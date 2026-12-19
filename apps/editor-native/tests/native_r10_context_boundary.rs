#![cfg(all(windows, not(feature = "native-isolated-desktop-tests")))]
#![allow(dead_code, unused_imports)]

#[path = "../src/agent_review.rs"]
mod agent_review;
#[path = "../src/document_tabs.rs"]
mod document_tabs;
#[path = "../src/chat_record.rs"]
mod chat_record;
#[path = "../src/model_job.rs"]
mod model_job;
#[path = "../src/model_session.rs"]
mod model_session;
#[path = "../src/profile_directory.rs"]
mod profile_directory;
#[path = "../src/reference_approval.rs"]
mod reference_approval;
#[path = "../src/reference_citation_edit.rs"]
mod reference_citation_edit;
// The staged edits name the document structures they change for the approval window.
#[path = "../src/review_structure.rs"]
mod review_structure;
#[path = "../src/translation.rs"]
mod translation;
#[path = "support/excel_fixture.rs"]
mod workbook_fixture;

// `translation.rs` keeps the last choice in the window's view settings.
mod view_layout {
    pub(crate) fn value(_key: &str) -> Option<String> {
        None
    }

    pub(crate) fn set_value(_key: &str, _value: &str) {}
}

// These imports also carry Win32-only table fill reviews. R10 has no way to create them.
mod window {
    pub(crate) mod window_agent_review {
        #[derive(Clone)]
        pub(crate) enum RepeatedRowWorkspace {}
    }

    // Local model outputs carry these window scopes. R10 never starts those jobs.
    pub(crate) enum LocalConnectionScope {}
    pub(crate) enum TranslationTarget {}
    pub(crate) enum LocalSelectionSummaryScope {}
}

/// The approval list rows of a stubbed review. R10 never constructs one.
pub(crate) type StructureUnits = Vec<crate::review_structure::StructureUnit>;

// Unrelated imported app modules refer to the UI page validator. The tested
// WindowAgentReview::apply receives an explicit failure injector instead.
mod preview {
    use jueony_editor_native::{DocumentError, DocumentPage, PageLayout};

    // Imported model variants carry this type, but R10 never constructs an A044 review.
    pub(crate) enum SolidBackgroundAgentReview {}
    impl SolidBackgroundAgentReview {
        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }
    pub(crate) enum HeaderFooterAlignmentReview {}
    impl HeaderFooterAlignmentReview {
        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }
    pub(crate) enum HeaderFooterBoldReview {}
    impl HeaderFooterBoldReview {
        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }
    pub(crate) enum HeaderFooterCreationReview {}
    impl HeaderFooterCreationReview {
        pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
            match *self {}
        }

        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }

    pub(crate) enum HeaderFooterDeletionReview {}
    impl HeaderFooterDeletionReview {
        pub(crate) fn workspace(&self) -> Option<&crate::window::window_agent_review::RepeatedRowWorkspace> {
            match *self {}
        }

        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }

    pub(crate) enum HeaderFooterTextReview {}
    impl HeaderFooterTextReview {
        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }
    pub(crate) enum SectionColumnsReview {}
    impl SectionColumnsReview {
        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }
    pub(crate) mod table_calculation {
        pub(crate) struct StoredSumReview {
            pub(crate) workspace: crate::window::window_agent_review::RepeatedRowWorkspace,
        }
        impl StoredSumReview {
            pub(crate) fn saves_hwp_copy(&self) -> bool { match self.workspace {} }
            pub(crate) fn edit_prompt(&self) -> Option<&str> { match self.workspace {} }
            pub(crate) fn with_model_proposal(self, _expression: String, _format: String) -> Self { match self.workspace {} }
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match self.workspace {} }
        }
    }
    pub(crate) mod formula_fill_agent {
        pub(crate) struct FormulaFillReview {
            pub(crate) workspace: crate::window::window_agent_review::RepeatedRowWorkspace,
        }
        impl FormulaFillReview {
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match self.workspace {} }
        }
    }
    pub(crate) mod month_fill_agent {
        pub(crate) struct MonthFillTarget {
            pub(crate) workspace: crate::window::window_agent_review::RepeatedRowWorkspace,
        }
        impl MonthFillTarget {
            pub(crate) fn is_month_shortcut(&self) -> bool {
                match self.workspace {}
            }

            pub(crate) fn is_copy_fill(&self) -> bool { match self.workspace {} }
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match self.workspace {} }
        }
    }
    pub(crate) mod nested_table_read {
        pub(crate) enum PositionedNestedCaptionReview {}
        impl PositionedNestedCaptionReview {
            pub(crate) fn direction(&self) -> jueony_editor_native::NestedCaptionDirection { match *self {} }
            pub(crate) fn lifecycle(&self) -> Option<(jueony_editor_native::NestedVerticalCaption, bool)> { match *self {} }
            pub(crate) fn lifecycle_prompt(&self) -> Option<&'static str> { match *self {} }
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
        }
        // N006 and G132 nested agent reviews ride the same model jobs. R10 never constructs one.
        pub(crate) enum NestedCellTextReview {}
        impl NestedCellTextReview {
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
        }
        pub(crate) enum NestedSpanReview {}
        impl NestedSpanReview {
            pub(crate) fn splits(&self) -> bool { match *self {} }
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
        }
    }
    pub(crate) mod agent_layout_audit {
        pub(crate) enum LayoutAuditTarget {}
        impl LayoutAuditTarget {
            pub(crate) fn includes_selected_body(&self) -> bool { match *self {} }
        }
    }
    pub(crate) enum MasterLineAgentReview {}
    impl MasterLineAgentReview {
        pub(crate) fn is_deletion(&self) -> bool {
            match *self {}
        }

        pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
    }
    pub(crate) mod table_cell_size {
        pub(crate) enum PreparedCellAlignment {}
        pub(crate) enum PreparedCellBold {}
        pub(crate) enum PreparedCellPadding {}
        pub(crate) enum TableRowSplitReview {}
        impl TableRowSplitReview {
            pub(crate) fn structure_units(&self) -> crate::StructureUnits { match *self {} }
        }
        pub(crate) enum PreparedRowHeight {}
        pub(crate) enum PreparedCellWidth {}
        /// The OpenAI title-row prompt reads the real row review. R10 never constructs one.
        pub(crate) struct PreparedSimpleRow {
            pub(crate) review: crate::agent_review::agent_simple_row::SimpleRowReview,
        }
        pub(crate) enum PreparedEmptyRowDelete {}
        pub(crate) enum PreparedEmptyColumnDelete {}
        pub(crate) enum PreparedSimpleColumn {}
    }

    pub(crate) fn validate_page(layout: PageLayout, index: u32) -> Result<DocumentPage, DocumentError> {
        layout.pages.into_iter().find(|page| page.index == index).ok_or(DocumentError::InvalidPageRange)
    }
}

