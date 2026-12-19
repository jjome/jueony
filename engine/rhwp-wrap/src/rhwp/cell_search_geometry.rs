use super::*;
use crate::{CellSearchFragment, DocumentSourceLocation, NestedCellRange};
use ::rhwp::renderer::render_tree::TextRunNode;

/// A validated, read-only span borrowing the exact document used for text and geometry.
pub struct ReadBodySectionSpan<'a> {
    document: &'a EngineDocument,
    first: BodyParagraph,
    sections: Vec<Vec<BodySlice<'a>>>,
}

struct BodySlice<'a> {
    source: &'a str,
    prefix: &'a str,
    selected: &'a str,
}

impl ReadBodySectionSpan<'_> {
    /// Returns source text in document order. Paragraph and section boundaries
    /// each contribute one CRLF, including boundaries around empty sections.
    pub fn plain_text(&self) -> String {
        let mut text = String::new();
        for (section, paragraphs) in self.sections.iter().enumerate() {
            if section != 0 {
                text.push_str("\r\n");
            }
            for (index, slice) in paragraphs.iter().enumerate() {
                if index != 0 {
                    text.push_str("\r\n");
                }
                text.push_str(slice.selected);
            }
        }
        text
    }

    /// Projects only matching visible body runs on the requested page.
    pub fn fragments(&self, page: u32) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        let tree = self.document.core.reuse_cached_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        Ok(page_fragments(&tree.root, page, |run, body| {
            if !body || run.cell_context.is_some() {
                return None;
            }
            let section = run.section_index?.checked_sub(self.first.section)?;
            let first_paragraph = if section == 0 { self.first.paragraph } else { 0 };
            let paragraph = run.para_index?.checked_sub(first_paragraph)?;
            let slice = self.sections.get(section)?.get(paragraph)?;
            body_run_span(run, slice.source, slice.scalar_range())
        }))
    }
}

impl BodySlice<'_> {
    fn scalar_range(&self) -> Range<usize> {
        let offset = self.prefix.chars().count();
        offset..offset + self.selected.chars().count()
    }
}

