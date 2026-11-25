use super::*;
use jueony_editor_native::{CellParagraph, DocumentError, PageLength, Paragraph, TextPosition, open};

#[test]
fn a033_cell_padding_approval() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let seed = editor.insert_table_with_width(blank, TextPosition { paragraph: anchor, byte: 0 },
        2, 2, PageLength(24000)).unwrap().version;
    let table = editor.tables(seed, anchor).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
    let other = CellParagraph { column: 0, ..cell };
    let units = [283, 567, 850, 1134];
    for (format, ext) in [(DocumentFormat::Hwpx, "hwpx"), (DocumentFormat::Hwp, "hwp")] {
        let input = dir.path().join(format!("source.{ext}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        std::fs::write(&input, &bytes).unwrap();
        let version = editor.open_file(input.clone()).unwrap();
        let selection = Selection { version, page: 0, cell, format };
        if format == DocumentFormat::Hwp {
            assert!(matches!(CellPaddingReview::prepare(&editor, selection, units), Err(AgentEditError::ProtectedRange)));
            assert!(CellPaddingReview::prepare(&editor, Selection { format: DocumentFormat::Hwpx, ..selection }, units).is_err());
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            let reopened = editor.open_file(input.clone()).unwrap();
            assert_eq!(editor.page_layout(version, 0..1).unwrap(), editor.page_layout(reopened, 0..1).unwrap());
        } else {
            let original = padding(&editor, selection).unwrap();
            let dimensions = sizes(&editor, selection).unwrap();
            for invalid in [[-1, 0, 0, 0], [6000, 6000, 0, 0], [0, 0, 0, 28347]] {
                assert!(CellPaddingReview::prepare(&editor, selection, invalid).is_err());
            }
            let prepare = |editor: &Jueony| CellPaddingReview::prepare(editor, selection, units).unwrap();
            let (cancelled, description) = prepare(&editor);
            drop(cancelled);
            assert!(description.after.contains("1행 2열"));
            assert!(description.after.contains("왼쪽 283 · 오른쪽 567 · 위 850 · 아래 1134 (HWPUNIT)"));
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            assert_eq!(prepare(&editor).0.approve().apply(&mut editor, Selection { cell: other, ..selection }),
                Err(AgentEditError::ChangedContext));
            use jueony_editor_native::workspaces::{
                FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore,
            };
            let profile = dir.path().join("profile");
            std::fs::create_dir(&profile).unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) =
                store.apply(WorkspaceCommand::CreateWorkspace { name: "A033" }).unwrap() else { panic!() };
            store.set_work_root(workspace, Some(dir.path())).unwrap();
            let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let policy = WorkspaceMutations::for_workspace(root, &profile, workspace).unwrap();
            let relative = FolderRelativePath::parse(std::path::Path::new(input.file_name().unwrap())).unwrap();
            editor.bind_workspace_edit_policy(version, Some(profile.clone()), input.clone());
            let locked = prepare(&editor).0.approve();
            policy.protect_file(&relative, true).unwrap();
            assert!(locked.apply(&mut editor, selection).is_err());
            policy.protect_file(&relative, false).unwrap();
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            let mut other_editor = open();
            let other_path = dir.path().join("same-content.hwpx");
            std::fs::write(&other_path, &bytes).unwrap();
            let other_version = other_editor.open_file(other_path).unwrap();
            assert_eq!(prepare(&editor).0.approve().apply(
                &mut other_editor, Selection { version: other_version, ..selection },
            ), Err(AgentEditError::ChangedContext));
            let stale = prepare(&editor).0.approve();
            let changed = prepare(&editor).0.approve().apply(&mut editor, selection).unwrap();
            assert_eq!(changed.revision, version.revision + 1);
            assert_eq!(stale.apply(&mut editor, Selection { version: changed, ..selection }), Err(AgentEditError::ChangedContext));
            let output = dir.path().join("edited.hwpx");
            editor.save_new_file(changed, output.clone()).unwrap();
            let mut reader = open();
            let saved = reader.open_file(output).unwrap();
            let reopened = Selection { version: saved, ..selection };
            let mut expected = original;
            expected[1] = CellPadding { stored: units, custom: true, ..original[1] };
            assert_eq!(padding(&reader, reopened).unwrap(), expected);
            assert_eq!(sizes(&reader, reopened).unwrap(), dimensions);
            let undone = editor.undo(changed).unwrap();
            assert_eq!(padding(&editor, Selection { version: undone, ..selection }).unwrap(), original);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        }
        assert_eq!(std::fs::read(input).unwrap(), bytes);
    }
}
