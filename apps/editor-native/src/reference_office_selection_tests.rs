use super::*;
use jueony_editor_native::{model_runtime::ModelSelection, workspaces::{WorkspaceChange, WorkspaceCommand}};

#[path = "../tests/support/word_fixture.rs"]
mod word_fixture;

#[test]
fn office_batch_rejects_duplicate_sources_and_duplicate_approved_citations() {
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    std::fs::write(linked.join("sample.docx"), word_fixture::package(word_fixture::XML)).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "중복 검증" }).unwrap()
    else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();
    let revision = store.state().revision();
    let path = FolderRelativePath::parse(Path::new("sample.docx")).unwrap();
    assert!(matches!(Sources::attach(&mut store, folder, vec![path.clone(), path.clone()], None, revision),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
    let sources = Sources::attach(&mut store, folder, vec![path], None, revision).unwrap();
    let (results, _) = sources.find(&mut store, "예산 & 😀").unwrap();
    let (_, SearchCitation::Office(hit)) = &results[1] else { panic!("office hit") };
    store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(sources.preview(&mut store, hit), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(sources.find(&mut store, "예산"), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    let SelectedReference::Word { reference, citation } = sources.selected(hit.clone()).unwrap() else { panic!("word") };
    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    assert!(matches!(reference.capture_review(&mut store, &model, &[citation.clone(), citation]),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
}