use agent_review::WindowAgentReview;
use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, TextRange, open,
    model_runtime::{
        ApiKey, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ModelReferenceData,
        ModelSelection, NetworkConsent, OpenAiResponses, ProviderPort,
    },
    reference_index::ReferenceIndex,
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceStore},
};
use model_job::{ModelJob, ModelOutput};
use model_session::{ModelSession, PendingDocumentEdit};
use reference_approval::{SelectedWorkspaceCitation, WorkspaceCitationOrigin, review_native};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{cell::Cell, fs, path::Path, sync::{Arc, mpsc}, thread, time::{Duration, Instant}};

const PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };
const DOCUMENT: &str = "PRIVATE_NEIGHBOR APPROVED_SELECTION PRIVATE_TAIL";
const EXCERPT: &str = "APPROVED_REFERENCE";
const REFERENCE: &str = "PRIVATE_REFERENCE_NEIGHBOR\nAPPROVED_REFERENCE\nPRIVATE_REFERENCE_TAIL";
const WORKSPACE: &str = "PRIVATE_WORKSPACE_NAME";
const FILE: &str = "PRIVATE_FILE_NAME.hwpx";

#[test]
fn r10_context_permission_and_review_lifetime() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile");
    let linked = scratch.path().join("linked");
    fs::create_dir(&profile).unwrap();
    fs::create_dir(&linked).unwrap();
    let mut store = WorkspaceStore::open(&profile).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace {
        name: WORKSPACE.into(),
    }).unwrap() else { panic!("workspace") };
    let folder = store.attach_folder(workspace, &linked).unwrap();

    let mut editor = open();
    let reference = fixture(&mut editor, REFERENCE);
    let reference_file = linked.join(FILE);
    let reference_bytes = editor.encode_document(reference, DocumentFormat::Hwpx).unwrap();
    fs::write(&reference_file, &reference_bytes).unwrap();
    let mut index = ReferenceIndex::new(workspace).unwrap();
    let id = index.attach(workspace, FILE.into(), &editor, reference).unwrap();
    let citation = index.find(workspace, &[id], EXCERPT).unwrap().citations.remove(0);
    let relative_path = FolderRelativePath::parse(Path::new(FILE)).unwrap();
    let (_, source_identity) = store.read_linked_original_snapshot(workspace, folder, &relative_path).unwrap();
    let selected = SelectedWorkspaceCitation {
        profile: store.directory().to_owned(), workspace, workspace_revision: store.state().revision(),
        origin: WorkspaceCitationOrigin::Folder(folder, relative_path), source_identity,
        source_sha256: Sha256::digest(&reference_bytes).into(), index, citation,
    };
    let model = ModelSelection::openai("r10-synthetic".into()).unwrap();
    let wrong_model = ModelSelection::openai("r10-incorrect".into()).unwrap();
    let session = ModelSession::default();
    let transport_calls = Cell::new(0);

    // Run the real app reference approval adapter without launching a worker.
    let cancelled = review_native::<std::io::Error>(&mut store, &selected, &model, |_| Ok(None)).unwrap();
    assert!(cancelled.is_none());
    let stale = review_native(&mut store, &selected, &model, |review| {
        fs::write(&reference_file, b"synthetic changed bytes")?;
        Ok::<_, std::io::Error>(Some(review.approve()))
    });
    assert!(stale.is_err());
    fs::write(&reference_file, &reference_bytes).unwrap();
    let approved_reference = review_native::<std::io::Error>(&mut store, &selected, &model, |review| {
        let entries: Vec<_> = review.entries().collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].excerpt, EXCERPT);
        Ok(Some(review.approve()))
    }).unwrap().unwrap();
    assert!(!session.has_request() && !session.has_review());
    println!("reference adapter: decline and stale capture returned no transferable data; approved excerpt only");

    let original_path = scratch.path().join("active-private.hwpx");
    let original = fixture(&mut editor, DOCUMENT);
    let original = editor.encode_document(original, DocumentFormat::Hwpx).unwrap();
    fs::write(&original_path, &original).unwrap();
    let version = editor.open_file(original_path.clone()).unwrap();
    let byte = DOCUMENT.find("APPROVED_SELECTION").unwrap();
    let range = TextRange { paragraph: PARAGRAPH, bytes: byte..byte + "APPROVED_SELECTION".len() };
    let capture = |editor: &Jueony| WindowAgentReview::capture(editor, version, range.clone(), None).unwrap();
    let prompt = format!("Rewrite only this selected span:\n{}", capture(&editor).selected_text());

    // Exact provider payload assembly with a closure that cannot reach the network.
    let foreign_consent = NetworkConsent::from_user_approval(&wrong_model);
    for consent in [None, Some(&foreign_consent)] {
        let request = GenerationRequest { selection: &model, prompt: &prompt, consent };
        let reply = OpenAiResponses::new().generate_body_tools_with(request, &Cancellation::default(), |_| {
            transport_calls.set(transport_calls.get() + 1);
            unreachable!("an unapproved request reached transport")
        });
        assert_eq!(reply, Err(ModelFailure::ConsentRequired));
    }
    assert_eq!(transport_calls.get(), 0);
    println!("provider assembly: absent and foreign consent never called the transport");

    let (observed, observations) = mpsc::channel();
    let approved_worker = ModelJob::spawn_with(
        LocalReferencePort(observed), model.clone(), "Synthetic question".into(),
        NetworkConsent::from_user_approval(&model),
        Arc::new(ApiKey::new("synthetic-placeholder".into()).unwrap()),
        Some(approved_reference),
    ).unwrap();
    assert_eq!(observations.recv_timeout(Duration::from_secs(3)).unwrap(), "Synthetic question");
    assert!(matches!(approved_worker.finish().unwrap(), Err(ModelFailure::InvalidResponse)));
    println!("reference worker: approved reference reached only the injected reference port");

    let launch = session.start(Some(capture(&editor)), None, |_| Err("synthetic launch failure"));
    assert!(launch.is_err());
    assert!(!session.has_request() && !session.has_review());
    println!("launch failure: no pending request or review");

    for (case, response) in [
        ("transport failure", Err(ModelFailure::InvalidResponse)),
        ("decode failure", Ok(b"invalid response".to_vec())),
        ("review declined", Ok(response())),
        ("confirmed application failure", Ok(response())),
    ] {
        let (sent, received) = mpsc::channel();
        let mut id = 0;
        session.start(Some(capture(&editor)), None, |request_id| {
            id = request_id;
            ModelJob::spawn_tool_rewrite_with(model.clone(), prompt.clone(), NetworkConsent::from_user_approval(&model),
                move |request, cancel| OpenAiResponses::new().generate_body_tools_with(request, cancel, |bytes| {
                    sent.send(bytes).unwrap();
                    response
                })).map_err(|_| "worker launch failed")
        }).unwrap();
        let bytes = received.recv_timeout(Duration::from_secs(3)).unwrap();
        let payload: Value = serde_json::from_slice(&bytes).unwrap();
        let wire = String::from_utf8(bytes).unwrap();
        assert!(wire.contains("APPROVED_SELECTION"));
        for private in ["PRIVATE_", "active-private", EXCERPT] {
            assert!(!wire.contains(private), "{case}: unexpected value {private}");
        }
        assert!(payload.get("tools").is_some());
        let deadline = Instant::now() + Duration::from_secs(3);
        let done = loop {
            if let Some(done) = session.finish_current(id) { break done; }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        };
        assert!(!session.has_request() && !session.has_review());
        let mut review = done.edit.unwrap();
        match done.result.unwrap() {
            Err(error) => {
                assert_eq!(case, "transport failure");
                assert_eq!(error, ModelFailure::InvalidResponse);
            }
            Ok(ModelOutput::OpenAiRewrite(bytes)) => {
                let received = review.receive_openai_response(&bytes, &done.cancellation);
                if case == "decode failure" {
                    assert!(received.is_err());
                } else {
                    assert_eq!(received.unwrap().changed, 1);
                    let id = session.stage_review(PendingDocumentEdit::ReplaceBody(review)).unwrap();
                    assert!(session.take_review(id).is_none());
                    if case == "review declined" {
                        session.cancel_review();
                        assert!(session.take_review(id).is_none());
                    } else {
                        session.confirm_review(id).unwrap().unwrap();
                        let PendingDocumentEdit::ReplaceBody(approved) = session.take_review(id).unwrap()
                        else { panic!("body review") };
                        assert!(approved.apply(&mut editor, version, Some(range.clone()), DocumentFormat::Hwpx, 0,
                            |_, _| Err(DocumentError::InvalidPageRange)).is_err());
                        assert!(session.take_review(id).is_none());
                    }
                }
            }
            Ok(_) => panic!("unexpected provider output"),
        }
        assert!(!session.has_request() && !session.has_review(), "{case}");
        assert_eq!(editor.paragraph(version, PARAGRAPH), Ok(DOCUMENT), "{case}");
        assert_eq!(fs::read(&original_path).unwrap(), original, "{case}");
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{case}");
        println!("{case}: pending state cleared; source bytes, body and Undo preserved");
    }
    let mut changed_store = WorkspaceStore::open(&profile).unwrap();
    changed_store.apply(WorkspaceCommand::CreateWorkspace { name: "Synthetic other workspace".into() }).unwrap();
    let wrong_workspace = review_native::<std::io::Error>(&mut store, &selected, &model, |_| {
        unreachable!("the stale workspace reached reference approval")
    });
    assert!(wrong_workspace.is_err());
    assert_eq!(fs::read(reference_file).unwrap(), reference_bytes);
    println!("changed workspace: rejected before reference approval");
}

