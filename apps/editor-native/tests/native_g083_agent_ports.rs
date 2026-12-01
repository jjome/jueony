#![cfg(windows)]

use std::{cell::{Cell, RefCell}, rc::Rc, sync::Arc, time::Duration};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open,
    agent_ports::{
        AgentModelPort, ApprovedBodyEditFacade, ApprovedModel, ApprovedReadFacade, DocumentEditFacade,
        DocumentReadFacade, EditResolution, LoopbackTurnPort, OwnedStrictTool, ProposedEdit, StrictTurnPort,
        TextStamp, TextTurnPort,
    },
    document_context::{ApprovedDocumentContext, ContextError},
    model_runtime::{
        ApiKey, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection,
        NetworkConsent, ProviderPort, StrictTool, StrictToolPort,
    },
};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const BODY: &str = "앞 문장 🧩 가운데 e\u{301} 끝";
const NEIGHBOR: &str = "이웃 문단";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn reopened(format: DocumentFormat, scratch: &std::path::Path) -> (Jueony, DocumentVersion, std::path::PathBuf, Vec<u8>) {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let filled = seed.paste_body(blank, at, at, &format!("{BODY}\n{NEIGHBOR}")).unwrap().version;
    let file = scratch.join(match format {
        DocumentFormat::Hwp => "ports.hwp",
        DocumentFormat::Hwpx => "ports.hwpx",
    });
    let original = seed.encode_document(filled, format).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut editor = open();
    let version = editor.open_file(file.clone()).unwrap();
    (editor, version, file, original)
}

fn middle() -> TextRange {
    let start = BODY.find("가운데").unwrap();
    TextRange { paragraph: FIRST, bytes: start..start + "가운데".len() }
}

#[test]
fn g083_read_facade_serves_only_the_approved_revision_in_both_formats() {
    for format in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let (mut editor, version, file, original) = reopened(format, scratch.path());
        let scope = middle();
        let first_character = BODY[..scope.bytes.start].chars().count();
        let mut context = ApprovedDocumentContext::from_user_approval(&editor, version, vec![scope.clone()]).unwrap();
        {
            let mut read = ApprovedReadFacade::new(&editor, &mut context);
            assert_eq!(read.check_current(), Ok(()));
            assert_eq!(read.list(0, 0).unwrap().paragraphs, [FIRST, SECOND]);
            assert_eq!(read.characters_read(), 0);
            assert_eq!(read.check_edit(&scope), Err(ContextError::UnreadRange));

            let window = read.read(FIRST, first_character, 3).unwrap();
            assert_eq!(window.text, "가운데");
            assert_eq!(window.characters, first_character..first_character + 3);
            assert_eq!(read.characters_read(), 3);
            assert_eq!(read.check_edit(&scope), Ok(()));

            // Reading a neighbour does not widen the edit scope.
            read.read(SECOND, 0, 2).unwrap();
            assert_eq!(read.check_edit(&TextRange { paragraph: SECOND, bytes: 0.."이웃".len() }),
                Err(ContextError::OutsideEditScope));
            assert_eq!(read.read(FIRST, 0, 0), Err(ContextError::InvalidRange));
        }

        let mut foreign = open();
        foreign.open_file(file.clone()).unwrap();
        assert_eq!(ApprovedReadFacade::new(&foreign, &mut context).check_current(), Err(ContextError::WrongEditor));

        let updated = editor.replace_text(ReplaceText { version, range: scope.clone(), replacement: "중앙" }).unwrap();
        let mut stale = ApprovedReadFacade::new(&editor, &mut context);
        let stale_error = Err(ContextError::Document(DocumentError::StaleVersion));
        assert_eq!(stale.check_current(), stale_error);
        assert_eq!(stale.list(0, 0).map(|_| ()), stale_error);
        assert_eq!(stale.read(FIRST, 0, 1).map(|_| ()), stale_error);
        assert_eq!(stale.check_edit(&scope), stale_error);
        assert_ne!(updated, version);
        assert_eq!(std::fs::read(&file).unwrap(), original);
        println!("{format:?}: list, budgeted read, read-coverage edit check; foreign editor and stale revision closed");
    }
}

