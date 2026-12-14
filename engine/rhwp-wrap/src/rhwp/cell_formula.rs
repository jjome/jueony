//! Hangul 2024's 계산식 window (표 > 계산식, Ctrl+N,F, and 고치기 on a cell holding a 계산식):
//! 계산식, 함수, 쉬운 범위, 형식 and 세 자리마다 쉼표로 자리 구분, then 설정. 설정 puts a calculation
//! field at the caret of a plain cell, keeping the cell's text around it, or changes the cell's
//! own field in place; the engine calculates the value and every field that reads the cell.
//!
//! Measured in a private Hangul 2024 (2026-12-15): the 형식 list stores `%g` (기본 형식),
//! `%.0f` (정수형) and `%.1f` to `%.4f` (소수점 이하 한~네 자리), with a trailing `,` when 세 자리마다
//! 쉼표 is on; HWP and HWPX keep the same `=SUM(LEFT)??%.2f,;;1,236.50` command.
use ::rhwp::model::control::{Control, FieldType};
use ::rhwp::model::paragraph::Paragraph;

use super::EngineDocument;
use crate::{CellFormula, CellParagraph, CellTextPosition, DocumentFormat, EditDocumentError};

/// 계산식's 형식 list in Hangul's order, as each is stored without its thousands comma.
pub const FORMULA_FORMATS: [&str; 6] = ["%g", "%.0f", "%.1f", "%.2f", "%.3f", "%.4f"];

/// A stored format 계산식 can write: one of [`FORMULA_FORMATS`], with or without a trailing `,`.
pub fn valid_formula_format(format: &str) -> bool {
    FORMULA_FORMATS.contains(&format.strip_suffix(',').unwrap_or(format))
}

/// A 계산식 the window takes: `=` and an expression, on one line, that the stored command can hold.
fn valid_formula(formula: &str) -> bool {
    formula.starts_with('=') && formula.len() > 1 && formula.len() <= 256 && !formula.contains("??") && !formula.contains(";;")
        && !formula.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
}

/// The one calculation field of a cell paragraph: its control index, ID, command and the parts
/// of the command.
fn formula_field(paragraph: &Paragraph) -> Option<(usize, u32, CellFormula, String)> {
    let mut found = paragraph.field_ranges.iter().filter_map(|range| match paragraph.controls.get(range.control_idx) {
        Some(Control::Field(field)) if field.field_type == FieldType::Formula => Some((range.control_idx, field)),
        _ => None,
    });
    let (control, field) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let (formula, tail) = field.command.rsplit_once("??")?;
    let (format, value) = tail.split_once(";;")?;
    let read = CellFormula { formula: formula.to_owned(), format: format.to_owned(), value: value.to_owned() };
    Some((control, field.field_id, read, field.command.clone()))
}

impl EngineDocument {
    fn formula_cell_paragraph(&self, at: CellParagraph) -> Option<(usize, &Paragraph, usize)> {
        let table = super::body_table(&self.core, at.table)?;
        let (index, cell) = super::unmerged_cell(table, at.row, at.column).ok()?;
        Some((index, cell.paragraphs.get(at.paragraph)?, cell.paragraphs.len()))
    }

    /// The 계산식 of a cell paragraph: its one calculation field, filling the cell or among its text.
    pub(crate) fn cell_formula(&self, at: CellParagraph) -> Option<CellFormula> {
        let (_, paragraph, _) = self.formula_cell_paragraph(at)?;
        formula_field(paragraph).map(|(_, _, read, _)| read)
    }

