#![cfg(windows)]

use jueony_editor_native::{
    Paragraph,
    agent_context::{
        AGENT_STEP_TOOL, AgentAction, AgentContextBuilder, AgentInstruction, BudgetLeft, ContextBuildError, EditScope,
        MAX_ANSWER_CHARACTERS, MAX_INSTRUCTION_CHARACTERS, MAX_REPLACEMENT_CHARACTERS, MAX_REPLY_BYTES, RunLimits,
        TurnObservation, WireError, decode_action, step_tool_parameters,
    },
    agent_run_record::{AgentRunRecord, RunEdit, RunEnd, RunRecordError, RunRecordPort, SessionRunRecords, ToolKind},
    document_context::{MAX_PARAGRAPHS, MAX_READ_CHARACTERS},
};
use serde_json::{Value, json};

const SCOPE: Paragraph = Paragraph { section: 2, index: 57 };
const NEIGHBOR: Paragraph = Paragraph { section: 2, index: 58 };
const LEFT: BudgetLeft = BudgetLeft { model_turns: 5, tool_calls: 4, read_characters: 4_000 };

fn builder() -> AgentContextBuilder {
    AgentContextBuilder::new(
        AgentInstruction::new("  이 문장을 공문서 어조로 다듬어 주세요.  ").unwrap(),
        EditScope { paragraph: SCOPE, characters: 10..14 },
    ).unwrap()
}

fn data(payload: &str) -> Value {
    let (protocol, data) = payload.rsplit_once("\n\n").unwrap();
    assert!(protocol.contains("propose_edit") && protocol.contains("인용 자료"));
    serde_json::from_str(data).unwrap()
}

#[test]
fn r10_context_builder_sends_only_approved_inputs() {
    for rejected in ["", " \n\t ", "제어\u{1}문자", "\u{7f}"] {
        assert_eq!(AgentInstruction::new(rejected), Err(ContextBuildError::InvalidInstruction));
    }
    assert!(AgentInstruction::new(&"가".repeat(MAX_INSTRUCTION_CHARACTERS)).is_ok());
    assert_eq!(AgentInstruction::new(&"가".repeat(MAX_INSTRUCTION_CHARACTERS + 1)),
        Err(ContextBuildError::InvalidInstruction));
    let instruction = || AgentInstruction::new("요청").unwrap();
    for characters in [3..3, 5..4, 0..MAX_READ_CHARACTERS + 1] {
        assert!(matches!(AgentContextBuilder::new(instruction(), EditScope { paragraph: SCOPE, characters }),
            Err(ContextBuildError::InvalidScope)));
    }
    assert!(AgentContextBuilder::new(instruction(), EditScope { paragraph: SCOPE, characters: 0..MAX_READ_CHARACTERS }).is_ok());

    let builder = builder();
    let common = |observation: Value| json!({
        "instruction": "이 문장을 공문서 어조로 다듬어 주세요.",
        "scope": { "paragraph": { "section": 2, "index": 57 }, "start": 10, "end": 14 },
        "budget": { "model_turns": 5, "tool_calls": 4, "read_characters": 4000 },
        "observation": observation,
    });
    assert_eq!(data(&builder.build(&TurnObservation::Start, LEFT).unwrap()), common(json!({ "kind": "start" })));

    // A section listing reaches the model as the approved address only.
    let listed = TurnObservation::Listed {
        paragraphs: vec![Paragraph { section: 2, index: 56 }, SCOPE, NEIGHBOR], next_offset: Some(40),
    };
    let payload = builder.build(&listed, LEFT).unwrap();
    assert_eq!(data(&payload), common(json!({
        "kind": "list", "paragraphs": [{ "section": 2, "index": 57 }], "next_offset": 40,
    })));
    assert!(!payload.contains("\"index\":56") && !payload.contains("\"index\":58"));
    let oversized = TurnObservation::Listed { paragraphs: vec![SCOPE; MAX_PARAGRAPHS + 1], next_offset: None };
    assert_eq!(builder.build(&oversized, LEFT), Err(ContextBuildError::OutsideScope));

    let read = |paragraph, characters: std::ops::Range<usize>, text: &str| TurnObservation::Read {
        paragraph, characters, text: text.into(), next_offset: Some(14),
    };
    assert_eq!(data(&builder.build(&read(SCOPE, 11..13, "🧩다"), LEFT).unwrap()), common(json!({
        "kind": "read", "paragraph": { "section": 2, "index": 57 }, "start": 11, "end": 13,
        "text": "🧩다", "next_offset": 14,
    })));
    for outside in [
        read(NEIGHBOR, 10..12, "이웃"),
        read(SCOPE, 9..12, "가나다"),
        read(SCOPE, 12..15, "가나다"),
        // The text must be exactly the range it claims to be.
        read(SCOPE, 10..12, "가나다"),
        read(SCOPE, 12..10, ""),
    ] {
        assert_eq!(builder.build(&outside, LEFT), Err(ContextBuildError::OutsideScope));
    }

    // The post-commit observation carries counts and the read-back result, never text.
    let applied = TurnObservation::Applied { verified: true, characters_before: 4, characters_after: 9, structures: Vec::new() };
    assert_eq!(data(&builder.build(&applied, BudgetLeft { model_turns: 1, tool_calls: 0, read_characters: 0 }).unwrap()), json!({
        "instruction": "이 문장을 공문서 어조로 다듬어 주세요.",
        "scope": { "paragraph": { "section": 2, "index": 57 }, "start": 10, "end": 14 },
        "budget": { "model_turns": 1, "tool_calls": 0, "read_characters": 0 },
        "observation": { "kind": "applied", "verified": true, "characters_before": 4, "characters_after": 9 },
    }));
    println!("builder: instruction, approved address, budget and one observation; foreign addresses and text refused");
}

