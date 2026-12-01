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

/// G122: integer, one and two decimals and the thousands comma apply independently, a formula
/// reads the real address of its cell, and each result is one undoable edit that keeps the table
/// frame, the cells and the page. A failed calculation, a merged target or a stale version keeps
/// both encodings and adds no history.
#[test]
fn g122_display_settings_real_addresses_and_failures_keep_the_source_in_both_formats() {
    let mut editor = open();
    for (format, input) in FORMATS.into_iter().zip(fixture(&mut editor, true)) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let before_layout = editor.page_layout(original, 0..1).unwrap();
        assert_eq!(before_layout.total_pages, 1);
        let target = cell(table, 2, 1);
        let mut current = original;
        for (precision, group_thousands, expected) in [
            (TablePrecision::Integer, false, "1234500"), (TablePrecision::Integer, true, "1,234,500"),
            (TablePrecision::OneDecimal, false, "1234500.0"), (TablePrecision::OneDecimal, true, "1,234,500.0"),
            (TablePrecision::TwoDecimals, false, "1234500.00"), (TablePrecision::TwoDecimals, true, "1,234,500.00"),
        ] {
            let label = format!("{format:?} {precision:?} {group_thousands}");
            assert_eq!(editor.preview_table_calculation(current, target, "=B1*1000", precision, group_thousands).as_deref(),
                Ok(expected), "{label}");
            let receipt = editor.edit_table_values(current, TableValueEdit::Calculate {
                target, formula: "=B1*1000", precision, group_thousands,
            }).unwrap_or_else(|error| panic!("{label}: {error:?}"));
            assert_eq!(receipt.outcome, TableValueOutcome::Calculated(expected.into()), "{label}");
            assert_eq!(receipt.version.revision, current.revision + 1, "{label}");
            for (row, column, text) in [(2, 1, expected), (0, 1, "1234.5"), (1, 1, "보존"), (0, 0, "2024-01-31")] {
                assert_eq!(editor.cell_paragraph(receipt.version, cell(table, row, column)).unwrap(), text, "{label} {row},{column}");
            }
            let layout = editor.page_layout(receipt.version, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1, "{label}: one page");
            assert_eq!(layout.pages[0].tables, before_layout.pages[0].tables, "{label}: table frame");
            assert_eq!(layout.pages[0].table_cells.iter().map(|region| (region.row, region.column, region.bounds)).collect::<Vec<_>>(),
                before_layout.pages[0].table_cells.iter().map(|region| (region.row, region.column, region.bounds)).collect::<Vec<_>>(),
                "{label}: cells and row heights");
            assert_eq!(layout.pages[0].merged_cells, before_layout.pages[0].merged_cells, "{label}: merged row");
            for bytes in encodings(&editor, receipt.version) {
                let reopened = editor.open_document(&bytes).unwrap();
                let reopened_table = editor.tables(reopened, HOST).unwrap()[0];
                assert_eq!(editor.cell_paragraph(reopened, cell(reopened_table, 2, 1)).unwrap(), expected, "{label} reopened");
            }
            current = editor.undo(receipt.version).unwrap();
            assert_eq!(encodings(&editor, current), before, "{label}: undo");
        }

        // The direction reads the cell's own column and the rows above it.
        let two = TablePrecision::TwoDecimals;
        assert_eq!(editor.preview_table_calculation(current, cell(table, 2, 1), "=SUM(ABOVE)", two, false).as_deref(), Ok("1234.50"), "{format:?}");
        assert_eq!(editor.preview_table_calculation(current, cell(table, 2, 0), "=SUM(ABOVE)", two, false).as_deref(), Ok("0.00"), "{format:?}");

        // Failures change nothing.
        for (edit, label) in [
            (TableValueEdit::Calculate { target, formula: "=1/0", precision: two, group_thousands: false }, "division by zero"),
            (TableValueEdit::Calculate { target, formula: "=Z99", precision: two, group_thousands: false }, "outside the table"),
            (TableValueEdit::Calculate { target: cell(table, 3, 0), formula: "=B1", precision: two, group_thousands: false }, "merged target"),
        ] {
            assert!(editor.edit_table_values(current, edit).is_err(), "{format:?}: {label}");
            assert_eq!(encodings(&editor, current), before, "{format:?}: {label}");
        }
        let applied = editor.edit_table_values(current, TableValueEdit::Calculate {
            target, formula: "=B1", precision: two, group_thousands: false,
        }).unwrap();
        let stale = editor.edit_table_values(current, TableValueEdit::Calculate {
            target, formula: "=B1*2", precision: two, group_thousands: false,
        });
        assert_eq!(stale, Err(DocumentError::StaleVersion), "{format:?}: stale version");
        assert_eq!(editor.cell_paragraph(applied.version, target).unwrap(), "1234.50", "{format:?}");
    }
}