    /// 계산식's 설정: the cell's own calculation field takes `formula` and `format`, or, in a cell
    /// without one, a new field goes in at `at`'s caret, keeping the cell's text. The engine
    /// calculates its value (and the fields reading the cell) as one edit, which must survive HWP
    /// and HWPX saves. Returns what the cell's field then stores.
    pub(crate) fn set_cell_formula(&mut self, at: CellTextPosition, formula: &str, format: &str) -> Result<CellFormula, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        let formula = formula.trim();
        if !valid_formula(formula) || !valid_formula_format(format) {
            return Err(InvalidRange);
        }
        let target = at.paragraph;
        // The engine keeps calculation fields in a cell's first and only paragraph.
        let (index, paragraph, paragraphs) = self.formula_cell_paragraph(target).ok_or(ParagraphNotFound)?;
        if target.paragraph != 0 || paragraphs != 1 {
            return Err(UnsupportedContent);
        }
        let existing = formula_field(paragraph).map(|(_, id, _, command)| (id, command));
        let text = paragraph.text.clone();
        let offset = text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        if existing.is_none() && !paragraph.controls.is_empty() {
            return Err(UnsupportedContent);
        }
        let anchor = target.table.anchor;
        let control = target.table.control;
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<CellFormula, EditDocumentError> {
            let (id, expected) = match existing {
                Some(found) => found,
                None => {
                    // A field showing 0 first; the planner below gives it its value.
                    let seed = format!("{formula}??{format};;0");
                    let reply = self.atomic_edit(|core| {
                        core.insert_table_formula_value_at(anchor.section, anchor.paragraph, control, index, offset, &text, &seed)
                            .map_err(|_| UnsupportedContent)
                    })?;
                    let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
                    let id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
                    (id, seed)
                }
            };
            self.atomic_edit(|core| {
                core.update_table_formula_field(anchor.section, anchor.paragraph, control, index, id, &expected, formula, format)
                    .map(|_| ()).map_err(|_| UnsupportedContent)
            })?;
            let stored = self.cell_formula(target).ok_or(EditFailed)?;
            if stored.formula != formula || stored.format != format {
                return Err(EditFailed);
            }
            let shown = self.formula_cell_paragraph(target).map(|(_, paragraph, _)| paragraph.text.clone()).ok_or(EditFailed)?;
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = EngineDocument::open(&self.encode(saved).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                let again = reopened.formula_cell_paragraph(target).map(|(_, paragraph, _)| paragraph.text.clone());
                if reopened.cell_formula(target).as_ref() != Some(&stored) || again.as_ref() != Some(&shown) {
                    return Err(EditFailed);
                }
            }
            Ok(stored)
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
        BodyParagraph, CellFormula, CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, EditDocumentError, NewDocument,
        PageLength, TextPosition, new_document, open_document,
    };