struct LocalReferencePort(mpsc::Sender<String>);

impl ProviderPort for LocalReferencePort {
    fn generate(
        &self, _: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        panic!("expected the reference-specific provider entry point");
    }

    fn generate_with_references(
        &self, request: GenerationRequest<'_>, _: ModelReferenceData, _: &ApiKey,
        _: &Cancellation, _: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        assert!(request.consent.is_some());
        self.0.send(request.prompt.to_owned()).unwrap();
        Err(ModelFailure::InvalidResponse)
    }
}

fn fixture(editor: &mut Jueony, text: &str) -> DocumentVersion {
    let blank = editor.create_document().unwrap();
    let at = jueony_editor_native::TextPosition { paragraph: PARAGRAPH, byte: 0 };
    editor.paste_body(blank, at, at, text).unwrap().version
}

fn response() -> Vec<u8> {
    serde_json::to_vec(&json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","name":"replace_body_text","call_id":"synthetic",
        "arguments":json!({"slot":0,"replacement":"SYNTHETIC_CHANGE"}).to_string()
    }]})).unwrap()
}

#[test]
fn n030_initial_request_and_followup_respect_the_approved_span() {

    use jueony_editor_native::{CharacterFormat, FontSlant, FontWeight, FormatBodyText, CellParagraph, CellTextRange, PageLength, ReplaceCellText, TextPosition, document_context::{
        ApprovedDocumentContext, ContextError, MAX_PARAGRAPHS, MAX_READ_CHARACTERS,
    }};

    const SHARED: &str = "동일한 문장입니다.";
    const NAME: &str = "SYNTHETIC_UNREAD_NAME";
    const PROTECTED: &str = "PROTECTED_SENTINEL_LOCAL_ONLY";
    let second = Paragraph { section: 1, index: 0 };
    let hidden = Paragraph { section: 1, index: 1 };
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: PARAGRAPH, byte: 0 };
    const UNREAD_EDGE: &str = "PRIVATE_EDGE";
    let approved = format!("{SHARED}{}🧩", "한".repeat(MAX_READ_CHARACTERS - SHARED.chars().count() - 1));
    let split_at = approved.len() + UNREAD_EDGE.len();
    let long = format!("{approved}{UNREAD_EDGE}{SHARED}\n{NAME}");
    let seeded = editor.paste_body(blank, at, at, &long).unwrap().version;
    let split = editor.insert_section_break(seeded, TextPosition { paragraph: PARAGRAPH, byte: split_at }).unwrap();
    let end = editor.paragraph(split.version, second).unwrap().len();
    let tail = TextPosition { paragraph: second, byte: end };
    let seeded = editor.paste_body(split.version, tail, tail, "\n구분").unwrap().version;
    let table = editor.insert_table_with_width(seeded, TextPosition { paragraph: hidden, byte: 0 },
        1, 1, PageLength(12000)).unwrap();
    let cell = CellParagraph { table: table.table, row: 0, column: 0, paragraph: 0 };
    let seeded = editor.replace_cell_text(ReplaceCellText {
        version: table.version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: PROTECTED,
    }).unwrap().version;
    let short = TextRange { paragraph: PARAGRAPH, bytes: "동일".len().."동일한".len() };
    let seeded = editor.set_body_character_format(FormatBodyText {
        version: seeded, range: TextRange { paragraph: PARAGRAPH, bytes: "동".len().."동일한 ".len() },
        format: CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
    }).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(seeded, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let source = scratch.path().join(format!("original.{extension}"));
        fs::write(&source, &bytes).unwrap();
        let version = editor.open_file(source.clone()).unwrap();

        let baseline = editor.encode_document(version, format).unwrap();
        let selected = TextRange { paragraph: PARAGRAPH, bytes: 0..approved.len() };
        let duplicate = TextRange { paragraph: second, bytes: 0..SHARED.len() };
        assert_eq!(&editor.paragraph(version, second).unwrap()[duplicate.bytes.clone()], SHARED);
        assert_eq!(editor.cell_paragraph(version, cell), Ok(PROTECTED));
        let mut context = ApprovedDocumentContext::from_user_approval(&editor, version, vec![selected.clone()]).unwrap();

        let addresses = [context.list(&editor, 0, 0).unwrap().paragraphs, context.list(&editor, 1, 0).unwrap().paragraphs].concat();
        assert!(addresses.iter().any(|&address| editor.paragraph(version, address) == Ok(NAME)));
        let address_input = json!({
            "addresses": addresses,
            "max_read_characters": MAX_READ_CHARACTERS, "max_paragraphs": MAX_PARAGRAPHS,
        });
        let model = ModelSelection::openai("gpt-4.1-mini".into()).unwrap();
        let consent = NetworkConsent::from_user_approval(&model);
        let cancel = Cancellation::default();
        let request = |prompt: &str, verify: &dyn Fn(&Value, &str)| {
            OpenAiResponses::new().generate_body_tools_with(
                GenerationRequest { selection: &model, prompt, consent: Some(&consent) }, &cancel,
                |bytes| {
                    let wire = String::from_utf8(bytes).unwrap();
                    let payload: Value = serde_json::from_str(&wire).unwrap();
                    for secret in [NAME, "PROTECTED_SENTINEL", "LOCAL_ONLY", UNREAD_EDGE] {
                        assert!(!wire.contains(secret), "unexpected context in provider input");
                    }
                    verify(&payload, &wire);
                    Ok(response())
                },
            ).unwrap()
        };
        request(&address_input.to_string(), &|payload, wire| {
            assert!(!wire.contains(SHARED));
            assert_eq!(serde_json::from_str::<Value>(payload["input"].as_str().unwrap()).unwrap(), address_input);
            assert!(address_input["addresses"].as_array().unwrap().contains(&json!(PARAGRAPH)));
            assert!(address_input["addresses"].as_array().unwrap().contains(&json!(second)));
        });
        assert_eq!(context.check_edit(&editor, &selected), Err(ContextError::UnreadRange));
        let read = context.read(&editor, PARAGRAPH, 0, MAX_READ_CHARACTERS).unwrap();
        assert_eq!(read.text, approved);
        assert_eq!(read.characters, 0..4_000);
        assert_eq!(read.next_offset, Some(4_000));
        assert!(read.text.ends_with("한🧩"));
        assert_eq!(context.read(&editor, PARAGRAPH, 0, MAX_READ_CHARACTERS + 1), Err(ContextError::InvalidRange));
        let hangul_start = approved.len() - "한🧩".len();
        let emoji_start = approved.len() - "🧩".len();
        for bytes in [hangul_start..emoji_start, emoji_start..approved.len()] {
            let scalar = TextRange { paragraph: PARAGRAPH, bytes };
            assert_eq!(editor.body_range_has_single_character_shape(version, scalar.clone()), Ok(true));
            assert!(WindowAgentReview::capture(&editor, version, scalar, None).is_ok());
        }
        for bytes in [hangul_start + 1..emoji_start, emoji_start..emoji_start + 1] {
            let split_scalar = TextRange { paragraph: PARAGRAPH, bytes };
            assert_eq!(editor.body_range_has_single_character_shape(version, split_scalar.clone()),
                Err(DocumentError::InvalidRange));
            assert!(matches!(
                WindowAgentReview::capture(&editor, version, split_scalar, None),
                Err(agent_review::AgentToolPortError::Edit(agent_review::AgentEditError::InvalidRange))
            ));
        }
        let insertion = TextRange { paragraph: PARAGRAPH, bytes: approved.len()..approved.len() };
        assert_eq!(context.check_edit(&editor, &insertion), Err(ContextError::UnreadRange));
        assert_eq!(context.read(&editor, PARAGRAPH, 3999, 2), Err(ContextError::BudgetExceeded));

        let mut right_only = ApprovedDocumentContext::from_user_approval(&editor, version, vec![insertion.clone()]).unwrap();
        assert_eq!(right_only.read(&editor, PARAGRAPH, 4000, 1).unwrap().text, "P");
        assert_eq!(right_only.check_edit(&editor, &insertion), Err(ContextError::UnreadRange));
        assert_eq!(right_only.read(&editor, PARAGRAPH, 3999, 1).unwrap().text, "🧩");
        assert_eq!(right_only.check_edit(&editor, &insertion), Ok(()));
        assert_eq!(context.check_edit(&editor, &selected), Ok(()));
        assert_eq!(context.check_edit(&editor, &duplicate), Err(ContextError::OutsideEditScope));

        let prompt = format!("Rewrite only this selected span:\n{approved}");
        request(&prompt, &|payload, wire| {
            assert_eq!(payload["input"], prompt);
            assert_eq!(wire.matches(SHARED).count(), 1);
        });
        assert!(matches!(
            WindowAgentReview::capture(&editor, version, selected, None),
            Err(agent_review::AgentToolPortError::Edit(agent_review::AgentEditError::ProtectedRange))
        ));
        let session = ModelSession::default();
        assert_eq!(editor.encode_document(version, format).unwrap(), baseline);
        // A separate approval grants only the middle scalar, with both neighbors read.

        let outside = TextRange { paragraph: PARAGRAPH, bytes: 0.."동일한".len() };
        let same_in_other_section = TextRange { paragraph: second, bytes: short.bytes.clone() };
        // The read-only menu constructs this context with an empty edit grant.
        let mut read_only = ApprovedDocumentContext::from_user_approval(&editor, version, vec![]).unwrap();
        assert_eq!(read_only.read(&editor, PARAGRAPH, 0, 3).unwrap().text, "동일한");
        assert_eq!(read_only.check_edit(&editor, &short), Err(ContextError::OutsideEditScope));

        let mut short_context = ApprovedDocumentContext::from_user_approval(&editor, version, vec![short.clone()]).unwrap();
        assert_eq!(short_context.read(&editor, PARAGRAPH, 0, 3).unwrap().text, "동일한");
        assert_eq!(short_context.check_edit(&editor, &short), Ok(()));
        assert_eq!(short_context.check_edit(&editor, &outside), Err(ContextError::OutsideEditScope));
        assert_eq!(short_context.check_edit(&editor, &same_in_other_section), Err(ContextError::OutsideEditScope));
        let original_first = editor.paragraph(version, PARAGRAPH).unwrap().to_owned();
        let original_second = editor.paragraph(version, second).unwrap().to_owned();
        let positions = [0, "동일".len(), "동일한 ".len()].map(|byte| TextPosition { paragraph: PARAGRAPH, byte });
        let character_formats = positions.map(|at| editor.body_character_format_at(version, at).unwrap());
        assert_ne!(character_formats[0], character_formats[1]);
        assert_eq!(character_formats[0], character_formats[2]);
        let paragraph_geometry = editor.paragraph_geometry(version, PARAGRAPH).unwrap();
        let paragraph_style = editor.paragraph_style(version, PARAGRAPH).unwrap();
        let mut expected = original_first.clone();
        expected.replace_range(short.bytes.clone(), "이");

        let confirm_short_review = |editor: &Jueony, version: DocumentVersion, target: &TextRange, replacement: &str| {
            let mut review = WindowAgentReview::capture(editor, version, target.clone(), None).unwrap();
            let prompt = format!("Rewrite only this selected span:\n{}", review.selected_text());
            let reply = request(&prompt, &|payload, _| {
                assert_eq!(payload["input"], format!("Rewrite only this selected span:\n{}", editor.paragraph(version, target.paragraph).unwrap().get(target.bytes.clone()).unwrap()));
            });
            let mut reply: Value = serde_json::from_slice(&reply).unwrap();
            reply["output"][0]["arguments"] = json!(json!({"slot":0,"replacement":replacement}).to_string());
            let comparison = review.receive_openai_response(&serde_json::to_vec(&reply).unwrap(), &cancel).unwrap();
            assert_eq!(comparison.changed, 1);
            assert!(comparison.before.contains("구역 1 · 문단 1"));
            assert!(comparison.before.ends_with(editor.paragraph(version, target.paragraph).unwrap().get(target.bytes.clone()).unwrap()));
            let id = session.stage_review(PendingDocumentEdit::ReplaceBody(review)).unwrap();
            assert!(session.take_review(id).is_none());
            session.confirm_review(id).unwrap().unwrap();
            let PendingDocumentEdit::ReplaceBody(approved) = session.take_review(id).unwrap()
            else { panic!("body review") };
            assert!(session.take_review(id).is_none());
            approved
        };
        for denied in [same_in_other_section, outside.clone()] {
            let wrong_target = confirm_short_review(&editor, version, &short, "이");
            assert!(wrong_target.apply(&mut editor, version, Some(denied), format, 0, preview::validate_page).is_err());
            assert_eq!(editor.encode_document(version, format).unwrap(), baseline);
        }

        let mut crossing = ApprovedDocumentContext::from_user_approval(&editor, version, vec![outside.clone()]).unwrap();
        assert_eq!(crossing.check_edit(&editor, &outside), Err(ContextError::UnreadRange));
        crossing.read(&editor, PARAGRAPH, 0, 3).unwrap();
        assert_eq!(crossing.check_edit(&editor, &outside), Ok(()));
        let overlap = agent_review::AgentToolScope::capture(&editor, version, &[short.clone(), short.clone()]).unwrap();
        assert!(matches!(overlap.propose(vec![
            agent_review::AgentReplaceRequest { slot: 0, replacement: "이".into() },
            agent_review::AgentReplaceRequest { slot: 1, replacement: "가나다".into() },
        ]), Err(agent_review::AgentEditError::InvalidRange)));

        assert!(matches!(
            WindowAgentReview::capture(&editor, version, outside.clone(), None),
            Err(agent_review::AgentToolPortError::Edit(agent_review::AgentEditError::ProtectedRange))
        ));
        assert_eq!(editor.encode_document(version, format).unwrap(), baseline);

        let approved_edit = confirm_short_review(&editor, version, &short, "이");
        let (receipt, _) = approved_edit.apply(&mut editor, version, Some(short.clone()), format, 0, preview::validate_page).unwrap();
        assert_eq!(receipt.version.revision, version.revision + 1);
        assert_eq!(editor.paragraph(receipt.version, PARAGRAPH), Ok(expected.as_str()));
        assert_eq!(editor.paragraph(receipt.version, second), Ok(original_second.as_str()));
        let copy = scratch.path().join(format!("reviewed.{extension}"));
        editor.save_new_file(receipt.version, copy.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(copy).unwrap();
        assert_eq!(reopened.paragraph(saved, PARAGRAPH), Ok(expected.as_str()));
        assert_eq!(reopened.paragraph(saved, second), Ok(original_second.as_str()));
        assert_eq!(reopened.cell_paragraph(saved, cell), Ok(PROTECTED));
        assert_eq!(positions.map(|at| reopened.body_character_format_at(saved, at).unwrap()), character_formats);
        assert_eq!(reopened.paragraph_geometry(saved, PARAGRAPH).unwrap(), paragraph_geometry);
        assert_eq!(reopened.paragraph_style(saved, PARAGRAPH).unwrap(), paragraph_style);
        assert_eq!(fs::read(source).unwrap(), bytes);
        let undone = editor.undo(receipt.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        println!("{format:?}: scoped approval, atomic apply, copy readback and one Undo verified");
    }
}

#[test]
fn a003_variable_length_preserves_character_runs_and_paragraph_direction() {
    use jueony_editor_native::{CharacterFormat, FontSlant, FontWeight, FormatBodyText, TextPosition};
    const ORIGINAL: &str = "표앞한🧩뒤꼬";
    let mut seed = open();
    let version = fixture(&mut seed, ORIGINAL);
    let styled = seed.set_body_character_format(FormatBodyText {
        version,
        range: TextRange { paragraph: PARAGRAPH, bytes: "표".len().."표앞한🧩뒤".len() },
        format: CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) },
    }).unwrap();
    let directed = with_rtl_paragraphs(&seed.encode_document(styled, DocumentFormat::Hwpx).unwrap());
    let version = seed.open_document(&directed).unwrap();
    let model = ModelSelection::openai("gpt-4.1-mini".into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let cancel = Cancellation::default();

    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(version, format).unwrap();
        for (prefix, selected, replacement) in [("표앞", "한🧩", "나"), ("표앞", "한🧩", "나🧪라"),
            ("표", "앞한🧩", "나"), ("표", "앞한🧩", "나🧪라한")]
        {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            fs::write(&source, &bytes).unwrap();
            let mut editor = open();
            let base = editor.open_file(source.clone()).unwrap();
            let baseline = editor.encode_document(base, format).unwrap();
            let paragraph_shape = body_rtl_shape(&editor.encode_document(base, DocumentFormat::Hwpx).unwrap());
            let at = |byte| TextPosition { paragraph: PARAGRAPH, byte };
            let regular = editor.body_character_format_at(base, at(0)).unwrap();
            let bold = editor.body_character_format_at(base, at("표".len())).unwrap();
            assert_ne!(regular, bold);
            let range = TextRange { paragraph: PARAGRAPH, bytes: prefix.len()..prefix.len() + selected.len() };
            let mut review = WindowAgentReview::capture(&editor, base, range.clone(), None).unwrap();
            assert_eq!(review.selected_text(), selected);
            let reply = OpenAiResponses::new().generate_body_tools_with(
                GenerationRequest { selection: &model, prompt: review.selected_text(), consent: Some(&consent) },
                &cancel, |wire| {
                    assert_eq!(serde_json::from_slice::<Value>(&wire).unwrap()["input"], selected);
                    let mut output: Value = serde_json::from_slice(&response()).unwrap();
                    output["output"][0]["arguments"] = json!(json!({"slot":0,"replacement":replacement}).to_string());
                    Ok(serde_json::to_vec(&output).unwrap())
                },
            ).unwrap();
            let received = review.receive_openai_response(&reply, &cancel);
            if prefix == "표" {
                assert!(matches!(received, Err(agent_review::AgentToolPortError::Edit(agent_review::AgentEditError::ProtectedRange))));
                assert_eq!(editor.encode_document(base, format).unwrap(), baseline);
                assert_eq!(fs::read(&source).unwrap(), bytes);
                assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));
                println!("{format:?}: blocked length change at the leading shape boundary");
                continue;
            }
            assert_eq!(received.unwrap().changed, 1);
            let session = ModelSession::default();
            let id = session.stage_review(PendingDocumentEdit::ReplaceBody(review)).unwrap();
            assert!(session.take_review(id).is_none());
            session.confirm_review(id).unwrap().unwrap();
            let PendingDocumentEdit::ReplaceBody(approved) = session.take_review(id).unwrap()
                else { panic!("body review") };
            let (receipt, _) = approved.apply(&mut editor, base, Some(range.clone()), format, 0, preview::validate_page).unwrap();
            assert_eq!(receipt.version.revision, base.revision + 1);
            let mut expected = ORIGINAL.to_owned();
            expected.replace_range(range.bytes, replacement);
            let path = scratch.path().join(format!("reviewed.{extension}"));
            editor.save_new_file(receipt.version, path.clone()).unwrap();
            let saved = editor.open_file(path).unwrap();
            assert_eq!(editor.paragraph(saved, PARAGRAPH), Ok(expected.as_str()));
            for (index, (byte, _)) in expected.char_indices().enumerate() {
                let expected_shape = if index == 0 || byte == expected.len() - "꼬".len() { regular } else { bold };
                assert_eq!(editor.body_character_format_at(saved, at(byte)).unwrap(), expected_shape,
                    "{format:?} {selected:?} -> {replacement:?} at byte {byte}");
            }
            assert_eq!(body_rtl_shape(&editor.encode_document(saved, DocumentFormat::Hwpx).unwrap()), paragraph_shape);
            assert_eq!(fs::read(source).unwrap(), bytes);
            let undone = editor.undo(receipt.version).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            println!("{format:?}: {selected} -> {replacement}; RTL, character shape, and one Undo verified");
        }
    }
}