#[test]
fn n029_agent_applied_structures_name_only_approved_slots_and_never_their_text() {
    use jueony_editor_native::agent_context::AppliedStructure;

    let builder = AgentContextBuilder::with_scopes(AgentInstruction::new("두 문구를 다듬어 주세요.").unwrap(), vec![
        EditScope { paragraph: SCOPE, characters: 10..14 }, EditScope { paragraph: NEIGHBOR, characters: 0..2 },
    ]).unwrap();
    let structure = |slot, paragraph, changed| AppliedStructure { slot, paragraph, changed, verified: true };
    let applied = |structures| TurnObservation::Applied { verified: true, characters_before: 6, characters_after: 7, structures };
    let observed = data(&builder.build(&applied(vec![structure(0, SCOPE, true), structure(1, NEIGHBOR, false)]), LEFT).unwrap());
    assert_eq!(observed["observation"], json!({
        "kind": "applied", "verified": true, "characters_before": 6, "characters_after": 7,
        "structures": [
            { "slot": 0, "paragraph": { "section": 2, "index": 57 }, "changed": true, "verified": true },
            { "slot": 1, "paragraph": { "section": 2, "index": 58 }, "changed": false, "verified": true },
        ],
    }));
    // A single-range commit keeps the earlier observation shape.
    let single = data(&builder.build(&applied(Vec::new()), LEFT).unwrap());
    assert!(single["observation"].get("structures").is_none());

    // A slot outside the approved scopes, at another paragraph, or repeated is refused.
    for refused in [
        vec![structure(2, NEIGHBOR, true)],
        vec![structure(0, NEIGHBOR, true)],
        vec![structure(1, NEIGHBOR, true), structure(0, SCOPE, true)],
        vec![structure(0, SCOPE, true), structure(0, SCOPE, true)],
    ] {
        assert_eq!(builder.build(&applied(refused), LEFT), Err(ContextBuildError::OutsideScope));
    }
}