#[test]
fn g083_edit_facade_requires_approval_and_commits_one_undo_unit_in_both_formats() {
    for format in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let (mut editor, version, file, original) = reopened(format, scratch.path());
        let scope = middle();
        let edit = ProposedEdit { range: scope.clone(), replacement: "한가운데 🙂".into() };

        // A decline shows the exact text and leaves no revision or history.
        let shown = RefCell::new(Vec::new());
        let declined = ApprovedBodyEditFacade::new(&mut editor, version, vec![scope.clone()], |preview| {
            shown.borrow_mut().push((preview.before.to_owned(), preview.after.to_owned(), preview.version));
            false
        }).resolve(&edit);
        assert_eq!(declined, EditResolution::Declined);
        assert_eq!(*shown.borrow(), [("가운데".to_owned(), "한가운데 🙂".to_owned(), version)]);
        assert_eq!(editor.paragraph(version, FIRST), Ok(BODY));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        // Refusals never reach the reviewer.
        let asked = Cell::new(0);
        let count = |_: jueony_editor_native::agent_ports::EditPreview<'_>| { asked.set(asked.get() + 1); true };
        for refused in [
            ProposedEdit { range: TextRange { paragraph: SECOND, bytes: 0.."이웃".len() }, replacement: "옆".into() },
            ProposedEdit { range: TextRange { paragraph: FIRST, bytes: 0..scope.bytes.end }, replacement: "넓힘".into() },
            ProposedEdit { range: scope.clone(), replacement: "줄\n바꿈".into() },
        ] {
            let result = ApprovedBodyEditFacade::new(&mut editor, version, vec![scope.clone()], count).resolve(&refused);
            assert_eq!(result, EditResolution::Rejected);
        }
        assert_eq!(asked.get(), 0);

        // An approved no-op is not a commit.
        let same = ProposedEdit { range: scope.clone(), replacement: "가운데".into() };
        assert_eq!(ApprovedBodyEditFacade::new(&mut editor, version, vec![scope.clone()], |_| true).resolve(&same),
            EditResolution::Unchanged);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let mut facade = ApprovedBodyEditFacade::new(&mut editor, version, vec![scope.clone()], |_| true);
        let EditResolution::Applied(applied) = facade.resolve(&edit) else { panic!("approved edit must apply") };
        // The same facade cannot commit twice.
        assert_eq!(facade.resolve(&edit), EditResolution::Rejected);
        assert!(applied.verified());
        assert_eq!(applied.original, version);
        assert_eq!(applied.range, scope);
        assert_eq!(applied.before, TextStamp::of("가운데"));
        assert_eq!(applied.approved, TextStamp::of("한가운데 🙂"));
        let expected = BODY.replace("가운데", "한가운데 🙂");
        assert_eq!(editor.paragraph(applied.applied, FIRST), Ok(expected.as_str()));
        assert_eq!(editor.paragraph(applied.applied, SECOND), Ok(NEIGHBOR));

        // The old approval cannot be replayed against the new revision.
        assert_eq!(ApprovedBodyEditFacade::new(&mut editor, version, vec![scope.clone()], count).resolve(&edit),
            EditResolution::Rejected);
        assert_eq!(asked.get(), 0);

        // One undo restores the whole edit, and redo returns to it.
        let undone = editor.undo(applied.applied).unwrap();
        assert_eq!(editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.paragraph(redone, FIRST), Ok(expected.as_str()));
        assert_eq!(std::fs::read(&file).unwrap(), original);
        println!("{format:?}: decline, scope and control-text refusal, no-op, single commit, replay refusal, one undo and redo");
    }
}

struct RecordingProvider {
    prompts: Rc<RefCell<Vec<String>>>,
    reply_as: ModelSelection,
}

impl ProviderPort for RecordingProvider {
    fn generate(
        &self, request: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert_eq!(timeout, Duration::from_secs(7));
        self.prompts.borrow_mut().push(request.prompt.to_owned());
        Ok(GenerationOutcome { selection: self.reply_as.clone(), text: "합성 응답".into() })
    }
}

struct RecordingStrictProvider(Rc<RefCell<Vec<(String, String, serde_json::Value)>>>);

impl StrictToolPort for RecordingStrictProvider {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, _: &Cancellation, _: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        self.0.borrow_mut().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        Ok(r#"{"action":"complete"}"#.into())
    }

    /// The recorder stands in for a tool-capable model, whichever model the test approved.
    fn supports_strict_tool(&self, _selection: &ModelSelection) -> bool {
        true
    }
}

