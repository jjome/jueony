use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, Paragraph, ReplaceCellText,
    TableFormulaFill, TablePrecision, TextPosition,
};

/// The Agent refresh of a stored formula first repeats the reviewed plan on a disposable copy.
/// A direct AVERAGE must produce the same plan there, apply once, and read back after a same-format save.
#[test]
fn n009_direct_average_refresh_matches_a_disposable_copy_and_reopens() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let mut version = editor.insert_table(blank, at, 3, 3).unwrap();
    let table = (0..3)
        .find_map(|index| editor.tables(version, Paragraph { section: 0, index }).ok()?.first().copied())
        .unwrap();
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (address, replacement) in [(cell(0, 0), "2"), (cell(1, 0), "4"), (cell(0, 2), "오른쪽보존"), (cell(2, 2), "이웃보존")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let formula = cell(0, 1);
    version = editor.fill_table_formulas(version, TableFormulaFill {
        first: formula, through: (0, 1), template: "=SUM(A1:A2)",
        precision: TablePrecision::TwoDecimals, group_thousands: false,
    }).unwrap();
    let sum_path = scratch.path().join("sum.hwpx");
    std::fs::write(&sum_path, editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    let loaded = editor.open_file(sum_path).unwrap();
    assert_eq!(editor.stored_formula_parts(loaded, formula), Some(("=SUM(A1:A2)", "%.2f", "6.00")));

    // Change the stored formula to a direct AVERAGE with one decimal and save it.
    let edit = editor.preview_stored_direct_formula_edit(
        loaded, formula, "=AVERAGE(A1:A2)", TablePrecision::OneDecimal, false,
    ).unwrap();
    assert_eq!((edit.expression(), edit.stored(), edit.calculated()), ("=AVERAGE(A1:A2)", "6.00", "3.0"));
    let averaged = editor.apply_stored_sum_refresh(loaded, edit)
        .unwrap_or_else(|error| panic!("SUM to AVERAGE edit: {error:?}"));
    let average_path = scratch.path().join("average.hwpx");
    editor.save_new_file(averaged, average_path.clone()).unwrap();

    let opened = editor.open_file(average_path.clone()).unwrap();
    assert_eq!(editor.stored_formula_parts(opened, formula), Some(("=AVERAGE(A1:A2)", "%.1f", "3.0")));
    let changed = editor.replace_cell_text(ReplaceCellText {
        version: opened, range: CellTextRange { paragraph: cell(1, 0), bytes: 0..1 }, replacement: "40",
    }).unwrap().version;
    // The SUM-only port refuses an AVERAGE, and the direct-formula port reviews it.
    assert!(matches!(editor.preview_stored_sum_refresh(changed, formula), Err(DocumentError::Unsupported)));
    let plan = editor.preview_stored_direct_formula_refresh(changed, formula).unwrap();
    assert_eq!((plan.expression(), plan.stored(), plan.calculated()), ("=AVERAGE(A1:A2)", "3.0", "21.0"));

    // Disposable copy: same plan, one applied revision, and the saved copy reads back.
    let shadow = editor.encode_document(changed, DocumentFormat::Hwpx).unwrap();
    let mut copy = open();
    let copied = copy.open_document(&shadow).unwrap();
    let copy_plan = copy.preview_stored_direct_formula_refresh(copied, formula).unwrap();
    assert_eq!(
        (copy_plan.field_id(), copy_plan.expression(), copy_plan.stored(), copy_plan.calculated()),
        (plan.field_id(), plan.expression(), plan.stored(), plan.calculated()),
    );
    let updated = copy.apply_stored_sum_refresh(copied, copy_plan)
        .unwrap_or_else(|error| panic!("AVERAGE refresh on the disposable copy: {error:?}"));
    assert_ne!(updated, copied);
    assert_eq!(copy.stored_formula_parts(updated, formula), Some(("=AVERAGE(A1:A2)", "%.1f", "21.0")));
    let review_path = scratch.path().join("review.hwpx");
    copy.save_new_file(updated, review_path.clone()).unwrap();
    let mut reopened = open();
    let saved = reopened.open_file(review_path).unwrap();
    assert_eq!(reopened.stored_formula_parts(saved, formula), Some(("=AVERAGE(A1:A2)", "%.1f", "21.0")));
    for (address, text) in [(cell(0, 0), "2"), (cell(1, 0), "40"), (cell(0, 2), "오른쪽보존"), (cell(2, 2), "이웃보존")] {
        assert_eq!(reopened.cell_paragraph(saved, address).unwrap(), text);
    }
    let settled = reopened.preview_stored_direct_formula_refresh(saved, formula).unwrap();
    assert_eq!(settled.stored(), settled.calculated());

    // The reviewed document changes only when its own approved plan is applied, as one undoable edit.
    assert_eq!(editor.stored_formula_parts(changed, formula), Some(("=AVERAGE(A1:A2)", "%.1f", "3.0")));
    let refreshed = editor.apply_stored_sum_refresh(changed, plan)
        .unwrap_or_else(|error| panic!("AVERAGE refresh on the reviewed document: {error:?}"));
    assert_eq!(refreshed.revision, changed.revision + 1);
    assert_eq!(editor.stored_formula_parts(refreshed, formula), Some(("=AVERAGE(A1:A2)", "%.1f", "21.0")));
    let undone = editor.undo(refreshed).unwrap();
    assert_eq!(editor.stored_formula_parts(undone, formula), Some(("=AVERAGE(A1:A2)", "%.1f", "3.0")));
    assert_eq!(editor.cell_paragraph(undone, cell(1, 0)).unwrap(), "40");
    assert!(std::fs::metadata(average_path).is_ok());
}

/// N009: stored table formulas whose SUM has no numbers, or numbers that cancel out, store and
/// refresh 0 without a minus sign. The engine's empty f64 sum is -0.0 since Rust 1.83, and
/// -0.1 - 0.2 + 0.3 is a small negative number. The field text and its last result agree.
/// Hangul 2024 does the same (12-16): beside -0.1, -0.2 and 0.3 (in either order) `=SUM(A1:A3)`
/// stores 0.00, 0 and 0 with `%.2f`, `%g` and `%.0f`, while `=A1+A2+A3` keeps the sign (-0.00, -0).
#[test]
fn n009_stored_sums_of_nothing_and_of_cancelling_values_keep_an_unsigned_zero() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let mut version = editor.insert_table(blank, at, 3, 3).unwrap();
    let table = (0..3)
        .find_map(|index| editor.tables(version, Paragraph { section: 0, index }).ok()?.first().copied())
        .unwrap();
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (address, replacement) in [(cell(0, 0), "2"), (cell(1, 0), "4"), (cell(2, 0), "0.3")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    // Column C has no numbers: both new fields over it store an unsigned zero.
    for (row, precision) in [(0, TablePrecision::TwoDecimals), (2, TablePrecision::Integer)] {
        version = editor.fill_table_formulas(version, TableFormulaFill {
            first: cell(row, 1), through: (row, 1), template: "=SUM(C1:C3)", precision, group_thousands: false,
        }).unwrap_or_else(|error| panic!("empty SUM field in row {row}: {error:?}"));
    }
    let formula = cell(1, 1);
    version = editor.fill_table_formulas(version, TableFormulaFill {
        first: formula, through: (1, 1), template: "=SUM(A1:A3)",
        precision: TablePrecision::TwoDecimals, group_thousands: false,
    }).unwrap();
    // A formula cell's paragraph holds its field, so the stored values are read through the
    // stored formula reader of each saved file, as the other stored formula tests read them.
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let path = scratch.path().join(format!("zero-fields.{extension}"));
        std::fs::write(&path, editor.encode_document(version, format).unwrap()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        for (row, expression, number_format, stored) in [
            (0, "=SUM(C1:C3)", "%.2f", "0.00"), (1, "=SUM(A1:A3)", "%.2f", "6.30"), (2, "=SUM(C1:C3)", "%.0f", "0"),
        ] {
            assert_eq!(editor.stored_formula_parts(reopened, cell(row, 1)), Some((expression, number_format, stored)),
                "{format:?} row {row}");
        }
    }
    let path = scratch.path().join("zero.hwpx");
    std::fs::write(&path, editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    let loaded = editor.open_file(path).unwrap();
    assert_eq!(editor.stored_formula_parts(loaded, cell(0, 1)), Some(("=SUM(C1:C3)", "%.2f", "0.00")));
    assert_eq!(editor.stored_formula_parts(loaded, formula), Some(("=SUM(A1:A3)", "%.2f", "6.30")));

    // A1 and A2 become -0.1 and -0.2, so the refreshed SUM over A1:A3 cancels out.
    let mut changed = loaded;
    for (row, replacement) in [(0, "-0.1"), (1, "-0.2")] {
        changed = editor.replace_cell_text(ReplaceCellText {
            version: changed, range: CellTextRange { paragraph: cell(row, 0), bytes: 0..1 }, replacement,
        }).unwrap().version;
    }
    let plan = editor.preview_stored_direct_formula_refresh(changed, formula)
        .unwrap_or_else(|error| panic!("cancelling refresh: {error:?}"));
    assert_eq!((plan.expression(), plan.stored(), plan.calculated()), ("=SUM(A1:A3)", "6.30", "0.00"));
    let refreshed = editor.apply_stored_sum_refresh(changed, plan)
        .unwrap_or_else(|error| panic!("cancelling refresh apply: {error:?}"));
    assert_eq!(refreshed.revision, changed.revision + 1);
    assert_eq!(editor.stored_formula_parts(refreshed, formula), Some(("=SUM(A1:A3)", "%.2f", "0.00")));
    let saved = scratch.path().join("zero-refreshed.hwpx");
    editor.save_new_file(refreshed, saved.clone()).unwrap();
    let mut reader = open();
    let reread = reader.open_file(saved).unwrap();
    assert_eq!(reader.stored_formula_parts(reread, formula), Some(("=SUM(A1:A3)", "%.2f", "0.00")));
    assert_eq!(reader.stored_formula_parts(reread, cell(0, 1)), Some(("=SUM(C1:C3)", "%.2f", "0.00")));
}
