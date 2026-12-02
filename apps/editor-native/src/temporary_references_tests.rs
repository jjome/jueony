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

/// G009: one reference file dropped or pasted without a linked folder, written in the format
/// its extension names. Text files put the line after one or two other lines.
fn g009_file(directory: &Path, name: &str, text: &str) -> PathBuf {
    let path = directory.join(name);
    let bytes = match path.extension().and_then(|ext| ext.to_str()) {
        Some("txt") => format!("\u{feff}다른 줄\r\n\r\n{text}").into_bytes(),
        Some("md") => format!("다른 줄\n{text}").into_bytes(),
        Some(extension) => {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(crate::ReplaceText {
                version: blank,
                range: crate::TextRange { paragraph: crate::Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: text,
            }).unwrap();
            let format = if extension == "hwp" { crate::DocumentFormat::Hwp } else { crate::DocumentFormat::Hwpx };
            editor.encode_document(version, format).unwrap()
        }
        None => panic!("{name} has no extension"),
    };
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn g009_folderless_hwp_hwpx_txt_and_md_attachments_cite_the_exact_excerpt() {
    let mut fixture = Fixture::new();
    let directory = fixture._directory.path().join("드롭");
    std::fs::create_dir(&directory).unwrap();
    let query = "근거 😀 선택";
    let mut references = TemporaryReferences::new(&mut fixture.store).unwrap();
    for (name, paragraph) in [("근거.hwp", 0), ("근거.hwpx", 0), ("근거.txt", 2), ("근거.md", 1)] {
        let path = g009_file(&directory, name, &format!("{query} · 보일러 교체"));
        let id = references.attach(&mut fixture.store, &path).unwrap();
        // Earlier attachments hold the same text but are not selected.
        let found = references.find(&mut fixture.store, &[id], query).unwrap().citations;
        let [citation] = found.as_slice() else { panic!("{name}: {} citations", found.len()) };
        assert_eq!(references.read_citation(&mut fixture.store, citation).unwrap(), (name, query));
        assert_eq!(references.read_original_location(&mut fixture.store, citation).unwrap(), format!("{query} · 보일러 교체"));
        assert_eq!(citation.location(),
            crate::DocumentSourceLocation::Body(crate::Paragraph { section: 0, index: paragraph }), "{name}");
        assert_eq!(citation.bytes(), 0..query.len(), "{name}");
        let review = references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(citation)).unwrap();
        assert_eq!(review.review().entries().next().unwrap().excerpt, query, "{name}");
        // No answer is an empty result, not an error.
        assert!(references.find(&mut fixture.store, &[id], "냉방 예산").unwrap().citations.is_empty(), "{name}");
        assert!(references.find_question(&mut fixture.store, &[id], "수장고 소방 점검 일정").unwrap().citations.is_empty(), "{name}");
    }
    assert!(matches!(references.attach(&mut fixture.store, Path::new("근거.md")), Err(TemporaryReferenceError::InvalidPath)));
    let damaged = directory.join("손상.txt");
    std::fs::write(&damaged, b"\xff\xfe\0").unwrap();
    assert!(matches!(references.attach(&mut fixture.store, &damaged), Err(TemporaryReferenceError::InvalidText)));
}

#[test]
fn g009_folderless_attachment_refuses_a_changed_file_and_its_old_citation() {
    let mut fixture = Fixture::new();
    let directory = fixture._directory.path().join("드롭");
    std::fs::create_dir(&directory).unwrap();
    let mut references = TemporaryReferences::new(&mut fixture.store).unwrap();
    for name in ["변경.hwpx", "변경.md"] {
        let path = g009_file(&directory, name, "승강기 점검 주기 6개월");
        let id = references.attach(&mut fixture.store, &path).unwrap();
        let citation = references.find(&mut fixture.store, &[id], "6개월").unwrap().citations.remove(0);
        let approval = references.capture_review(&mut fixture.store, &fixture.model, std::slice::from_ref(&citation))
            .unwrap().approve();
        g009_file(&directory, name, "승강기 점검 주기 3개월");
        assert!(matches!(references.find(&mut fixture.store, &[id], "6개월"), Err(TemporaryReferenceError::SourceChanged)), "{name}");
        assert!(matches!(references.read_citation(&mut fixture.store, &citation), Err(TemporaryReferenceError::SourceChanged)), "{name}");
        assert!(matches!(references.read_original_location(&mut fixture.store, &citation), Err(TemporaryReferenceError::SourceChanged)), "{name}");
        assert!(matches!(references.consume_approval(&mut fixture.store, &fixture.model, approval),
            Err(TemporaryReferenceError::SourceChanged)), "{name}");

        // Attaching the file again reads its current text; the old citation stays refused.
        let again = references.attach(&mut fixture.store, &path).unwrap();
        assert!(references.find(&mut fixture.store, &[again], "6개월").unwrap().citations.is_empty(), "{name}");
        assert_eq!(references.find(&mut fixture.store, &[again], "3개월").unwrap().citations.len(), 1, "{name}");
        references.remove(&mut fixture.store, id).unwrap();
        assert!(matches!(references.read_citation(&mut fixture.store, &citation),
            Err(TemporaryReferenceError::Index(ReferenceError::StaleCitation))), "{name}");
    }
}

#[test]
fn g009_folderless_hwp_and_hwpx_cite_the_table_cell_of_a_whole_number() {
    use crate::{CellParagraph, CellTextRange, DocumentFormat, DocumentSourceLocation, Paragraph, ReplaceCellText,
        ReplaceText, TextPosition, TextRange};

    let mut fixture = Fixture::new();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let body_text = "설비 단가 요약";
    let mut version = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: body_text,
    }).unwrap();
    version = editor.insert_table(version, TextPosition { paragraph: body, byte: body_text.len() }, 2, 2).unwrap();
    let table = editor.tables(version, Paragraph { section: 0, index: 1 }).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let total = "합계 12,480원";
    // A longer number and a decimal that only contain the queried digits are not the value.
    for (paragraph, replacement) in [
        (cell(0, 0), "품목"), (cell(0, 1), "단가 112,480원"), (cell(1, 0), "예비 12,480.5원"), (cell(1, 1), total),
    ] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let number = "12,480";
    let start = total.find(number).unwrap();
    let mut references = TemporaryReferences::new(&mut fixture.store).unwrap();
    for (name, format) in [("표.hwp", DocumentFormat::Hwp), ("표.hwpx", DocumentFormat::Hwpx)] {
        let path = fixture._directory.path().join(name);
        std::fs::write(&path, editor.encode_document(version, format).unwrap()).unwrap();
        let id = references.attach(&mut fixture.store, &path).unwrap();
        let found = references.find(&mut fixture.store, &[id], number).unwrap().citations;
        let [citation] = found.as_slice() else { panic!("{name}: {} citations", found.len()) };
        assert_eq!(citation.location(), DocumentSourceLocation::Cell(cell(1, 1)), "{name}");
        assert_eq!(citation.bytes(), start..start + number.len(), "{name}");
        assert_eq!(references.read_citation(&mut fixture.store, citation).unwrap(), (name, number));
        assert_eq!(references.read_original_location(&mut fixture.store, citation).unwrap(), total, "{name}");
    }
}

