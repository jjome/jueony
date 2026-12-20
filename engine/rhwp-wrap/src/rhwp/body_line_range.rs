use ::rhwp::renderer::layout::{EmbeddedTextMeasurer, TextMeasurer};
use super::{page_rect, structurally_editable_paragraph, EngineDocument, RenderNode, RenderNodeType};
use crate::{CaretRect, Rect, TextPosition};
use std::ops::Range;

pub(crate) struct VisibleBodyLine {
    pub bytes: Range<usize>,
    pub wrapped_end: Option<(f64, f64, f64)>,
}

impl EngineDocument {
    pub(crate) fn body_line_range(&self, page: u32, at: TextPosition) -> Option<Range<usize>> {
        Some(self.visible_body_line(page, at)?.bytes)
    }

    pub(crate) fn visible_body_line_end(
        &self, page: u32, at: TextPosition,
    ) -> Option<(Range<usize>, Option<CaretRect>)> {
        let Some(line) = self.visible_body_line(page, at) else { return self.stored_body_line_end(page, at) };
        // In a vertical section the line was read on the page lying on its side.
        let end = line.wrapped_end.map(|(x, y, height)| match self.core.vertical_page_width(page) {
            Some(width) => CaretRect { page_index: page, x: width - y - height, y: x, height, turned: true },
            None => CaretRect { page_index: page, x, y, height, turned: false },
        });
        Some((line.bytes, end))
    }

    /// The line of `at` by the paragraph's line records, for the paragraphs [`Self::visible_body_line`]
    /// does not read: those that hold objects, and those in columns.
    fn stored_body_line_end(&self, page: u32, at: TextPosition) -> Option<(Range<usize>, Option<CaretRect>)> {
        let paragraph = super::body_objects::with_objects(&self.core, at.paragraph).ok()?;
        let text = paragraph.text.as_str();
        if !text.is_char_boundary(at.byte) || self.caret_rect(at).ok()?.page_index != page {
            return None;
        }
        let mut starts: Vec<usize> = paragraph.line_segs.iter().map(|line| {
            let scalar = paragraph.char_offsets.partition_point(|&offset| offset < line.text_start);
            text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
        }).collect();
        starts.sort_unstable();
        starts.dedup();
        let start = starts.iter().copied().filter(|start| *start <= at.byte).next_back().unwrap_or(0);
        let Some(end) = starts.iter().copied().find(|next| *next > at.byte) else { return Some((start..text.len(), None)) };
        if text[..end].ends_with('\n') {
            return Some((start..end - 1, None));
        }
        // The place of a wrapped line's end is also the next line's start: it is shown after the
        // line's last letter.
        let last = text[..end].char_indices().next_back().map(|(byte, _)| byte).filter(|last| *last >= start)?;
        let before = self.caret_rect(TextPosition { byte: last, ..at }).ok()?;
        let middle = before.y + before.height / 2.0;
        let shown = self.layout(crate::PageRange(page..page + 1)).ok()?;
        let right = shown.pages.first()?.text.iter()
            .filter(|run| run.bounds.y <= middle && middle <= run.bounds.y + run.bounds.height
                && run.bounds.x <= before.x + 0.5 && before.x <= run.bounds.x + run.bounds.width)
            .map(|run| run.bounds.x + run.bounds.width).reduce(f64::max);
        Some((start..end, right.filter(|_| !before.turned).map(|x| CaretRect { x, ..before })))
    }

    pub(crate) fn viewport_body_line(
        &self, page: u32, viewport: Rect, end: bool,
    ) -> Option<(TextPosition, usize, Option<CaretRect>)> {
        self.plain_viewport_line(page, viewport, end).or_else(|| self.stored_viewport_line(page, viewport, end))
    }

