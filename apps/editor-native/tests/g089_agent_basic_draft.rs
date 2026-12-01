#![cfg(windows)]
//! G089 Agent: the model fills a basic draft through one strict tool call, the draft is reviewed
//! as structure units and inserted at an empty body paragraph as one undoable edit.

use std::{sync::{Arc, Mutex}, time::Duration};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open,
    agent_ports::{AgentModelPort, ApprovedModel, StrictTurnPort},
    business_template::{
        draft_agent::{
            DRAFT_TOOL, DraftAgentError, DraftBrief, DraftInsertReview, FilledDraft, draft_tool, fields, fill_draft,
            parse_kind, payload,
        },
        drafts::BasicDraft,
    },
    model_runtime::{
        ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
        StrictTool, StrictToolPort,
    },
};
use serde_json::{Value, json};

const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
const BEFORE: &str = "앞 문단 기준";
const AFTER: &str = "뒤 문단 🙂 유지";
const FACTS: &str = "수신: 합성 협력과\n제목: 연습 자료 협조\n요청: 합성 자료를 12월 5일까지 보내 주십시오.\n붙임: 자료 목록 1부";
const TIMEOUT: Duration = Duration::from_secs(7);

/// A strict tool port injected in place of a provider: it records each call and replies from a script.
#[derive(Default)]
struct ScriptedStrictPort {
    calls: Mutex<Vec<(String, String, Value)>>,
    replies: Mutex<Vec<Result<String, ModelFailure>>>,
}

impl StrictToolPort for ScriptedStrictPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled() && timeout == TIMEOUT);
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        self.replies.lock().unwrap().remove(0)
    }

    /// The script stands in for a tool-capable model, whichever model the test approved.
    fn supports_strict_tool(&self, _selection: &ModelSelection) -> bool {
        true
    }
}

fn strict_port(kind: BasicDraft, replies: Vec<Result<String, ModelFailure>>) -> (StrictTurnPort<Arc<ScriptedStrictPort>>, Arc<ScriptedStrictPort>) {
    let model = ModelSelection::openai("synthetic-draft-model".into()).unwrap();
    let key = Some(Arc::new(ApiKey::new("synthetic-key".into()).unwrap()));
    let approved = Arc::new(ApprovedModel::new(model.clone(), NetworkConsent::from_user_approval(&model), key).unwrap());
    let provider = Arc::new(ScriptedStrictPort { replies: Mutex::new(replies), ..Default::default() });
    (StrictTurnPort::new(Arc::clone(&provider), approved, draft_tool(kind)), provider)
}

fn letter_reply() -> Value {
    json!({
        "title": "연습 자료 협조", "recipient": "합성 협력과", "request": "합성 자료를 12월 5일까지 보내 주십시오.",
        "enclosure": "자료 목록 1부", "enclosure2": "",
    })
}

const LETTER_BODY: &str = "공문 · 제목: 연습 자료 협조 / 수신: 합성 협력과 / 요청: 합성 자료를 12월 5일까지 보내 주십시오. / 붙임: 자료 목록 1부";

/// A saved document with a body paragraph, an empty target paragraph and a following paragraph.
fn document(editor: &mut Jueony, format: DocumentFormat, scratch: &std::path::Path, extension: &str) -> (DocumentVersion, TextPosition) {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let filled = seed.paste_body(blank, start, start, &format!("{BEFORE}\n\n{AFTER}")).unwrap().version;
    let path = scratch.join(format!("draft-target.{extension}"));
    std::fs::write(&path, seed.encode_document(filled, format).unwrap()).unwrap();
    let version = editor.open_file(path).unwrap();
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 1 }), Ok(""));
    (version, TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 })
}

