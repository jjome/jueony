use super::*;
use jueony_editor_native::{CellTextRange, Paragraph, ReplaceCellText, TextPosition, open};

#[test]
fn a033_cell_width_approval() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let mut seed = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 },
        2, 2, PageLength(24000)).unwrap().version;
    let table = editor.tables(seed, anchor).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let neighbor = CellParagraph { column: 1, ..cell };
    for (paragraph, replacement) in [(cell, "한😀"), (neighbor, "이웃")] {
        seed = editor.replace_cell_text(ReplaceCellText {
            version: seed, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
        let source = scratch.path().join(format!("input.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        let version = editor.open_file(source.clone()).unwrap();
        let selection = Selection { version, page: 0, cell, format };
        let before = sizes(&editor, selection).unwrap();
        let original = editor.page_layout(version, 0..1).unwrap();
        let neighbor_run = |version, editor: &Jueony| {
            editor.page_layout(version, 0..1).unwrap().pages[0].text.iter()
                .find(|run| run.text == "이웃").unwrap().clone()
        };
        let neighbor_before = neighbor_run(version, &editor);
        let width = PageLength(before[0].0.0 + 500);
        let prepare = |editor: &Jueony| CellWidthReview::prepare(editor, selection, width).unwrap();
        assert!(CellWidthReview::prepare(&editor, selection, PageLength(1)).is_err());
        assert!(CellWidthReview::prepare(&editor, Selection { cell: CellParagraph { paragraph: 1, ..cell }, ..selection }, width).is_err());
        assert_eq!(prepare(&editor).1.changed, 2);
        // Dropping the review is cancellation.
        assert_eq!(editor.undo(version), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
        let other = Selection { cell: neighbor, ..selection };
        assert_eq!(prepare(&editor).0.approve().apply(&mut editor, other), Err(AgentEditError::ChangedContext));
        let mut other_editor = open();
        let other_version = other_editor.open_file(source.clone()).unwrap();
        assert_eq!(prepare(&editor).0.approve().apply(&mut other_editor, Selection { version: other_version, ..selection }),
            Err(AgentEditError::ChangedContext));
        let stale = prepare(&editor).0.approve();
        let changed = prepare(&editor).0.approve().apply(&mut editor, selection).unwrap();
        assert_eq!(stale.apply(&mut editor, Selection { version: changed, ..selection }), Err(AgentEditError::ChangedContext));
        assert_eq!(changed.revision, version.revision + 1);
        let output = scratch.path().join(format!("edited.{ext}"));
        editor.save_new_file(changed, output.clone()).unwrap();
        let saved = other_editor.open_file(output).unwrap();
        assert_eq!(sizes(&other_editor, Selection { version: saved, ..selection }).unwrap(),
            [(width, before[0].1), before[1], (width, before[2].1), before[3]]);
        assert_eq!(other_editor.cell_paragraph(saved, cell).unwrap(), "한😀");
        let neighbor_after = neighbor_run(saved, &other_editor);
        assert!((neighbor_after.bounds.x - neighbor_before.bounds.x - 500.0 / 75.0).abs() < 0.001);
        let mut neighbor_before = neighbor_before;
        neighbor_before.bounds.x = neighbor_after.bounds.x;
        assert_eq!(neighbor_after, neighbor_before);
        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}
