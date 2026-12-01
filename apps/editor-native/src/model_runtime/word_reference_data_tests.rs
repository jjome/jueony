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

#[test]
fn g126_word_reference_cites_a_table_cell_paragraph_and_refuses_a_changed_file() {
    use serde_json::{Value, json};

    const BUDGET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r><w:t>2026 시설 예산</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>항목</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>합계 12,480원</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:del><w:r><w:delText>삭제된 13,000원</w:delText></w:r></w:del></w:p>
</w:body></w:document>"#;

    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("예산.docx");
    let source = package(BUDGET);
    fs::write(&path, &source).unwrap();
    // Paragraphs are numbered in document order, table cell paragraphs included.
    let paragraphs = crate::temporary_references::extract_docx_paragraphs(&source).unwrap();
    assert_eq!(paragraphs[..3], ["2026 시설 예산", "항목", "합계 12,480원"]);

    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
    let word = WordReference::attach(&mut store, &path).unwrap();
    let number = "12,480";
    let start = "합계 ".len();
    let (hits, more) = word.find(&mut store, number).unwrap();
    assert!(!more);
    let [hit] = hits.as_slice() else { panic!("{} hits", hits.len()) };
    assert_eq!((hit.paragraph(), hit.bytes()), (3, start..start + number.len()));
    assert_eq!(word.read_citation(&mut store, hit).unwrap(), number);
    // No answer: deleted text and absent values give no citation.
    assert!(word.find(&mut store, "13,000").unwrap().0.is_empty());
    assert!(word.find(&mut store, "99,999").unwrap().0.is_empty());

    let model = ModelSelection::gemini("gemini-g126".into()).unwrap();
    let approved = word.capture_review(&mut store, &model, std::slice::from_ref(hit)).unwrap().approve();
    let payload = word.consume_approval(&mut store, &model, approved).unwrap().encode(&model).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&payload).unwrap(), json!({
        "type": "jueony_reference_data", "citations": [{
            "label": "예산.docx", "location": {"kind": "word_paragraph", "paragraph": 3},
            "bytes": {"start": start, "end": start + number.len()}, "excerpt": number,
        }]
    }));

    let stale = word.capture_review(&mut store, &model, std::slice::from_ref(hit)).unwrap().approve();
    fs::write(&path, package(&BUDGET.replace("12,480", "12,490"))).unwrap();
    assert!(matches!(word.find(&mut store, number), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(word.read_citation(&mut store, hit), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(word.consume_approval(&mut store, &model, stale), Err(TemporaryReferenceError::SourceChanged)));
}