/// G122: a SUM of no numbers and numbers that cancel out show and store 0 without a minus sign in
/// every display setting, before and after a same-format save. The engine's empty f64 sum is -0.0
/// since Rust 1.83, and -0.1 - 0.2 + 0.3 is a small negative number.
#[test]
fn g122_empty_and_cancelling_sums_show_an_unsigned_zero_in_both_formats() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let mut seed = editor.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 4, 2).unwrap();
    let table = editor.tables(seed, HOST).unwrap()[0];
    // Column A has no number above row 4. Column B holds -0.1, -0.2 and 0.3.
    for (row, column, replacement) in [(0, 0, "가"), (0, 1, "-0.1"), (1, 1, "-0.2"), (2, 1, "0.3")] {
        let range = CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 };
        seed = editor.replace_cell_text(ReplaceCellText { version: seed, range, replacement }).unwrap().version;
    }
    for (format, input) in FORMATS.into_iter().zip(encodings(&editor, seed)) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        for (target, formula) in [
            (cell(table, 3, 0), "=SUM(ABOVE)"), (cell(table, 3, 1), "=SUM(ABOVE)"),
            (cell(table, 3, 1), "=SUM(B1:B3)"), (cell(table, 3, 1), "=B1+B2+B3"),
        ] {
            for (precision, group_thousands, expected) in [
                (TablePrecision::Integer, false, "0"), (TablePrecision::Integer, true, "0"),
                (TablePrecision::OneDecimal, false, "0.0"), (TablePrecision::OneDecimal, true, "0.0"),
                (TablePrecision::TwoDecimals, false, "0.00"), (TablePrecision::TwoDecimals, true, "0.00"),
            ] {
                let label = format!("{format:?} {},{} {formula} {precision:?} {group_thousands}", target.row, target.column);
                assert_eq!(editor.preview_table_calculation(original, target, formula, precision, group_thousands).as_deref(),
                    Ok(expected), "{label}");
            }
        }
        // Applied, the cells store the unsigned zero, which a reopened copy keeps.
        let two = TablePrecision::TwoDecimals;
        let empty = editor.edit_table_values(original, TableValueEdit::Calculate {
            target: cell(table, 3, 0), formula: "=SUM(ABOVE)", precision: two, group_thousands: false,
        }).unwrap_or_else(|error| panic!("{format:?} empty sum: {error:?}"));
        assert_eq!(empty.outcome, TableValueOutcome::Calculated("0.00".into()), "{format:?}");
        let cancelling = editor.edit_table_values(empty.version, TableValueEdit::Calculate {
            target: cell(table, 3, 1), formula: "=SUM(ABOVE)", precision: two, group_thousands: true,
        }).unwrap_or_else(|error| panic!("{format:?} cancelling sum: {error:?}"));
        assert_eq!(cancelling.outcome, TableValueOutcome::Calculated("0.00".into()), "{format:?}");
        for bytes in encodings(&editor, cancelling.version) {
            let reopened = editor.open_document(&bytes).unwrap();
            let reopened_table = editor.tables(reopened, HOST).unwrap()[0];
            for column in [0, 1] {
                assert_eq!(editor.cell_paragraph(reopened, cell(reopened_table, 3, column)).unwrap(), "0.00",
                    "{format:?} reopened column {column}");
            }
        }
    }
}
