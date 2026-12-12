//! 표 안에 표 만들기 (Ctrl+N,T in a cell): a new table inside a body table's cell, placed as
//! Hangul 2024 places one. Hangul splits the cell paragraph at the caret and gives the table a
//! paragraph of its own between the two halves; in an empty paragraph the table comes first and
//! an empty paragraph follows it. The new table spans the cell's text width less its outer
//! margins, in equal columns.
use ::rhwp::document_core::{TableColumnWidths, TableCreationOptions};
use ::rhwp::model::control::Control;

use super::{body_table, unmerged_cell, EngineDocument};
use crate::{CellParagraph, CellTextPosition, DocumentFormat, EditDocumentError, NestedTableAddress};

/// The largest nested table this makes, as the nested table edits accept.
const MAX_ROWS: u16 = 50;
const MAX_COLUMNS: u16 = 20;

/// Rows, columns and the cell paragraph texts around the nested table at `address`.
fn nested_shape(document: &EngineDocument, parent: CellParagraph) -> Option<(u16, u16, Vec<String>, Vec<u32>)> {
    let table = body_table(&document.core, parent.table)?;
    let (_, cell) = unmerged_cell(table, parent.row, parent.column).ok()?;
    let host = cell.paragraphs.get(parent.paragraph)?;
    let [Control::Table(nested)] = host.controls.as_slice() else { return None };
    let texts = cell.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
    let widths = nested.cells.iter().filter(|cell| cell.row == 0).map(|cell| cell.width).collect();
    Some((nested.row_count, nested.col_count, texts, widths))
}

impl EngineDocument {
    /// Puts a `rows` × `columns` table in the cell paragraph of `at`, split at its caret. Returns
    /// where the new table is. It must survive HWP and HWPX saves, or nothing changes.
    pub(crate) fn insert_table_in_cell(
        &mut self, at: CellTextPosition, rows: u16, columns: u16,
    ) -> Result<NestedTableAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, InvalidTableSize, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        if !(1..=MAX_ROWS).contains(&rows) || !(1..=MAX_COLUMNS).contains(&columns) {
            return Err(InvalidTableSize);
        }
        let parent = at.paragraph;
        let anchor = parent.table.anchor;
        let (cell_index, offset, inner_width, before, after) = {
            let table = body_table(&self.core, parent.table).ok_or(ParagraphNotFound)?;
            if table.common.locked {
                return Err(UnsupportedContent);
            }
            let (index, cell) = unmerged_cell(table, parent.row, parent.column)?;
            if cell.cell_protect() || cell.field_name.is_some() || cell.text_direction != 0 {
                return Err(UnsupportedContent);
            }
            let paragraph = cell.paragraphs.get(parent.paragraph).ok_or(ParagraphNotFound)?;
            if !paragraph.controls.is_empty() || !paragraph.field_ranges.is_empty() {
                return Err(UnsupportedContent);
            }
            let before = paragraph.text.get(..at.byte).ok_or(InvalidRange)?;
            let padding = if cell.apply_inner_margin { cell.padding } else { table.padding };
            // Hangul: the cell's text width less the new table's outer margins (283 each side).
            let inner = i64::from(cell.width) - i64::from(padding.left) - i64::from(padding.right) - 2 * 283;
            (index, before.chars().count(), inner, before.to_owned(), paragraph.text[at.byte..].to_owned())
        };
        let column = u32::try_from(inner_width).ok().filter(|width| *width >= u32::from(columns) * 600)
            .ok_or(UnsupportedContent)? / u32::from(columns);
        let widths = vec![column; usize::from(columns)];

