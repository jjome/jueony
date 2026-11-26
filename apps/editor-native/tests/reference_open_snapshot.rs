#![cfg(windows)]

use std::{fs, path::Path};

use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange, open,
    reference_index::ReferenceIndex,
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn linked_file_snapshot_does_not_capture_the_open_editor_revision() {
    let scratch = tempfile::tempdir().unwrap();
    let folder_path = scratch.path().join("linked");
    fs::create_dir(&folder_path).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let mut create = |name: &str| {
        let WorkspaceChange::WorkspaceCreated(id) = store
            .apply(WorkspaceCommand::CreateWorkspace { name: name.into() })
            .unwrap() else { panic!("expected a new workspace") };
        id
    };
    let workspace = create("원본 업무");
    let other = create("다른 업무");
    let folder = store.attach_folder(workspace, &folder_path).unwrap();

    let paragraph = Paragraph { section: 0, index: 0 };
    for (filename, format) in [("open.hwp", DocumentFormat::Hwp), ("open.hwpx", DocumentFormat::Hwpx)] {
        let mut tab = open();
        let blank = tab.create_document().unwrap();
        let saved = tab.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: "SAVED-101",
        }).unwrap();
        let bytes = tab.encode_document(saved, format).unwrap();
        let path = folder_path.join(filename);
        fs::write(&path, &bytes).unwrap();
        let opened = tab.open_file(path.clone()).unwrap();
        let latest = tab.replace_text(ReplaceText {
            version: opened,
            range: TextRange { paragraph, bytes: 0.."SAVED-101".len() },
            replacement: "LIVE-303",
        }).unwrap();
        assert_eq!(tab.paragraph(latest, paragraph).unwrap(), "LIVE-303");

        let relative = FolderRelativePath::parse(Path::new(filename)).unwrap();
        let (selected_bytes, _) = store.read_linked_original_snapshot(workspace, folder, &relative).unwrap();
        assert_eq!(selected_bytes, bytes);
        assert!(store.read_linked_original_snapshot(other, folder, &relative).is_err());

        let mut read_only = open();
        let selected = read_only.open_document(&selected_bytes).unwrap();
        let mut index = ReferenceIndex::new(workspace).unwrap();
        let source = index.attach(workspace, filename.into(), &read_only, selected).unwrap();
        assert_eq!(index.find(workspace, &[source], "SAVED-101").unwrap().citations.len(), 1);
        assert!(index.find(workspace, &[source], "LIVE-303").unwrap().citations.is_empty());
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn open_tab_capture_uses_the_lookup_scope_and_leaves_the_editor_untouched() {
    use jueony_editor_native::{
        model_runtime::ModelSelection, reference_open_snapshot::OpenReferenceSnapshot,
    };

    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    fs::create_dir(&linked).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = store
        .apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap()
    else { panic!("expected a workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();

    for (name, format) in [("live.hwp", DocumentFormat::Hwp), ("live.hwpx", DocumentFormat::Hwpx)] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let saved = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: "SAVED-101",
        }).unwrap();
        let bytes = editor.encode_document(saved, format).unwrap();
        let path = linked.join(name);
        fs::write(&path, &bytes).unwrap();
        let relative = FolderRelativePath::parse(Path::new(name)).unwrap();
        let opened = editor.open_file(path.clone()).unwrap();
        let live = editor.replace_text(ReplaceText {
            version: opened,
            range: TextRange { paragraph, bytes: 0..9 },
            replacement: "LIVE-303",
        }).unwrap();
        let lookup = |store: &mut WorkspaceStore, revision| {
            OpenReferenceSnapshot::capture(store, workspace, revision, folder, &relative, 1, &editor, live, &path)
        };
        let old = store.state().revision();
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "새 채팅".into() }).unwrap();
        assert!(lookup(&mut store, old).is_err());
        let revision = store.state().revision();
        let snapshot = lookup(&mut store, revision).unwrap().unwrap();
        assert!(snapshot.find("SAVED-101").unwrap().citations.is_empty());
        let citation = snapshot.find("LIVE-303").unwrap().citations.remove(0);
        let approve = || snapshot.review(&model, &citation).unwrap().approve();
        let output = snapshot.consume_approval(approve(), &mut store, 1, &editor, live, &model).unwrap();
        assert_eq!(output.entries()[0].excerpt, "LIVE-303");
        assert!(snapshot.consume_approval(approve(), &mut store, 2, &editor, live, &model).is_err());
        let parked = path.with_extension("parked");
        fs::rename(&path, &parked).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(lookup(&mut store, revision).is_err());
        assert!(snapshot.consume_approval(approve(), &mut store, 1, &editor, live, &model).is_err());
        assert_eq!(editor.paragraph(live, paragraph).unwrap(), "LIVE-303");
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