    /// The first or last whole body line in view beside tables, objects and columns, by the
    /// paragraphs' line records.
    fn stored_viewport_line(&self, page: u32, viewport: Rect, end: bool) -> Option<(TextPosition, usize, Option<CaretRect>)> {
        if self.core.vertical_page_width(page).is_some() {
            return None;
        }
        let tree = self.core.reuse_cached_page_render_tree(page).ok()?;
        let mut lines = Vec::new();
        for body in tree.root.children.iter().filter(|node| visible(node) && matches!(node.node_type, RenderNodeType::Body { .. })) {
            for column in body.children.iter().filter(|node| visible(node) && matches!(node.node_type, RenderNodeType::Column(_))) {
                lines.extend(column.children.iter().filter(|node| visible(node)).filter_map(|node| match &node.node_type {
                    RenderNodeType::TextLine(line) if line.caption_owner.is_none() => Some((page_rect(node.bbox), line)),
                    _ => None,
                }));
            }
        }
        lines.retain(|(bounds, _)| bounds.y >= viewport.y - TOLERANCE && bounds.y + bounds.height <= viewport.y + viewport.height + TOLERANCE);
        lines.sort_by(|(a, _), (b, _)| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        if end {
            lines.reverse();
        }
        // The text of 미주 stands among the body's lines too: it is not where the caret goes.
        lines.into_iter().find_map(|(bounds, line)| {
            let paragraph = crate::BodyParagraph { section: line.section_index?, paragraph: line.para_index? };
            let owner = super::body_objects::with_objects(&self.core, paragraph).ok()?;
            let record = owner.line_segs.get(line.line_index? as usize)?;
            let scalar = owner.char_offsets.partition_point(|&offset| offset < record.text_start);
            let start = owner.text.char_indices().nth(scalar).map_or(owner.text.len(), |(byte, _)| byte);
            let (range, wrapped) = self.stored_body_line_end(page, TextPosition { paragraph, byte: start })?;
            let target = TextPosition { paragraph, byte: if end { range.end } else { range.start } };
            let affinity = wrapped.filter(|_| end);
            let caret = match affinity { Some(caret) => caret, None => self.caret_rect(target).ok()? };
            let on_line = caret.page_index == page && caret.y + caret.height > bounds.y && caret.y < bounds.y + bounds.height;
            on_line.then_some((target, range.start, affinity))
        })
    }

    fn plain_viewport_line(
        &self, page: u32, viewport: Rect, end: bool,
    ) -> Option<(TextPosition, usize, Option<CaretRect>)> {
        let sections = &self.core.document().sections;
        if sections.len() != 1
            || self.section_columns(0).ok()?.0 != 1
        {
            return None;
        }
        let tree = self.core.reuse_cached_page_render_tree(page).ok()?;
        let mut bodies = tree.root.children.iter().filter(|node| visible(node) && matches!(node.node_type, RenderNodeType::Body { .. }));
        let body = bodies.next()?;
        if bodies.next().is_some() { return None; }
        let RenderNodeType::Body { clip_rect } = &body.node_type else { return None; };
        let clip = super::intersect_rects(page_rect(tree.root.bbox), page_rect(body.bbox))?;
        let clip = if let Some(rect) = clip_rect { super::intersect_rects(clip, page_rect(*rect))? } else { clip };
        let mut columns = body.children.iter().filter(|node| visible(node) && matches!(node.node_type, RenderNodeType::Column(_)));
        let column = columns.next()?;
        if columns.next().is_some() { return None; }
        let viewport = super::intersect_rects(clip, viewport)?;
        let mut edge = None;
        let mut previous_bottom = f64::NEG_INFINITY;
        for node in column.children.iter().filter(|node| visible(node)) {
            let bounds = page_rect(node.bbox);
            let bottom = bounds.y + bounds.height;
            if !bounds.y.is_finite() || !bottom.is_finite() { return None; }
            if bounds.y >= viewport.y + viewport.height || bottom <= viewport.y { continue; }
            if bounds.y < previous_bottom - TOLERANCE
                || !matches!(node.node_type, RenderNodeType::TextLine(_))
            {
                return None;
            }
            previous_bottom = bottom;
            if end || edge.is_none() { edge = Some(node); }
        }
        let node = edge?;
        let bounds = page_rect(node.bbox);
        let RenderNodeType::TextLine(line) = &node.node_type else { return None; };
        if line.caption_owner.is_some() || bounds.y < viewport.y - TOLERANCE
            || bounds.y + bounds.height > viewport.y + viewport.height + TOLERANCE
        {
            return None;
        }
        let paragraph = crate::BodyParagraph { section: line.section_index?, paragraph: line.para_index? };
        let source = structurally_editable_paragraph(&self.core, paragraph).ok()?.text.as_str();
        if source.is_empty() || source.len() > 128 * 1024 { return None; }
        let bytes: Vec<_> = source.char_indices().map(|(byte, _)| byte).chain(std::iter::once(source.len())).collect();
        let origin = TextPosition { paragraph, byte: 0 };
        let (range, _) = source_line_range(node, viewport, source, &bytes, origin)?;
        let (verified, wrapped) = self.visible_body_line_end(page, TextPosition { byte: range.start, ..origin })?;
        if range != verified || end && range.end < source.len() && wrapped.is_none() {
            return None;
        }
        let target = TextPosition { byte: if end { range.end } else { range.start }, ..origin };
        let affinity = if end { wrapped } else { None };
        let caret = match affinity { Some(caret) => caret, None => self.caret_rect(target).ok()? };
        if caret.page_index != page || caret.x < viewport.x - TOLERANCE
            || caret.x > viewport.x + viewport.width + TOLERANCE || caret.y < viewport.y - TOLERANCE
            || caret.y + caret.height > viewport.y + viewport.height + TOLERANCE
        {
            return None;
        }
        Some((target, range.start, affinity))
    }

    /// The unrounded distance in DIPs from the start of a body paragraph's first line to `at`
    /// on that line. The engine's caret rectangles round x to 0.1 DIP (7.5 HWPUNIT), while
    /// Hangul 2024's 빠른 내어쓰기 (Shift+Tab) keeps this width in whole HWPUNITs. `None` when the
    /// line holds anything but plain horizontal text runs of the paragraph from its start.
    pub(crate) fn first_line_advance(&self, page: u32, at: TextPosition) -> Option<f64> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph).ok()?;
        let source = paragraph.text.as_str();
        let scalar = source.get(..at.byte)?.chars().count();
        let tree = self.core.body_page_render_tree(page).ok()?;
        let line = first_text_line(&tree.root, at)?;
        let mut origin = None;
        for child in line.children.iter().filter(|node| visible(node)) {
            let RenderNodeType::TextRun(run) = &child.node_type else { return None; };
            if run.section_index != Some(at.paragraph.section) || run.para_index != Some(at.paragraph.paragraph)
                || run.cell_context.is_some() || run.rotation != 0.0 || run.is_vertical || run.char_overlap.is_some()
                || run.display_or_text() != run.text || !child.bbox.x.is_finite()
            {
                return None;
            }
            let start = run.char_start?;
            let count = run.text.chars().count();
            if origin.is_none() && start != 0 {
                return None;
            }
            let origin = *origin.get_or_insert(child.bbox.x);
            if !source.chars().skip(start).take(count).eq(run.text.chars()) {
                return None;
            }
            if (start..=start + count).contains(&scalar) {
                let local = scalar - start;
                let advance = match &run.layout_positions {
                    Some(positions) if positions.len() == count + 1 => positions[local],
                    Some(_) => return None,
                    None => *EmbeddedTextMeasurer.compute_char_positions(&run.text, &run.style).get(local)?,
                };
                let width = child.bbox.x + advance - origin;
                return width.is_finite().then_some(width);
            }
        }
        None
    }

    fn visible_body_line(&self, page: u32, at: TextPosition) -> Option<VisibleBodyLine> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph).ok()?;
        let source = paragraph.text.as_str();
        let section = self.core.document().sections.get(at.paragraph.section)?;
        if source.is_empty() || source.len() > 128 * 1024 || !source.is_char_boundary(at.byte)
            || self.section_columns(at.paragraph.section).ok()?.0 != 1
        {
            return None;
        }
        let tree = self.core.body_page_render_tree(page).ok()?;
        projected_body_line(&tree.root, source, at)
    }
}