fn with_rtl_paragraphs(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
    let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if entry.name() == "Contents/header.xml" {
            let text = String::from_utf8(data).unwrap();
            assert!(text.contains("<hh:paraPr "));
            assert!(!text.contains("textDir="));
            data = text.replace("<hh:paraPr ", "<hh:paraPr textDir=\"RTL\" ").into_bytes();
        }
        output.start_file(entry.name(), SimpleFileOptions::default().compression_method(entry.compression())).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn body_rtl_shape(bytes: &[u8]) -> (String, String) {
    use std::io::{Cursor, Read};
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let read = |zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str| {
        let mut xml = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
        xml
    };
    let section = read(&mut zip, "Contents/section0.xml");
    let header = read(&mut zip, "Contents/header.xml");
    let section = roxmltree::Document::parse(&section).unwrap();
    let header = roxmltree::Document::parse(&header).unwrap();
    let paragraph = section.descendants().find(|node| node.has_tag_name("p")).unwrap();
    let id = paragraph.attribute("paraPrIDRef").unwrap();
    let shape = header.descendants().find(|node| node.has_tag_name("paraPr") && node.attribute("id") == Some(id)).unwrap();
    assert_eq!(shape.attribute("textDir"), Some("RTL"));
    (paragraph.attribute("styleIDRef").unwrap().to_owned(), header.input_text()[shape.range()].to_owned())
}

#[test]
fn approved_citation_body_edit_rejects_stale_source_before_mutating() {
    use document_tabs::DocumentTabId;
    use reference_citation_edit::{CitationEditProof, CitationEditSource};
    let tab = DocumentTabId::new(1).unwrap();
    let other_tab = DocumentTabId::new(2).unwrap();
    let model = ModelSelection::openai("synthetic-citation-edit".into()).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let ext = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        for case in ["approval-cancel", "replacement", "detach", "tab", "revision", "success", "model-save", "external-after-model-save"] {
            let tmp = tempfile::tempdir().unwrap();
            let profile = tmp.path().join("profile");
            let folder = tmp.path().join("linked");
            fs::create_dir(&profile).unwrap();
            fs::create_dir(&folder).unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let WorkspaceChange::WorkspaceCreated(id) = store.apply(WorkspaceCommand::CreateWorkspace { name: "synthetic" }).unwrap()
                else { panic!("workspace") };
            let folder_id = store.attach_folder(id, &folder).unwrap();
            let name = format!("reference.{ext}");
            let path = folder.join(&name);
            let target = tmp.path().join(format!("target.{ext}"));
            let mut editor = open();
            let reference = fixture(&mut editor, REFERENCE);
            let source_bytes = editor.encode_document(reference, format).unwrap();
            fs::write(&path, &source_bytes).unwrap();
            let mut index = ReferenceIndex::new(id).unwrap();
            let doc = index.attach(id, name.clone(), &editor, reference).unwrap();
            let citation = index.find(id, &[doc], EXCERPT).unwrap().citations.remove(0);
            let relative = FolderRelativePath::parse(Path::new(&name)).unwrap();
            let (_, identity) = store.read_linked_original_snapshot(id, folder_id, &relative).unwrap();
            let source = SelectedWorkspaceCitation {
                profile: store.directory().to_owned(), workspace: id, workspace_revision: store.state().revision(),
                origin: WorkspaceCitationOrigin::Folder(folder_id, relative), source_identity: identity,
                source_sha256: Sha256::digest(&source_bytes).into(), index, citation,
            };
            let seed = fixture(&mut editor, DOCUMENT);
            let expected = editor.encode_document(seed, format).unwrap();
            fs::write(&target, &expected).unwrap();
            let version = editor.open_file(target.clone()).unwrap();
            let start = DOCUMENT.find("APPROVED_SELECTION").unwrap();
            let range = TextRange { paragraph: PARAGRAPH, bytes: start..start + "APPROVED_SELECTION".len() };
            if matches!(case, "model-save" | "external-after-model-save") {
                use agent_review::{AgentToolCall, REPLACE_BODY_TOOL};
                let mut chat = chat_record::ChatModelContext::open(&profile).unwrap().unwrap();
                review_native::<std::io::Error>(&mut store, &source, &model, |review| Ok(Some(review.approve())))
                    .unwrap().unwrap();
                let before = chat.revision();
                chat.confirm(model.clone()).unwrap();
                let after = chat.revision();
                assert!(after > before);
                if case == "external-after-model-save" {
                    store.refresh().unwrap();
                    store.apply(WorkspaceCommand::CreateWorkspace { name: "external" }).unwrap();
                    assert!(CitationEditProof::after_model_confirmation(CitationEditSource::Native(source), tab.get(), before, after).is_err());
                    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
                } else {
                    let proof = CitationEditProof::after_model_confirmation(CitationEditSource::Native(source), tab.get(), before, after).unwrap();
                    let mut review = WindowAgentReview::capture(&editor, version, range.clone(), None).unwrap();
                    review.bind_citation(proof);
                    assert!(!review.matches_citation_tab(Some(other_tab.get())));
                    assert_eq!(review.receive(vec![AgentToolCall { id: "synthetic".into(),
                        name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "확인한 변경".into() }]).unwrap().changed, 1);
                    review.confirm().unwrap();
                    let (receipt, _) = review.apply(&mut editor, version, Some(range), format, 0, preview::validate_page).unwrap();
                    let undone = editor.undo(receipt.version).unwrap();
                    assert_eq!(editor.paragraph(undone, PARAGRAPH), Ok(DOCUMENT));
                }
                assert_eq!(fs::read(&target).unwrap(), expected);
                assert_eq!(fs::read(&path).unwrap(), source_bytes);
                println!("{ext}/{case}: verified");
                continue;
            }
            use agent_review::{AgentToolCall, REPLACE_BODY_TOOL};
            review_native::<std::io::Error>(&mut store, &source, &model, |review| Ok(Some(review.approve())))
                .unwrap().unwrap();
            let revision = store.state().revision();
            let proof = CitationEditProof::after_model_confirmation(CitationEditSource::Native(source), tab.get(), revision, revision).unwrap();
            let mut review = WindowAgentReview::capture(&editor, version, range.clone(), None).unwrap();
            review.bind_citation(proof);
            assert_eq!(review.receive(vec![AgentToolCall { id: "synthetic".into(),
                name: REPLACE_BODY_TOOL.into(), slot: 0, replacement: "확인한 변경".into() }]).unwrap().changed, 1);
            if case != "approval-cancel" {
                review.confirm().unwrap();
                if case == "replacement" {
                    fs::rename(&path, folder.join("parked")).unwrap();
                    fs::write(&path, &source_bytes).unwrap();
                }
                if case == "detach" { store.detach_folder(id, folder_id).unwrap(); }
                let current = if case == "revision" {
                    editor.replace_text(jueony_editor_native::ReplaceText {
                        version, range: TextRange { paragraph: PARAGRAPH, bytes: 0..0 }, replacement: "X",
                    }).unwrap()
                } else { version };
                let result = if review.matches_citation_tab(Some(if case == "tab" { other_tab.get() } else { tab.get() })) { review.apply(&mut editor, current, Some(range), format, 0, preview::validate_page) } else { Err(agent_review::AgentToolPortError::StaleCitation) };
                if case == "success" {
                    let (receipt, _) = result.unwrap();
                    assert_eq!(editor.paragraph(receipt.version, PARAGRAPH).unwrap(), DOCUMENT.replace("APPROVED_SELECTION", "확인한 변경"));
                    let undone = editor.undo(receipt.version).unwrap();
                    assert_eq!(editor.paragraph(undone, PARAGRAPH), Ok(DOCUMENT));
                    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                } else {
                    assert!(result.is_err(), "{ext}/{case}");
                    if case != "revision" {
                        assert_eq!(editor.paragraph(version, PARAGRAPH), Ok(DOCUMENT));
                        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
                    }
                }
            } else {
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            }
            assert_eq!(fs::read(&target).unwrap(), expected);
            assert_eq!(fs::read(&path).unwrap(), source_bytes);
            println!("{ext}/{case}: verified");
        }
    }
}