#[test]
fn g083_model_ports_send_only_the_payload_under_the_approved_model() {
    let model = ModelSelection::openai("synthetic-model".into()).unwrap();
    let other = ModelSelection::openai("other-model".into()).unwrap();
    let key = || Some(Arc::new(ApiKey::new("synthetic-key".into()).unwrap()));
    let cancel = Cancellation::default();
    let timeout = Duration::from_secs(7);

    // Consent for another model never becomes a port.
    assert!(matches!(ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&other), key()),
        Err(ModelFailure::ConsentRequired)));

    let approved = Arc::new(ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&model), key()).unwrap());
    let prompts = Rc::new(RefCell::new(Vec::new()));
    let provider = RecordingProvider { prompts: Rc::clone(&prompts), reply_as: model.clone() };
    let port = TextTurnPort::new(provider, Arc::clone(&approved));
    assert_eq!(port.turn("승인한 전송 내용", &cancel, timeout), Ok("합성 응답".into()));
    assert_eq!(*prompts.borrow(), ["승인한 전송 내용"]);

    // A reply attributed to a different model is not accepted as this run's turn.
    let foreign = TextTurnPort::new(
        RecordingProvider { prompts: Rc::clone(&prompts), reply_as: other.clone() }, Arc::clone(&approved),
    );
    assert_eq!(foreign.turn("승인한 전송 내용", &cancel, timeout), Err(ModelFailure::InvalidResponse));

    // A hosted model without a key fails before the provider is entered.
    struct Unreachable;
    impl ProviderPort for Unreachable {
        fn generate(
            &self, _: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
        ) -> Result<GenerationOutcome, ModelFailure> {
            panic!("a turn without a key reached the provider");
        }
    }
    let keyless = Arc::new(ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&model), None).unwrap());
    assert_eq!(TextTurnPort::new(Unreachable, keyless).turn("내용", &cancel, timeout),
        Err(ModelFailure::InvalidCredential));

    let tool = OwnedStrictTool {
        name: "agent_step".into(), description: "합성 도구".into(),
        parameters: serde_json::json!({"type":"object","additionalProperties":false}),
    };
    let calls = Rc::new(RefCell::new(Vec::new()));
    let strict = StrictTurnPort::new(RecordingStrictProvider(Rc::clone(&calls)), Arc::clone(&approved), tool.clone());
    let shared: Arc<dyn AgentModelPort> = Arc::new(strict);
    assert_eq!(shared.turn("도구 전송 내용", &cancel, timeout), Ok(r#"{"action":"complete"}"#.into()));
    assert_eq!(*calls.borrow(), [("도구 전송 내용".to_owned(), tool.name.clone(), tool.parameters.clone())]);

    // The loopback port refuses hosted destinations at construction.
    assert!(matches!(LoopbackTurnPort::new(Arc::clone(&approved)), Err(ModelFailure::InvalidModel)));
    let port = std::num::NonZeroU16::new(43210).unwrap();
    let local = ModelSelection::openai_compatible_loopback("synthetic-local".into(), port).unwrap();
    let local = Arc::new(ApprovedModel::new(local.clone(), NetworkConsent::from_user_approval(&local), None).unwrap());
    assert!(LoopbackTurnPort::new(local).is_ok());
    println!("text, strict-tool and loopback ports: approved model only, payload only, foreign reply and missing key refused");
}

/// A thread-safe strict tool port that records each call and replies from a script.
struct ScriptedStrictPort {
    calls: std::sync::Mutex<Vec<(String, String, serde_json::Value)>>,
    replies: std::sync::Mutex<std::collections::VecDeque<Result<String, ModelFailure>>>,
}

impl StrictToolPort for ScriptedStrictPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled());
        assert!(timeout > Duration::ZERO && timeout <= Duration::from_secs(7));
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        self.replies.lock().unwrap().pop_front().expect("unscripted strict tool call")
    }
}