#[test]
fn r10_wire_accepts_one_exact_action_and_refuses_everything_else() {
    assert_eq!(decode_action(r#"{"action":"list","section":2,"offset":40}"#), Ok(AgentAction::List { section: 2, offset: 40 }));
    assert_eq!(decode_action(r#" {"action":"read","paragraph":{"section":2,"index":57},"start":10,"count":4} "#),
        Ok(AgentAction::Read { paragraph: SCOPE, start: 10, count: 4 }));
    assert_eq!(decode_action(r#"{"action":"propose_edit","replacement":"다듬은 문장 🙂"}"#),
        Ok(AgentAction::ProposeEdit { replacement: "다듬은 문장 🙂".into() }));
    assert_eq!(decode_action(r#"{"action":"complete","answer":" 한 문장을\n다듬었습니다. "}"#),
        Ok(AgentAction::Complete { answer: Some("한 문장을\n다듬었습니다.".into()) }));
    assert_eq!(decode_action(r#"{"action":"complete"}"#), Ok(AgentAction::Complete { answer: None }));
    assert_eq!(decode_action(r#"{"action":"complete","answer":"  "}"#), Ok(AgentAction::Complete { answer: None }));

    // The strict-tool shape: every field present, unused ones null.
    assert_eq!(decode_action(&json!({
        "action": "read", "section": null, "offset": null, "paragraph": { "section": 2, "index": 57 },
        "start": 10, "count": 4, "replacement": null, "answer": null,
    }).to_string()), Ok(AgentAction::Read { paragraph: SCOPE, start: 10, count: 4 }));
    let schema = step_tool_parameters();
    assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
    assert_eq!(schema["properties"]["action"]["enum"], json!(["list", "read", "propose_edit", "complete", "unsupported"]));
    assert_eq!(schema["additionalProperties"], json!(false));
    assert_eq!(AGENT_STEP_TOOL, "agent_step");

    for (reply, expected) in [
        ("다듬었습니다.", WireError::Malformed),
        ("```json\n{\"action\":\"complete\"}\n```", WireError::Malformed),
        (r#"[{"action":"complete"}]"#, WireError::Malformed),
        (r#"{"action":"complete"}{"action":"complete"}"#, WireError::Malformed),
        (r#"{"action":"complete","path":"C:\\private.hwpx"}"#, WireError::Malformed),
        (r#"{"action":"read","paragraph":{"section":2,"index":57,"cell":0},"start":0,"count":1}"#, WireError::Malformed),
        (r#"{"action":"read","paragraph":{"section":2,"index":57},"start":-1,"count":1}"#, WireError::Malformed),
        (r#"{"action":"delete_document"}"#, WireError::UnknownAction),
        (r#"{"action":"replace_body_text","replacement":"가"}"#, WireError::UnknownAction),
        (r#"{"action":"list","section":2}"#, WireError::FieldMismatch),
        (r#"{"action":"read","paragraph":{"section":2,"index":57},"start":0,"count":1,"replacement":"가"}"#, WireError::FieldMismatch),
        (r#"{"action":"propose_edit","replacement":"가","paragraph":{"section":0,"index":0}}"#, WireError::FieldMismatch),
        (r#"{"action":"propose_edit"}"#, WireError::FieldMismatch),
        (r#"{"action":"complete","replacement":"가"}"#, WireError::FieldMismatch),
        (r#"{"action":"propose_edit","replacement":"   "}"#, WireError::InvalidText),
        (r#"{"action":"propose_edit","replacement":"줄\n바꿈"}"#, WireError::InvalidText),
        (r#"{"action":"propose_edit","replacement":"개체\ufffc"}"#, WireError::InvalidText),
        (r#"{"action":"complete","answer":"제어\u0007문자"}"#, WireError::InvalidText),
    ] {
        assert_eq!(decode_action(reply), Err(expected), "{reply}");
    }
    let long = |field: &str, action: &str, count: usize| json!({ "action": action, field: "가".repeat(count) }).to_string();
    assert!(decode_action(&long("replacement", "propose_edit", MAX_REPLACEMENT_CHARACTERS)).is_ok());
    assert_eq!(decode_action(&long("replacement", "propose_edit", MAX_REPLACEMENT_CHARACTERS + 1)), Err(WireError::InvalidText));
    assert!(decode_action(&long("answer", "complete", MAX_ANSWER_CHARACTERS)).is_ok());
    assert_eq!(decode_action(&long("answer", "complete", MAX_ANSWER_CHARACTERS + 1)), Err(WireError::InvalidText));
    let mut padded = r#"{"action":"complete"}"#.to_owned();
    padded.push_str(&" ".repeat(MAX_REPLY_BYTES - padded.len()));
    assert_eq!(decode_action(&padded), Ok(AgentAction::Complete { answer: None }));
    padded.push(' ');
    assert_eq!(decode_action(&padded), Err(WireError::TooLarge));
    println!("wire: five exact actions and the strict-tool null form; prose, fences, extra fields, foreign tools and unsafe text refused");
}

#[test]
fn r10_run_records_hold_counts_only_and_refuse_inconsistent_runs() {
    assert_eq!(RunLimits::DEFAULT.checked(), Some(RunLimits::DEFAULT));
    for unsupported in [
        RunLimits { model_turns: 1, ..RunLimits::DEFAULT },
        RunLimits { model_turns: 13, ..RunLimits::DEFAULT },
        RunLimits { tool_calls: 0, ..RunLimits::DEFAULT },
        RunLimits { tool_calls: 9, ..RunLimits::DEFAULT },
        RunLimits { input_characters: 0, ..RunLimits::DEFAULT },
        RunLimits { seconds: 601, ..RunLimits::DEFAULT },
    ] {
        assert_eq!(unsupported.checked(), None);
    }

    let applied = AgentRunRecord {
        limits: RunLimits::DEFAULT, model_turns: 3, tools: vec![ToolKind::Read, ToolKind::ProposeEdit],
        read_characters: 4, input_characters: 2_400, replanned: false,
        edit: RunEdit::AppliedVerified, end: RunEnd::Completed,
    };
    assert!(applied.is_consistent());
    assert!(RunEdit::AppliedVerified.changed_document() && RunEdit::AppliedUnverified.changed_document());
    assert!(!RunEdit::Declined.changed_document() && !RunEdit::Unchanged.changed_document());
    let summary = applied.summary();
    assert!(summary.contains("3/6회") && summary.contains("편집 적용·확인") && summary.contains("4자"), "{summary}");

    // A cancel while the proposal waits for review leaves a proposal without an edit outcome.
    let waiting = AgentRunRecord { edit: RunEdit::None, end: RunEnd::Cancelled, ..applied.clone() };
    assert!(waiting.is_consistent());
    // A stop after the commit keeps the applied outcome on the record.
    let stopped = AgentRunRecord { end: RunEnd::Cancelled, ..applied.clone() };
    assert!(stopped.is_consistent());

    let mut records = SessionRunRecords::default();
    for inconsistent in [
        AgentRunRecord { model_turns: 7, ..applied.clone() },
        AgentRunRecord { input_characters: 24_001, ..applied.clone() },
        AgentRunRecord { tools: vec![ToolKind::Read; 5], edit: RunEdit::None, ..applied.clone() },
        AgentRunRecord { tools: vec![ToolKind::ProposeEdit; 2], ..applied.clone() },
        AgentRunRecord { tools: vec![ToolKind::Read], ..applied.clone() },
        AgentRunRecord { end: RunEnd::EditDeclined, ..applied.clone() },
        AgentRunRecord { edit: RunEdit::Declined, ..applied.clone() },
        AgentRunRecord { edit: RunEdit::AppliedUnverified, ..applied.clone() },
        AgentRunRecord { end: RunEnd::Unverified, ..applied.clone() },
        AgentRunRecord { limits: RunLimits { model_turns: 99, ..RunLimits::DEFAULT }, ..applied.clone() },
    ] {
        assert_eq!(records.record(&inconsistent), Err(RunRecordError::Inconsistent), "{inconsistent:?}");
    }
    assert!(records.latest().is_none());

    for end in [RunEnd::Cancelled, RunEnd::Stale, RunEnd::TurnLimit, RunEnd::RequestFailed, RunEnd::RetryLimit] {
        let record = AgentRunRecord { tools: vec![ToolKind::List, ToolKind::Read], edit: RunEdit::None, end, ..applied.clone() };
        assert_eq!(records.record(&record), Ok(()));
        assert_eq!(records.latest(), Some(&record));
    }
    for _ in 0..SessionRunRecords::CAPACITY {
        records.record(&applied).unwrap();
    }
    assert_eq!(records.all().len(), SessionRunRecords::CAPACITY);
    assert!(records.all().iter().all(|record| record == &applied));
    println!("run record: counts and outcomes only; impossible counts and outcome pairs refused; session store bounded");
}

#[test]
fn r10_agent_run_records_persist_in_their_chat_only_after_approval() {
    use jueony_editor_native::workspaces::{
        ActivityRunId, AgentRunActivity, WorkspaceChange, WorkspaceCommand, WorkspaceError, WorkspaceStore, WorkspaceStoreError,
    };
    use std::fs;

    let scratch = tempfile::tempdir().unwrap();
    let snapshot = scratch.path().join("workspaces.json");
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
        else { panic!("workspace") };
    let thread = store.state().workspace(workspace).unwrap().active_thread();
    store.append_exchange(workspace, thread, store.state().revision(), "기존 질문", "기존 답변").unwrap();
    let original = fs::read(&snapshot).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&original).unwrap()["schema"], 1);

    let record = AgentRunRecord {
        limits: RunLimits::DEFAULT, model_turns: 3, tools: vec![ToolKind::Read, ToolKind::ProposeEdit],
        read_characters: 4, input_characters: 2_400, replanned: true,
        edit: RunEdit::AppliedVerified, end: RunEnd::Completed,
    };
    let entry = AgentRunActivity { run: ActivityRunId::new().unwrap(), record: record.clone() };

    // A review alone writes nothing; an inconsistent record never becomes a review.
    let scope = || store.capture_activity_scope(workspace, thread).unwrap();
    drop(scope().review_agent_run(&store, entry.clone()).unwrap());
    let broken = AgentRunActivity { record: AgentRunRecord { model_turns: 99, ..record.clone() }, ..entry.clone() };
    assert!(matches!(scope().review_agent_run(&store, broken),
        Err(WorkspaceStoreError::Command(WorkspaceError::InvalidActivity))));
    assert_eq!(fs::read(&snapshot).unwrap(), original);

    let review = scope().review_agent_run(&store, entry.clone()).unwrap();
    let stale = scope().review_agent_run(&store, entry.clone()).unwrap();
    assert_eq!(store.append_approved_agent_run(review.approve()).unwrap(), WorkspaceChange::Updated);
    // The second approval was captured at the old revision and is refused.
    assert!(matches!(store.append_approved_agent_run(stale.approve()), Err(WorkspaceStoreError::StaleState)));
    let saved = fs::read(&snapshot).unwrap();

    let reopened = WorkspaceStore::open(scratch.path()).unwrap();
    let chat = reopened.state().thread(workspace, thread).unwrap();
    assert_eq!(chat.agent_runs(), &[entry.clone()]);
    assert!(chat.activity().is_empty());
    assert_eq!(chat.messages().len(), 2);
    let json: Value = serde_json::from_slice(&saved).unwrap();
    assert_eq!(json["schema"], 3);
    let stored = &json["state"]["workspaces"][0]["threads"][0]["agent_runs"][0];
    assert_eq!(stored["record"]["end"], "completed");
    assert_eq!(stored["record"]["edit"], "applied_verified");
    assert_eq!(stored["record"]["tools"], json!(["read", "propose_edit"]));
    assert!(!stored.to_string().contains("기존"));

    // The same run is recorded once; a different record under its ID conflicts.
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let again = store.capture_activity_scope(workspace, thread).unwrap().review_agent_run(&store, entry.clone()).unwrap();
    assert_eq!(store.append_approved_agent_run(again.approve()).unwrap(), WorkspaceChange::Unchanged);
    let changed = AgentRunActivity { record: AgentRunRecord { end: RunEnd::Cancelled, ..record.clone() }, ..entry.clone() };
    let conflict = store.capture_activity_scope(workspace, thread).unwrap().review_agent_run(&store, changed).unwrap();
    assert!(matches!(store.append_approved_agent_run(conflict.approve()),
        Err(WorkspaceStoreError::Command(WorkspaceError::ActivityConflict))));
    assert_eq!(fs::read(&snapshot).unwrap(), saved);

    // An agent run in a schema 2 snapshot is refused instead of being read by an older format.
    let mut downgraded = json.clone();
    downgraded["schema"] = json!(2);
    fs::write(&snapshot, serde_json::to_vec(&downgraded).unwrap()).unwrap();
    assert!(matches!(WorkspaceStore::open(scratch.path()), Err(WorkspaceStoreError::CorruptSnapshot)));
    fs::write(&snapshot, &saved).unwrap();
    assert!(WorkspaceStore::open(scratch.path()).is_ok());
    println!("agent run record: review writes nothing, one approval appends once in schema 3, stale and conflicting approvals refused");
}