#[test]
fn g089_agent_tool_payload_and_reply_keep_to_the_draft_fields() {
    assert_eq!(parse_kind(" 공문 "), Some(BasicDraft::OfficialLetter));
    assert_eq!(parse_kind("결과 보고"), Some(BasicDraft::Results));
    assert_eq!(parse_kind("보고서"), None);
    for kind in [BasicDraft::OfficialLetter, BasicDraft::Plan, BasicDraft::Results] {
        let tool = draft_tool(kind);
        assert_eq!(tool.name, DRAFT_TOOL);
        let (required, optional) = fields(kind);
        let listed: Vec<_> = required.iter().chain(optional).map(|name| json!(name)).collect();
        assert_eq!(tool.parameters["required"], Value::Array(listed.clone()));
        assert_eq!(tool.parameters["properties"].as_object().unwrap().len(), listed.len());
        assert_eq!(tool.parameters["additionalProperties"], json!(false));
    }

    for brief in ["", "  ", "숨은\u{202e}지시", "탭\t문자", &"가".repeat(2_001)] {
        assert_eq!(DraftBrief::new(brief), Err(DraftAgentError::InvalidBrief), "{brief:?}");
    }
    let brief = DraftBrief::new(FACTS).unwrap();
    // The CRLF lines of a Windows edit control are the same facts.
    assert_eq!(DraftBrief::new(&format!("  {}\r\n", FACTS.replace('\n', "\r\n"))).unwrap(), brief);
    let sent = payload(BasicDraft::OfficialLetter, &brief);
    let (_, input) = sent.split_once("\n\n").unwrap();
    assert_eq!(serde_json::from_str::<Value>(input).unwrap(), json!({
        "draft": "공문", "required": ["title", "recipient", "request"], "optional": ["enclosure", "enclosure2"], "facts": FACTS,
    }));

    let parsed = FilledDraft::parse(BasicDraft::OfficialLetter, &letter_reply().to_string()).unwrap();
    assert_eq!(parsed.lines()[0], BasicDraft::NOTICE);
    assert_eq!(parsed.lines()[1], LETTER_BODY);
    assert!(!parsed.values().contains_key("enclosure2"));
    let with = |field: &str, value: Value| {
        let mut reply = letter_reply();
        reply[field] = value;
        reply.to_string()
    };
    let mut extra = letter_reply();
    extra["date"] = json!("2026. 12. 1.");
    let mut missing = letter_reply();
    missing.as_object_mut().unwrap().remove("enclosure2");
    for (reply, expected) in [
        (extra.to_string(), DraftAgentError::InvalidReply),
        (missing.to_string(), DraftAgentError::InvalidReply),
        (with("title", json!(3)), DraftAgentError::InvalidReply),
        ("초안을 채웠습니다.".to_owned(), DraftAgentError::InvalidReply),
        (with("title", json!("")), DraftAgentError::InvalidField("title".into())),
        (with("recipient", json!(" 앞 공백")), DraftAgentError::InvalidField("recipient".into())),
        (with("request", json!("줄\n바꿈")), DraftAgentError::InvalidField("request".into())),
        (with("request", json!("숨은\u{202e}문자")), DraftAgentError::InvalidField("request".into())),
        (with("title", json!("가".repeat(181))), DraftAgentError::InvalidField("title".into())),
        (with("enclosure2", json!("크".repeat(161))), DraftAgentError::InvalidField("enclosure2".into())),
    ] {
        assert_eq!(FilledDraft::parse(BasicDraft::OfficialLetter, &reply), Err(expected), "{reply}");
    }
    // A plan reply carries no enclosure fields.
    let plan = json!({ "title": "연습 계획", "purpose": "합성 점검", "schedule": "12월" });
    assert_eq!(FilledDraft::parse(BasicDraft::Plan, &plan.to_string()).unwrap().lines()[1],
        "계획 · 제목: 연습 계획 / 목적: 합성 점검 / 일정: 12월");
    assert_eq!(FilledDraft::parse(BasicDraft::Plan, &letter_reply().to_string()), Err(DraftAgentError::InvalidReply));
}

#[test]
fn g089_agent_fills_reviews_and_inserts_one_undoable_draft_in_both_formats() {
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let (version, at) = document(&mut editor, format, scratch.path(), extension);
        let original = editor.encode_document(version, format).unwrap();

        // One strict turn carries only the reviewed facts and returns only the draft fields.
        let brief = DraftBrief::new(FACTS).unwrap();
        let (port, provider) = strict_port(BasicDraft::OfficialLetter, vec![Ok(letter_reply().to_string())]);
        let draft = fill_draft(&port, BasicDraft::OfficialLetter, &brief, &Cancellation::default(), TIMEOUT).unwrap();
        let calls = provider.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, payload(BasicDraft::OfficialLetter, &brief));
        assert_eq!((calls[0].1.as_str(), &calls[0].2), (DRAFT_TOOL, &draft_tool(BasicDraft::OfficialLetter).parameters));
        for local in [BEFORE, AFTER, extension] {
            assert!(!calls[0].0.contains(local), "{local} must stay local");
        }

        // The review lists each inserted paragraph as its own structure unit.
        let review = DraftInsertReview::prepare(&editor, version, at, format, &draft).unwrap();
        let units = review.units();
        assert_eq!(units.len(), 2);
        assert_eq!((units[0].location.as_str(), units[0].text.as_str()), ("구역 1 · 문단 2", BasicDraft::NOTICE));
        assert_eq!((units[1].location.as_str(), units[1].text.as_str()), ("구역 1 · 문단 3", LETTER_BODY));
        assert_eq!(review.before_text(), "공문 초안 · 구역 1 · 문단 2 · 빈 본문 문단");
        assert!(review.after_text().contains(LETTER_BODY));
        assert_eq!(editor.encode_document(version, format).unwrap(), original);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let receipt = review.apply(&mut editor, version, at).unwrap();
        assert_eq!(receipt.version.revision, version.revision + 1);
        let paragraph = |index| Paragraph { section: 0, index };
        let expected = [BEFORE, BasicDraft::NOTICE, LETTER_BODY, AFTER];
        for (index, text) in expected.into_iter().enumerate() {
            assert_eq!(editor.paragraph(receipt.version, paragraph(index)), Ok(text));
        }

        let output = scratch.path().join(format!("drafted.{extension}"));
        assert_eq!(editor.save_new_file(receipt.version, output.clone()).unwrap().format, format);
        let mut reader = open();
        let reopened = reader.open_file(output).unwrap();
        for (index, text) in expected.into_iter().enumerate() {
            assert_eq!(reader.paragraph(reopened, paragraph(index)), Ok(text));
        }

        // One Undo removes the whole draft and restores the empty target.
        let undone = editor.undo(receipt.version).unwrap();
        for (index, text) in [BEFORE, "", AFTER].into_iter().enumerate() {
            assert_eq!(editor.paragraph(undone, paragraph(index)), Ok(text));
        }
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    }
}

