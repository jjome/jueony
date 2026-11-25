use ::rhwp::model::table::VerticalAlign;

use super::{EngineDocument, body_table, resolve_cell_paragraph};
use super::cell_bold::cell_grid_bounds;
use crate::{CellParagraph, CellVerticalAlignment, DocumentFormat, EditDocumentError};

impl EngineDocument {
    pub(super) fn vertical_alignment_index(&self, target: CellParagraph) -> Result<usize, EditDocumentError> {
        if !matches!(self.opened_format, Some(DocumentFormat::Hwp | DocumentFormat::Hwpx)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let (_, index) = self.simple_cell_bold_source(target)?;
        let table = body_table(&self.core, target.table).ok_or(EditDocumentError::UnsupportedContent)?;
        if table.row_count != 2 || table.col_count != 2 || table.cells.len() != 4 {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(index)
    }

    pub(crate) fn cell_vertical_alignment(&self, target: CellParagraph) -> Result<CellVerticalAlignment, EditDocumentError> {
        self.vertical_alignment_index(target)?;
        let cell = resolve_cell_paragraph(&self.core, target)?.cell;
        Ok(match cell.vertical_align {
            VerticalAlign::Top => CellVerticalAlignment::Top,
            VerticalAlign::Center => CellVerticalAlignment::Center,
            VerticalAlign::Bottom => CellVerticalAlignment::Bottom,
        })
    }

    pub(crate) fn set_cell_vertical_alignment(
        &mut self, target: CellParagraph, alignment: CellVerticalAlignment,
    ) -> Result<bool, EditDocumentError> {
        let index = self.vertical_alignment_index(target)?;
        let (value, properties) = match alignment {
            CellVerticalAlignment::Top => (VerticalAlign::Top, r#"{"verticalAlign":0}"#),
            CellVerticalAlignment::Center => (VerticalAlign::Center, r#"{"verticalAlign":1}"#),
            CellVerticalAlignment::Bottom => (VerticalAlign::Bottom, r#"{"verticalAlign":2}"#),
        };
        let mut expected = body_table(&self.core, target.table).ok_or(EditDocumentError::UnsupportedContent)?.clone();
        if expected.cells[index].vertical_align == value {
            return Ok(false);
        }
        expected.cells[index].vertical_align = value;
        let before = cell_grid_bounds(&self.core, target.table)?;
        let anchor = target.table.anchor;
        self.apply_table_geometry(target.table, expected, |_| false, |core| {
            core.set_cell_properties_native(anchor.section, anchor.paragraph, target.table.control, index, properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if cell_grid_bounds(core, target.table)? != before {
                return Err(EditDocumentError::UnsupportedContent);
            }
            Ok(())
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellTextRange, NewDocument, PageLength, PageRange, TextPosition, new_document, open_document};

    #[test]
    fn a033_cell_vertical_alignment_same_format_and_position() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = seed.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(24000)).unwrap().table;
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let (width, _) = seed.table_cell_size(table, (0, 0)).unwrap();
        seed.set_table_cell_size(table, (0, 0), (width, PageLength(5000))).unwrap();
        for (paragraph, text) in [(cell, "Target"), (neighbor, "Adjacent")] {
            seed.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, text).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = open_document(&seed.encode(format).unwrap()).unwrap();
            let original = editor.encode(format).unwrap();
            let old = editor.checkpoint().unwrap();
            let horizontal = editor.cell_alignment(cell).unwrap();
            let baseline = editor.layout(PageRange(0..1)).unwrap().pages.remove(0);
            let neighbor_alignment = editor.cell_vertical_alignment(neighbor).unwrap();
            let mut last_y = f64::NEG_INFINITY;
            for alignment in [CellVerticalAlignment::Top, CellVerticalAlignment::Center, CellVerticalAlignment::Bottom] {
                editor.set_cell_vertical_alignment(cell, alignment).unwrap();
                let reopened = open_document(&editor.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.cell_vertical_alignment(cell), Ok(alignment));
                assert_eq!(reopened.cell_vertical_alignment(neighbor), Ok(neighbor_alignment));
                assert_eq!(reopened.cell_alignment(cell), Ok(horizontal));
                let page = reopened.layout(PageRange(0..1)).unwrap().pages.remove(0);
                assert_eq!(page.table_cells, baseline.table_cells);
                let text = page.text.iter().find(|run| run.text == "Target").unwrap();
                assert!(text.baseline_y > last_y, "{format:?} / {alignment:?} / {}", text.baseline_y);
                assert_eq!(text.bounds.x, baseline.text.iter().find(|run| run.text == "Target").unwrap().bounds.x);
                assert_eq!(page.text.iter().find(|run| run.text == "Adjacent"), baseline.text.iter().find(|run| run.text == "Adjacent"));
                last_y = text.baseline_y;
            }
            editor.restore_checkpoint(&old).unwrap();
            assert_eq!(editor.encode(format).unwrap(), original);
        }
    }
}
