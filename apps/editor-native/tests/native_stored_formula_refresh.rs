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
