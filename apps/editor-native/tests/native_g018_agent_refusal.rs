#![cfg(windows)]
//! G018: an AI agent run that is asked for a feature it cannot carry out ends as a refusal.
//! It never presents the model's words as a success, and the document stays as it was.
//! The model is an injected scripted port, so no network or provider is involved.

use std::{cell::{Cell, RefCell}, collections::VecDeque, path::PathBuf, time::Duration};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, TextPosition, TextRange, open,
    agent_context::{AgentAction, AgentInstruction, MAX_ANSWER_CHARACTERS, RunLimits, WireError, decode_action, step_tool_parameters},
    agent_loop::{AgentLoop, UNCHANGED_ANSWER, drive},
    agent_ports::{AgentModelPort, ApprovedDocumentSession},
    agent_run_record::{RunEdit, RunEnd, ToolKind},
    model_runtime::{Cancellation, ModelFailure},
};
use serde_json::json;

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const BODY: &str = "앞 문장 가운데 끝";
const NEIGHBOR: &str = "PRIVATE_NEIGHBOR 이웃 문단";
const TARGET: &str = "가운데";
const REPLACEMENT: &str = "한가운데";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const TAB: u64 = 7;
const TIMEOUT: Duration = Duration::from_secs(5);
const REASON: &str = "표 삽입은 문구 편집이 아니어서 할 수 없습니다.";
const CLAIM: &str = "표를 넣었습니다.";

struct Fixture {
    editor: Jueony,
    version: DocumentVersion,
    file: PathBuf,
    original: Vec<u8>,
    _scratch: tempfile::TempDir,
}

fn open_fixture(format: DocumentFormat) -> Fixture {
    let scratch = tempfile::tempdir().unwrap();
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let filled = seed.paste_body(blank, at, at, &format!("{BODY}\n{NEIGHBOR}")).unwrap().version;
    let file = scratch.path().join(match format {
        DocumentFormat::Hwp => "refusal.hwp",
        DocumentFormat::Hwpx => "refusal.hwpx",
    });
    let original = seed.encode_document(filled, format).unwrap();
    std::fs::write(&file, &original).unwrap();
    let mut editor = open();
    let version = editor.open_file(file.clone()).unwrap();
    Fixture { editor, version, file, original, _scratch: scratch }
}

fn target() -> TextRange {
    let start = BODY.find(TARGET).unwrap();
    TextRange { paragraph: FIRST, bytes: start..start + TARGET.len() }
}

fn read_target() -> Result<String, ModelFailure> {
    let start = BODY[..target().bytes.start].chars().count();
    Ok(json!({ "action": "read", "paragraph": FIRST, "start": start, "count": TARGET.chars().count() }).to_string())
}

fn propose(replacement: &str) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "propose_edit", "replacement": replacement }).to_string())
}

fn complete(answer: &str) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "complete", "answer": answer }).to_string())
}

fn unsupported(reason: &str) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "unsupported", "answer": reason }).to_string())
}

/// A command the editor has elsewhere but the agent protocol does not carry.
fn foreign_command() -> Result<String, ModelFailure> {
    Ok(json!({ "action": "insert_table", "rows": 2, "columns": 2 }).to_string())
}

struct ScriptedModel {
    replies: RefCell<VecDeque<Result<String, ModelFailure>>>,
    payloads: RefCell<Vec<String>>,
}

impl ScriptedModel {
    fn new(replies: impl IntoIterator<Item = Result<String, ModelFailure>>) -> Self {
        Self { replies: RefCell::new(replies.into_iter().collect()), payloads: RefCell::default() }
    }

    fn turns(&self) -> usize {
        self.payloads.borrow().len()
    }

    fn unused(&self) -> usize {
        self.replies.borrow().len()
    }
}

impl AgentModelPort for ScriptedModel {
    fn turn(&self, payload: &str, _cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        assert_eq!(timeout, TIMEOUT);
        self.payloads.borrow_mut().push(payload.to_owned());
        self.replies.borrow_mut().pop_front().expect("the run asked for a turn the script does not have")
    }
}