fn visible(node: &RenderNode) -> bool {
    node.visible && !node.editor_only
}

/// The first line (line index 0) of `at`'s body paragraph anywhere on the page.
fn first_text_line(node: &RenderNode, at: TextPosition) -> Option<&RenderNode> {
    if !visible(node) {
        return None;
    }
    if let RenderNodeType::TextLine(line) = &node.node_type {
        // A cell's lines carry the cell paragraph's index: they are known by their runs' cell context.
        let in_cell = node.children.iter().any(|child| {
            matches!(&child.node_type, RenderNodeType::TextRun(run) if run.cell_context.is_some())
        });
        let owned = line.section_index == Some(at.paragraph.section) && line.para_index == Some(at.paragraph.paragraph)
            && line.line_index == Some(0) && line.caption_owner.is_none() && !in_cell;
        return if owned { Some(node) } else { None };
    }
    node.children.iter().find_map(|child| first_text_line(child, at))
}

const TOLERANCE: f64 = 0.01;

fn contains(clip: Rect, bounds: Rect) -> bool {
    [bounds.x, bounds.y, bounds.width, bounds.height].into_iter().all(f64::is_finite)
        && bounds.width > 0.0 && bounds.height > 0.0
        && bounds.x >= clip.x - TOLERANCE && bounds.y >= clip.y - TOLERANCE
        && bounds.x + bounds.width <= clip.x + clip.width + TOLERANCE
        && bounds.y + bounds.height <= clip.y + clip.height + TOLERANCE
}

