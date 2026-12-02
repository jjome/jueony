//! G022: the properties of a selected body equation are its owner, original script and
//! typeset bounds, read without an edit, in both formats; equations inside tables are left out.
use super::Preview;
use jueony_editor_native::DocumentFormat;

#[test]
fn g022_body_equation_selection_reads_script_and_bounds_without_an_edit_in_both_formats() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../../tests/fixtures/equation-inspector.hwpx")).unwrap();
        let source = editor.encode_document(seed, format).unwrap();
        let baseline = editor.open_document(&source).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let input = scratch.path().join(format!("equation.{extension}"));
        std::fs::write(&input, &source).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(input.clone()).unwrap();
        let (primary, neighbor, cell) = {
            let page = preview.page().unwrap();
            assert_eq!(page.equations.len(), 2, "{format:?}: two body equations");
            assert!(!page.equations.iter().any(|equation| equation.script == "9 over 7"),
                "{format:?}: the table equation is not a body equation");
            let find = |script: &str| page.equations.iter().find(|equation| equation.script == script).unwrap().clone();
            (find("1 over 2"), find("sqrt {3}"), page.table_cells[0].bounds)
        };
        assert_ne!(primary.owner, neighbor.owner, "{format:?}");
        let version = preview.document_version();

        // Each equation is selected by its own typeset bounds and reads its own script and size.
        for equation in [&primary, &neighbor] {
            let b = equation.bounds;
            assert!(b.width > 0.0 && b.height > 0.0, "{format:?}: {equation:?}");
            assert!(preview.begin_text_drag(b.x + b.width / 2.0, b.y + b.height / 2.0).is_some(), "{format:?}");
            assert_eq!(preview.selected_equation(), Some(equation), "{format:?}");
        }
        assert!(preview.is_current_version(version), "{format:?}: reading properties is not an edit");
        assert!(!preview.has_unsaved_changes(), "{format:?}");

        // A click inside the table selects no equation.
        let _ = preview.begin_text_drag(cell.x + cell.width / 2.0, cell.y + cell.height / 2.0);
        assert!(preview.selected_equation().is_none(), "{format:?}: table equations are left out");

        // A saved copy keeps both equations with the same owners, scripts and bounds.
        let copy = scratch.path().join(format!("copy.{extension}"));
        preview.save_new_file(copy.clone()).unwrap();
        let bytes = std::fs::read(&copy).unwrap();
        assert_eq!(bytes, editor.encode_document(baseline, format).unwrap(), "{format:?}");
        let reopened = editor.open_document(&bytes).unwrap();
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        assert!(layout.pages[0].equations.contains(&primary), "{format:?}");
        assert!(layout.pages[0].equations.contains(&neighbor), "{format:?}");
        assert_eq!(std::fs::read(&input).unwrap(), source, "{format:?}: the source is unchanged");
    }
}

/// Opening another document drops the equation selected in the one shown before, so a paste
/// into the new document is not refused by a selection the user can no longer see.
#[test]
fn opening_another_document_drops_the_previous_equation_selection_in_both_formats() {
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = jueony_editor_native::open();
        let seed = editor.open_document(include_bytes!("../../tests/fixtures/equation-inspector.hwpx")).unwrap();
        let source = editor.encode_document(seed, format).unwrap();
        let blank = editor.create_document().unwrap();
        let destination_bytes = editor.encode_document(blank, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let input = scratch.path().join(format!("equation.{extension}"));
        let destination = scratch.path().join(format!("destination.{extension}"));
        std::fs::write(&input, &source).unwrap();
        std::fs::write(&destination, &destination_bytes).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(input).unwrap();
        let b = preview.page().unwrap().equations[0].bounds;
        assert!(preview.begin_text_drag(b.x + b.width / 2.0, b.y + b.height / 2.0).is_some(), "{format:?}");
        assert!(preview.selected_equation().is_some(), "{format:?}");
        assert!(!preview.has_paste_target(), "{format:?}: a selected equation takes no paste");

        preview.open_file(destination).unwrap();
        assert!(preview.selected_equation().is_none(), "{format:?}");
        assert!(preview.has_paste_target(), "{format:?}: the opened document takes a paste at its caret");
    }
}
