//! Hangul 2024's 계산식 window (표 > 계산식, Ctrl+N,F, and 고치기 on a cell holding a 계산식):
//! 계산식, 함수, 쉬운 범위, 형식 and 세 자리마다 쉼표로 자리 구분, then 설정. 설정 puts a calculation
//! field at the caret of a plain cell, keeping the cell's text around it, or changes the cell's
//! own field in place; the engine calculates the value and every field that reads the cell.
//!
//! Measured in a private Hangul 2024 (2026-12-15): the 형식 list stores `%g` (기본 형식),
//! `%.0f` (정수형) and `%.1f` to `%.4f` (소수점 이하 한~네 자리), with a trailing `,` when 세 자리마다
//! 쉼표 is on; HWP and HWPX keep the same `=SUM(LEFT)??%.2f,;;1,236.50` command.
//!
//! A 계산식 Hangul cannot calculate goes in all the same and shows 잘못된 계산식
//! (`=NOPE(1)??%g;;잘못된 계산식`, 12-16): `=` alone, an unknown function, an unfinished bracket,
//! a division by zero, a cell outside the table, `SUM(RIGHT)` in the last column. The table's
//! other fields go on following their cells, and a formula reading such a cell takes it as 0.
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

/// What a 계산식 Hangul 2024 cannot calculate shows and stores as its value.
pub const WRONG_FORMULA: &str = "잘못된 계산식";