#[test]
fn g083_structured_edit_contracts_run_over_an_injected_strict_tool_port() {
    use jueony_editor_native::model_runtime::{OPENAI_BOOKMARK_MODEL, OpenAiResponses};

    let port = Arc::new(ScriptedStrictPort { calls: Default::default(), replies: Default::default() });
    let script = |replies: &[&str]| {
        *port.replies.lock().unwrap() = replies.iter().map(|reply| Ok((*reply).to_owned())).collect();
    };
    let contracts = OpenAiResponses::over_strict_port(port.clone());
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let key = ApiKey::new("synthetic-key".into()).unwrap();
    let cancel = Cancellation::default();
    let timeout = Duration::from_secs(7);
    let request = |prompt| GenerationRequest { selection: &model, prompt, consent: Some(&consent) };

    // The contract owns the tool name, schema and argument checks; the port only carries the call.
    script(&[r#"{"slot":0,"name":"합성_책갈피"}"#, r#"{"slot":0}"#, r#"{"slot":1}"#, r#"{"slot":0,"extra":true}"#]);
    assert_eq!(contracts.generate_bookmark(request("책갈피 제안"), &key, &cancel, timeout), Ok("합성_책갈피".into()));
    assert_eq!(contracts.generate_bookmark_delete(request("책갈피 삭제"), &key, &cancel, timeout), Ok(()));
    assert_eq!(contracts.generate_bookmark_delete(request("책갈피 삭제"), &key, &cancel, timeout),
        Err(ModelFailure::InvalidResponse));
    assert_eq!(contracts.generate_bookmark_delete(request("책갈피 삭제"), &key, &cancel, timeout),
        Err(ModelFailure::InvalidResponse));
    {
        let calls = port.calls.lock().unwrap();
        assert_eq!(calls.len(), 4);
        assert_eq!((calls[0].0.as_str(), calls[0].1.as_str()), ("책갈피 제안", "add_body_bookmark"));
        assert_eq!(calls[1].1, "delete_body_bookmark");
        assert_eq!(calls[1].2["properties"]["slot"]["enum"], serde_json::json!([0]));
        assert_eq!(calls[1].2["additionalProperties"], serde_json::json!(false));
    }

    // Consent, model and fixed-prompt checks run before the port is entered.
    port.calls.lock().unwrap().clear();
    script(&[]);
    let other = ModelSelection::openai("gpt-other".into()).unwrap();
    let other_consent = NetworkConsent::from_user_approval(&other);
    assert_eq!(contracts.generate_bookmark_delete(
        GenerationRequest { selection: &model, prompt: "삭제", consent: Some(&other_consent) }, &key, &cancel, timeout,
    ), Err(ModelFailure::ConsentRequired));
    assert_eq!(contracts.generate_bookmark_delete(
        GenerationRequest { selection: &other, prompt: "삭제", consent: Some(&other_consent) }, &key, &cancel, timeout,
    ), Err(ModelFailure::InvalidModel));
    assert_eq!(contracts.generate_rectangle_merge(request("다른 지시"), &key, &cancel, timeout),
        Err(ModelFailure::InvalidPrompt));
    cancel.cancel();
    assert_eq!(contracts.generate_bookmark_delete(request("삭제"), &key, &cancel, timeout), Err(ModelFailure::Cancelled));
    assert!(port.calls.lock().unwrap().is_empty());

    // A port failure reaches the caller unchanged.
    let failing = Arc::new(ScriptedStrictPort { calls: Default::default(), replies: Default::default() });
    failing.replies.lock().unwrap().push_back(Err(ModelFailure::HttpStatus(503)));
    let contracts = OpenAiResponses::over_strict_port(failing.clone());
    assert_eq!(contracts.generate_bookmark_delete(request("삭제"), &key, &Cancellation::default(), timeout),
        Err(ModelFailure::HttpStatus(503)));
    println!("structured contracts over an injected port: schema and checks kept, unapproved requests never reach the port");
}

/// The edit facade writes a range that mixes stored character shapes run by run, as the window's
/// review does, so every new character keeps the shape of the run it replaces; proposals that
/// cannot keep them are refused before the reviewer is asked.
#[test]
fn g083_agent_edit_facade_writes_mixed_format_ranges_run_by_run_in_both_formats() {
    use jueony_editor_native::{CharacterFormat, FontWeight::{self, Bold, Regular}, FormatBodyText};
    const TEXT: &str = "가나다라마바";
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let typed = seed.paste_body(blank, at, at, TEXT).unwrap().version;
    // "다라" is bold; the rest is regular.
    let styled = seed.set_body_character_format(FormatBodyText {
        version: typed, range: TextRange { paragraph: FIRST, bytes: "가나".len().."가나다라".len() },
        format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
    }).unwrap();
    let range = |start: &str, end: &str| TextRange { paragraph: FIRST, bytes: start.len()..end.len() };
    let weights = |editor: &Jueony, version, text: &str| text.char_indices()
        .map(|(byte, _)| editor.body_character_format_at(version, TextPosition { paragraph: FIRST, byte }).unwrap().weight)
        .collect::<Vec<_>>();
    for format in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let file = scratch.path().join(match format { DocumentFormat::Hwp => "shaped.hwp", DocumentFormat::Hwpx => "shaped.hwpx" });
        let original = seed.encode_document(styled, format).unwrap();
        std::fs::write(&file, &original).unwrap();
        // (range, replacement, expected paragraph, expected weights); `None` is refused.
        let cases: [(TextRange, &str, Option<(&str, [FontWeight; 8])>); 4] = [
            // Across the runs with the same character count: each new character keeps its old run.
            (range("가", "가나다라마"), "누XY무", Some(("가누XY무바", [Regular, Regular, Bold, Bold, Regular, Regular, Regular, Regular]))),
            // A longer replacement of the bold run alone stays bold, though it starts after regular text.
            (range("가나", "가나다라"), "굵은글자", Some(("가나굵은글자마바", [Regular, Regular, Bold, Bold, Bold, Bold, Regular, Regular]))),
            // New text where the bold run begins has no shape of its own; a cross-run change of another length.
            (range("가", "가나다라마"), "나Q다라마", None),
            (range("가", "가나다라마"), "누X마", None),
        ];
        for (index, (scope, replacement, expected)) in cases.into_iter().enumerate() {
            let mut editor = open();
            let version = editor.open_file(file.clone()).unwrap();
            let asked = Cell::new(0);
            let edit = ProposedEdit { range: scope.clone(), replacement: replacement.into() };
            let resolution = ApprovedBodyEditFacade::new(&mut editor, version, vec![scope], |_| {
                asked.set(asked.get() + 1);
                true
            }).resolve(&edit);
            let Some((paragraph, expected_weights)) = expected else {
                assert_eq!((resolution, asked.get()), (EditResolution::Rejected, 0), "{format:?} case {index}");
                assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
                continue;
            };
            let EditResolution::Applied(applied) = resolution else { panic!("{format:?} case {index}: {resolution:?}") };
            assert!(applied.verified(), "{format:?} case {index}");
            assert_eq!(asked.get(), 1);
            let expected_weights = &expected_weights[..paragraph.chars().count()];
            assert_eq!(editor.paragraph(applied.applied, FIRST), Ok(paragraph));
            assert_eq!(weights(&editor, applied.applied, paragraph), expected_weights, "{format:?} case {index}");

            // The same-format copy keeps them after a save and reopen; one undo restores the source.
            let saved = scratch.path().join(format!("saved-{index}.{}", match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" }));
            editor.save_new_file(applied.applied, saved.clone()).unwrap();
            let mut reopened = open();
            let reopened_version = reopened.open_file(saved).unwrap();
            assert_eq!(weights(&reopened, reopened_version, paragraph), expected_weights, "{format:?} case {index} reopened");
            let undone = editor.undo(applied.applied).unwrap();
            assert_eq!(editor.paragraph(undone, FIRST), Ok(TEXT));
            assert_eq!(weights(&editor, undone, TEXT), [Regular, Regular, Bold, Bold, Regular, Regular]);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        }
        assert_eq!(std::fs::read(&file).unwrap(), original);
        println!("{format:?}: mixed-format ranges written run by run, refusals unasked, one undo each");
    }
}

/// A step reply, from a strict tool call or plain text, is read only from one JSON object. The
/// same fields in a positional array (which serde would read into the step struct) are refused.
#[test]
fn g083_agent_step_replies_are_read_only_from_one_json_object() {
    use jueony_editor_native::agent_context::{AgentAction, WireError, decode_action};
    use serde_json::json;
    let paragraph = Paragraph { section: 0, index: 0 };
    let cases = [
        (json!({"action":"read","section":null,"offset":null,"paragraph":paragraph,"start":9,"count":3,
            "replacement":null,"answer":null,"edits":null}),
            json!(["read", null, null, paragraph, 9, 3, null, null, null]),
            AgentAction::Read { paragraph, start: 9, count: 3 }),
        (json!({"action":"unsupported","answer":"표 서식 변경"}),
            json!(["unsupported", null, null, null, null, null, null, "표 서식 변경", null]),
            AgentAction::Unsupported { reason: Some("표 서식 변경".to_owned()) }),
        (json!({"action":"complete","answer":"고쳤습니다."}),
            json!(["complete", null, null, null, null, null, null, "고쳤습니다.", null]),
            AgentAction::Complete { answer: Some("고쳤습니다.".to_owned()) }),
    ];
    for (object, array, expected) in cases {
        assert_eq!(decode_action(&object.to_string()), Ok(expected), "{object}");
        assert_eq!(decode_action(&array.to_string()), Err(WireError::Malformed), "{array}");
    }
    for other in [r#"["complete"]"#, r#""complete""#, "3", "null", "true"] {
        assert_eq!(decode_action(other), Err(WireError::Malformed), "{other}");
    }
    // Duplicate keys in one object stay refused too.
    assert_eq!(decode_action(r#"{"action":"read","action":"complete"}"#), Err(WireError::Malformed));
}