        // The engine makes tables only in the body: make one in a copy of this document, after
        // the outer table's paragraph, and take it with any border it added.
        let mut scratch = Self::open(&self.encode(DocumentFormat::Hwpx).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
        scratch.core.set_document(self.core.document().clone());
        let options = TableCreationOptions {
            column_widths: Some(TableColumnWidths::Absolute(widths.clone())),
            ..TableCreationOptions::default()
        };
        let reply = scratch.core.create_table_with_options_native(anchor.section, anchor.paragraph, 0, rows, columns, &options)
            .map_err(|_| UnsupportedContent)?;
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
        let host_index = reply["paraIdx"].as_u64().and_then(|index| usize::try_from(index).ok()).ok_or(EditFailed)?;
        let made = scratch.core.document();
        let mut host = made.sections.get(anchor.section).and_then(|section| section.paragraphs.get(host_index)).cloned().ok_or(EditFailed)?;
        if !matches!(host.controls.as_slice(), [Control::Table(_)]) {
            return Err(EditFailed);
        }
        let mut staged = self.core.document().clone();
        let borders = &made.doc_info.border_fills;
        if borders.len() != staged.doc_info.border_fills.len() {
            if borders.len() != staged.doc_info.border_fills.len() + 1 {
                return Err(EditFailed);
            }
            staged.doc_info.border_fills.push(borders[borders.len() - 1].clone());
            staged.doc_info.raw_stream = None;
        }
        let section = staged.sections.get_mut(anchor.section).ok_or(EditFailed)?;
        let Some(Control::Table(outer)) = section.paragraphs.get_mut(anchor.paragraph).and_then(|p| p.controls.get_mut(parent.table.control)) else {
            return Err(EditFailed);
        };
        let cell = outer.cells.get_mut(cell_index).ok_or(EditFailed)?;
        let source = cell.paragraphs.get_mut(parent.paragraph).ok_or(EditFailed)?;
        // The table's paragraph takes the cell paragraph's shapes, as Hangul's does.
        host.para_shape_id = source.para_shape_id;
        host.style_id = source.style_id;
        if let (Some(shape), Some(id)) = (host.char_shapes.first_mut(), source.char_shape_id_at(offset)) {
            shape.char_shape_id = id;
        }
        let table_paragraph = if source.text.is_empty() {
            let empty = source.clone();
            cell.paragraphs.splice(parent.paragraph..=parent.paragraph, [host, empty]);
            parent.paragraph
        } else {
            let rest = source.split_at(offset);
            cell.paragraphs.splice(parent.paragraph + 1..parent.paragraph + 1, [host, rest]);
            parent.paragraph + 1
        };
        section.raw_stream = None;

        let address = NestedTableAddress { parent: CellParagraph { paragraph: table_paragraph, ..parent }, control: 0 };
        let mut texts = Vec::new();
        {
            let table = body_table(&self.core, parent.table).ok_or(EditFailed)?;
            let (_, cell) = unmerged_cell(table, parent.row, parent.column).map_err(|_| EditFailed)?;
            for (index, paragraph) in cell.paragraphs.iter().enumerate() {
                if index == parent.paragraph {
                    if before.is_empty() && after.is_empty() {
                        texts.extend([String::new(), String::new()]);
                    } else {
                        texts.extend([before.clone(), String::new(), after.clone()]);
                    }
                } else {
                    texts.push(paragraph.text.clone());
                }
            }
        }
        let expected = (rows, columns, texts, widths);
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<NestedTableAddress, EditDocumentError> {
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let shape = nested_shape(candidate, address.parent).ok_or(EditFailed)?;
                (shape == expected && candidate.nested_tables_in_cell(address.parent).is_ok_and(|found| found == [address]))
                    .then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(address)
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyParagraph, CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_table_goes_into_a_cell_as_hanguls() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(41954)).unwrap().table;
        let cell = |column, paragraph| CellParagraph { table, row: 0, column, paragraph };
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..0 }, "12").unwrap();

        // An empty cell: the table, then an empty paragraph (Hangul 2024, measured).
        let nested = doc.insert_table_in_cell(CellTextPosition { paragraph: cell(0, 0), byte: 0 }, 1, 3).unwrap();
        assert_eq!(nested.parent, cell(0, 0));
        assert_eq!(doc.cell_paragraph_text(cell(0, 1)), Ok(""));
        // Text: split at the caret, the table between the halves.
        let between = doc.insert_table_in_cell(CellTextPosition { paragraph: cell(1, 0), byte: 1 }, 2, 2).unwrap();
        assert_eq!(between.parent, cell(1, 1));
        assert_eq!(doc.cell_paragraph_text(cell(1, 0)), Ok("1"));
        assert_eq!(doc.cell_paragraph_text(cell(1, 2)), Ok("2"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.nested_tables_in_cell(cell(0, 0)).unwrap(), [nested], "{format:?}");
            assert_eq!(reopened.nested_tables_in_cell(cell(1, 1)).unwrap(), [between], "{format:?}");
            assert_eq!(reopened.cell_paragraph_text(cell(1, 2)), Ok("2"), "{format:?}");
        }
        // The new table spans the cell's text width less its outer margins, in equal columns:
        // Hangul made 3 × 6463 in a 20977-wide cell.
        let widths = super::nested_shape(&doc.inner, nested.parent).unwrap().3;
        assert_eq!(widths, [6463; 3]);
        assert!(doc.insert_table_in_cell(CellTextPosition { paragraph: cell(1, 0), byte: 0 }, 0, 2).is_err());
    }
}
