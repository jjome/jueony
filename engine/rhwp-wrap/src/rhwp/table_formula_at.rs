//! Hangul's 블록 합계·평균·곱 into a cell that already holds text: a calculation field goes in at
//! the caret and the cell's text stays around it, so the value follows the cells it reads.
use ::rhwp::model::control::{Control, FieldType};

use super::table_fill::resolve_fill_cell;
use super::EngineDocument;
use crate::{CellParagraph, CellTextPosition, DocumentFormat, EditDocumentError, TableNumberFormat, TablePrecision};

/// The calculation fields in a cell paragraph: (expression, the value text it shows).
fn cell_formulas(document: &EngineDocument, target: CellParagraph) -> Option<(String, Vec<(String, String)>)> {
    let table = super::body_table(&document.core, target.table)?;
    let (_, cell) = super::unmerged_cell(table, target.row, target.column).ok()?;
    let paragraph = cell.paragraphs.get(target.paragraph)?;
    let fields = paragraph.field_ranges.iter().filter_map(|range| match paragraph.controls.get(range.control_idx) {
        Some(Control::Field(field)) if field.field_type == FieldType::Formula => {
            let shown: String = paragraph.text.chars().skip(range.start_char_idx).take(range.end_char_idx - range.start_char_idx).collect();
            let expression = field.command.split_once("??").map_or(field.command.as_str(), |(expression, _)| expression).to_owned();
            Some((expression, shown))
        }
        _ => None,
    }).collect();
    Some((paragraph.text.clone(), fields))
}

impl EngineDocument {
    /// Puts a calculation field for `formula` (such as `=SUM(LEFT)`) showing `value` at `at` in a plain
    /// one-paragraph cell, keeping its text, stored as Hangul stores one. It must survive HWP and
    /// HWPX saves.
    pub(crate) fn insert_table_formula_at(
        &mut self, at: CellTextPosition, formula: &str, value: &str, format: TableNumberFormat,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if !formula.starts_with('=') || formula.len() > 256 || formula.contains("??") || formula.chars().any(char::is_control)
            || value.is_empty() || value.chars().count() > 64 || value.contains(";;") || value.chars().any(char::is_control)
        {
            return Err(InvalidRange);
        }
        let target = at.paragraph;
        let (index, expected) = {
            let cell = resolve_fill_cell(&self.core, target)?;
            (cell.index, cell.paragraph.text.clone())
        };
        let offset = expected.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let native_format = match (format.precision, format.group_thousands) {
            (TablePrecision::Integer, false) => "%.0f",
            (TablePrecision::Integer, true) => "%.0f,",
            (TablePrecision::OneDecimal, false) => "%.1f",
            (TablePrecision::OneDecimal, true) => "%.1f,",
            (TablePrecision::TwoDecimals, false) => "%.2f",
            (TablePrecision::TwoDecimals, true) => "%.2f,",
        };
        let anchor = target.table.anchor;
        let control = target.table.control;
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let command = format!("{formula}??{native_format};;{value}");
        let result = (|| -> Result<(), EditDocumentError> {
            self.atomic_edit(|core| {
                core.insert_table_formula_value_at(anchor.section, anchor.paragraph, control, index, offset, &expected, &command)
                    .map(|_| ()).map_err(|_| UnsupportedContent)
            })?;
            let (text, fields) = cell_formulas(self, target).ok_or(EditFailed)?;
            let [(expression, shown)] = fields.as_slice() else { return Err(EditFailed) };
            let mut wanted = expected.clone();
            wanted.insert_str(at.byte, shown);
            if text != wanted || expression != formula || shown != value {
                return Err(EditFailed);
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                if cell_formulas(&reopened, target) != Some((text.clone(), fields.clone())) {
                    return Err(EditFailed);
                }
            }
            Ok(())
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
    use crate::{
        BodyParagraph, CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, NewDocument, PageLength, TableNumberFormat, TablePrecision,
        TextPosition, new_document, open_document,
    };

    #[test]
    fn a_sum_goes_in_beside_a_cells_text() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 3, PageLength(30000)).unwrap().table;
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        for (column, text) in [(0, "12"), (1, "30"), (2, "합계: 원")] {
            doc.replace_cell_text(CellTextRange { paragraph: cell(column), bytes: 0..0 }, text).unwrap();
        }
        let format = TableNumberFormat { precision: TablePrecision::Integer, group_thousands: false };
        for format_kind in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format_kind).unwrap()).unwrap();
            let at = CellTextPosition { paragraph: cell(2), byte: "합계: ".len() };
            assert_eq!(copy.insert_table_formula_at(at, "=SUM(LEFT)", "42", format), Ok(()), "{format_kind:?}");
            let reopened = open_document(&copy.encode(format_kind).unwrap()).unwrap();
            let read = super::cell_formulas(&reopened.inner, cell(2)).unwrap();
            assert_eq!(read, ("합계: 42원".to_owned(), vec![("=SUM(LEFT)".to_owned(), "42".to_owned())]), "{format_kind:?}");
        }
    }
}
