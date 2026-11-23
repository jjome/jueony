use std::{fs, io::{Cursor, Write}};

use super::*;
use crate::{
    temporary_references::{TemporaryReferenceError, WordReference},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};

fn package(xml: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("[Content_Types].xml", options).unwrap();
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).unwrap();
    zip.start_file("_rels/.rels", options).unwrap();
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).unwrap();
    zip.start_file("word/document.xml", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>미선택 예산 &amp; 😀</w:t></w:r></w:p>
    <w:p />
    <w:tbl><w:tr><w:tc><w:p>
      <w:r><w:t xml:space="preserve">앞 </w:t></w:r><w:r><w:t xml:space="preserve">예산 &amp; </w:t></w:r>
      <w:r><w:t>😀</w:t><w:tab/><w:t>뒤</w:t><w:br/><w:t>다음 줄</w:t></w:r>
      <w:del><w:r><w:delText>삭제됨</w:delText></w:r></w:del>
    </w:p></w:tc></w:tr></w:tbl>
  </w:body>
</w:document>"#;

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
    store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(word.load_citation(&mut store, &hits[1]), Err(TemporaryReferenceError::WrongChat)));
    store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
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
