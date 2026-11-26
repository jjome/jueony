use super::*;
use crate::{CellSearchFragment, DocumentSourceLocation, NestedCellRange};
use ::rhwp::renderer::render_tree::TextRunNode;

impl EngineDocument {
    pub(crate) fn cell_search_fragments(&self, range: &CellTextRange) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        let cell = resolve_cell_paragraph(&self.core, range.paragraph)?;
        let target = range.paragraph;
        let TableAddress { anchor, control } = target.table;
        let text = self.source_text(DocumentSourceLocation::Cell(target))
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        self.search_fragments(anchor, &[(control, cell.index, target.paragraph)], text, &range.bytes)
    }

    pub(crate) fn nested_cell_search_fragments(&self, range: &NestedCellRange) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        let (text, path) = nested_cell::resolve(&self.core, &range.address)?;
        self.search_fragments(range.address.anchor, &path, text, &range.bytes)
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
        let mut paragraphs = Vec::new();
        for slice in self.body_span_slices(start, end)? {
            let (source, prefix, selected) = slice?;
            let offset = prefix.chars().count();
            paragraphs.push((source, offset..offset + selected.chars().count()));
        }
        let tree = self.core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        Ok(page_fragments(&tree.root, page, |run, body| {
            if !body || run.cell_context.is_some() || run.section_index != Some(first.section) {
                return None;
            }
            let index = run.para_index?.checked_sub(first.paragraph)?;
            let (source, span) = paragraphs.get(index)?;
            let offset = run.char_start?;
            let count = run.text.chars().count();
            source.chars().skip(offset).take(count).eq(run.text.chars()).then(|| span.clone())
        }))
    }

    pub(crate) fn body_span_plain_text(
        &self, start: TextPosition, end: TextPosition,
    ) -> Result<String, EditDocumentError> {
        let mut text = String::new();
        for (index, slice) in self.body_span_slices(start, end)?.enumerate() {
            let (_, _, selected) = slice?;
            if index != 0 {
                text.push_str("\r\n");
            }
            text.push_str(selected);
        }
        Ok(text)
    }

    fn body_span_slices(
        &self, start: TextPosition, end: TextPosition,
    ) -> Result<impl Iterator<Item = Result<(&str, &str, &str), EditDocumentError>>, EditDocumentError> {
        let first = start.paragraph;
        let last = end.paragraph;
        if first.section != last.section || first.paragraph >= last.paragraph {
            return Err(EditDocumentError::InvalidRange);
        }
        Ok((first.paragraph..=last.paragraph).map(move |index| {
            let paragraph = editable_paragraph(&self.core, BodyParagraph { paragraph: index, ..first })?;
            if has_unmapped_annotations(paragraph)
                || paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t')
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let source = paragraph.text.as_str();
            let from = if index == first.paragraph { start.byte } else { 0 };
            let to = if index == last.paragraph { end.byte } else { source.len() };
            let prefix = source.get(..from).ok_or(EditDocumentError::InvalidRange)?;
            let selected = source.get(from..to).ok_or(EditDocumentError::InvalidRange)?;
            Ok((source, prefix, selected))
        }))
    }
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
        if run.is_vertical || run.rotation != 0.0 || run.display_or_text().is_empty() {
            continue;
        }
        let index = run_index;
        run_index += 1;
        let Some(span) = scalar_span(run, body) else { continue };
        let Some(run_start) = run.char_start else { continue };
        let from = span.start.max(run_start);
        let to = span.end.min(run_start + run.text.chars().count());
        if from >= to || run.display_or_text() != run.text {
            continue;
        }
        let boundary = |scalar: usize| run.text.chars().take(scalar - run_start)
            .map(char::len_utf16).sum::<usize>();
        let (Ok(from), Ok(to)) = (u32::try_from(boundary(from)), u32::try_from(boundary(to))) else { continue };
        fragments.push(CellSearchFragment { page_index, run: index, utf16: from..to, bounds: page_rect(node.bbox) });
    }
    fragments
}