fn run_script(fixture: &mut Fixture, model: &ScriptedModel, approve: bool) -> (AgentLoop, usize) {
    let reviews = Cell::new(0);
    let mut run = AgentLoop::new(AgentInstruction::new("이 자리에 2×2 표를 넣어 주세요.").unwrap(), BODY, target(),
        RunLimits::DEFAULT, TAB).unwrap();
    let mut session = ApprovedDocumentSession::new(&mut fixture.editor, fixture.version, vec![target()], |preview| {
        assert_eq!((preview.before, preview.range), (TARGET, &target()));
        reviews.set(reviews.get() + 1);
        approve
    }).unwrap();
    let end = drive(&mut run, &mut session, model, &Cancellation::default(), TIMEOUT, TAB, || true);
    assert_eq!(run.end(), Some(end));
    (run, reviews.get())
}

fn assert_unchanged(fixture: &mut Fixture) {
    assert_eq!(fixture.editor.paragraph(fixture.version, FIRST), Ok(BODY));
    assert_eq!(fixture.editor.paragraph(fixture.version, SECOND), Ok(NEIGHBOR));
    assert_eq!(fixture.editor.undo(fixture.version), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
}

/// What a window would show: the presented answer and the status line must both read as a refusal.
fn assert_reads_as_refusal(run: &AgentLoop) {
    let record = run.record().unwrap();
    assert!(record.is_consistent(), "{record:?}");
    assert_eq!((record.end, record.edit), (RunEnd::Unsupported, RunEdit::None));
    assert!(!record.tools.contains(&ToolKind::ProposeEdit));
    let refusal = RunEnd::Unsupported.describe();
    assert!(refusal.contains("지원하지 않는") && refusal.contains("바꾸지 않고"), "{refusal}");
    assert_ne!(refusal, RunEnd::Completed.describe());
    assert!(record.summary().contains(refusal), "{}", record.summary());
    assert!(!record.summary().contains(RunEnd::Completed.describe()), "{}", record.summary());
    if let Some(shown) = run.presented_answer() {
        assert!(shown.starts_with(refusal), "{shown}");
    }
}

#[test]
fn g018_agent_command_outside_the_protocol_ends_as_a_refusal_without_a_change_in_both_formats() {
    for format in FORMATS {
        for script in [vec![foreign_command()], vec![read_target(), foreign_command()]] {
            let turns = script.len();
            let mut fixture = open_fixture(format);
            let model = ScriptedModel::new(script);
            let (run, reviews) = run_script(&mut fixture, &model, true);
            assert_eq!((run.end(), reviews, model.turns(), model.unused()), (Some(RunEnd::Unsupported), 0, turns, 0));
            assert!(run.committed().is_none());
            // The foreign command carried no reason, so there are no model words to show at all.
            assert_eq!((run.answer(), run.presented_answer()), (None, None));
            assert_reads_as_refusal(&run);
            assert_unchanged(&mut fixture);
        }
        println!("{format:?}: a foreign command ends Unsupported with no review, no edit and an untouched file");
    }
}

#[test]
fn g018_agent_unsupported_reply_shows_the_refusal_with_its_reason_in_both_formats() {
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([unsupported(REASON)]);
        let (run, reviews) = run_script(&mut fixture, &model, true);
        assert_eq!((run.end(), reviews, model.turns()), (Some(RunEnd::Unsupported), 0, 1));
        // The protocol the model received offers the refusal step.
        assert!(model.payloads.borrow()[0].contains(r#"{"action":"unsupported","answer":"#));
        assert_eq!(run.answer(), Some(REASON));
        assert_eq!(run.presented_answer(),
            Some(format!("{} 모델이 밝힌 이유: {REASON}", RunEnd::Unsupported.describe())));
        assert_reads_as_refusal(&run);
        assert_unchanged(&mut fixture);
        println!("{format:?}: the model's refusal is shown after the editor's own refusal sentence");
    }
}

#[test]
fn g018_agent_completion_without_an_edit_never_reads_as_a_success_in_both_formats() {
    for format in FORMATS {
        // The model claims a table it could not insert. Nothing was proposed or committed.
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([read_target(), complete(CLAIM)]);
        let (run, reviews) = run_script(&mut fixture, &model, true);
        assert_eq!((run.end(), reviews), (Some(RunEnd::Completed), 0));
        assert!(run.committed().is_none());
        let shown = run.presented_answer().unwrap();
        assert!(shown.starts_with(UNCHANGED_ANSWER), "{shown}");
        assert!(shown.ends_with(CLAIM) && shown != CLAIM, "{shown}");
        let record = run.record().unwrap();
        assert!(record.is_consistent() && !record.edit.changed_document(), "{record:?}");
        assert_unchanged(&mut fixture);

        // A declined proposal ends without any model words to present.
        let mut declined = open_fixture(format);
        let model = ScriptedModel::new([read_target(), propose(REPLACEMENT)]);
        let (run, reviews) = run_script(&mut declined, &model, false);
        assert_eq!((run.end(), reviews, run.presented_answer()), (Some(RunEnd::EditDeclined), 1, None));
        assert_unchanged(&mut declined);
        println!("{format:?}: a completion with no committed edit is prefixed as unchanged");
    }
}

#[test]
fn g018_agent_answer_after_a_committed_edit_is_shown_as_written_and_a_late_refusal_is_out_of_sequence() {
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([read_target(), propose(REPLACEMENT), complete("한 낱말을 다듬었습니다.")]);
        let (run, reviews) = run_script(&mut fixture, &model, true);
        assert_eq!((run.end(), reviews), (Some(RunEnd::Completed), 1));
        assert!(run.committed().is_some_and(|applied| applied.verified()));
        assert_eq!(run.presented_answer().as_deref(), Some("한 낱말을 다듬었습니다."));

        // Once the edit is in the document the model may only describe it.
        for late in [unsupported(REASON), foreign_command()] {
            let mut fixture = open_fixture(format);
            let model = ScriptedModel::new([read_target(), propose(REPLACEMENT), late]);
            let (run, _) = run_script(&mut fixture, &model, true);
            let end = run.end().unwrap();
            assert!(matches!(end, RunEnd::InvalidSequence | RunEnd::InvalidResponse), "{end:?}");
            assert!(run.committed().is_some());
            assert_eq!(run.presented_answer(), None);
            assert!(run.record().unwrap().is_consistent());
        }
        println!("{format:?}: a committed run shows its answer; a refusal after the commit is not accepted");
    }
}

#[test]
fn g018_agent_wire_reads_the_unsupported_step_like_a_completion() {
    assert_eq!(decode_action(r#"{"action":"unsupported","answer":" 표는 넣을 수 없습니다. "}"#),
        Ok(AgentAction::Unsupported { reason: Some("표는 넣을 수 없습니다.".into()) }));
    assert_eq!(decode_action(r#"{"action":"unsupported"}"#), Ok(AgentAction::Unsupported { reason: None }));
    assert_eq!(decode_action(&json!({
        "action": "unsupported", "section": null, "offset": null, "paragraph": null,
        "start": null, "count": null, "replacement": null, "answer": REASON,
    }).to_string()), Ok(AgentAction::Unsupported { reason: Some(REASON.into()) }));
    for (reply, expected) in [
        (r#"{"action":"unsupported","replacement":"가"}"#, WireError::FieldMismatch),
        (r#"{"action":"unsupported","answer":"제어\u0007문자"}"#, WireError::InvalidText),
        // A foreign command is unknown whatever fields it carries; a known step with a foreign
        // field is still malformed.
        (r#"{"action":"insert_table","rows":2}"#, WireError::UnknownAction),
        (r#"{"action":"insert_table"}"#, WireError::UnknownAction),
        (r#"{"action":"unsupported","rows":2}"#, WireError::Malformed),
        (r#"{"action":"insert_table"}{"action":"insert_table"}"#, WireError::Malformed),
        (r#"[{"action":"insert_table"}]"#, WireError::Malformed),
        (r#"{"action":7}"#, WireError::Malformed),
    ] {
        assert_eq!(decode_action(reply), Err(expected), "{reply}");
    }
    let long = json!({ "action": "unsupported", "answer": "가".repeat(MAX_ANSWER_CHARACTERS + 1) }).to_string();
    assert_eq!(decode_action(&long), Err(WireError::InvalidText));
    let schema = step_tool_parameters();
    assert!(schema["properties"]["action"]["enum"].as_array().unwrap().contains(&json!("unsupported")));
}
