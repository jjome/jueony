use super::*;
use crate::{
    pdf_reference::{PopplerPdfExtractor, tests::document},
    reference_transfer::ReferenceTransferError,
    temporary_references::{TemporaryReferenceError, TemporaryReferences},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use std::{fs, path::Path};

#[test]
#[ignore = "requires a trusted local pdftotext path in JUEONY_PDFTOTEXT"]
fn pdf_only_explicitly_approved_text_crosses_the_sender_contract() {
    use serde_json::{Value, json};

    let executable = std::env::var_os("JUEONY_PDFTOTEXT").expect("set JUEONY_PDFTOTEXT");
    let extractor = PopplerPdfExtractor::new(Path::new(&executable)).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "검토 업무" }).unwrap()
    else { panic!("expected workspace") };
    let mut references = TemporaryReferences::new(&mut store).unwrap();
    let path = scratch.path().join("budget.pdf");
    let other_path = scratch.path().join("excluded.pdf");
    let original = document("UNSELECTED 48,000,000", "Budget 48,000,000 OMIT-TAIL");
    fs::write(&path, &original).unwrap();
    fs::write(&other_path, document("OTHER-FILE 48,000,000", "")).unwrap();
    let source = references.attach_pdf(&mut store, &path, &extractor).unwrap();
    let other = references.attach_pdf(&mut store, &other_path, &extractor).unwrap();
    let all = references.find_mixed(&mut store, &[source, other], "48,000,000").unwrap();
    assert_eq!(all.citations.len(), 3);
    let selected = &all.citations[1..2];
    assert_eq!(selected[0].pdf().unwrap().page(), 3);

    let model = ModelSelection::gemini("gemini-synthetic".into()).unwrap();
    let changed_model = ModelSelection::gemini("gemini-changed".into()).unwrap();
    assert!(matches!(references.capture_pdf_review(&mut store, &model, &[]),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::EmptySelection))));
    assert!(matches!(references.capture_pdf_review(&mut store, &model, &[selected[0].clone(), selected[0].clone()]),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::DuplicateCitation))));
    let review = references.capture_pdf_review(&mut store, &model, selected).unwrap();
    assert_eq!(review.model(), &model);
    assert_eq!(review.destination(), model.destination());
    assert_eq!(review.entries().len(), 1);
    assert_eq!(review.entries()[0].excerpt, "48,000,000");
    let data = references.consume_pdf_approval(&mut store, &model, review.approve()).unwrap();
    let text = data.encode(&model).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!({
        "type": "jueony_reference_data",
        "citations": [{
            "label": "budget.pdf", "location": {"kind": "pdf_page", "page": 3},
            "bytes": {"start": 7, "end": 17}, "excerpt": "48,000,000",
        }]
    }));

    let approval = references.capture_pdf_review(&mut store, &model, selected).unwrap().approve();
    assert!(matches!(references.consume_pdf_approval(&mut store, &changed_model, approval),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::ModelChanged))));
    let approval = references.capture_pdf_review(&mut store, &model, selected).unwrap().approve();
    let delayed = references.capture_pdf_review(&mut store, &model, selected).unwrap().approve();
    let mut peer = WorkspaceStore::open(scratch.path()).unwrap();
    peer.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
    assert!(matches!(references.capture_pdf_review(&mut store, &model, selected), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.consume_pdf_approval(&mut store, &model, approval), Err(TemporaryReferenceError::WrongChat)));
    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
    assert!(matches!(references.consume_pdf_approval(&mut store, &model, delayed), Err(TemporaryReferenceError::WrongChat)));
    let fresh = references.capture_pdf_review(&mut store, &model, selected).unwrap().approve();
    assert!(references.consume_pdf_approval(&mut store, &model, fresh).is_ok());
    assert_eq!(fs::read(&path).unwrap(), original);

    let approval = references.capture_pdf_review(&mut store, &model, selected).unwrap().approve();
    let replacement = document("UNSELECTED 48,000,000", "Budget 48,000,000 NEW-TAIL");
    fs::write(&path, &replacement).unwrap();
    assert!(matches!(references.consume_pdf_approval(&mut store, &model, approval), Err(TemporaryReferenceError::SourceChanged)));
    assert_eq!(fs::read(path).unwrap(), replacement);
}