#[test]
fn approved_excel_citation_edit_records_git_only_on_apply() {
    use agent_review::{AgentToolCall, REPLACE_BODY_TOOL};
    use jueony_editor_native::{
        document_history::WorkspaceHistory, temporary_references::ExcelReference,
    };
    use reference_citation_edit::{CitationEditProof, CitationEditSource};

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        for case in ["cancel", "identity", "sha256", "detach", "registered-detach", "apply", "registered-apply"] {
            let tmp = tempfile::tempdir().unwrap();
            let profile = tmp.path().join("profile");
            let root = tmp.path().join("documents");
            let linked = tmp.path().join("linked");
            for dir in [&profile, &root, &linked] { fs::create_dir(dir).unwrap(); }
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "Excel".into() }).unwrap()
                else { panic!("workspace") };
            store.set_work_root(workspace, Some(&root)).unwrap();
            let folder = store.attach_folder(workspace, &linked).unwrap();
            let path = linked.join("proof.xlsx");
            let original = workbook_fixture::fixture("worksheets/current.xml", "이전", "48000.00");
            fs::write(&path, &original).unwrap();
            let registered = case.starts_with("registered")
                .then(|| store.attach_reference_file(workspace, &path, "proof.xlsx").unwrap());
            let reference = match registered {
                Some(id) => ExcelReference::attach_registered(&mut store, id).unwrap(),
                None => ExcelReference::attach_linked(&mut store, folder,
                    &FolderRelativePath::parse(Path::new("proof.xlsx")).unwrap()).unwrap(),
            };
            let citation = reference.cite_cell(&mut store, "현행", "B1").unwrap().unwrap();
            assert_eq!(reference.read_citation(&mut store, &citation).unwrap(), "48000.00");
            let model = ModelSelection::openai("gpt-4.1-mini".into()).unwrap();
            let send = reference.capture_review(&mut store, &model, &citation).unwrap();
            reference.consume_approval(&mut store, &model, send.approve()).unwrap();

            let mut editor = open();
            let version = fixture(&mut editor, "ABCD");
            let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
            let file = root.join(format!("target.{extension}"));
            editor.save_document_with_automatic_history(version, Some(file.clone()), &mut store, workspace).unwrap().1.unwrap();
            let disk = fs::read(&file).unwrap();
            let version = editor.open_file(file.clone()).unwrap();
            let id = editor.workspace_history_document_id(version, &mut store, workspace).unwrap().unwrap();
            let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
            let baseline = history.versions(&id, format).unwrap();
            assert_eq!(baseline.len(), 1);
            let mut chat = chat_record::ChatModelContext::open(&profile).unwrap().unwrap();
            let before = chat.revision();
            chat.confirm(model.clone()).unwrap();
            let proof = CitationEditProof::after_model_confirmation(
                CitationEditSource::Excel { reference, citation, profile: profile.clone(), workspace, revision: before },
                1, before, chat.revision(),
            ).unwrap();
            let range = TextRange { paragraph: PARAGRAPH, bytes: 0..4 };
            let mut review = WindowAgentReview::capture(&editor, version, range.clone(), None).unwrap();
            review.bind_citation(proof);
            review.receive(vec![AgentToolCall { id: "synthetic".into(), name: REPLACE_BODY_TOOL.into(),
                slot: 0, replacement: "REVIEWED".into() }]).unwrap();
            if case != "cancel" {
                review.confirm().unwrap();
                let before_bytes = editor.encode_document(version, format).unwrap();
                let pending = editor.capture_approved_edit_history(version, &profile, format).unwrap().unwrap();
                match case {
                    "identity" => {
                        fs::rename(&path, linked.join("parked")).unwrap();
                        fs::write(&path, &original).unwrap();
                    }
                    "sha256" => fs::write(&path, workbook_fixture::fixture("worksheets/current.xml", "이전", "99000")).unwrap(),
                    "detach" => { store.refresh().unwrap(); store.detach_folder(workspace, folder).unwrap(); }
                    "registered-detach" => {
                        store.refresh().unwrap();
                        store.detach_reference_file(workspace, registered.unwrap()).unwrap();
                    }
                    _ => {}
                }
                let result = review.apply(&mut editor, version, Some(range), format, 0, preview::validate_page);
                if case.ends_with("apply") {
                    let (receipt, _) = result.unwrap();
                    pending.record(&editor, receipt.version).unwrap();
                    let versions = history.versions(&id, format).unwrap();
                    assert_eq!(versions.len(), 2);
                    let edit = versions.iter().find(|entry| entry.name.starts_with("ai-")).unwrap();
                    assert_eq!(history.read_before_version(&id, format, &edit.id).unwrap(),
                        Some(before_bytes));
                    assert_eq!(history.read_version(&id, format, &edit.id).unwrap(),
                        Some(editor.encode_document(receipt.version, format).unwrap()));
                    assert_eq!(fs::read(&file).unwrap(), disk);
                    store.refresh().unwrap();
                    editor.save_document_with_automatic_history(receipt.version, None, &mut store, workspace).unwrap().1.unwrap();
                    let versions = history.versions(&id, format).unwrap();
                    assert_eq!(versions.len(), 3);
                    let save = versions.iter().find(|entry| entry.name.starts_with("auto-") && entry.id != baseline[0].id).unwrap();
                    assert_eq!(history.read_before_version(&id, format, &save.id).unwrap(), None);
                    assert_eq!(history.read_version(&id, format, &save.id).unwrap(), Some(fs::read(&file).unwrap()));
                    let undone = editor.undo(receipt.version).unwrap();
                    assert_eq!(editor.paragraph(undone, PARAGRAPH), Ok("ABCD"));
                    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                } else { assert!(result.is_err(), "{extension}/{case}"); }
            }
            if !case.ends_with("apply") {
                assert_eq!(history.versions(&id, format).unwrap()[0].id, baseline[0].id);
                assert_eq!(history.versions(&id, format).unwrap().len(), 1);
                assert_eq!(fs::read(&file).unwrap(), disk);
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
            }
            println!("{extension}/{case}: verified");
        }
    }
}

