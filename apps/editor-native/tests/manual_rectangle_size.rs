#![cfg(windows)]

use jueony_editor_native::{
    DocumentError, DocumentFormat, PageLength, RectangleAxis,
    macro_replay::{RectangleResizeProposal, RectangleSizeProposal}, macro_store::MacroStore,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn n038_rectangle_two_axes_record_and_replay_hwp_hwpx() {
    let mut editor = jueony_editor_native::open();
    let seed = editor.open_document(include_bytes!("fixtures/basic-rectangle.hwpx")).unwrap();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let dir = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(dir.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = workspaces.apply(
            WorkspaceCommand::CreateWorkspace { name: "사각형 합성 업무" },
        ).unwrap() else { panic!("workspace creation") };
        let store = MacroStore::open(dir.path()).unwrap();
        store.save(workspace, "한 축", "old", "new").unwrap();
        store.save(workspace, "두 축", "old", "new").unwrap();
        // A definition handle is bound to the definitions file it was read from, so saving
        // "두 축" makes the handle returned for "한 축" stale. Take both from the current list.
        let listed = store.list(workspace).unwrap();
        let reviewed = |name: &str| listed.iter().find(|definition| definition.name() == name).cloned().unwrap();
        let (legacy, both) = (reviewed("한 축"), reviewed("두 축"));
        let source = dir.path().join(format!("source.{extension}"));
        let twin = dir.path().join(format!("twin.{extension}"));
        let bytes = editor.encode_document(seed, format).unwrap();
        std::fs::write(&source, &bytes).unwrap();
        std::fs::write(&twin, &bytes).unwrap();
        let original = editor.open_file(source.clone()).unwrap();
        let original_pages = editor.page_layout(original, 0..2).unwrap();
        let shape = original_pages.pages[0].basic_rectangle.unwrap();
        let selected = editor.rectangle_selection(original, 0, shape.owner).unwrap();
        let before = selected.size();
        let after = (PageLength(before.0.0 + 300), PageLength(before.1.0 + 300));
        let axis = RectangleResizeProposal::preview(&editor, selected, format, RectangleAxis::Width, after.0).unwrap();
        let edited = axis.approve().record(&mut editor, selected, |recipe| store.save_reviewed_recording(&legacy, None, recipe))
            .unwrap().unwrap();
        let unchanged = editor.undo(edited).unwrap();
        let selected = editor.rectangle_selection(unchanged, 0, shape.owner).unwrap();
        let snapshot = editor.encode_document(unchanged, format).unwrap();
        let records = dir.path().join(format!("macro-definitions-{}.recordings.json", workspace.get()));
        let old_bytes = std::fs::read(&records).unwrap();
        let read_json = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).unwrap();
        let prior = read_json(&old_bytes);
        assert_eq!(prior["schema"], 13);
        assert!(RectangleSizeProposal::preview(&editor, selected, format, (after.0, before.1)).is_err());
        let proposal = RectangleSizeProposal::preview(&editor, selected, format, after).unwrap();
        assert_eq!(proposal.review(), (before, after));
        assert_eq!(proposal.approve().record(&mut editor, selected, |_| Err("게시 실패")), Ok(Err("게시 실패")));
        assert_eq!(editor.encode_document(unchanged, format).unwrap(), snapshot);
        assert_eq!(std::fs::read(&records).unwrap(), old_bytes);
        assert_eq!(editor.undo(unchanged), Err(DocumentError::HistoryUnavailable));
        let proposal = RectangleSizeProposal::preview(&editor, selected, format, after).unwrap();
        let recorded = proposal.approve().record(&mut editor, selected, |recipe| store.save_reviewed_recording(&both, None, recipe))
            .unwrap().unwrap();
        assert_eq!(recorded.revision, unchanged.revision + 1);
        let stored = std::fs::read(&records).unwrap();
        let parsed = read_json(&stored);
        assert_eq!(parsed["schema"], 29);
        assert!(parsed["definitions"].as_array().unwrap().contains(&prior["definitions"][0]));

        let version = editor.open_file(twin.clone()).unwrap();
        let target = editor.rectangle_selection(version, 0, shape.owner).unwrap();
        assert!(store.load_recording(workspace, legacy.name()).unwrap().unwrap()
            .preview_recorded_rectangle_resize(&editor, target, format).is_ok());
        let recipe = store.load_recording(workspace, both.name()).unwrap().unwrap();
        let wrong = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        assert!(recipe.preview_recorded_rectangle_size(&editor, target, wrong).is_err());
        let stale = recipe.preview_recorded_rectangle_size(&editor, target, format).unwrap().approve();
        let approval = recipe.preview_recorded_rectangle_size(&editor, target, format).unwrap().approve();
        let updated = approval.apply(&mut editor, target).unwrap();
        assert_eq!(updated.revision, version.revision + 1);
        let now = editor.rectangle_selection(updated, 0, shape.owner).unwrap();
        assert!(stale.apply(&mut editor, now).is_err());
        let output = dir.path().join(format!("reopened.{extension}"));
        editor.save_new_file(updated, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.rectangle_selection(reopened, 0, shape.owner).unwrap().size(), after);
        let reopened_pages = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(reopened_pages.pages[1], original_pages.pages[1]);
        let result = reopened_pages.pages[0].basic_rectangle.unwrap();
        assert_eq!((result.owner, result.bounds.x, result.bounds.y, result.fill, result.stroke),
            (shape.owner, shape.bounds.x, shape.bounds.y, shape.fill, shape.stroke));
        let undo = editor.undo(updated).unwrap();
        assert_eq!(editor.rectangle_selection(undo, 0, shape.owner).unwrap().size(), before);
        assert_eq!(editor.undo(undo), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), bytes);
        assert_eq!(std::fs::read(twin).unwrap(), bytes);
        assert_eq!(std::fs::read(records).unwrap(), stored);
    }
}
