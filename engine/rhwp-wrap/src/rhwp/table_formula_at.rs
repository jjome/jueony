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
    /// Hangul: "계산식에서 사용한 셀의 내용을 수정하면 그 결과가 자동으로 반영된다". After the text
    /// of `input` changed, every calculation field of its table that reads it, directly or
    /// through another field, shows its new value: fields filling a cell and fields among a
    /// cell's text alike. Hangul 2024 calculates the table's other fields again then too (12-17:
    /// typing into a cell no formula reads fixed a stale `=SUM(LEFT)`), so they follow their
    /// cells as well; a ring, a field reading a cell that cannot be calculated and a result the
    /// user typed over keep what they show. Returns whether any field changed; a table the engine
    /// cannot calculate is left as it is.
    pub(crate) fn refresh_formulas_reading(&mut self, input: CellParagraph) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, ParagraphNotFound, UnsupportedContent};
        let table = super::body_table(&self.core, input.table).ok_or(ParagraphNotFound)?;
        let has_formula = table.cells.iter().flat_map(|cell| &cell.paragraphs).flat_map(|paragraph| &paragraph.controls)
            .any(|control| matches!(control, Control::Field(field) if field.field_type == FieldType::Formula));
        if !has_formula {
            return Ok(false);
        }
        let (index, _) = super::unmerged_cell(table, input.row, input.column)?;
        let anchor = input.table.anchor;
        let control = input.table.control;
        if !self.core.table_formulas_change_after_input(anchor.section, anchor.paragraph, control, index).unwrap_or(false) {
            return Ok(false);
        }
        let reply = self.atomic_edit(|core| {
            core.refresh_table_formulas_after_input(anchor.section, anchor.paragraph, control, index).map_err(|_| UnsupportedContent)
        })?;
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
        Ok(reply["changed"].as_u64().ok_or(EditFailed)? > 0)
    }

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
            (TablePrecision::General, false) => "%g",
            (TablePrecision::General, true) => "%g,",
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

    /// The comparison's case: the field before the cell's text, reading the cells to its right.
    #[test]
    fn a_field_before_a_cells_text_follows_the_cells_it_reads() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 3, PageLength(30000)).unwrap().table;
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        for (column, text) in [(0, "11"), (1, "22"), (2, "33")] {
            doc.replace_cell_text(CellTextRange { paragraph: cell(column), bytes: 0..0 }, text).unwrap();
        }
        let format = TableNumberFormat { precision: TablePrecision::Integer, group_thousands: true };
        doc.insert_table_formula_at(CellTextPosition { paragraph: cell(0), byte: 0 }, "=SUM(RIGHT)", "55", format).unwrap();
        doc.replace_cell_text(CellTextRange { paragraph: cell(1), bytes: 2..2 }, "0").unwrap();
        let anchor = table.anchor;
        let direct = doc.inner.core.refresh_table_formula_input(anchor.section, anchor.paragraph, table.control, 1);
        assert!(direct.is_ok(), "{direct:?}");
        assert_eq!(doc.cell_paragraph_text(cell(0)), Ok("25311"));
        assert_eq!(super::cell_formulas(&doc.inner, cell(0)).unwrap().1, [("=SUM(RIGHT)".to_owned(), "253".to_owned())]);
    }

    /// Hangul 2024 (12-17, a private COM instance): a file opened keeps the values it was saved
    /// with, but typing into any cell of the table, also one no formula reads, calculates all of
    /// its formulas again (C1 `=SUM(LEFT)` left at 42 beside 120 and 30 became 150, and C3
    /// `=SUM(ABOVE)` reading it 161).
    #[test]
    fn typing_anywhere_in_a_table_calculates_its_stale_formulas_again() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 3, 3, PageLength(30000)).unwrap().table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for (row, column, text) in [(0, 0, "12"), (0, 1, "30"), (1, 0, "5"), (1, 1, "6")] {
            doc.replace_cell_text(CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, text).unwrap();
        }
        let format = TableNumberFormat { precision: TablePrecision::General, group_thousands: false };
        doc.fill_table_formulas(cell(0, 2), (1, 2), "=SUM(A1:B1)", format).unwrap();
        doc.fill_table_formulas(cell(2, 2), (2, 2), "=SUM(C1:C2)", format).unwrap();
        assert_eq!(doc.stored_formula_parts(cell(2, 2)).map(|parts| parts.2.to_owned()), Some("53".to_owned()));
        // A1 changed with no recalculation, as an agent's edit or Hangul's automation leaves it.
        doc.replace_cell_text(CellTextRange { paragraph: cell(0, 0), bytes: 2..2 }, "0").unwrap();
        for format_kind in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format_kind).unwrap()).unwrap();
            assert_eq!(copy.stored_formula_parts(cell(0, 2)).map(|parts| parts.2.to_owned()), Some("42".to_owned()), "{format_kind:?}: opening keeps it");
            copy.replace_cell_text(CellTextRange { paragraph: cell(2, 1), bytes: 0..0 }, "9").unwrap();
            assert_eq!(copy.inner.refresh_formulas_reading(cell(2, 1)), Ok(true), "{format_kind:?}");
            assert_eq!(copy.stored_formula_parts(cell(0, 2)).map(|parts| parts.2.to_owned()), Some("150".to_owned()), "{format_kind:?}");
            assert_eq!(copy.stored_formula_parts(cell(1, 2)).map(|parts| parts.2.to_owned()), Some("11".to_owned()), "{format_kind:?}");
            assert_eq!(copy.stored_formula_parts(cell(2, 2)).map(|parts| parts.2.to_owned()), Some("161".to_owned()), "{format_kind:?}");
            assert_eq!(copy.inner.refresh_formulas_reading(cell(2, 1)), Ok(false), "{format_kind:?}: already current");
        }
    }

    /// Hangul 2024 (measured through COM with its window shown): after 12 → 120 in A1 and leaving
    /// the cell, both `합계: 42원` (a field among text) and a whole-cell field show 150.
    #[test]
    fn fields_follow_the_cells_they_read() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 3, PageLength(30000)).unwrap().table;
        let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
        for (row, column, text) in [(0, 0, "12"), (0, 1, "30"), (0, 2, "합계: 원"), (1, 0, "5"), (1, 1, "6")] {
            doc.replace_cell_text(CellTextRange { paragraph: cell(row, column), bytes: 0..0 }, text).unwrap();
        }
        let format = TableNumberFormat { precision: TablePrecision::Integer, group_thousands: true };
        let at = CellTextPosition { paragraph: cell(0, 2), byte: "합계: ".len() };
        doc.insert_table_formula_at(at, "=SUM(LEFT)", "42", format).unwrap();
        doc.fill_table_formulas(cell(1, 2), (1, 2), "=SUM(A2:B2)", format).unwrap();
        assert_eq!(doc.stored_formula_parts(cell(1, 2)), Some(("=SUM(A2:B2)", "%.0f,", "11")));
        // A cell no field reads changes nothing.
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 1), bytes: 0..1 }, "6").unwrap();
        for format_kind in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format_kind).unwrap()).unwrap();
            copy.replace_cell_text(CellTextRange { paragraph: cell(0, 0), bytes: 2..2 }, "0").unwrap();
            assert_eq!(copy.inner.refresh_formulas_reading(cell(0, 0)), Ok(true), "{format_kind:?}");
            assert_eq!(super::cell_formulas(&copy.inner, cell(0, 2)).unwrap().0, "합계: 150원", "{format_kind:?}");
            copy.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, "1,000").unwrap();
            assert_eq!(copy.inner.refresh_formulas_reading(cell(1, 0)), Ok(true), "{format_kind:?}");
            assert_eq!(copy.stored_formula_parts(cell(1, 2)), Some(("=SUM(A2:B2)", "%.0f,", "1,006")), "{format_kind:?}");
            assert_eq!(copy.inner.refresh_formulas_reading(cell(1, 0)), Ok(false), "already current");
            assert_eq!(copy.inner.refresh_formulas_reading(cell(0, 2)), Ok(false), "the field's own cell");
            let reopened = open_document(&copy.encode(format_kind).unwrap()).unwrap();
            let read = super::cell_formulas(&reopened.inner, cell(0, 2)).unwrap();
            assert_eq!(read, ("합계: 150원".to_owned(), vec![("=SUM(LEFT)".to_owned(), "150".to_owned())]), "{format_kind:?}");
            assert_eq!(reopened.stored_formula_parts(cell(1, 2)), Some(("=SUM(A2:B2)", "%.0f,", "1,006")), "{format_kind:?}");
            // Typing at the value's start goes into the field, as in Hangul; that result is then
            // the user's and stays, while the other field still follows its cells.
            copy.replace_cell_text(CellTextRange { paragraph: cell(0, 2), bytes: "합계: ".len().."합계: ".len() }, "x").unwrap();
            assert_eq!(copy.cell_paragraph_text(cell(0, 2)), Ok("합계: x150원"), "{format_kind:?}");
            copy.replace_cell_text(CellTextRange { paragraph: cell(0, 1), bytes: 0..2 }, "31").unwrap();
            assert_eq!(copy.inner.refresh_formulas_reading(cell(0, 1)), Ok(false), "{format_kind:?}: the changed result stays");
            copy.replace_cell_text(CellTextRange { paragraph: cell(1, 1), bytes: 0..1 }, "7").unwrap();
            assert_eq!(copy.inner.refresh_formulas_reading(cell(1, 1)), Ok(true), "{format_kind:?}");
            assert_eq!(copy.stored_formula_parts(cell(1, 2)), Some(("=SUM(A2:B2)", "%.0f,", "1,007")), "{format_kind:?}");
            assert_eq!(copy.cell_paragraph_text(cell(0, 2)), Ok("합계: x150원"), "{format_kind:?}");
        }
    }
}