impl EngineDocument {
    pub(crate) fn read_body_section_span(
        &self, start: TextPosition, end: TextPosition,
    ) -> Result<ReadBodySectionSpan<'_>, EditDocumentError> {
        let first = start.paragraph;
        let last = end.paragraph;
        if first.section >= last.section {
            return Err(EditDocumentError::InvalidRange);
        }
        let source = self.core.document().sections.get(first.section..=last.section)
            .ok_or(EditDocumentError::InvalidRange)?;
        let mut sections = Vec::with_capacity(source.len());
        for (offset, section) in source.iter().enumerate() {
            let section_index = first.section + offset;
            let from = if section_index == first.section { first.paragraph } else { 0 };
            let to = if section_index == last.section {
                last.paragraph.checked_add(1).ok_or(EditDocumentError::InvalidRange)?
            } else {
                section.paragraphs.len()
            };
            if (section_index == first.section && from >= to) || to > section.paragraphs.len() {
                return Err(EditDocumentError::InvalidRange);
            }
            let paragraphs = (from..to).map(|index| {
                self.shown_body_slice(BodyParagraph { section: section_index, paragraph: index }, start, end)
            }).collect::<Result<Vec<_>, _>>()?;
            sections.push(paragraphs);
        }
        Ok(ReadBodySectionSpan { document: self, first, sections })
    }

    pub(crate) fn cell_search_fragments(&self, range: &CellTextRange) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        let cell = resolve_cell_paragraph(&self.core, range.paragraph)?;
        let target = range.paragraph;
        let TableAddress { anchor, control } = target.table;
        let text = self.source_text(DocumentSourceLocation::Cell(target))
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        self.search_fragments(anchor, &[(control, cell.index, target.paragraph)], text, &range.bytes)
    }

    pub(crate) fn nested_cell_search_fragments(&self, range: &NestedCellRange) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        // A paragraph with 글자 겹치기 or 각주/미주 marks is read too: a block there is drawn (12-18).
        let (paragraph, path) = nested_cell::resolve_with(&self.core, &range.address, true)?;
        self.search_fragments(range.address.anchor, &path, &paragraph.text, &range.bytes)
    }

    fn search_fragments(
        &self, anchor: BodyParagraph, path: &[(usize, usize, usize)], source: &str, bytes: &Range<usize>,
    ) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        let (before, selected) = replacement_source(source, bytes, "")?;
        let start = before.chars().count();
        let end = start + selected.chars().count();
        let mut fragments = Vec::new();
        for page_index in 0..self.core.page_count() {
            let tree = self.core.build_page_render_tree(page_index).map_err(|_| EditDocumentError::EditFailed)?;
            fragments.extend(page_fragments(&tree.root, page_index, |run, _| {
                let context = run.cell_context.as_ref()?;
                (run.section_index == Some(anchor.section) && context.parent_para_index == anchor.paragraph
                    && !context.in_textbox && context.path.iter().map(|step| {
                        (step.control_index, step.cell_index, step.cell_para_index)
                    }).eq(path.iter().copied())).then_some(start..end)
            }));
        }
        Ok(fragments)
    }

    pub(crate) fn body_span_fragments(
        &self, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        let first = start.paragraph;
        if first.section != end.paragraph.section || first.paragraph >= end.paragraph.paragraph {
            return Err(EditDocumentError::InvalidRange);
        }
        // A block runs over tables, pictures and notes too; only the text it finds is marked here.
        let paragraphs = (first.paragraph..=end.paragraph.paragraph).map(|paragraph| {
            let slice = self.shown_body_slice(BodyParagraph { paragraph, ..first }, start, end)?;
            Ok((slice.source, slice.scalar_range()))
        }).collect::<Result<Vec<_>, EditDocumentError>>()?;
        let tree = self.core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        Ok(page_fragments(&tree.root, page, |run, body| {
            if !body || run.cell_context.is_some() || run.section_index != Some(first.section) {
                return None;
            }
            let index = run.para_index?.checked_sub(first.paragraph)?;
            let (source, span) = paragraphs.get(index)?;
            body_run_span(run, source, span.clone())
        }))
    }

    pub(crate) fn body_span_plain_text(
        &self, start: TextPosition, end: TextPosition,
    ) -> Result<String, EditDocumentError> {
        let mut text = String::new();
        for (index, slice) in self.body_span_slices(start, end)?.enumerate() {
            if index != 0 {
                text.push_str("\r\n");
            }
            text.push_str(slice?.selected);
        }
        Ok(text)
    }

    fn body_span_slices(
        &self, start: TextPosition, end: TextPosition,
    ) -> Result<impl Iterator<Item = Result<BodySlice<'_>, EditDocumentError>>, EditDocumentError> {
        let first = start.paragraph;
        let last = end.paragraph;
        if first.section != last.section || first.paragraph >= last.paragraph {
            return Err(EditDocumentError::InvalidRange);
        }
        Ok((first.paragraph..=last.paragraph).map(move |index| {
            self.checked_body_slice(BodyParagraph { paragraph: index, ..first }, start, end)
        }))
    }

    /// The selected text of any paragraph, whatever objects and fields it holds.
    fn shown_body_slice(
        &self, address: BodyParagraph, start: TextPosition, end: TextPosition,
    ) -> Result<BodySlice<'_>, EditDocumentError> {
        let source = body_paragraph(&self.core, address).ok_or(EditDocumentError::ParagraphNotFound)?.text.as_str();
        let from = if address == start.paragraph { start.byte } else { 0 };
        let to = if address == end.paragraph { end.byte } else { source.len() };
        let prefix = source.get(..from).ok_or(EditDocumentError::InvalidRange)?;
        let selected = source.get(from..to).ok_or(EditDocumentError::InvalidRange)?;
        Ok(BodySlice { source, prefix, selected })
    }

    fn checked_body_slice(
        &self, address: BodyParagraph, start: TextPosition, end: TextPosition,
    ) -> Result<BodySlice<'_>, EditDocumentError> {
        let paragraph = editable_paragraph(&self.core, address)?;
        if has_unmapped_annotations(paragraph)
            || paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t')
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let source = paragraph.text.as_str();
        let from = if address == start.paragraph { start.byte } else { 0 };
        let to = if address == end.paragraph { end.byte } else { source.len() };
        let prefix = source.get(..from).ok_or(EditDocumentError::InvalidRange)?;
        let selected = source.get(from..to).ok_or(EditDocumentError::InvalidRange)?;
        Ok(BodySlice { source, prefix, selected })
    }
}

