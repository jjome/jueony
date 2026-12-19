//! 표 뒤집기 (T on a chosen table): Hangul's three mirrors and three turns of a simple body table.
//! Rows and columns move whole, so a mirror keeps every cell's size; a turn goes through the
//! engine's own transpose, which shares the table's width among the new columns.
use ::rhwp::model::control::Control;

use super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::table_rows::supports_simple_table;
use super::{EngineDocument, body_table};
use crate::{DocumentFormat, EditDocumentError, TableAddress};

/// Hangul's 표 뒤집기 choices, in its dialog's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableFlip {
    /// 줄 기준 뒤집기: the last row comes first.
    Rows,
    /// 칸 기준 뒤집기: the last column comes first.
    Columns,
    /// 줄/칸 뒤집기: rows become columns.
    Transpose,
    /// 반시계 방향 90도.
    TurnLeft,
    /// 180도.
    TurnHalf,
    /// 시계 방향 90도.
    TurnRight,
}

impl TableFlip {
    /// Where the cell at (row, column) of a rows × columns table goes, and the new size.
    fn place(self, (row, column): (u16, u16), (rows, columns): (u16, u16)) -> ((u16, u16), (u16, u16)) {
        let (last_row, last_column) = (rows - 1, columns - 1);
        match self {
            Self::Rows => ((last_row - row, column), (rows, columns)),
            Self::Columns => ((row, last_column - column), (rows, columns)),
            Self::Transpose => ((column, row), (columns, rows)),
            Self::TurnLeft => ((last_column - column, row), (columns, rows)),
            Self::TurnHalf => ((last_row - row, last_column - column), (rows, columns)),
            Self::TurnRight => ((column, last_row - row), (columns, rows)),
        }
    }

    /// The engine transpose, then mirrors, that make this choice.
    pub(super) fn steps(self) -> (bool, bool, bool) {
        // (transpose first, mirror rows, mirror columns)
        match self {
            Self::Rows => (false, true, false),
            Self::Columns => (false, false, true),
            Self::Transpose => (true, false, false),
            Self::TurnLeft => (true, true, false),
            Self::TurnHalf => (false, true, true),
            Self::TurnRight => (true, false, true),
        }
    }
}

/// Each cell's text (its paragraphs joined by line breaks), row by row.
fn cell_texts(document: &EngineDocument, address: TableAddress) -> Option<(u16, u16, Vec<String>)> {
    let table = body_table(&document.core, address)?;
    let mut texts = vec![String::new(); usize::from(table.row_count) * usize::from(table.col_count)];
    for cell in &table.cells {
        let slot = texts.get_mut(usize::from(cell.row) * usize::from(table.col_count) + usize::from(cell.col))?;
        *slot = cell.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("\n");
    }
    Some((table.row_count, table.col_count, texts))
}