    fn table_document(rows: &[[&str; 3]]) -> (crate::Document, crate::TableAddress) {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, rows.len() as u16, 3, PageLength(30000)).unwrap().table;
        for (row, texts) in rows.iter().enumerate() {
            for (column, text) in texts.iter().enumerate() {
                if !text.is_empty() {
                    let at = CellParagraph { table, row: row as u16, column: column as u16, paragraph: 0 };
                    doc.replace_cell_text(CellTextRange { paragraph: at, bytes: 0..0 }, text).unwrap();
                }
            }
        }
        (doc, table)
    }

    /// Hangul 2024's stored commands for `=SUM(LEFT)` over 1234.5 and 2 with each 형식 (12-15).
    #[test]
    fn each_format_stores_what_hangul_stores() {
        let wanted = [
            ("%g", "1236.5"), ("%g,", "1,236.5"), ("%.0f", "1237"), ("%.0f,", "1,237"), ("%.1f", "1236.5"),
            ("%.2f,", "1,236.50"), ("%.3f", "1236.500"), ("%.4f,", "1,236.5000"),
        ];
        for (format, value) in wanted {
            let (mut doc, table) = table_document(&[["1234.5", "2", ""]]);
            let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
            let stored = doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: 0 }, "=SUM(LEFT)", format).unwrap();
            let expected = CellFormula { formula: "=SUM(LEFT)".into(), format: format.into(), value: value.into() };
            assert_eq!(stored, expected, "{format}");
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
                assert_eq!(reopened.cell_formula(cell).as_ref(), Some(&expected), "{format} {saved:?}");
                let shown = reopened.inner.formula_cell_paragraph(cell).map(|(_, paragraph, _)| paragraph.text.clone());
                assert_eq!(shown.as_deref(), Some(value), "{format} {saved:?}");
            }
        }
    }

    /// 설정 in a cell with text puts the field at the caret; 고치기 then changes it in place.
    #[test]
    fn a_formula_goes_in_among_text_and_changes_in_place() {
        let (mut doc, table) = table_document(&[["12", "30", "합계: 원"], ["5", "6", ""]]);
        let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
        let at = CellTextPosition { paragraph: cell, byte: "합계: ".len() };
        doc.set_cell_formula(at, "=SUM(LEFT)", "%g,").unwrap();
        assert_eq!(doc.cell_paragraph_text(cell), Ok("합계: 42원"));
        // 고치기 from the cell's start, as Hangul opens it.
        let changed = doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: 0 }, "=PRODUCT(LEFT)", "%.2f,").unwrap();
        assert_eq!(changed, CellFormula { formula: "=PRODUCT(LEFT)".into(), format: "%.2f,".into(), value: "360.00".into() });
        assert_eq!(doc.cell_paragraph_text(cell), Ok("합계: 360.00원"));
        for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
            assert_eq!(reopened.cell_paragraph_text(cell), Ok("합계: 360.00원"), "{saved:?}");
            assert_eq!(reopened.cell_formula(cell), Some(changed.clone()), "{saved:?}");
        }
        // The field still follows the cells it reads.
        doc.replace_cell_text(CellTextRange { paragraph: CellParagraph { column: 0, ..cell }, bytes: 2..2 }, "0").unwrap();
        assert_eq!(doc.refresh_formulas_reading(CellParagraph { column: 0, ..cell }), Ok(true));
        assert_eq!(doc.cell_paragraph_text(cell), Ok("합계: 3,600.00원"));
    }

    /// What Hangul 2024 stored for these 계산식 (12-15): LOG is base 10, LN natural, ROUND's second
    /// argument the decimals kept.
    #[test]
    fn functions_calculate_as_hangul_does() {
        for (formula, format, value) in [
            ("=LOG(100)", "%.1f", "2.0"), ("=LN(100)", "%.4f", "4.6052"), ("=DEGTORAD(180)", "%.4f", "3.1416"),
            ("=RADTODEG(1)", "%.4f", "57.2958"), ("=ROUND(2.345,2)", "%.4f", "2.3500"), ("=ROUND(2.345,1)", "%.4f", "2.3000"),
            ("=ROUND(1234.5,-2)", "%.4f", "1200.0000"), ("=MOD(7,3)", "%g", "1"),
        ] {
            let (mut doc, table) = table_document(&[["", "", ""]]);
            let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
            let stored = doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: 0 }, formula, format).unwrap();
            assert_eq!(stored.value, value, "{formula}");
        }
    }

    #[test]
    fn a_wrong_formula_or_format_changes_nothing() {
        let (mut doc, table) = table_document(&[["1", "2", ""]]);
        let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
        let at = CellTextPosition { paragraph: cell, byte: 0 };
        let before = doc.encode(DocumentFormat::Hwpx).unwrap();
        for (formula, format) in [("=", "%g"), ("SUM(LEFT)", "%g"), ("=SUM(LEFT)", "%.5f"), ("=SUM(LEFT)??x", "%g"), ("=NOPE(LEFT)", "%g")] {
            assert!(doc.set_cell_formula(at, formula, format).is_err(), "{formula} {format}");
        }
        assert_eq!(doc.set_cell_formula(at, "=", "%g"), Err(EditDocumentError::InvalidRange));
        assert_eq!(doc.encode(DocumentFormat::Hwpx).unwrap(), before);
        assert_eq!(doc.cell_formula(cell), None);
    }
}