fn projected_body_line(root: &RenderNode, source: &str, at: TextPosition) -> Option<VisibleBodyLine> {
    let mut bodies = root.children.iter().filter(|node| visible(node) && matches!(node.node_type, RenderNodeType::Body { .. }));
    let body = bodies.next()?;
    if bodies.next().is_some() { return None; }
    let RenderNodeType::Body { clip_rect } = &body.node_type else { return None; };
    let clip = super::intersect_rects(page_rect(root.bbox), page_rect(body.bbox))?;
    let clip = if let Some(rect) = clip_rect { super::intersect_rects(clip, page_rect(*rect))? } else { clip };

    let mut columns = body.children.iter().filter(|node| visible(node) && matches!(node.node_type, RenderNodeType::Column(_)));
    let column = columns.next()?;
    if columns.next().is_some() { return None; }
    let bytes: Vec<_> = source.char_indices().map(|(byte, _)| byte).chain(std::iter::once(source.len())).collect();
    let mut previous: Option<(Range<usize>, f64, u32)> = None;
    let mut target = None;
    for node in column.children.iter().filter(|node| visible(node)) {
        let RenderNodeType::TextLine(line) = &node.node_type else { continue; };
        if line.section_index != Some(at.paragraph.section) || line.para_index != Some(at.paragraph.paragraph) {
            continue;
        }
        if line.caption_owner.is_some() { return None; }
        let (range, end) = source_line_range(node, clip, source, &bytes, at)?;
        let line_index = line.line_index?;
        let y = node.bbox.y;
        if !y.is_finite() || previous.as_ref().is_some_and(|(prior, prior_y, prior_index)|
            prior.end != range.start || *prior_y >= y || prior_index.checked_add(1) != Some(line_index))
        {
            return None;
        }
        if range.contains(&at.byte) || range.end == source.len() && at.byte == range.end {
            if target.is_some() { return None; }
            target = Some(VisibleBodyLine {
                bytes: range.clone(),
                wrapped_end: if range.end < source.len() { end } else { None },
            });
        }
        previous = Some((range, y, line_index));
    }
    let target = target?;
    // A wrap whose next source line is on another page is outside this contract.
    (target.bytes.end == source.len() || previous?.0.start >= target.bytes.end).then_some(target)
}

