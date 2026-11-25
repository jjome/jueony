use super::*;
use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, Paragraph, ReplaceCellText, TextPosition, open};

#[test]
fn a033_row_height_approval() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let mut seed = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 },
        2, 2, PageLength(24000)).unwrap().version;
    let table = editor.tables(seed, anchor).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let neighbor = CellParagraph { row: 1, ..cell };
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
        let height = PageLength(before[0].1.0 + 500);
        let prepare = |editor: &Jueony| RowHeightReview::prepare(editor, selection, height).unwrap();
        assert!(RowHeightReview::prepare(&editor, selection, PageLength(1)).is_err());
        assert!(RowHeightReview::prepare(&editor, Selection { cell: CellParagraph { paragraph: 1, ..cell }, ..selection }, height).is_err());
        assert_eq!(prepare(&editor).1.changed, 2);
        // Dropping the review is cancellation.
        assert_eq!(editor.undo(version), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
        let other = Selection { cell: neighbor, ..selection };
        assert_eq!(prepare(&editor).0.approve().apply(&mut editor, other), Err(AgentEditError::ChangedContext));
        let mut other_editor = open();
        let other_version = other_editor.open_file(source.clone()).unwrap();
        assert_eq!(prepare(&editor).0.approve().apply(&mut other_editor, Selection { version: other_version, ..selection }),
            Err(AgentEditError::ChangedContext));
        use jueony_editor_native::workspaces::{
            FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
        };
        let profile = scratch.path().join(format!("profile-{ext}"));
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "A033" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(scratch.path())).unwrap();
        let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &profile, workspace).unwrap();
        let relative = FolderRelativePath::parse(std::path::Path::new(source.file_name().unwrap())).unwrap();
        editor.bind_workspace_edit_policy(version, Some(profile.clone()), source.clone());
        let locked = prepare(&editor).0.approve();
        policy.protect_file(&relative, true).unwrap();
        assert!(locked.apply(&mut editor, selection).is_err());
        policy.protect_file(&relative, false).unwrap();
        assert_eq!(editor.undo(version), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
        let stale = prepare(&editor).0.approve();
        let changed = prepare(&editor).0.approve().apply(&mut editor, selection).unwrap();
        assert_eq!(stale.apply(&mut editor, Selection { version: changed, ..selection }), Err(AgentEditError::ChangedContext));
        assert_eq!(changed.revision, version.revision + 1);
        let output = scratch.path().join(format!("edited.{ext}"));
        editor.save_new_file(changed, output.clone()).unwrap();
        let saved = other_editor.open_file(output).unwrap();
        assert_eq!(sizes(&other_editor, Selection { version: saved, ..selection }).unwrap(),
            [(before[0].0, height), (before[1].0, height), before[2], before[3]]);
        assert_eq!(other_editor.cell_paragraph(saved, cell).unwrap(), "한😀");
        let neighbor_after = neighbor_run(saved, &other_editor);
        // Stored row dimensions are checked above. The renderer can lay out a taller content minimum.
        let mut neighbor_before = neighbor_before;
        let before_baseline = neighbor_before.baseline_y - neighbor_before.bounds.y;
        let after_baseline = neighbor_after.baseline_y - neighbor_after.bounds.y;
        assert!((before_baseline - after_baseline).abs() < 0.001);
        neighbor_before.bounds.y = neighbor_after.bounds.y;
        neighbor_before.baseline_y = neighbor_after.baseline_y;
        assert_eq!(neighbor_after, neighbor_before);
        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
    }
}