/// A 계산식 the stored command can hold: `=` and, on one line, what is to be calculated. Hangul
/// stores `=` alone too (12-15); whether it can be calculated is not asked here.
fn valid_formula(formula: &str) -> bool {
    formula.starts_with('=') && formula.len() <= 256 && !formula.contains("??") && !formula.contains(";;")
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
    pub(crate) fn formula_cell_paragraph(&self, at: CellParagraph) -> Option<(usize, &Paragraph, usize)> {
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
    /// and HWPX saves; a formula that cannot be calculated shows [`WRONG_FORMULA`], as in Hangul.
    /// Returns what the cell's field then stores.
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
                core.set_table_formula_field(anchor.section, anchor.paragraph, control, index, id, &expected, formula, format)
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
    use super::WRONG_FORMULA;

    fn table_document<const N: usize>(rows: &[[&str; N]]) -> (crate::Document, crate::TableAddress) {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, rows.len() as u16, N as u16, PageLength(30000)).unwrap().table;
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

    /// The text a cell shows, a field filling the cell included.
    fn shown(doc: &crate::Document, cell: CellParagraph) -> String {
        doc.inner.formula_cell_paragraph(cell).map(|(_, paragraph, _)| paragraph.text.clone()).unwrap()
    }

    /// Hangul 2024's values (12-16, each set with `TableFormula` in a private instance): INT goes
    /// down, CEILING up, ROUND's halves away from zero, MOD works on whole numbers.
    #[test]
    fn rounding_functions_follow_hangul_below_zero() {
        for (formula, format, value) in [
            ("=INT(-2.5)", "%g", "-3"), ("=INT(2.5)", "%.4f", "2.0000"), ("=INT(-2)", "%g", "-2"), ("=INT(-0.5)", "%.4f", "-1.0000"),
            ("=INT(2.9)", "%g", "2"), ("=INT(-2.9)", "%.4f", "-3.0000"), ("=INT(-7/2)", "%g", "-4"), ("=0-INT(2.5)", "%g", "-2"),
            ("=FLOOR(-2.5)", "%g", "-3"), ("=FLOOR(2.5)", "%.4f", "2.0000"), ("=FLOOR(-0.5)", "%g", "-1"),
            ("=CEILING(-2.5)", "%g", "-2"), ("=CEILING(2.5)", "%.4f", "3.0000"), ("=CEILING(2.1)", "%g", "3"),
            ("=CEILING(-0.5)", "%.4f", "0.0000"),
            ("=ROUND(2.5,0)", "%.4f", "3.0000"), ("=ROUND(-2.5,0)", "%g", "-3"), ("=ROUND(0.5,0)", "%.4f", "1.0000"),
            ("=ROUND(1.5,0)", "%g", "2"), ("=ROUND(-0.5,0)", "%.4f", "-1.0000"), ("=ROUND(-2.345,2)", "%.4f", "-2.3500"),
            ("=ROUND(2.345,2)", "%g", "2.35"), ("=ROUND(0.125,2)", "%g", "0.13"), ("=ROUND(1.005,2)", "%.4f", "1.0100"),
            ("=ROUND(-1250,-2)", "%.4f", "-1300.0000"), ("=ROUND(1250,-2)", "%g", "1300"), ("=ROUND(2.345,1.9)", "%.4f", "2.3000"),
            ("=MOD(-7,3)", "%.4f", "-1.0000"), ("=MOD(7,-3)", "%g", "1"), ("=MOD(7.5,2)", "%.4f", "1.0000"),
            ("=MOD(7.5,2.5)", "%.4f", "1.0000"), ("=MOD(-7.5,2)", "%.4f", "-1.0000"), ("=MOD(7.9,2.9)", "%.4f", "1.0000"),
            ("=SIGN(-3)", "%g", "-1"), ("=SIGN(0)", "%.4f", "0.0000"), ("=ABS(-2.5)", "%g", "2.5"),
            ("=-(2+3)", "%g", "-5"), ("=--5", "%.4f", "5.0000"), ("=2*(-3)", "%g", "-6"), ("=1/3", "%g", "0.333333"),
            ("=10000000/3", "%g", "3333333.333333"), ("=RADIAN(180)", "%g", "3.141593"), ("=AVERAGE(LEFT)", "%g", "6"),
            ("=sum(left)", "%.4f", "12.0000"), ("= SUM( LEFT )", "%g", "12"), ("=SUM(A1,B1,10)", "%g", "22"), ("=A?+B?", "%.4f", "12.0000"),
        ] {
            let (mut doc, table) = table_document(&[["5", "7", ""]]);
            let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
            let stored = doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: 0 }, formula, format).unwrap();
            assert_eq!(stored.value, value, "{formula}");
        }
    }

    /// What Hangul 2024 stores as 잘못된 계산식 (12-15 and 12-16): the field goes in with that text
    /// as its value, in HWP and HWPX alike, and a right formula later calculates again.
    #[test]
    fn a_formula_hangul_cannot_calculate_shows_wrong_formula() {
        for formula in [
            "=", "=SUM(", "=NOPE(1)", "=SUM()", "=abc", "=SUM(LEFT", "=5%", "=2^3", "=Z1", "=SUM(A1:Z99)", "=1/0", "=MOD(7,0)",
            "=MOD(1,0.5)", "=MOD(7)", "=SQRT(-1)", "=LOG(0)", "=LN(-1)", "=ACOS(2)", "=EXP(1000)", "=1e3", "=1.5+.5",
            "=ROUND(2.5)", "=ROUND(2.5,0,1)", "=TRUNC(2.5)", "=LOG10(100)", "=IF(1,2,3)", "=SUM(RIGHT)", "=COUNT(RIGHT)",
            "=AVG(RIGHT)", "=SUM(BELOW)", "=SUM(ABOVE)", "=SUM(LEFT,3)", "=SUM(3,LEFT)", "=MIN()", "=2(3)", "=(2)(3)", "=C1+1",
        ] {
            let (mut doc, table) = table_document(&[["5", "7", ""]]);
            let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
            let at = CellTextPosition { paragraph: cell, byte: 0 };
            let stored = doc.set_cell_formula(at, formula, "%.2f,").unwrap_or_else(|error| panic!("{formula}: {error:?}"));
            let expected = CellFormula { formula: formula.into(), format: "%.2f,".into(), value: WRONG_FORMULA.into() };
            assert_eq!(stored, expected, "{formula}");
            assert_eq!(shown(&doc, cell), WRONG_FORMULA, "{formula}");
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
                assert_eq!(reopened.cell_formula(cell).as_ref(), Some(&expected), "{formula} {saved:?}");
                assert_eq!(shown(&reopened, cell), WRONG_FORMULA, "{formula} {saved:?}");
            }
            // 고치기 with a formula that can be calculated.
            let fixed = doc.set_cell_formula(at, "=SUM(LEFT)", "%g").unwrap();
            assert_eq!(fixed.value, "12", "{formula}");
            assert_eq!(shown(&doc, cell), "12", "{formula}");
        }
        // Among a cell's text, as `합계: 잘못된 계산식원` (12-15).
        let (mut doc, table) = table_document(&[["5", "7", "합계: 원"]]);
        let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
        doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: "합계: ".len() }, "=", "%g").unwrap();
        assert_eq!(shown(&doc, cell), "합계: 잘못된 계산식원");
    }

    /// A wrong formula does not stop the table's other fields: they follow their cells, and one
    /// reading the wrong cell takes it as 0, as Hangul 2024 does (12-16: `=A1+1` beside a wrong A1
    /// was 1, `=SUM(LEFT)` 1 and `=COUNT(LEFT)` 3).
    #[test]
    fn the_tables_other_formulas_go_on_beside_a_wrong_one() {
        let (mut doc, table) = table_document(&[["", "", "", ""], ["5", "7", "", ""]]);
        let cell = |row: u16, column: u16| CellParagraph { table, row, column, paragraph: 0 };
        let at = |row: u16, column: u16| CellTextPosition { paragraph: cell(row, column), byte: 0 };
        assert_eq!(doc.set_cell_formula(at(0, 0), "=NOPE(1)", "%g").unwrap().value, WRONG_FORMULA);
        assert_eq!(doc.set_cell_formula(at(0, 1), "=A1+1", "%g").unwrap().value, "1");
        assert_eq!(doc.set_cell_formula(at(0, 2), "=SUM(LEFT)", "%g").unwrap().value, "1");
        assert_eq!(doc.set_cell_formula(at(0, 3), "=COUNT(LEFT)", "%g").unwrap().value, "3");
        assert_eq!(doc.set_cell_formula(at(1, 2), "=SUM(LEFT)", "%g").unwrap().value, "12");
        assert_eq!(doc.set_cell_formula(at(1, 3), "=10/A2", "%.2f").unwrap().value, "2.00");
        // A cell the fields read changes: they follow, the wrong one stays.
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, "4").unwrap();
        assert_eq!(doc.refresh_formulas_reading(cell(1, 0)), Ok(true));
        assert_eq!(shown(&doc, cell(1, 2)), "11");
        assert_eq!(shown(&doc, cell(1, 3)), "2.50");
        assert_eq!(shown(&doc, cell(0, 0)), WRONG_FORMULA);
        // A field that can no longer be calculated shows 잘못된 계산식, and calculates again later.
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, "0").unwrap();
        assert_eq!(doc.refresh_formulas_reading(cell(1, 0)), Ok(true));
        assert_eq!(shown(&doc, cell(1, 3)), WRONG_FORMULA);
        assert_eq!(doc.cell_formula(cell(1, 3)).unwrap().formula, "=10/A2");
        assert_eq!(shown(&doc, cell(1, 2)), "7");
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, "8").unwrap();
        assert_eq!(doc.refresh_formulas_reading(cell(1, 0)), Ok(true));
        assert_eq!(shown(&doc, cell(1, 3)), "1.25");
        assert_eq!(shown(&doc, cell(1, 2)), "15");
        // The wrong cell made right: the fields reading it follow.
        assert_eq!(doc.set_cell_formula(at(0, 0), "=2*3", "%g").unwrap().value, "6");
        assert_eq!(shown(&doc, cell(0, 1)), "7");
        assert_eq!(shown(&doc, cell(0, 2)), "13");
        for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
            assert_eq!(shown(&reopened, cell(0, 3)), "3", "{saved:?}");
            assert_eq!(shown(&reopened, cell(1, 3)), "1.25", "{saved:?}");
        }
    }

    /// What Hangul 2024 read from a cell's text (12-16, `=A?+B?` with 10 beside it, and
    /// `=COUNT(A?:B?)`): the number the text holds first, and nothing from text without one.
    #[test]
    fn a_cells_text_is_read_for_its_number_as_hangul_reads_it() {
        for (text, sum, count) in [
            ("abc", "10", "1"), ("abc12", "22", "2"), ("12abc", "22", "2"), ("1,234", "1244", "2"), ("1,23", "133", "2"),
            ("1,2345", "12355", "2"), ("12.5%", "22.5", "2"), ("-3", "7", "2"), ("+7", "17", "2"), (".5", "10.5", "2"),
            ("5.", "15", "2"), ("(3)", "13", "2"), ("1 2", "11", "2"), ("3-4", "13", "2"), ("1.5kg", "11.5", "2"),
            (" 4 ", "14", "2"), ("1.2.3", "11.2", "2"), ("--3", "10", "2"), ("1e3", "11", "2"), ("0x10", "10", "2"),
            ("12원 34", "22", "2"), ("₩1,200", "1210", "2"), ("$5", "15", "2"), ("삼", "10", "1"), ("", "10", "1"),
        ] {
            let (mut doc, table) = table_document(&[[text, "10", ""], ["", "", ""]]);
            let at = |row: u16, column: u16| CellTextPosition { paragraph: CellParagraph { table, row, column, paragraph: 0 }, byte: 0 };
            assert_eq!(doc.set_cell_formula(at(0, 2), "=A?+B?", "%g").unwrap().value, sum, "{text:?}");
            assert_eq!(doc.set_cell_formula(at(1, 2), "=COUNT(A1:B1)", "%g").unwrap().value, count, "{text:?}");
        }
    }

    /// Hangul 2024's order of operators (12-16, `TableFormula` beside 5 and 7): a sign after `*` or
    /// `/` cuts the product short, a missing value is 0 on the left, values written one after
    /// another run together. The field keeps following its cells.
    #[test]
    fn operators_take_hangul_s_order() {
        for (formula, value) in [
            ("=10-3-2", "5"), ("=8/4/2", "1"), ("=10-3+2", "9"), ("=2+3*4", "14"), ("=2*3+4", "10"), ("=100/10*2", "20"),
            ("=2-3*4-5", "-15"), ("=A1*-1", "-1"), ("=2*(-3)", "-6"), ("=2*-3+10", "7"), ("=-2*3", "-6"), ("=10/-2", "-2"),
            ("=1--1", "2"), ("=1+-1", "0"), ("=1-+1", "0"), ("=-A1", "-5"), ("=--A1", "5"), ("=2**3", "0"), ("=6//2", "0"),
            ("=A1+B1*2", "19"), ("=(A1+B1)/(B1-A1)", "6"), ("=ABS(-3)+-2", "1"), ("=10-(3-2)", "9"), ("=1-2-3-4", "-8"),
            ("=64/4/4/2", "2"), ("=-(2+3)", "-5"), ("=--5", "5"), ("=0-INT(2.5)", "-2"),
            ("=1+", "1"), ("=3-", "-3"), ("=3*", "0"), ("=3/", "0"), ("=*3", "0"), ("=/3", "0"), ("=5+*3", "15"), ("=1 2", "12"),
            ("=A1 B1", "57"), ("=SUM(A1:B1)SUM(A1:B1)", "1212"), ("=1.+2", "3"), ("=SUM(A1:B1,3)", "15"),
        ] {
            let (mut doc, table) = table_document(&[["5", "7", ""]]);
            let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
            let stored = doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: 0 }, formula, "%g").unwrap();
            assert_eq!(stored.value, value, "{formula}");
        }
        let (mut doc, table) = table_document(&[["5", "7", ""], ["", "", ""]]);
        let cell = |row: u16, column: u16| CellParagraph { table, row, column, paragraph: 0 };
        let at = |row: u16, column: u16| CellTextPosition { paragraph: cell(row, column), byte: 0 };
        assert_eq!(doc.set_cell_formula(at(0, 2), "=A1 B1", "%g,").unwrap().value, "57");
        assert_eq!(doc.set_cell_formula(at(1, 0), "=A1-", "%g").unwrap().value, "-5");
        assert_eq!(doc.set_cell_formula(at(1, 1), "=B1*-A1", "%g").unwrap().value, "-5");
        doc.replace_cell_text(CellTextRange { paragraph: cell(0, 0), bytes: 0..1 }, "123").unwrap();
        assert_eq!(doc.refresh_formulas_reading(cell(0, 0)), Ok(true));
        assert_eq!(shown(&doc, cell(0, 2)), "1,237");
        assert_eq!(shown(&doc, cell(1, 0)), "-123");
        assert_eq!(shown(&doc, cell(1, 1)), "-123");
        for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
            assert_eq!(reopened.cell_formula(cell(0, 2)).unwrap().value, "1,237", "{saved:?}");
            assert_eq!(shown(&reopened, cell(1, 0)), "-123", "{saved:?}");
        }
    }

    /// More of Hangul 2024's values (12-16, `TableFormula` in a private instance, saved as HWPX):
    /// a sign after `*` or `/` ends everything before it and what is left adds up, values written
    /// apart join as text that must be a number, a range runs forward, and cells hold one value
    /// each whatever their sign, empty and text cells being 0 and left out of COUNT and AVG.
    #[test]
    fn mixed_orders_signs_and_cells_take_hangul_s_values() {
        let cases: [(&str, &str, &[(&str, &str)]); 3] = [
            ("5", "7", &[
                ("=1+2*-3", "-1"), ("=10+10/-2", "-1"), ("=7*-2*3", "-6"), ("=-2*-3", "-3"), ("=2*(-3)+1", "-5"),
                ("=-(2+3)*2", "-10"), ("=2- -3", "5"), ("=4/2*-1+1", "0"), ("=1-2*-3-4", "-9"), ("=-A1*-B1", "-7"),
                ("=A1/-B1*2", "-14"), ("=1+2*+3", "5"), ("=2*--3", "3"), ("=---3", "-3"), ("=1---1", "0"), ("=0*-1", "-1"),
                ("=1/-0", "0"), ("=-1*0", "0"), ("=-0", "0"), ("=1+2 3*4", "93"), ("=A1 B1*2", "114"), ("=2.5 3", "2.53"),
                ("=1 .5", "1.5"), ("=A1 .5", "5.5"), ("=3 SUM(A1:B1)", "312"), ("=SQRT(A1 B1)", "7.549834"),
                ("=1.5 2.5", WRONG_FORMULA), ("=SUM(B1:A1)", WRONG_FORMULA), ("=A1:B1", WRONG_FORMULA), ("=SUM(A1,,B1)", WRONG_FORMULA),
                ("=SUM(A1:B1)/0", WRONG_FORMULA), ("=0*(1/0)", WRONG_FORMULA), ("=SIN(30)", "-0.988032"), ("=2/3*3", "2"),
                ("=ROUND(A1/B1,-1)", "0"), ("=PRODUCT(A1:B1,0.5)", "17.5"), ("=123456789012.345", "123456789012.345001"),
            ]),
            ("-5", "2", &[
                ("=2*A1", "-10"), ("=10-A1", "15"), ("=10/A1", "-2"), ("=B1*-A1", "5"), ("=B1--A1", "-3"), ("=-A1*B1", "10"),
                ("=1+2*A1", "-9"), ("=A1 B1", WRONG_FORMULA), ("=B1 A1", WRONG_FORMULA), ("=SQRT(A1)", WRONG_FORMULA),
                ("=SQRT(-A1)", "2.236068"), ("=MOD(A1,B1)", "-1"), ("=INT(A1/B1)", "-3"), ("=PRODUCT(LEFT)", "-10"),
            ]),
            ("abc", "7", &[
                ("=A1+B1", "7"), ("=B1/A1", WRONG_FORMULA), ("=-A1", "0"), ("=COUNT(A1:B1)", "1"), ("=AVG(A1:B1)", "7"),
                ("=MIN(A1:B1)", "7"), ("=A1 B1", "7"), ("=B1 A1", "70"), ("=2*A1+1", "1"), ("=A1-3", "-3"),
            ]),
        ];
        for (a1, b1, formulas) in cases {
            for (formula, value) in formulas.iter().copied() {
                let (mut doc, table) = table_document(&[[a1, b1, ""]]);
                let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
                let stored = doc.set_cell_formula(CellTextPosition { paragraph: cell, byte: 0 }, formula, "%g").unwrap();
                assert_eq!(stored.value, value, "{formula} beside {a1}, {b1}");
            }
        }
        // An empty A1 is 0 too.
        let (mut doc, table) = table_document(&[["", "7", ""]]);
        let at = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 2, paragraph: 0 }, byte: 0 };
        assert_eq!(doc.set_cell_formula(at, "=B1 A1", "%g").unwrap().value, "70");
    }

    /// Hangul 2024 keeps the sign of a negative value rounded to zero, as C does (12-16): `-0`,
    /// `-0.00`; an exact zero has none (`=-0`, `=-1*0`).
    #[test]
    fn a_negative_value_rounded_to_zero_keeps_its_sign() {
        for (formula, format, value) in [
            ("=-0.4", "%.0f", "-0"), ("=-0.4", "%.0f,", "-0"), ("=-0.5", "%.0f", "-1"), ("=-0.0000001", "%g", "-0"),
            ("=-0.0000001", "%.2f,", "-0.00"), ("=-1/3", "%.0f", "-0"), ("=0.0000001", "%.1f", "0.0"), ("=-0", "%.2f", "0.00"),
            ("=-1*0", "%.0f", "0"), ("=999.995", "%.2f,", "1,000.00"), ("=1.005", "%.2f", "1.00"), ("=-1234567.891", "%g,", "-1,234,567.891"),
        ] {
            let (mut doc, table) = table_document(&[["", "", ""]]);
            let at = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 2, paragraph: 0 }, byte: 0 };
            assert_eq!(doc.set_cell_formula(at, formula, format).unwrap().value, value, "{formula} {format}");
        }
    }

    /// Hangul 2024 reads a formula cell through the text it shows (12-16): `=A1*3` beside `=1/3`
    /// shown as 0.33 is 0.99, beside `=2/3` shown as 0.666667 it is 2.000001, and `-1,234.50`
    /// doubles to -2469. The fields keep following when the plain cell under them changes.
    #[test]
    fn a_formula_reads_another_through_the_text_it_shows() {
        let (mut doc, table) = table_document(&[["", "", "", ""], ["", "", "", ""], ["", "", "", ""]]);
        let cell = |row: u16, column: u16| CellParagraph { table, row, column, paragraph: 0 };
        let at = |row: u16, column: u16| CellTextPosition { paragraph: cell(row, column), byte: 0 };
        assert_eq!(doc.set_cell_formula(at(0, 0), "=1/3", "%.2f").unwrap().value, "0.33");
        assert_eq!(doc.set_cell_formula(at(0, 1), "=A1*3", "%g").unwrap().value, "0.99");
        assert_eq!(doc.set_cell_formula(at(0, 2), "=A1*3", "%.4f").unwrap().value, "0.9900");
        assert_eq!(doc.set_cell_formula(at(0, 3), "=SUM(LEFT)", "%g").unwrap().value, "2.31");
        assert_eq!(doc.set_cell_formula(at(1, 0), "=2/3", "%g").unwrap().value, "0.666667");
        assert_eq!(doc.set_cell_formula(at(1, 1), "=A2*3", "%g").unwrap().value, "2.000001");
        assert_eq!(doc.set_cell_formula(at(1, 2), "=ROUND(A2,2)", "%.4f").unwrap().value, "0.6700");
        assert_eq!(doc.set_cell_formula(at(2, 0), "=-1234.5", "%.2f,").unwrap().value, "-1,234.50");
        assert_eq!(doc.set_cell_formula(at(2, 1), "=A3*2", "%g").unwrap().value, "-2469");
        assert_eq!(doc.set_cell_formula(at(2, 2), "=10-A3", "%g").unwrap().value, "1244.5");
        // 고치기 of a formula others read: they read its new shown text.
        assert_eq!(doc.set_cell_formula(at(0, 0), "=1/3", "%.1f").unwrap().value, "0.3");
        assert_eq!(shown(&doc, cell(0, 1)), "0.9");
        assert_eq!(shown(&doc, cell(0, 2)), "0.9000");
        assert_eq!(shown(&doc, cell(0, 3)), "2.1");
        // Through a plain cell.
        let (mut doc, table) = table_document(&[["1", "", ""]]);
        let cell = |column: u16| CellParagraph { table, row: 0, column, paragraph: 0 };
        let at = |column: u16| CellTextPosition { paragraph: cell(column), byte: 0 };
        assert_eq!(doc.set_cell_formula(at(1), "=A1/3", "%.2f").unwrap().value, "0.33");
        assert_eq!(doc.set_cell_formula(at(2), "=B1*3", "%g").unwrap().value, "0.99");
        doc.replace_cell_text(CellTextRange { paragraph: cell(0), bytes: 0..1 }, "2").unwrap();
        assert_eq!(doc.refresh_formulas_reading(cell(0)), Ok(true));
        assert_eq!(shown(&doc, cell(1)), "0.67");
        assert_eq!(shown(&doc, cell(2)), "2.01");
    }

    /// Hangul 2024 stores a 계산식 without `=` as written and calculates it as if it had one (12-16:
    /// `SUM(LEFT)`, `@SUM(LEFT)`, `A1+B1`, `-A1` beside 5 and 7 stored 12, 12, 12, -5). Such a field
    /// in a file follows its cells, is read by other formulas and takes 고치기.
    #[test]
    fn a_formula_without_its_sign_calculates_and_takes_changes() {
        let (mut doc, table) = table_document(&[["5", "7", "", "", ""]]);
        let cell = |column: u16| CellParagraph { table, row: 0, column, paragraph: 0 };
        for (column, command) in [(2, "SUM(LEFT)??%g;;12"), (3, "@A1+B1??%g;;12")] {
            let (index, paragraph, _) = doc.inner.formula_cell_paragraph(cell(column)).unwrap();
            let text = paragraph.text.clone();
            let core = &mut doc.inner.core;
            core.insert_table_formula_value_at(table.anchor.section, table.anchor.paragraph, table.control, index, 0, &text, command).unwrap();
        }
        assert_eq!(doc.cell_formula(cell(2)).unwrap().formula, "SUM(LEFT)");
        // The cells it reads change: both follow.
        doc.replace_cell_text(CellTextRange { paragraph: cell(0), bytes: 1..1 }, "0").unwrap();
        assert_eq!(doc.refresh_formulas_reading(cell(0)), Ok(true));
        assert_eq!(shown(&doc, cell(2)), "57");
        assert_eq!(shown(&doc, cell(3)), "57");
        // Another formula reads them.
        let at = |column: u16| CellTextPosition { paragraph: cell(column), byte: 0 };
        assert_eq!(doc.set_cell_formula(at(4), "=C1+D1", "%g").unwrap().value, "114");
        // 고치기 changes it and the formula reading it.
        let changed = doc.set_cell_formula(at(2), "=PRODUCT(A1:B1)", "%g").unwrap();
        assert_eq!(changed.value, "350");
        assert_eq!(shown(&doc, cell(4)), "407");
        for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
            assert_eq!(reopened.cell_formula(cell(3)).unwrap().formula, "@A1+B1", "{saved:?}");
            assert_eq!(shown(&reopened, cell(4)), "407", "{saved:?}");
        }
    }

    #[test]
    fn a_formula_or_format_the_command_cannot_hold_changes_nothing() {
        let (mut doc, table) = table_document(&[["1", "2", ""]]);
        let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
        let at = CellTextPosition { paragraph: cell, byte: 0 };
        let before = doc.encode(DocumentFormat::Hwpx).unwrap();
        for (formula, format) in [("", "%g"), ("SUM(LEFT)", "%g"), ("=SUM(LEFT)", "%.5f"), ("=SUM(LEFT)??x", "%g"), ("=1;;2", "%g"), ("=1\n2", "%g")] {
            assert_eq!(doc.set_cell_formula(at, formula, format), Err(EditDocumentError::InvalidRange), "{formula:?} {format}");
        }
        assert_eq!(doc.encode(DocumentFormat::Hwpx).unwrap(), before);
        assert_eq!(doc.cell_formula(cell), None);
    }
}
