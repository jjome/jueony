use super::*;
use jueony_editor_native::{CellParagraph, CellTextRange, DocumentFormat, ReplaceCellText, open};

#[path = "../../tests/support/cell_subdivision_fixture.rs"]
mod fixture;

#[test]
fn a033_row_height_approval() {
    use jueony_editor_native::document_compare::{ComparedRowHeight, FlatTableComparison, compare_documents_with_flat_table};

    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let mut seed = editor.open_document(&fixture::fixture(3500, false)).unwrap();
    let table = editor.tables(seed, fixture::BODY).unwrap()[0];
    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    let neighbor = CellParagraph { row: 1, ..cell };
    for (paragraph, replacement) in [(neighbor, "이웃")] {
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
        let height = PageLength(8823);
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
        let saved_bytes = std::fs::read(&output).unwrap();
        let saved = other_editor.open_file(output.clone()).unwrap();
        assert_eq!(sizes(&other_editor, Selection { version: saved, ..selection }).unwrap(),
            [(before[0].0, height), (before[1].0, height), before[2], before[3]]);
        assert_eq!(other_editor.cell_paragraph(saved, cell).unwrap(), "한😀");
        let mut source_editor = open();
        let source_version = source_editor.open_file(source.clone()).unwrap();
        let report = compare_documents_with_flat_table(&source_editor, source_version, &other_editor, saved).unwrap();
        let Some(FlatTableComparison::Matched { changes, row_heights, .. }) = report.flat_table()
            else { panic!("{ext}: expected a matched table") };
        assert!(changes.is_empty(), "{ext}: row resize must not report a text change");
        assert_eq!(row_heights, &[ComparedRowHeight { row: 0, before: before[0].1, after: height }], "{ext}");
        assert!(crate::comparison_text::comparison_targets(&report).is_empty(), "{ext}: no text jump for a height change");
        let (left, right) = crate::comparison_text::comparison_text(&report);
        for (display, height) in [(left, before[0].1), (right, height)] {
            assert!(display.contains("표 행 높이 변경"), "{ext}: {display}");
            assert!(display.contains(&format!("1행 · 저장 높이 {:.3} mm", f64::from(height.0) * 25.4 / 7200.0)));
            assert!(!display.contains("2행 · 저장 높이"), "{ext}: unchanged adjacent row");
        }
        if format == DocumentFormat::Hwpx {
            let reopened = other_editor.page_layout(saved, 0..1).unwrap();
            assert_eq!(reopened, editor.page_layout(changed, 0..1).unwrap());
            for region in reopened.pages[0].table_cells.iter().filter(|region| region.row == 0) {
                assert!((region.bounds.height - 117.64).abs() < 0.05);
            }
        }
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
        assert_eq!(std::fs::read(output).unwrap(), saved_bytes);
    }
}

#[test]
fn g050_exact_height_rejects_slack_and_content_without_history() {
    let target = PageLength(8823);
    let mut editor = open();
    for (height, common_height, long) in [(3500, 9700, false), (16000, 32000, true)] {
        let bytes = fixture::fixture_with_common_height(height, common_height, false);
        let mut version = editor.open_document(&bytes).unwrap();
        let table = editor.tables(version, fixture::BODY).unwrap()[0];
        let cell = CellParagraph { table, row: if long { 0 } else { 1 }, column: 0, paragraph: 0 };
        if long {
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: cell, bytes: 0..0 },
                replacement: &"가나다라마바사 ".repeat(47),
            }).unwrap().version;
            let source = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
            version = editor.open_document(&source).unwrap();
        }
        let selection = Selection { version, page: 0, cell, format: DocumentFormat::Hwpx };
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let before = editor.page_layout(version, 0..1).unwrap();
        assert!(sizes(&editor, selection).is_ok());
        assert_eq!(editor.set_exact_table_row_height(version, cell, target), Err(DocumentError::TableRowWouldChangeLayout));
        assert_eq!(editor.encode_document(version, DocumentFormat::Hwpx).unwrap(), original);
        assert_eq!(editor.page_layout(version, 0..1).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert!(matches!(RowHeightReview::prepare(&editor, selection, target),
            Err(AgentEditError::Engine(DocumentError::TableRowWouldChangeLayout))));
    }
}
