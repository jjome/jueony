use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony,
    Paragraph, ReplaceCellText, TableAddress, TableDateStep, TablePrecision, TableSpanEdit,
    TableValueEdit, TableValueOutcome, TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn fixture(editor: &mut Jueony, merge_last_row: bool) -> [Vec<u8>; 2] {
    let blank = editor.create_document().unwrap();
    let mut version = editor.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 4, 2).unwrap();
    let table = editor.tables(version, HOST).unwrap()[0];
    for (row, column, replacement) in [(0, 0, "2024-01-31"), (0, 1, "1234.5"), (1, 1, "보존")] {
        let range = CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 };
        version = editor.replace_cell_text(ReplaceCellText { version, range, replacement }).unwrap().version;
    }
    if merge_last_row {
        version = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (3, 0), end: (3, 1) }).unwrap();
    }
    encodings(editor, version)
}

#[test]
fn manual_values_round_trip_with_one_undo_and_noop_keeps_revision() {
    let mut editor = open();
    for input in fixture(&mut editor, false) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let target = cell(table, 2, 1);
        let calculate = TableValueEdit::Calculate {
            target, formula: "=B1", precision: TablePrecision::TwoDecimals, group_thousands: true,
        };
        let calculated = editor.edit_table_values(original, calculate).unwrap();
        assert_eq!(calculated.outcome, TableValueOutcome::Calculated("1,234.50".into()));
        assert_eq!(calculated.version.revision, original.revision + 1);
        let calculated_bytes = encodings(&editor, calculated.version);
        assert_eq!(editor.edit_table_values(calculated.version, calculate).unwrap(), calculated);
        assert_eq!(encodings(&editor, calculated.version), calculated_bytes);
        assert_eq!(editor.edit_table_values(original, calculate), Err(DocumentError::StaleVersion));

        let fill = TableValueEdit::FillDates {
            seed: cell(table, 0, 0), through: (3, 0), step: TableDateStep::Months(1),
        };
        let filled = editor.edit_table_values(calculated.version, fill).unwrap();
        assert_eq!(filled.outcome, TableValueOutcome::DatesFilled(3));
        assert_eq!(filled.version.revision, calculated.version.revision + 1);
        let filled_bytes = encodings(&editor, filled.version);
        let unchanged = editor.edit_table_values(filled.version, fill).unwrap();
        assert_eq!(unchanged.version, filled.version);
        assert_eq!(unchanged.outcome, TableValueOutcome::DatesFilled(0));
        let saved = encodings(&editor, filled.version);
        assert_eq!(saved, filled_bytes);

        let undone = editor.undo(filled.version).unwrap();
        assert_eq!(editor.cell_paragraph(undone, target).unwrap(), "1,234.50");
        assert_eq!(editor.cell_paragraph(undone, cell(table, 1, 0)).unwrap(), "");
        let original_again = editor.undo(undone).unwrap();
        assert_eq!(encodings(&editor, original_again), before);
        assert_eq!(editor.undo(original_again), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(original_again).unwrap();
        let redone = editor.redo(redone).unwrap();
        assert_eq!(encodings(&editor, redone), saved);

        for bytes in saved {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            for (row, date) in ["2024-01-31", "2024-02-29", "2024-03-31", "2024-04-30"].into_iter().enumerate() {
                assert_eq!(editor.cell_paragraph(reopened, cell(table, row as u16, 0)).unwrap(), date);
            }
            assert_eq!(editor.cell_paragraph(reopened, cell(table, 0, 1)).unwrap(), "1234.5");
            assert_eq!(editor.cell_paragraph(reopened, cell(table, 1, 1)).unwrap(), "보존");
            assert_eq!(editor.cell_paragraph(reopened, cell(table, 2, 1)).unwrap(), "1,234.50");
        }
    }
}

#[test]
fn manual_value_failures_keep_both_encodings_and_redo() {
    let mut editor = open();
    for input in fixture(&mut editor, true) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let target = cell(table, 2, 1);
        let valid = TableValueEdit::Calculate {
            target, formula: "=B1", precision: TablePrecision::Integer, group_thousands: false,
        };
        let calculated = editor.edit_table_values(original, valid).unwrap();
        let saved = encodings(&editor, calculated.version);
        let current = editor.undo(calculated.version).unwrap();

        let bad_formula = TableValueEdit::Calculate {
            target, formula: "=1/0", precision: TablePrecision::Integer, group_thousands: false,
        };
        let bad_date = TableValueEdit::FillDates {
            seed: cell(table, 0, 1), through: (2, 1), step: TableDateStep::Days(1),
        };
        let late_failure = TableValueEdit::FillDates {
            seed: cell(table, 0, 0), through: (3, 0), step: TableDateStep::Days(1),
        };
        for (edit, error) in [
            (bad_formula, DocumentError::InvalidTableFormula),
            (bad_date, DocumentError::InvalidTableDate),
            (late_failure, DocumentError::Unsupported),
        ] {
            assert_eq!(editor.edit_table_values(current, edit), Err(error));
            assert_eq!(encodings(&editor, current), before);
        }
        assert_eq!(editor.undo(current), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(current).unwrap();
        assert_eq!(encodings(&editor, redone), saved);
    }
}