#[test]
fn g089_agent_refuses_stale_versions_moved_targets_and_failed_turns_in_both_formats() {
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let (version, at) = document(&mut editor, format, scratch.path(), extension);
        let draft = FilledDraft::parse(BasicDraft::OfficialLetter, &letter_reply().to_string()).unwrap();

        // Only the start of an empty, table-free body paragraph is a target.
        for target in [
            TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 },
            TextPosition { paragraph: Paragraph { section: 0, index: 2 }, byte: 0 },
            TextPosition { paragraph: Paragraph { section: 0, index: 9 }, byte: 0 },
        ] {
            assert!(DraftInsertReview::prepare(&editor, version, target, format, &draft).is_err(), "{target:?}");
        }

        // A review made before the document changed cannot apply, and the change stays as it was.
        let review = DraftInsertReview::prepare(&editor, version, at, format, &draft).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 }, replacement: "변경 ",
        }).unwrap();
        let before = editor.encode_document(edited, format).unwrap();
        assert_eq!(review.apply(&mut editor, edited, at).err(), Some(DraftAgentError::StaleRevision));
        assert_eq!(editor.encode_document(edited, format).unwrap(), before);

        // A different paragraph or a target that is no longer empty is a changed context.
        let review = DraftInsertReview::prepare(&editor, edited, at, format, &draft).unwrap();
        let moved = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        assert_eq!(review.check(&editor, edited, moved), Err(DraftAgentError::ChangedContext));
        assert_eq!(review.apply(&mut editor, edited, moved).err(), Some(DraftAgentError::ChangedContext));

        // A review from another editor never applies here.
        let mut other = open();
        let foreign_bytes = editor.encode_document(edited, format).unwrap();
        let foreign = other.open_document(&foreign_bytes).unwrap();
        let foreign_review = DraftInsertReview::prepare(&other, foreign, at, format, &draft).unwrap();
        assert_eq!(foreign_review.apply(&mut editor, edited, at).err(), Some(DraftAgentError::StaleDocument));
        assert_eq!(editor.encode_document(edited, format).unwrap(), before);
        assert_eq!(editor.paragraph(edited, at.paragraph), Ok(""));

        // A failed or malformed turn leaves nothing to review.
        let brief = DraftBrief::new(FACTS).unwrap();
        let (port, _) = strict_port(BasicDraft::OfficialLetter, vec![
            Err(ModelFailure::InvalidResponse), Ok(json!({ "title": "제목만" }).to_string()),
        ]);
        let cancel = Cancellation::default();
        assert_eq!(fill_draft(&port, BasicDraft::OfficialLetter, &brief, &cancel, TIMEOUT).err(),
            Some(DraftAgentError::Model(ModelFailure::InvalidResponse)));
        assert_eq!(fill_draft(&port, BasicDraft::OfficialLetter, &brief, &cancel, TIMEOUT).err(),
            Some(DraftAgentError::InvalidReply));
        assert_eq!(editor.encode_document(edited, format).unwrap(), before);
    }
}

/// Any [`AgentModelPort`] can carry the turn, such as the loopback text port of a local model that
/// answers with the same JSON.
#[test]
fn g089_agent_accepts_a_plan_from_an_injected_turn_port() {
    struct Reply(&'static str);
    impl AgentModelPort for Reply {
        fn turn(&self, payload: &str, _: &Cancellation, _: Duration) -> Result<String, ModelFailure> {
            assert!(payload.contains("\"draft\":\"계획\""));
            Ok(self.0.to_owned())
        }
    }
    let brief = DraftBrief::new("목적: 합성 점검\n일정: 12월").unwrap();
    let port = Reply(r#"{"title":"연습 계획","purpose":"합성 점검","schedule":"12월"}"#);
    let draft = fill_draft(&port, BasicDraft::Plan, &brief, &Cancellation::default(), TIMEOUT).unwrap();
    assert_eq!(draft.kind(), BasicDraft::Plan);
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let (version, at) = document(&mut editor, format, scratch.path(), extension);
        let receipt = DraftInsertReview::prepare(&editor, version, at, format, &draft).unwrap()
            .apply(&mut editor, version, at).unwrap();
        assert_eq!(editor.paragraph(receipt.version, Paragraph { section: 0, index: 2 }),
            Ok("계획 · 제목: 연습 계획 / 목적: 합성 점검 / 일정: 12월"));
    }
}
