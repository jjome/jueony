use std::fs;

use super::*;
use crate::{
    reference_transfer::ReferenceTransferError,
    temporary_references::{TemporaryReferenceError, WordReference},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

#[path = "../../tests/support/word_fixture.rs"]
mod fixture;
use fixture::{XML, package};
#[test]
fn word_reference_approval_serializes_only_the_exact_selected_paragraph_excerpt() {
    use serde_json::{Value, json};

    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("검토.docx");
    let source = package(XML);
    fs::write(&path, &source).unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    let mut word = WordReference::attach(&mut store, &path).unwrap();
    let phrase = "예산 & 😀";
    let (hits, more) = word.find(&mut store, phrase).unwrap();
    assert!(!more);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[1].paragraph(), 3);
    assert_eq!(hits[1].bytes(), 4..4 + phrase.len());
    assert_eq!(word.read_citation(&mut store, &hits[1]).unwrap(), phrase);
    assert_eq!(word.load_citation(&mut store, &hits[1]).unwrap(), source);
    assert!(word.find(&mut store, "삭제됨").unwrap().0.is_empty());
    assert_eq!(word.find(&mut store, "😀\t뒤\n다음 줄").unwrap().0.len(), 1);
    let other_attachment = WordReference::attach(&mut store, &path).unwrap();
    assert!(other_attachment.read_citation(&mut store, &hits[1]).is_err());

    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    let selected = &hits[1..2];
    assert!(matches!(word.capture_review(&mut store, &model, &[]),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::EmptySelection))));
    let wrong_model = ModelSelection::gemini("gemini-other".into()).unwrap();
    let review = word.capture_review(&mut store, &model, selected).unwrap().approve();
    assert!(matches!(word.consume_approval(&mut store, &wrong_model, review),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::ModelChanged))));
    let review = word.capture_review(&mut store, &model, selected).unwrap();
    assert_eq!(review.entries()[0].excerpt, phrase);
    assert_eq!(review.destination(), model.destination());
    let dto = word.consume_approval(&mut store, &model, review.approve()).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&dto.encode(&model).unwrap()).unwrap(), json!({
        "type": "jueony_reference_data",
        "citations": [{
            "label": "검토.docx", "location": {"kind": "word_paragraph", "paragraph": 3},
            "bytes": {"start": 4, "end": 4 + phrase.len()}, "excerpt": phrase,
        }]
    }));

    let approval = word.capture_review(&mut store, &model, selected).unwrap().approve();
    store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap();
    assert!(matches!(word.find(&mut store, phrase), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(word.consume_approval(&mut store, &model, approval), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchThread { workspace, thread }).unwrap();
    let delayed = word.capture_review(&mut store, &model, selected).unwrap().approve();
    let mut peer = WorkspaceStore::open(scratch.path()).unwrap();
    peer.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(word.load_citation(&mut store, &hits[1]), Err(TemporaryReferenceError::WrongChat)));
    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    assert!(matches!(word.consume_approval(&mut store, &model, delayed), Err(TemporaryReferenceError::WrongChat)));
    let fresh = word.capture_review(&mut store, &model, selected).unwrap().approve();
    assert!(word.consume_approval(&mut store, &model, fresh).is_ok());
    assert_eq!(fs::read(&path).unwrap(), source);
    let approval = word.capture_review(&mut store, &model, selected).unwrap().approve();
    let replacement = package(&XML.replace("미선택", "바뀜"));
    fs::write(&path, &replacement).unwrap();
    assert!(matches!(word.load_citation(&mut store, &hits[1]), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(word.consume_approval(&mut store, &model, approval), Err(TemporaryReferenceError::SourceChanged)));
    word.close();
    assert!(matches!(word.find(&mut store, phrase), Err(TemporaryReferenceError::Closed)));
    assert_eq!(fs::read(&path).unwrap(), replacement);
}

#[test]
fn word_reference_rejects_non_word_xml_and_doctype() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("잘못된.docx");
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    for xml in ["<document><body /></document>".to_owned(),
        XML.replace("<w:document", "<!DOCTYPE w:document><w:document")] {
        fs::write(&path, package(&xml)).unwrap();
        assert!(matches!(WordReference::attach(&mut store, &path),
            Err(TemporaryReferenceError::InvalidWordDocument)));
    }
}