#[test]
fn g009_folderless_question_leaves_out_a_superseded_attachment_unless_asked() {
    let mut fixture = Fixture::new();
    let mut references = TemporaryReferences::new(&mut fixture.store).unwrap();
    let files = [
        ("현행.md", "발행일: 2026-11-01 | 버전: 2", "본관 승강기 교체 공사 완료 예정일은 2026-12-08이다."),
        ("구본.txt", "발행일: 2026-11-01 | 버전: 1 | 상태: 구본", "본관 승강기 교체 공사 완료 예정일은 2026-12-01이다."),
    ];
    let mut ids = Vec::new();
    for (name, metadata, body) in files {
        let path = fixture._directory.path().join(name);
        std::fs::write(&path, format!("{metadata}\n{body}")).unwrap();
        ids.push(references.attach(&mut fixture.store, &path).unwrap());
    }
    let current = references.find_question(&mut fixture.store, &ids, "본관 승강기 교체 공사 완료 예정일").unwrap().citations;
    assert!(!current.is_empty());
    for hit in &current {
        assert_eq!(references.read_citation(&mut fixture.store, hit).unwrap(), (files[0].0, files[0].2));
    }
    let old = references.find_question(&mut fixture.store, &ids, "본관 승강기 교체 공사 이전 완료 예정일").unwrap().citations;
    assert_eq!(references.read_citation(&mut fixture.store, &old[0]).unwrap(), (files[1].0, files[1].2));
    assert!(references.find_question(&mut fixture.store, &ids, "수장고 소방 공사 최신 완료 예정일").unwrap().citations.is_empty());
}
