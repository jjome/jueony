use super::*;
use crate::workspaces::{WorkspaceChange, WorkspaceCommand};

const DOCUMENT: &[u8] = include_bytes!("../../../fixtures/rag-evaluation/workspace-service/service-budget-2026-v2.hwpx");
const EVIDENCE: &str = "48,000,000";

struct Fixture {
    _directory: tempfile::TempDir,
    profile: PathBuf,
    source: PathBuf,
    store: WorkspaceStore,
    workspace: WorkspaceId,
    thread: ThreadId,
    model: ModelSelection,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let profile = directory.path().join("profile");
        std::fs::create_dir(&profile).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "업무" }).unwrap()
        else {
            panic!("workspace was not created");
        };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        let source = directory.path().join("예산.hwpx");
        std::fs::write(&source, DOCUMENT).unwrap();
        let model = ModelSelection::gemini("gemini-consent-test".into()).unwrap();
        Self { _directory: directory, profile, source, store, workspace, thread, model }
    }

    fn attach(&mut self) -> (TemporaryReferences, TemporaryReferenceId, Citation) {
        let mut references = TemporaryReferences::new(&mut self.store).unwrap();
        let id = references.attach(&mut self.store, &self.source).unwrap();
        let citation = references.find(&mut self.store, &[id], EVIDENCE).unwrap().citations.remove(0);
        (references, id, citation)
    }
}

#[test]
fn temporary_references_reject_another_active_chat_and_foreign_session_ids() {
    let mut fixture = Fixture::new();
    let (mut references, id, citation) = fixture.attach();
    assert_eq!(references.attachments(&mut fixture.store).unwrap(), vec![(id, fixture.source.as_path())]);
    let review = references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(&citation)).unwrap();
    assert_eq!(review.review().entries().next().unwrap().excerpt, EVIDENCE);
    let approval = review.approve();

    let mut other_profile = Fixture::new();
    assert_eq!(other_profile.workspace, fixture.workspace);
    assert_eq!(other_profile.thread, fixture.thread);
    assert!(matches!(references.load_citation(&mut other_profile.store, &citation), Err(TemporaryReferenceError::WrongChat)));

    let mut external_store = WorkspaceStore::open(&fixture.profile).unwrap();
    external_store.apply(WorkspaceCommand::CreateThread { workspace: fixture.workspace, title: "다른 채팅" }).unwrap();
    assert!(matches!(references.attachments(&mut fixture.store), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.find(&mut fixture.store, &[id], EVIDENCE), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.attach(&mut fixture.store, &fixture.source), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.remove(&mut fixture.store, id), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.load_citation(&mut fixture.store, &citation), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(&citation)), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.consume_approval(&mut fixture.store, &fixture.model, approval), Err(TemporaryReferenceError::WrongChat)));

    let (foreign, _, _) = fixture.attach();
    assert!(matches!(foreign.find(&mut fixture.store, &[id], EVIDENCE),
        Err(TemporaryReferenceError::Index(ReferenceError::UnknownReference))));
    external_store.apply(WorkspaceCommand::SwitchThread { workspace: fixture.workspace, thread: fixture.thread }).unwrap();
    assert_eq!(references.load_citation(&mut fixture.store, &citation).unwrap(), DOCUMENT);
    let approved = references.capture_review(&mut fixture.store, &fixture.model, &[citation]).unwrap().approve();
    let data = references.consume_approval(&mut fixture.store, &fixture.model, approved).unwrap();
    assert_eq!(data.entries()[0].excerpt, EVIDENCE);
}