fn live_table(core: &mut ::rhwp::DocumentCore, address: TableAddress) -> Option<&mut ::rhwp::model::table::Table> {
    match core.document_mut().sections.get_mut(address.anchor.section)?
        .paragraphs.get_mut(address.anchor.paragraph)?.controls.get_mut(address.control)?
    {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

impl EngineDocument {
    pub(crate) fn flip_table(&mut self, address: TableAddress, flip: TableFlip) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let section = &self.core.document().sections[address.anchor.section];
        if !supports_simple_table(table) || table.cells.iter().any(|cell| cell.is_header)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(UnsupportedContent);
        }
        let (rows, columns, before) = cell_texts(self, address).ok_or(UnsupportedContent)?;
        let (_, (new_rows, new_columns)) = flip.place((0, 0), (rows, columns));
        let mut expected = vec![String::new(); before.len()];
        for row in 0..rows {
            for column in 0..columns {
                let ((to_row, to_column), _) = flip.place((row, column), (rows, columns));
                expected[usize::from(to_row) * usize::from(new_columns) + usize::from(to_column)] =
                    before[usize::from(row) * usize::from(columns) + usize::from(column)].clone();
            }
        }
        if expected == before {
            return Ok(false);
        }
        let repeat_header = table.repeat_header;
        let (transpose, mirror_rows, mirror_columns) = flip.steps();
        let (section_index, paragraph, control) = (address.anchor.section, address.anchor.paragraph, address.control);
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<(), EditDocumentError> {
            if transpose {
                self.atomic_edit(|core| {
                    // The engine will not turn a table that repeats a title row; with no title cells
                    // the repeat means nothing, so it is set aside for the turn and put back.
                    live_table(core, address).ok_or(EditFailed)?.repeat_header = false;
                    core.transpose_table_cells_in_place_native(section_index, paragraph, control).map_err(|_| UnsupportedContent)?;
                    live_table(core, address).ok_or(EditFailed)?.repeat_header = repeat_header;
                    Ok(())
                })?;
            }
            if mirror_rows || mirror_columns {
                let mut staged = self.core.document().clone();
                let Some(Control::Table(table)) = staged.sections.get_mut(section_index)
                    .and_then(|section| section.paragraphs.get_mut(paragraph))
                    .and_then(|paragraph| paragraph.controls.get_mut(control))
                else { return Err(EditFailed) };
                let (last_row, last_column) = (table.row_count - 1, table.col_count - 1);
                for cell in &mut table.cells {
                    if mirror_rows { cell.row = last_row - cell.row; }
                    if mirror_columns { cell.col = last_column - cell.col; }
                }
                table.cells.sort_by_key(|cell| (cell.row, cell.col));
                table.rebuild_grid();
                table.update_ctrl_dimensions();
                staged.sections[section_index].raw_stream = None;
                self.core.set_document(staged);
            }
            // The cells hold Hangul's arrangement now and after both formats are saved.
            let arranged = |document: &EngineDocument| {
                cell_texts(document, address) == Some((new_rows, new_columns, expected.clone()))
                    && body_table(&document.core, address).is_some_and(|table| table.repeat_header == repeat_header)
            };
            if !arranged(self) {
                return Err(EditFailed);
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let saved = self.encode(format).map_err(|_| EditFailed)?;
                if !arranged(&EngineDocument::open(&saved).map_err(|_| EditFailed)?) {
                    return Err(EditFailed);
                }
            }
            Ok(())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| true)
    }
}

#[cfg(test)]
mod tests {
    use super::TableFlip;
    use crate::{BodyParagraph, CellParagraph, CellTextRange, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    fn grid(doc: &crate::Document, table: crate::TableAddress, rows: u16, columns: u16) -> Vec<String> {
        (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column)))
            .map(|(row, column)| doc.cell_paragraph_text(CellParagraph { table, row, column, paragraph: 0 }).unwrap().to_owned())
            .collect()
    }

    #[test]
    fn mirrors_and_turns_move_cells_as_hangul_does() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = seed.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 3, PageLength(24000)).unwrap().table;
        for (index, text) in ["1", "2", "3", "4", "5", "6"].into_iter().enumerate() {
            let cell = CellParagraph { table, row: (index / 3) as u16, column: (index % 3) as u16, paragraph: 0 };
            seed.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, text).unwrap();
        }
        let cases = [
            (TableFlip::Rows, (2, 3), ["4", "5", "6", "1", "2", "3"]),
            (TableFlip::Columns, (2, 3), ["3", "2", "1", "6", "5", "4"]),
            (TableFlip::Transpose, (3, 2), ["1", "4", "2", "5", "3", "6"]),
            (TableFlip::TurnLeft, (3, 2), ["3", "6", "2", "5", "1", "4"]),
            (TableFlip::TurnHalf, (2, 3), ["6", "5", "4", "3", "2", "1"]),
            (TableFlip::TurnRight, (3, 2), ["4", "1", "5", "2", "6", "3"]),
        ];
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for (flip, (rows, columns), expected) in cases {
                let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
                assert_eq!(doc.flip_table(table, flip), Ok(true), "{format:?} {flip:?}");
                let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
                assert_eq!(grid(&reopened, table, rows, columns), expected, "{format:?} {flip:?}");
            }
        }
    }
}