fn source_line_range(
    line: &RenderNode, clip: Rect, source: &str, bytes: &[usize], at: TextPosition,
) -> Option<(Range<usize>, Option<(f64, f64, f64)>)> {
    let mut first = None;
    let mut through = 0;
    let mut prev_right = f64::NEG_INFINITY;
    let mut end_caret = None;
    for child in line.children.iter().filter(|node| visible(node)) {
        let RenderNodeType::TextRun(run) = &child.node_type else { return None; };
        if run.section_index != Some(at.paragraph.section) || run.para_index != Some(at.paragraph.paragraph)
            || run.cell_context.is_some() || run.rotation != 0.0 || run.is_vertical || run.char_overlap.is_some()
            || run.display_or_text() != run.text || run.text.is_empty() || run.is_line_break_end
        {
            return None;
        }
        let start = run.char_start?;
        let end = start.checked_add(run.text.chars().count())?;
        let mut bounds = page_rect(child.bbox);
        // 양쪽·배분 정렬 puts its spacing after every letter, the last one too; that blank is no ink.
        bounds.width -= run.style.extra_char_spacing.max(0.0);
        if !contains(clip, bounds) || bounds.x < prev_right - 0.01
            || first.is_some() && start != through || source.get(*bytes.get(start)?..*bytes.get(end)?)? != run.text
        {
            return None;
        }
        first.get_or_insert(start);
        through = end;
        prev_right = bounds.x + bounds.width;
        let height = run.style.font_size;
        let y = bounds.y + run.baseline - height * 0.8;
        // The trailing caret is a point on the right clip edge. Its painted
        // stroke is clipped by the viewport, not part of the body run bounds.
        let right = clip.x + clip.width;
        let inside_clip = prev_right <= right + TOLERANCE && y.is_finite()
            && height.is_finite() && height > 0.0 && y >= clip.y - TOLERANCE
            && y + height <= clip.y + clip.height + TOLERANCE;
        #[cfg(test)]
        if start <= 51 && end >= 46 {
            eprintln!("line-clip: run={start}..{end} bounds={bounds:?} caret=({prev_right}, {y}, {height}) clip={clip:?} accepted={inside_clip}");
        }
        end_caret = inside_clip.then_some((prev_right.min(right), y, height));
    }
    Some((*bytes.get(first?)?..*bytes.get(through)?, end_caret))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, BodyParagraph, DocumentFormat, NewDocument};

    #[test]
    fn body_line_range_owns_exact_visible_wrapped_bytes() {
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let at = |byte| TextPosition { paragraph, byte };
        let text = "한🙂글자동줄바꿈경계".repeat(320);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = new_document(NewDocument::default()).unwrap();
            seed.paste_body(at(0), at(0), &[text.as_str()]).unwrap();
            let document = open_document(&seed.encode(format).unwrap()).unwrap();
            let mut starts = Vec::new();
            for (byte, _) in text.char_indices() {
                let rect = document.inner.caret_rect(at(byte)).unwrap();
                assert_eq!(rect.page_index, 0);
                if starts.last().is_none_or(|&(_, y)| y != rect.y) {
                    starts.push((byte, rect.y));
                    if starts.len() == 3 { break; }
                }
            }
            let caret_inferred = starts[1].0..starts[2].0;
            let inside = caret_inferred.start + text[caret_inferred.start..].chars().next().unwrap().len_utf8();
            let rect = document.inner.caret_rect(at(inside)).unwrap();
            let tree = document.inner.core.build_page_render_tree(0).unwrap();
            let y = rect.y + rect.height / 2.0;
            let hit_start = document.inner.hit_test_body(0, 1.0, y).unwrap().unwrap();
            let hit_end = document.inner.hit_test_body(0, tree.root.bbox.width - 1.0, y).unwrap().unwrap();
            assert_eq!(hit_start.paragraph, paragraph);
            assert_eq!(hit_end.paragraph, paragraph);
            let expected = hit_start.byte..hit_end.byte;
            assert!(expected.contains(&inside) && expected.end < text.len() && text[expected.clone()].contains('🙂'));
            let (range, visual) = document.visible_body_line_end(0, at(inside)).unwrap();
            println!("{format:?}: range={range:?} visual={visual:?}");
            assert_eq!(range, expected, "{format:?}");
            assert!(visual.is_some(), "{format:?}: verified line should supply a visual caret");
            assert_eq!(document.body_line_range(0, at(expected.start)), Some(expected.clone()), "{format:?}");
            assert_ne!(document.body_line_range(0, at(expected.end)), Some(expected.clone()), "{format:?}");
            assert_eq!(document.body_line_range(0, at(expected.start + 1)), None, "interior UTF-8 byte");
            println!("{format:?}: renderer/hit-test {:?}, scalar caret row transitions {:?}", expected, caret_inferred);
            let mut root = document.inner.core.build_page_render_tree(0).unwrap().root;
            let body = root.children.iter_mut().find(|node| matches!(node.node_type, RenderNodeType::Body { .. })).unwrap();
            let RenderNodeType::Body { clip_rect } = &mut body.node_type else { unreachable!() };
            *clip_rect = Some(::rhwp::renderer::render_tree::BoundingBox::new(0.0, 0.0, 1.0, 1.0));
            assert!(projected_body_line(&root, &text, at(inside)).is_none(), "clipped glyphs");
            let body = root.children.iter_mut().find(|node| matches!(node.node_type, RenderNodeType::Body { .. })).unwrap();
            body.node_type = RenderNodeType::FootnoteArea;
            assert!(projected_body_line(&root, &text, at(inside)).is_none(), "identical tags inside footnote");
        }
    }

    #[test]
    fn first_line_advance_is_the_unrounded_layout_width() {
        // Hangul 2024 (12-13): Shift+Tab after "가나다 " in the default 함초롬바탕 10pt stores a
        // first line of -6832/14400 inch, 3 × 972 + 500 HWPUNIT. Caret rectangles say 45.5 DIP.
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let at = |byte| TextPosition { paragraph, byte };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = new_document(NewDocument::default()).unwrap();
            seed.paste_body(at(0), at(0), &["가나다 라마바"]).unwrap();
            let document = open_document(&seed.encode(format).unwrap()).unwrap();
            let caret = |byte| document.inner.caret_rect(at(byte)).unwrap();
            let width = document.first_line_advance(0, at("가나다 ".len())).unwrap();
            assert!((width * 75.0 - 3416.0).abs() < 1e-6, "{format:?}: {}", width * 75.0);
            assert!((caret("가나다 ".len()).x - caret(0).x - width).abs() <= 0.1, "{format:?}");
            assert_eq!(document.first_line_advance(0, at(0)), Some(0.0), "{format:?}");
            let whole = document.first_line_advance(0, at("가나다 라마바".len())).unwrap();
            assert!((whole * 75.0 - (6.0 * 972.0 + 500.0)).abs() < 1e-6, "{format:?}: {}", whole * 75.0);
            assert_eq!(document.first_line_advance(0, at(1)), None, "{format:?}: inside a character");
        }
    }
}
