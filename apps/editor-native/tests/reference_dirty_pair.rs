#![cfg(windows)]

use std::{fs, path::Path};

use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange, model_runtime::ModelSelection, open,
    reference_open_snapshot::{OpenReferencePair, OpenReferenceSnapshot},
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[test]
fn approval_of_one_dirty_reference_requires_both_file_and_editor_proofs() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("linked");
    fs::create_dir(&root).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 두 자료" }).unwrap()
    else { panic!("expected a workspace") };
    let folder = store.attach_folder(workspace, &root).unwrap();
    let revision = store.state().revision();
    let paragraph = Paragraph { section: 0, index: 0 };
    let seed = |name: &str, format, text, store: &mut WorkspaceStore, tab| {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let original = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "SAVED",
        }).unwrap();
        let bytes = editor.encode_document(original, format).unwrap();
        let path = root.join(name);
        fs::write(&path, &bytes).unwrap();
        let opened = editor.open_file(path.clone()).unwrap();
        let version = editor.replace_text(ReplaceText {
            version: opened, range: TextRange { paragraph, bytes: 0..5 }, replacement: text,
        }).unwrap();
        let relative = FolderRelativePath::parse(Path::new(name)).unwrap();
        let snapshot = OpenReferenceSnapshot::capture(
            store, workspace, revision, folder, &relative, tab, &editor, version, &path,
        ).unwrap().unwrap();
        (editor, version, snapshot, bytes)
    };
    let (active, active_version, left, active_bytes) =
        seed("active.hwp", DocumentFormat::Hwp, "ACTIVE SAME", &mut store, 1);
    let (mut parked, parked_version, right, parked_bytes) =
        seed("parked.hwpx", DocumentFormat::Hwpx, "PARKED SAME", &mut store, 2);
    let pair = OpenReferencePair::new(left, right, false).unwrap();
    let [(false, parked_snapshot), (true, active_snapshot)] = pair.ordered_sources()
    else { panic!("expected original selection order") };
    let parked_hit = parked_snapshot.find("SAME").unwrap().citations.remove(0);
    let active_hit = active_snapshot.find("SAME").unwrap().citations.remove(0);
    assert_eq!(active_hit.bytes(), parked_hit.bytes());
    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    let approve = || pair.review(&model, &parked_hit).unwrap().approve();
    let active_view = (1, &active, active_version);
    let parked_view = (2, &parked, parked_version);
    assert!(pair.consume_approval(&active_hit, approve(), &mut store, active_view, parked_view, &model).is_err());
    let approved = pair.consume_approval(&parked_hit, approve(), &mut store, active_view, parked_view, &model).unwrap();
    let [entry] = approved.entries() else { panic!("expected one approved citation") };
    assert_eq!((entry.label, entry.excerpt), ("parked.hwpx", "SAME"));

    let path = root.join("parked.hwpx");
    fs::rename(&path, root.join("original.hwpx")).unwrap();
    fs::write(&path, &parked_bytes).unwrap();
    let approval = pair.review(&model, &active_hit).unwrap().approve();
    assert!(pair.consume_approval(&active_hit, approval, &mut store, active_view, parked_view, &model).is_err());
    fs::remove_file(&path).unwrap();
    fs::rename(root.join("original.hwpx"), &path).unwrap();
    let updated = parked.replace_text(ReplaceText {
        version: parked_version, range: TextRange { paragraph, bytes: 0..6 }, replacement: "CHANGE",
    }).unwrap();
    let approval = pair.review(&model, &active_hit).unwrap().approve();
    assert!(pair.consume_approval(&active_hit, approval, &mut store, active_view, (2, &parked, updated), &model).is_err());
    assert_eq!(fs::read(root.join("active.hwp")).unwrap(), active_bytes);
    assert_eq!(fs::read(path).unwrap(), parked_bytes);
}