fn body_run_span(run: &TextRunNode, source: &str, span: Range<usize>) -> Option<Range<usize>> {
    let offset = run.char_start?;
    let count = run.text.chars().count();
    source.chars().skip(offset).take(count).eq(run.text.chars()).then_some(span)
}

pub(super) fn owned_direct_story_runs(
    core: &DocumentCore, rectangle: &RenderNode, page: u32, owner: crate::BodyObjectAddress, outer: crate::Rect,
    first: usize, projected: &[PageTextRun],
) -> Option<crate::TextBoxStoryRuns> {
    use ::rhwp::model::shape::ShapeObject;
    if projected.is_empty() {
        return None;
    }
    let host = body_paragraph(core, owner.anchor)?;
    let Control::Shape(shape) = host.controls.get(owner.control)? else { return None };
    let ShapeObject::Rectangle(model) = shape.as_ref() else { return None };
    let [paragraph] = model.drawing.text_box.as_ref()?.paragraphs.as_slice() else { return None };
    let source = paragraph.text.as_str();
    if source.is_empty() {
        return None;
    }
    let count = source.chars().count();
    let mut next = 0;
    let fragments = page_fragments(rectangle, page, |run, _| {
        let context = run.cell_context.as_ref()?;
        let [entry] = context.path.as_slice() else { return None };
        if !context.in_textbox || context.parent_para_index != owner.anchor.paragraph
            || run.section_index != Some(owner.anchor.section) || run.para_index != Some(0)
            || entry.control_index != owner.control || entry.cell_index != 0 || entry.cell_para_index != 0
            || run.char_start != Some(next)
        {
            return None;
        }
        let span = body_run_span(run, source, 0..count)?;
        next = next.checked_add(run.text.chars().count())?;
        Some(span)
    });
    if next != count || fragments.len() != projected.len() {
        return None;
    }
    for (index, (fragment, run)) in fragments.iter().zip(projected).enumerate() {
        let bounds = fragment.bounds;
        // Reconstructing the intersection's width/height subtracts the origin
        // from a rounded edge. Compare the original edges instead.
        let (right, bottom) = (bounds.x + bounds.width, bounds.y + bounds.height);
        let (outer_right, outer_bottom) = (outer.x + outer.width, outer.y + outer.height);
        if fragment.run != index || bounds != run.bounds || fragment.utf16.start != 0
            || fragment.utf16.end as usize != run.text.encode_utf16().count()
            || ![bounds.x, bounds.y, right, bottom, outer.x, outer.y, outer_right, outer_bottom]
                .into_iter().all(f64::is_finite)
            || !(outer.x <= bounds.x && bounds.x < right && right <= outer_right
                && outer.y <= bounds.y && bounds.y < bottom && bottom <= outer_bottom)
        {
            return None;
        }
    }
    Some(crate::TextBoxStoryRuns { first, count: projected.len(), utf16_len: source.encode_utf16().count().try_into().ok()? })
}