/// N031: an agent run's span review over two paragraphs, the first with a bold run inside the
/// range. The approved batch is written run by run, keeps every character's stored weight through
/// the same-format copy check, a save and reopen, and comes back with one Undo.
#[test]
fn n031_span_review_writes_a_mixed_format_range_run_by_run_with_one_undo() {
    use agent_review::{AgentEditError, AgentToolCall, AgentToolPortError, REPLACE_BODY_TOOL};
    use jueony_editor_native::{CharacterFormat, FontWeight::{self, Bold, Regular}, FormatBodyText, TextPosition};
    const FIRST: &str = "가나다라마바";
    const SECOND: &str = "사아자차";
    let second = Paragraph { section: 0, index: 1 };
    let mut seed = open();
    let version = fixture(&mut seed, &format!("{FIRST}\n{SECOND}"));
    let styled = seed.set_body_character_format(FormatBodyText {
        version,
        range: TextRange { paragraph: PARAGRAPH, bytes: "가나".len().."가나다라".len() },
        format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
    }).unwrap();
    // "나|다라|마": regular, bold, regular, and a plain range in the next paragraph.
    let ranges = [
        TextRange { paragraph: PARAGRAPH, bytes: "가".len().."가나다라마".len() },
        TextRange { paragraph: second, bytes: 0.."사아".len() },
    ];
    let call = |id: &str, slot: usize, replacement: &str| AgentToolCall {
        id: id.into(), name: REPLACE_BODY_TOOL.into(), slot, replacement: replacement.into(),
    };
    let weights = |editor: &Jueony, version, paragraph, text: &str| text.char_indices()
        .map(|(byte, _)| editor.body_character_format_at(version, TextPosition { paragraph, byte }).unwrap().weight)
        .collect::<Vec<_>>();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(styled, format).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("span.{extension}"));
        fs::write(&source, &bytes).unwrap();
        let mut editor = open();
        let base = editor.open_file(source.clone()).unwrap();
        let baseline = editor.encode_document(base, format).unwrap();
        assert_eq!(weights(&editor, base, PARAGRAPH, FIRST), [Regular, Regular, Bold, Bold, Regular, Regular]);

        // Refused before any review: new text where the bold run begins, and a change across
        // runs whose new text has another length. Nothing is staged or applied.
        for refused in ["나Q다라마", "누X마"] {
            let mut review = WindowAgentReview::capture_scope(&editor, base, &ranges).unwrap();
            assert_eq!(review.receive(vec![call("refused", 0, refused)]).err(),
                Some(AgentToolPortError::Edit(AgentEditError::MixedShape)), "{extension}: {refused}");
        }
        assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));

        // Same character count across the runs: each new character takes its old one's run.
        let mut review = WindowAgentReview::capture_scope(&editor, base, &ranges).unwrap();
        assert!(review.spans_paragraphs());
        let comparison = review.receive(vec![call("span-0", 0, "누XY무"), call("span-1", 1, "새아")]).unwrap();
        assert_eq!(comparison.changed, 2);
        let session = ModelSession::default();
        let id = session.stage_review(PendingDocumentEdit::ReplaceBody(review)).unwrap();
        let review_structure::StructureSource::Typed(units) = session.review_outline(id) else { panic!("typed units") };
        assert_eq!(units.len(), 2, "one structure unit per range in the approval window");
        session.confirm_review(id).unwrap().unwrap();
        let PendingDocumentEdit::ReplaceBody(approved) = session.take_review(id).unwrap() else { panic!("body review") };
        let (receipt, _) = approved.apply(&mut editor, base, Some(ranges[0].clone()), format, 0, preview::validate_page).unwrap();
        assert_eq!(receipt.version.revision, base.revision + 1);
        assert_eq!(receipt.caret, TextPosition { paragraph: second, byte: "새아".len() });
        let expected = [Regular, Regular, Bold, Bold, Regular, Regular];
        assert_eq!(editor.paragraph(receipt.version, PARAGRAPH), Ok("가누XY무바"));
        assert_eq!(editor.paragraph(receipt.version, second), Ok("새아자차"));
        assert_eq!(weights(&editor, receipt.version, PARAGRAPH, "가누XY무바"), expected);

        let path = scratch.path().join(format!("reviewed.{extension}"));
        editor.save_new_file(receipt.version, path.clone()).unwrap();
        let mut reopened = open();
        let saved = reopened.open_file(path).unwrap();
        assert_eq!(reopened.paragraph(saved, PARAGRAPH), Ok("가누XY무바"));
        assert_eq!(reopened.paragraph(saved, second), Ok("새아자차"));
        assert_eq!(weights(&reopened, saved, PARAGRAPH, "가누XY무바"), expected);
        assert_eq!(fs::read(&source).unwrap(), bytes);

        let undone = editor.undo(receipt.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        println!("{format:?}: mixed-format span written run by run, weights kept after reopen, one Undo");
    }
}
