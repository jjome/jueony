use super::{page_rect, structurally_editable_paragraph, EngineDocument, RenderNode, RenderNodeType};
use crate::{Rect, TextPosition};
use std::ops::Range;

impl EngineDocument {
    pub(crate) fn body_line_range(&self, page: u32, at: TextPosition) -> Option<Range<usize>> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph).ok()?;
        let source = paragraph.text.as_str();
        let section = self.core.document().sections.get(at.paragraph.section)?;
        if source.is_empty() || source.len() > 128 * 1024 || !source.is_char_boundary(at.byte)
            || section.section_def.text_direction != 0 || self.section_columns(at.paragraph.section).ok()?.0 != 1
        {
            return None;
        }
        let tree = self.core.reuse_cached_page_render_tree(page).ok()?;
        projected_line_range(&tree.root, source, at)
    }
}

fn visible(node: &RenderNode) -> bool {
    node.visible && !node.editor_only
}

fn contains(clip: Rect, bounds: Rect) -> bool {
    const TOLERANCE: f64 = 0.01;
    [bounds.x, bounds.y, bounds.width, bounds.height].into_iter().all(f64::is_finite)
        && bounds.width > 0.0 && bounds.height > 0.0
        && bounds.x >= clip.x - TOLERANCE && bounds.y >= clip.y - TOLERANCE
        && bounds.x + bounds.width <= clip.x + clip.width + TOLERANCE
        && bounds.y + bounds.height <= clip.y + clip.height + TOLERANCE
}

fn projected_line_range(root: &RenderNode, source: &str, at: TextPosition) -> Option<Range<usize>> {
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
        let range = source_line_range(node, clip, source, &bytes, at)?;
        let line_index = line.line_index?;
        let y = node.bbox.y;
        if !y.is_finite() || previous.as_ref().is_some_and(|(prior, prior_y, prior_index)|
            prior.end != range.start || *prior_y >= y || prior_index.checked_add(1) != Some(line_index))
        {
            return None;
        }
        if range.contains(&at.byte) || range.end == source.len() && at.byte == range.end {
            if target.is_some() { return None; }
            target = Some(range.clone());
        }
        previous = Some((range, y, line_index));
    }
    let target = target?;
    // A wrap whose next source line is on another page is outside this contract.
    (target.end == source.len() || previous?.0.start >= target.end).then_some(target)
}

fn source_line_range(
    line: &RenderNode, clip: Rect, source: &str, bytes: &[usize], at: TextPosition,
) -> Option<Range<usize>> {
    let mut first = None;
    let mut through = 0;
    let mut prev_right = f64::NEG_INFINITY;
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
        let bounds = page_rect(child.bbox);
        if !contains(clip, bounds) || bounds.x < prev_right - 0.01
            || first.is_some() && start != through || source.get(*bytes.get(start)?..*bytes.get(end)?)? != run.text
        {
            return None;
        }
        first.get_or_insert(start);
        through = end;
        prev_right = bounds.x + bounds.width;
    }
    Some(*bytes.get(first?)?..*bytes.get(through)?)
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
            assert_eq!(document.body_line_range(0, at(inside)), Some(expected.clone()), "{format:?}");
            assert_eq!(document.body_line_range(0, at(expected.start)), Some(expected.clone()), "{format:?}");
            assert_ne!(document.body_line_range(0, at(expected.end)), Some(expected.clone()), "{format:?}");
            assert_eq!(document.body_line_range(0, at(expected.start + 1)), None, "interior UTF-8 byte");
            println!("{format:?}: renderer/hit-test {:?}, scalar caret row transitions {:?}", expected, caret_inferred);
            let mut root = document.inner.core.build_page_render_tree(0).unwrap().root;
            let body = root.children.iter_mut().find(|node| matches!(node.node_type, RenderNodeType::Body { .. })).unwrap();
            let RenderNodeType::Body { clip_rect } = &mut body.node_type else { unreachable!() };
            *clip_rect = Some(::rhwp::renderer::render_tree::BoundingBox::new(0.0, 0.0, 1.0, 1.0));
            assert_eq!(projected_line_range(&root, &text, at(inside)), None, "clipped glyphs");
            let body = root.children.iter_mut().find(|node| matches!(node.node_type, RenderNodeType::Body { .. })).unwrap();
            body.node_type = RenderNodeType::FootnoteArea;
            assert_eq!(projected_line_range(&root, &text, at(inside)), None, "identical tags inside footnote");
        }
    }
}