/// The caret of a direct box whose one paragraph is empty, in page DIPs. Hangul puts it at the
/// start of the first line inside the box margins. The engine lays an empty paragraph out with
/// one empty run for the caret, which the page leaves out; its place follows the engine's own
/// caret rule (baseline less 0.8 of the font size, one font size high). Without that run, the
/// caret stands at the inner top-left of the box, one default character (10 pt) high.
pub(super) fn empty_direct_story_caret(
    core: &DocumentCore, rectangle: &RenderNode, owner: crate::BodyObjectAddress, outer: crate::Rect,
) -> Option<crate::Rect> {
    use ::rhwp::model::shape::ShapeObject;
    let host = body_paragraph(core, owner.anchor)?;
    let Control::Shape(shape) = host.controls.get(owner.control)? else { return None };
    let ShapeObject::Rectangle(model) = shape.as_ref() else { return None };
    let [paragraph] = model.drawing.text_box.as_ref()?.paragraphs.as_slice() else { return None };
    if !paragraph.text.is_empty() {
        return None;
    }
    let mut empty_run = None;
    let mut inner = None;
    let mut pending = vec![rectangle];
    while let Some(node) = pending.pop() {
        if !node.visible || node.editor_only {
            continue;
        }
        match &node.node_type {
            RenderNodeType::TextBox if inner.is_none() => inner = Some(node.bbox),
            RenderNodeType::TextRun(run) => {
                let owned = run.cell_context.as_ref().is_some_and(|context| {
                    matches!(context.path.as_slice(), [entry] if context.in_textbox
                        && context.parent_para_index == owner.anchor.paragraph
                        && entry.control_index == owner.control && entry.cell_index == 0
                        && entry.cell_para_index == 0)
                }) && run.section_index == Some(owner.anchor.section) && run.char_start == Some(0);
                // Any run with text means the page shows something other than an empty story.
                if !run.display_or_text().is_empty() {
                    return None;
                }
                if owned && empty_run.is_none() && run.is_vertical {
                    // 세로 글상자: a level bar as wide as the column.
                    empty_run = Some(crate::Rect { x: node.bbox.x, y: node.bbox.y, width: node.bbox.width, height: 0.0 });
                } else if owned && empty_run.is_none() && run.rotation == 0.0 {
                    let size = run.style.font_size;
                    empty_run = Some(crate::Rect {
                        x: node.bbox.x, y: node.bbox.y + run.baseline - size * 0.8, width: 0.0, height: size,
                    });
                }
            }
            _ => {}
        }
        pending.extend(node.children.iter().rev());
    }
    let caret = empty_run.or_else(|| {
        let inner = inner?;
        Some(crate::Rect { x: inner.x, y: inner.y, width: 0.0, height: 10.0 * 96.0 / 72.0 })
    })?;
    // A low box may cut the caret off below, but its top stays inside the box.
    let (right, bottom) = (outer.x + outer.width, outer.y + outer.height);
    ([caret.x, caret.y, caret.height, right, bottom].into_iter().all(f64::is_finite) && (caret.height > 0.0 || caret.width > 0.0)
        && outer.x <= caret.x && caret.x < right && outer.y <= caret.y && caret.y < bottom)
        .then_some(caret)
}

