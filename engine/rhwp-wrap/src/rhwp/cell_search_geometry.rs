use super::*;
use crate::{CellSearchFragment, DocumentSourceLocation, NestedCellRange};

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
            let mut run_index = 0;
            let mut pending = vec![&tree.root];
            while let Some(node) = pending.pop() {
                if !node.visible || node.editor_only {
                    continue;
                }
                pending.extend(node.children.iter().rev());
                let RenderNodeType::TextRun(run) = &node.node_type else { continue };
                if run.is_vertical || run.rotation != 0.0 || run.display_or_text().is_empty() {
                    continue;
                }
                let index = run_index;
                run_index += 1;
                let Some(context) = &run.cell_context else { continue };
                if run.section_index != Some(anchor.section) || context.parent_para_index != anchor.paragraph
                    || context.in_textbox || !context.path.iter().map(|step| {
                        (step.control_index, step.cell_index, step.cell_para_index)
                    }).eq(path.iter().copied())
                {
                    continue;
                }
                let Some(run_start) = run.char_start else { continue };
                let run_end = run_start + run.text.chars().count();
                let from = start.max(run_start);
                let to = end.min(run_end);
                if from >= to || run.display_or_text() != run.text {
                    continue;
                }
                let boundary = |scalar: usize| run.text.chars().take(scalar - run_start)
                    .map(char::len_utf16).sum::<usize>();
                let utf16 = u32::try_from(boundary(from)).map_err(|_| EditDocumentError::InvalidRange)?
                    ..u32::try_from(boundary(to)).map_err(|_| EditDocumentError::InvalidRange)?;
                fragments.push(CellSearchFragment {
                    page_index, run: index, utf16, bounds: page_rect(node.bbox),
                });
            }
        }
        Ok(fragments)
    }
}