#[test]
fn temporary_references_detect_source_changes_at_every_boundary() {
    let mut fixture = Fixture::new();
    let (references, id, citation) = fixture.attach();
    let approval = references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(&citation)).unwrap().approve();
    std::fs::write(&fixture.source, b"replaced").unwrap();

    assert!(matches!(references.find(&mut fixture.store, &[id], EVIDENCE), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(references.load_citation(&mut fixture.store, &citation), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(references.capture_review(&mut fixture.store, &fixture.model, &[citation]), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(references.consume_approval(&mut fixture.store, &fixture.model, approval), Err(TemporaryReferenceError::SourceChanged)));
    assert_eq!(std::fs::read(&fixture.source).unwrap(), b"replaced");
}

#[test]
fn temporary_references_invalidate_on_attachment_removal_or_chat_close() {
    let mut fixture = Fixture::new();
    let (mut references, id, citation) = fixture.attach();
    let approval = references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(&citation)).unwrap().approve();
    references.remove(&mut fixture.store, id).unwrap();
    assert!(references.attachments(&mut fixture.store).unwrap().is_empty());
    assert!(matches!(references.load_citation(&mut fixture.store, &citation),
        Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
    assert!(matches!(references.consume_approval(&mut fixture.store, &fixture.model, approval),
        Err(TemporaryReferenceError::Transfer(ReferenceTransferError::StaleCitation))));

    let id = references.attach(&mut fixture.store, &fixture.source).unwrap();
    let citation = references.find(&mut fixture.store, &[id], EVIDENCE).unwrap().citations.remove(0);
    let approval = references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(&citation)).unwrap().approve();
    references.close();
    assert!(matches!(references.load_citation(&mut fixture.store, &citation), Err(TemporaryReferenceError::Closed)));
    assert!(matches!(references.consume_approval(&mut fixture.store, &fixture.model, approval), Err(TemporaryReferenceError::Closed)));
    assert_eq!(std::fs::read(&fixture.source).unwrap(), DOCUMENT);
}

#[test]
#[ignore = "requires a trusted local pdftotext path in JUEONY_PDFTOTEXT"]
fn scoped_pdf_citations_survive_mixed_lookup_but_not_file_or_scope_changes() {
    use crate::pdf_reference::{PopplerPdfExtractor, tests::document};

    let executable = std::env::var_os("JUEONY_PDFTOTEXT").expect("set JUEONY_PDFTOTEXT");
    let extractor = PopplerPdfExtractor::new(Path::new(&executable)).unwrap();
    let mut fixture = Fixture::new();
    let (mut references, hwp, _) = fixture.attach();
    let path = fixture._directory.path().join("budget.pdf");
    let original = document("Other budget", "Budget 48,000,000");
    std::fs::write(&path, &original).unwrap();
    let pdf = references.attach_pdf(&mut fixture.store, &path, &extractor).unwrap();
    assert_eq!(references.mixed_attachments(&mut fixture.store).unwrap().len(), 2);
    let selected = [hwp.into(), pdf, pdf];
    let results = references.find_mixed(&mut fixture.store, &selected, EVIDENCE).unwrap();
    assert!(!results.has_more);
    assert!(results.citations.iter().any(|hit| hit.native().is_some()));
    let pdf_hits: Vec<_> = results.citations.iter().filter(|hit| hit.reference() == pdf).collect();
    assert_eq!(pdf_hits.len(), 1);
    let hit = pdf_hits[0];
    assert_eq!(hit.pdf().unwrap().page(), 3);
    assert_eq!(references.read_mixed(&mut fixture.store, hit).unwrap(), EVIDENCE);
    assert_eq!(references.load_mixed_source(&mut fixture.store, hit).unwrap(), original);

    let WorkspaceChange::WorkspaceCreated(other) =
        fixture.store.apply(WorkspaceCommand::CreateWorkspace { name: "별개 업무" }).unwrap()
    else { panic!("workspace was not created") };
    assert_ne!(other, fixture.workspace);
    assert!(matches!(references.read_mixed(&mut fixture.store, hit), Err(TemporaryReferenceError::WrongChat)));
    assert!(matches!(references.load_mixed_source(&mut fixture.store, hit), Err(TemporaryReferenceError::WrongChat)));
    let foreign = TemporaryReferences::new(&mut fixture.store).unwrap();
    assert!(matches!(foreign.read_mixed(&mut fixture.store, hit), Err(TemporaryReferenceError::Index(ReferenceError::UnknownReference))));

    fixture.store.apply(WorkspaceCommand::SwitchWorkspace { workspace: fixture.workspace }).unwrap();
    fixture.store.apply(WorkspaceCommand::CreateThread { workspace: fixture.workspace, title: "다른 채팅" }).unwrap();
    assert!(matches!(references.find_mixed(&mut fixture.store, &selected, EVIDENCE), Err(TemporaryReferenceError::WrongChat)));
    fixture.store.apply(WorkspaceCommand::SwitchThread { workspace: fixture.workspace, thread: fixture.thread }).unwrap();
    let replacement = document("Other budget", "Budget 51,000,000");
    std::fs::write(&path, &replacement).unwrap();
    assert!(matches!(references.read_mixed(&mut fixture.store, hit), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(references.load_mixed_source(&mut fixture.store, hit), Err(TemporaryReferenceError::SourceChanged)));
    assert!(matches!(references.find_mixed(&mut fixture.store, &selected, EVIDENCE), Err(TemporaryReferenceError::SourceChanged)));
    references.remove_mixed(&mut fixture.store, pdf).unwrap();
    assert!(matches!(references.read_mixed(&mut fixture.store, hit), Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))));
    assert_eq!(std::fs::read(path).unwrap(), replacement);
}