fn page_fragments(
    root: &RenderNode, page_index: u32,
    mut scalar_span: impl FnMut(&TextRunNode, bool) -> Option<Range<usize>>,
) -> Vec<CellSearchFragment> {
    let mut fragments = Vec::new();
    let mut run_index = 0;
    let mut pending = vec![(root, false)];
    while let Some((node, body)) = pending.pop() {
        if !node.visible || node.editor_only {
            continue;
        }
        let body = match node.node_type {
            RenderNodeType::Body { .. } => true,
            RenderNodeType::Table(_) | RenderNodeType::TextBox | RenderNodeType::Group(_)
            | RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::FootnoteArea => false,
            _ => body,
        };
        pending.extend(node.children.iter().rev().map(|child| (child, body)));
        let RenderNodeType::TextRun(run) = &node.node_type else { continue };
        if run.rotation != 0.0 && !run.is_vertical || run.display_or_text().is_empty() {
            continue;
        }
        let index = run_index;
        run_index += 1;
        let Some(span) = scalar_span(run, body) else { continue };
        let Some(run_start) = run.char_start else { continue };
        let from = span.start.max(run_start);
        let to = span.end.min(run_start + run.text.chars().count());
        // 기호 대체 shows another character in vertical text, still one for one.
        if from >= to || run.display_or_text() != run.text && !run.is_vertical {
            continue;
        }
        let boundary = |scalar: usize| run.text.chars().take(scalar - run_start)
            .map(char::len_utf16).sum::<usize>();
        let (Ok(from), Ok(to)) = (u32::try_from(boundary(from)), u32::try_from(boundary(to))) else { continue };
        fragments.push(CellSearchFragment { page_index, run: index, utf16: from..to, bounds: page_rect(node.bbox) });
    }
    fragments
}

#[cfg(test)]
#[test]
fn g091_direct_rectangle_story_runs_match_owned_canvas_projection() {
    use ::rhwp::model::shape::ShapeObject;

    for (format, bytes) in [
        ("HWP", include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwp").as_slice()),
        ("HWPX", include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx").as_slice()),
    ] {
        let doc = EngineDocument::open(bytes).unwrap();
        let page = doc.project_page(0, true).unwrap();
        let [textbox] = page.text_boxes.as_slice() else { panic!("expected one visible Rectangle") };
        assert!(textbox.restorable_selection);
        let owner = textbox.owner;
        let host = body_paragraph(&doc.core, owner.anchor).unwrap();
        let Control::Shape(shape) = &host.controls[owner.control] else { panic!("expected shape") };
        let ShapeObject::Rectangle(rectangle) = shape.as_ref() else { panic!("expected Rectangle") };
        let [paragraph] = rectangle.drawing.text_box.as_ref().unwrap().paragraphs.as_slice()
            else { panic!("expected one story paragraph") };
        let source = paragraph.text.as_str();
        let root = doc.core.build_page_render_tree(0).unwrap().root;
        let runs = |control| page_fragments(&root, 0, |run, body| {
            let context = run.cell_context.as_ref()?;
            let [entry] = context.path.as_slice() else { return None };
            if body || !context.in_textbox || context.parent_para_index != owner.anchor.paragraph
                || run.section_index != Some(owner.anchor.section) || run.para_index != Some(0)
                || entry.control_index != control || entry.cell_index != 0 || entry.cell_para_index != 0
            {
                return None;
            }
            body_run_span(run, source, 0..source.chars().count())
        });
        let fragments = runs(owner.control);
        assert!(!fragments.is_empty());
        let reconstructed_exactly = fragments.iter()
            .all(|fragment| intersect_rects(fragment.bounds, textbox.bounds) == Some(fragment.bounds));
        eprintln!("{format}: {} owned run(s), old reconstructed intersection equals original: {reconstructed_exactly}", fragments.len());
        let proof = textbox.story_runs.unwrap_or_else(|| panic!("{format}: missing complete direct Rectangle story"));
        assert_eq!(proof.count, fragments.len());
        assert_eq!(proof.utf16_len as usize, source.encode_utf16().count());
        assert!(fragments.iter().enumerate().all(|(index, fragment)| fragment.run == proof.first + index));
        let mut displayed = String::new();
        for fragment in fragments {
            let rendered = &page.text[fragment.run];
            assert_eq!(fragment.bounds, rendered.bounds);
            let utf16: Vec<_> = rendered.text.encode_utf16().collect();
            let span = fragment.utf16.start as usize..fragment.utf16.end as usize;
            displayed.push_str(&String::from_utf16(&utf16[span]).unwrap());
        }
        assert_eq!(displayed, source);
        assert!(runs(owner.control + 1).is_empty());
    }
}
