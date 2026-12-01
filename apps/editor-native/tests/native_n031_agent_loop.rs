#![cfg(windows)]

use std::{cell::{Cell, RefCell}, collections::VecDeque, path::PathBuf, time::Duration};

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextPosition, TextRange, open,
    agent_context::{AgentInstruction, RunLimits},
    agent_loop::{AgentLoop, LoopStep, StartError, TurnRefusal, drive},
    agent_ports::{
        AgentModelPort, AppliedEdit, ApprovedDocumentSession, ApprovedReadFacade, DocumentReadFacade, EditResolution,
        TextStamp,
    },
    agent_run_record::{RunEdit, RunEnd, RunRecordPort, SessionRunRecords, ToolKind},
    document_context::ApprovedDocumentContext,
    document_read_loop::ModelPlanApproval,
    model_runtime::{Cancellation, ModelFailure},
};
use serde_json::json;

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const SECOND: Paragraph = Paragraph { section: 0, index: 1 };
const BODY: &str = "앞 문장 🧩 가운데 e\u{301} 끝";
const NEIGHBOR: &str = "PRIVATE_NEIGHBOR 이웃 문단";
const TARGET: &str = "가운데";
const REPLACEMENT: &str = "한가운데";
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const TAB: u64 = 7;
const TIMEOUT: Duration = Duration::from_secs(5);
const UNAVAILABLE: ModelFailure = ModelFailure::HttpStatus(503);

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
        DocumentFormat::Hwp => "loop.hwp",
        DocumentFormat::Hwpx => "loop.hwpx",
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

fn first_character() -> usize {
    BODY[..target().bytes.start].chars().count()
}

fn new_run(limits: RunLimits) -> AgentLoop {
    AgentLoop::new(AgentInstruction::new("이 낱말을 다듬어 주세요.").unwrap(), BODY, target(), limits, TAB).unwrap()
}

fn read(start: usize, count: usize) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "read", "paragraph": FIRST, "start": start, "count": count }).to_string())
}

fn read_target() -> Result<String, ModelFailure> {
    read(first_character(), TARGET.chars().count())
}

fn propose(replacement: &str) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "propose_edit", "replacement": replacement }).to_string())
}

fn complete(answer: &str) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "complete", "answer": answer }).to_string())
}

struct ScriptedModel {
    replies: RefCell<VecDeque<Result<String, ModelFailure>>>,
    payloads: RefCell<Vec<String>>,
    cancel_during_turn: Cell<Option<usize>>,
}

impl ScriptedModel {
    fn new(replies: impl IntoIterator<Item = Result<String, ModelFailure>>) -> Self {
        Self { replies: RefCell::new(replies.into_iter().collect()), payloads: RefCell::default(), cancel_during_turn: Cell::new(None) }
    }

    fn turns(&self) -> usize {
        self.payloads.borrow().len()
    }

    fn unused(&self) -> usize {
        self.replies.borrow().len()
    }
}

impl AgentModelPort for ScriptedModel {
    fn turn(&self, payload: &str, cancellation: &Cancellation, timeout: Duration) -> Result<String, ModelFailure> {
        assert_eq!(timeout, TIMEOUT);
        if self.cancel_during_turn.get() == Some(self.turns()) {
            cancellation.cancel();
        }
        self.payloads.borrow_mut().push(payload.to_owned());
        self.replies.borrow_mut().pop_front().expect("the run asked for a turn the script does not have")
    }
}

/// Runs one scripted loop to its end with the given reviewer decision.
fn run_script(
    fixture: &mut Fixture, limits: RunLimits, model: &ScriptedModel, approve: bool, cancellation: &Cancellation,
) -> (AgentLoop, usize) {
    let reviews = Cell::new(0);
    let mut run = new_run(limits);
    let mut session = ApprovedDocumentSession::new(&mut fixture.editor, fixture.version, vec![target()], |preview| {
        assert_eq!((preview.before, preview.range), (TARGET, &target()));
        reviews.set(reviews.get() + 1);
        approve
    }).unwrap();
    let end = drive(&mut run, &mut session, model, cancellation, TIMEOUT, TAB, || true);
    assert_eq!(run.end(), Some(end));
    (run, reviews.get())
}

fn assert_unchanged(fixture: &mut Fixture) {
    assert_eq!(fixture.editor.paragraph(fixture.version, FIRST), Ok(BODY));
    assert_eq!(fixture.editor.paragraph(fixture.version, SECOND), Ok(NEIGHBOR));
    assert_eq!(fixture.editor.undo(fixture.version), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
}

#[test]
fn n031_agent_loop_observes_acts_once_and_verifies_in_both_formats() {
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([read_target(), propose(REPLACEMENT), complete("한 낱말을 다듬었습니다.")]);
        let (run, reviews) = run_script(&mut fixture, RunLimits::DEFAULT, &model, true, &Cancellation::default());
        assert_eq!(run.end(), Some(RunEnd::Completed));
        assert_eq!(run.answer(), Some("한 낱말을 다듬었습니다."));
        assert_eq!((reviews, model.turns(), model.unused()), (1, 3, 0));

        // Observe: the first request carries the address, the second only the approved text.
        let payloads = model.payloads.borrow();
        assert!(payloads[0].contains(r#""kind":"start""#) && !payloads[0].contains(TARGET));
        assert!(payloads[1].contains(r#""kind":"read""#) && payloads[1].contains(TARGET));
        // Verify: the last request reports the read-back result and no document text.
        assert!(payloads[2].contains(r#""kind":"applied""#) && payloads[2].contains(r#""verified":true"#));
        assert!(!payloads[2].contains(TARGET) && !payloads[2].contains(REPLACEMENT));
        for payload in payloads.iter() {
            assert!(!payload.contains("PRIVATE_NEIGHBOR") && !payload.contains("앞 문장") && !payload.contains("loop.hw"));
        }

        // Act: exactly one committed edit, read back as approved.
        let applied = run.committed().unwrap().clone();
        assert!(applied.verified());
        assert_eq!((applied.original, &applied.range), (fixture.version, &target()));
        assert_eq!((applied.before, applied.approved), (TextStamp::of(TARGET), TextStamp::of(REPLACEMENT)));
        let expected = BODY.replace(TARGET, REPLACEMENT);
        assert_eq!(fixture.editor.paragraph(applied.applied, FIRST), Ok(expected.as_str()));
        assert_eq!(fixture.editor.paragraph(applied.applied, SECOND), Ok(NEIGHBOR));

        let record = run.record().unwrap();
        assert!(record.is_consistent());
        assert_eq!((record.model_turns, record.tools.as_slice(), record.edit, record.replanned),
            (3, [ToolKind::Read, ToolKind::ProposeEdit].as_slice(), RunEdit::AppliedVerified, false));
        assert_eq!(record.read_characters, TARGET.chars().count());
        assert_eq!(record.input_characters, payloads.iter().map(|payload| payload.chars().count()).sum::<usize>());
        let mut records = SessionRunRecords::default();
        assert_eq!(records.record(&record), Ok(()));

        // The whole run is one undo unit and the file on disk was never written.
        let undone = fixture.editor.undo(applied.applied).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: address-only start, approved read, one reviewed commit, verified read-back, one undo");
    }
}

#[test]
fn n031_agent_loop_closes_without_change_on_refusals_and_limits_in_both_formats() {
    let turns = |model_turns| RunLimits { model_turns, ..RunLimits::DEFAULT };
    let first = first_character();
    for format in FORMATS {
        // (script, limits, reviewer answer, expected end, expected reviews, expected model turns)
        let cases: Vec<(Vec<Result<String, ModelFailure>>, RunLimits, bool, RunEnd, usize, usize)> = vec![
            (vec![read_target(), propose(REPLACEMENT)], RunLimits::DEFAULT, false, RunEnd::EditDeclined, 1, 2),
            (vec![propose(REPLACEMENT)], RunLimits::DEFAULT, true, RunEnd::UnreadEdit, 0, 1),
            (vec![read(first, 2), propose(REPLACEMENT)], RunLimits::DEFAULT, true, RunEnd::UnreadEdit, 0, 2),
            (vec![read(first - 1, 2)], RunLimits::DEFAULT, true, RunEnd::OutsideScope, 0, 1),
            (vec![read(first + 1, 3)], RunLimits::DEFAULT, true, RunEnd::OutsideScope, 0, 1),
            (vec![read(first, 0)], RunLimits::DEFAULT, true, RunEnd::OutsideScope, 0, 1),
            (vec![Ok(json!({ "action": "read", "paragraph": SECOND, "start": 0, "count": 2 }).to_string())],
                RunLimits::DEFAULT, true, RunEnd::OutsideScope, 0, 1),
            (vec![Ok(json!({ "action": "list", "section": 1, "offset": 0 }).to_string())],
                RunLimits::DEFAULT, true, RunEnd::OutsideScope, 0, 1),
            (vec![read(first, 1), read(first, 1)], RunLimits::DEFAULT, true, RunEnd::Duplicate, 0, 2),
            (vec![read(first, 1), read(first + 1, 1)], RunLimits { tool_calls: 1, ..RunLimits::DEFAULT }, true, RunEnd::ToolLimit, 0, 2),
            (vec![read(first, 1), read(first + 1, 1)], turns(2), true, RunEnd::TurnLimit, 0, 2),
            (vec![], RunLimits { input_characters: 10, ..RunLimits::DEFAULT }, true, RunEnd::InputLimit, 0, 0),
            (vec![Ok("가운데를 다듬었습니다.".into())], RunLimits::DEFAULT, true, RunEnd::InvalidResponse, 0, 1),
            // G018: an action outside the protocol is a command the run cannot carry out.
            (vec![Ok(json!({ "action": "replace_body_text", "slot": 0, "replacement": "가" }).to_string())],
                RunLimits::DEFAULT, true, RunEnd::Unsupported, 0, 1),
            (vec![Err(ModelFailure::Refused)], RunLimits::DEFAULT, true, RunEnd::Refused, 0, 1),
            (vec![Err(ModelFailure::TimedOut)], RunLimits::DEFAULT, true, RunEnd::RequestFailed, 0, 1),
            (vec![Err(ModelFailure::Cancelled)], RunLimits::DEFAULT, true, RunEnd::Cancelled, 0, 1),
            (vec![Err(UNAVAILABLE), read_target(), Err(UNAVAILABLE)], RunLimits::DEFAULT, true, RunEnd::RetryLimit, 0, 3),
            (vec![complete("바꿀 곳이 없습니다.")], RunLimits::DEFAULT, true, RunEnd::Completed, 0, 1),
        ];
        let count = cases.len();
        for (index, (script, limits, approve, expected, reviews, model_turns)) in cases.into_iter().enumerate() {
            let mut fixture = open_fixture(format);
            let model = ScriptedModel::new(script);
            let (run, asked) = run_script(&mut fixture, limits, &model, approve, &Cancellation::default());
            assert_eq!((run.end(), asked, model.turns(), model.unused()), (Some(expected), reviews, model_turns, 0), "case {index}");
            assert!(run.committed().is_none(), "case {index}");
            let record = run.record().unwrap();
            assert!(record.is_consistent() && !record.edit.changed_document(), "case {index}: {record:?}");
            assert_eq!(record.model_turns, model_turns, "case {index}");
            for payload in model.payloads.borrow().iter() {
                assert!(!payload.contains("PRIVATE_NEIGHBOR"), "case {index}");
            }
            assert_unchanged(&mut fixture);
        }

        // A stop requested before the first request sends nothing.
        let mut fixture = open_fixture(format);
        let stopped = Cancellation::default();
        stopped.cancel();
        let model = ScriptedModel::new([]);
        let (run, _) = run_script(&mut fixture, RunLimits::DEFAULT, &model, true, &stopped);
        assert_eq!((run.end(), model.turns()), (Some(RunEnd::Cancelled), 0));
        // A stop that arrives with the reply discards the reply before any tool runs.
        let model = ScriptedModel::new([read_target()]);
        model.cancel_during_turn.set(Some(0));
        let (run, _) = run_script(&mut fixture, RunLimits::DEFAULT, &model, true, &Cancellation::default());
        assert_eq!((run.end(), run.record().unwrap().read_characters), (Some(RunEnd::Cancelled), 0));
        // A declined replan ends the run with the one failed request on record.
        let model = ScriptedModel::new([Err(UNAVAILABLE)]);
        let mut run = new_run(RunLimits::DEFAULT);
        let mut session = ApprovedDocumentSession::new(&mut fixture.editor, fixture.version, vec![target()], |_| true).unwrap();
        assert_eq!(drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || false), RunEnd::Cancelled);
        assert_eq!((model.turns(), run.record().unwrap().replanned), (1, true));
        assert_unchanged(&mut fixture);
        println!("{format:?}: {count} refusals, limits and failures plus three stops left text, history and file unchanged");
    }
}

#[test]
fn n031_agent_loop_keeps_one_commit_when_the_run_stops_after_it_in_both_formats() {
    for format in FORMATS {
        // (script after the commit, limits, expected end, expected model turns)
        for (after, limits, expected, model_turns) in [
            (vec![Err(UNAVAILABLE)], RunLimits::DEFAULT, RunEnd::RequestFailed, 3),
            (vec![Err(ModelFailure::Cancelled)], RunLimits::DEFAULT, RunEnd::Cancelled, 3),
            (vec![propose("두 번째 제안")], RunLimits::DEFAULT, RunEnd::InvalidSequence, 3),
            (vec![read_target()], RunLimits::DEFAULT, RunEnd::InvalidSequence, 3),
            (vec![], RunLimits { model_turns: 2, ..RunLimits::DEFAULT }, RunEnd::TurnLimit, 2),
        ] {
            let mut fixture = open_fixture(format);
            let script: Vec<_> = [read_target(), propose(REPLACEMENT)].into_iter().chain(after).collect();
            let model = ScriptedModel::new(script);
            let (run, reviews) = run_script(&mut fixture, limits, &model, true, &Cancellation::default());
            assert_eq!((run.end(), reviews, model.turns(), model.unused()), (Some(expected), 1, model_turns, 0));
            assert_eq!(run.answer(), None);

            // The commit and its receipt survive the stop, and nothing was applied twice.
            let applied = run.committed().unwrap().clone();
            assert!(applied.verified());
            let record = run.record().unwrap();
            assert!(record.is_consistent());
            assert_eq!((record.edit, record.replanned), (RunEdit::AppliedVerified, false));
            assert_eq!(record.tools.iter().filter(|tool| **tool == ToolKind::ProposeEdit).count(), 1);
            let expected_text = BODY.replace(TARGET, REPLACEMENT);
            assert_eq!(fixture.editor.paragraph(applied.applied, FIRST), Ok(expected_text.as_str()));
            let undone = fixture.editor.undo(applied.applied).unwrap();
            assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
            assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        }
        println!("{format:?}: provider failure, stop, second edit, further read and turn limit after the commit kept one undoable edit");
    }
}

#[test]
fn n031_agent_loop_steps_reject_stale_documents_replays_and_unverified_commits() {
    assert_eq!(AgentLoop::new(AgentInstruction::new("요청").unwrap(), BODY, target(),
        RunLimits { model_turns: 1, ..RunLimits::DEFAULT }, TAB).err(), Some(StartError::InvalidLimits));
    for bytes in [0..0, 1..4, 0..BODY.len() + 1] {
        let range = TextRange { paragraph: FIRST, bytes };
        assert_eq!(AgentLoop::new(AgentInstruction::new("요청").unwrap(), BODY, range, RunLimits::DEFAULT, TAB).err(),
            Some(StartError::InvalidScope));
    }

    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let version = fixture.version;
        let initial = ModelPlanApproval::Initial;
        let context = |editor: &Jueony| ApprovedDocumentContext::from_user_approval(editor, version, vec![target()]).unwrap();
        let reply = read_target().unwrap();

        // The same reply delivered twice runs the tool once and then closes the run.
        let mut approved = context(&fixture.editor);
        let mut facade = ApprovedReadFacade::new(&fixture.editor, &mut approved);
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        assert_eq!(run.begin_turn(&facade, false, TAB, Duration::ZERO, initial), Err(TurnRefusal::Ended(RunEnd::InvalidSequence)));
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        assert_eq!(run.receive_reply(&mut facade, false, TAB, Ok(&reply)), LoopStep::Observed(ToolKind::Read));
        assert_eq!(run.progress().read_characters, 3);
        assert_eq!(run.receive_reply(&mut facade, false, TAB, Ok(&reply)), LoopStep::Finished(RunEnd::InvalidSequence));
        assert_eq!(facade.characters_read(), 3);
        // A closed run answers every later call with the same end.
        assert_eq!(run.edit_resolved(EditResolution::Declined), LoopStep::Finished(RunEnd::InvalidSequence));
        assert_eq!(run.cancel(), RunEnd::InvalidSequence);

        // A replan needs the explicit approval, and an approval without a failure is refused.
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        assert_eq!(run.receive_reply(&mut facade, false, TAB, Err(UNAVAILABLE)), LoopStep::ReplanAvailable);
        assert_eq!(run.begin_turn(&facade, false, TAB, Duration::ZERO, initial), Err(TurnRefusal::ReplanApprovalRequired));
        assert!(run.begin_turn(&facade, false, TAB, Duration::ZERO, ModelPlanApproval::Replan).is_ok());
        let mut run = new_run(RunLimits::DEFAULT);
        assert_eq!(run.begin_turn(&facade, false, TAB, Duration::ZERO, ModelPlanApproval::Replan),
            Err(TurnRefusal::Ended(RunEnd::InvalidSequence)));

        // Time and tab are checked before anything is sent.
        let mut run = new_run(RunLimits::DEFAULT);
        assert_eq!(run.begin_turn(&facade, false, TAB, Duration::from_secs(180), initial), Err(TurnRefusal::Ended(RunEnd::TimeLimit)));
        let mut run = new_run(RunLimits::DEFAULT);
        assert_eq!(run.begin_turn(&facade, false, TAB + 1, Duration::ZERO, initial), Err(TurnRefusal::Ended(RunEnd::Stale)));
        assert_eq!(run.record().unwrap().model_turns, 0);

        // An unverified commit ends the run at once: no further request and no retry.
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        run.receive_reply(&mut facade, false, TAB, Ok(&reply));
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        let LoopStep::EditProposed(edit) = run.receive_reply(&mut facade, false, TAB, Ok(&propose(REPLACEMENT).unwrap()))
        else { panic!("a fully read range must accept one proposal") };
        assert_eq!((&edit.range, edit.replacement.as_str()), (&target(), REPLACEMENT));
        assert!(run.is_awaiting_edit());
        // While the proposal waits for review the run sends nothing.
        assert_eq!(run.begin_turn(&facade, false, TAB, Duration::ZERO, initial), Err(TurnRefusal::Ended(RunEnd::InvalidSequence)));
        let unread_receipt = |read_back| AppliedEdit {
            original: version, applied: version, range: target(), before: TextStamp::of(TARGET),
            approved: TextStamp::of(REPLACEMENT), read_back,
        };
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        // The context already holds the read from above, so the proposal is covered.
        let LoopStep::EditProposed(_) = run.receive_reply(&mut facade, false, TAB, Ok(&propose(REPLACEMENT).unwrap()))
        else { panic!("read coverage belongs to the approved context") };
        assert_eq!(run.edit_resolved(EditResolution::Applied(unread_receipt(None))), LoopStep::Finished(RunEnd::Unverified));
        assert_eq!(run.begin_turn(&facade, false, TAB, Duration::ZERO, initial), Err(TurnRefusal::Ended(RunEnd::Unverified)));
        let record = run.record().unwrap();
        assert!(record.is_consistent());
        assert_eq!((record.edit, record.model_turns), (RunEdit::AppliedUnverified, 1));
        // A receipt for a different text or range does not verify this proposal either.
        for receipt in [
            unread_receipt(Some(TextStamp::of("다른 문구"))),
            AppliedEdit { range: TextRange { paragraph: SECOND, bytes: 0..3 }, ..unread_receipt(Some(TextStamp::of(REPLACEMENT))) },
        ] {
            let mut run = new_run(RunLimits::DEFAULT);
            run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
            run.receive_reply(&mut facade, false, TAB, Ok(&propose(REPLACEMENT).unwrap()));
            assert_eq!(run.edit_resolved(EditResolution::Applied(receipt)), LoopStep::Finished(RunEnd::Unverified));
        }
        // An approved no-op completes without a commit, and a host stop leaves a consistent record.
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        run.receive_reply(&mut facade, false, TAB, Ok(&propose(REPLACEMENT).unwrap()));
        assert_eq!(run.edit_resolved(EditResolution::Unchanged), LoopStep::Finished(RunEnd::Completed));
        assert_eq!(run.record().unwrap().edit, RunEdit::Unchanged);
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&facade, false, TAB, Duration::ZERO, initial).unwrap();
        run.receive_reply(&mut facade, false, TAB, Ok(&propose(REPLACEMENT).unwrap()));
        assert_eq!(run.mark_stale(), RunEnd::Stale);
        assert!(run.record().unwrap().is_consistent());
        assert_eq!(run.edit_resolved(EditResolution::Declined), LoopStep::Finished(RunEnd::Stale));

        // A manual edit while a reply is pending makes the reply stale before any tool runs.
        let mut approved = context(&fixture.editor);
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&ApprovedReadFacade::new(&fixture.editor, &mut approved), false, TAB, Duration::ZERO, initial).unwrap();
        let end = NEIGHBOR.len();
        let edited = fixture.editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: SECOND, bytes: end..end }, replacement: " 수동 편집",
        }).unwrap();
        let mut stale = ApprovedReadFacade::new(&fixture.editor, &mut approved);
        assert_eq!(run.receive_reply(&mut stale, false, TAB, Ok(&reply)), LoopStep::Finished(RunEnd::Stale));
        assert_eq!(stale.characters_read(), 0);
        assert_eq!(fixture.editor.paragraph(edited, FIRST), Ok(BODY));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: duplicate delivery, replan gate, time, tab, unverified and foreign receipts, no-op, host stop and stale reply closed");
    }
}

fn second_target() -> TextRange {
    let start = NEIGHBOR.find("이웃").unwrap();
    TextRange { paragraph: SECOND, bytes: start..start + "이웃".len() }
}

fn read_second() -> Result<String, ModelFailure> {
    let start = NEIGHBOR[..second_target().bytes.start].chars().count();
    Ok(json!({ "action": "read", "paragraph": SECOND, "start": start, "count": 2 }).to_string())
}

fn propose_both(first: &str, second: &str) -> Result<String, ModelFailure> {
    Ok(json!({ "action": "propose_edit", "edits": [
        { "slot": 0, "replacement": first }, { "slot": 1, "replacement": second },
    ] }).to_string())
}

fn two_range_run(limits: RunLimits) -> AgentLoop {
    AgentLoop::with_ranges(
        AgentInstruction::new("두 낱말을 다듬어 주세요.").unwrap(),
        &[(BODY, target()), (NEIGHBOR, second_target())], limits, TAB,
    ).unwrap()
}

#[test]
fn n031_agent_loop_edits_two_paragraphs_as_one_undo_in_both_formats() {
    // Overlapping or oversized range sets never start a run.
    let overlapping = TextRange { paragraph: FIRST, bytes: target().bytes.start..target().bytes.end + 1 };
    assert_eq!(AgentLoop::with_ranges(AgentInstruction::new("요청").unwrap(),
        &[(BODY, target()), (BODY, overlapping)], RunLimits::DEFAULT, TAB).err(), Some(StartError::InvalidScope));
    assert_eq!(AgentLoop::with_ranges(AgentInstruction::new("요청").unwrap(), &[], RunLimits::DEFAULT, TAB).err(),
        Some(StartError::InvalidScope));

    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([
            read_target(), read_second(), propose_both(REPLACEMENT, "옆집"), complete("두 곳을 고쳤습니다."),
        ]);
        let mut run = two_range_run(RunLimits::DEFAULT);
        let reviews = RefCell::new(Vec::new());
        let mut session = ApprovedDocumentSession::new(
            &mut fixture.editor, fixture.version, vec![target(), second_target()], |preview| {
                reviews.borrow_mut().push((preview.before.to_owned(), preview.after.to_owned()));
                true
            },
        ).unwrap();
        let end = drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || true);
        assert_eq!((end, run.answer()), (RunEnd::Completed, Some("두 곳을 고쳤습니다.")));
        assert_eq!(*reviews.borrow(), [(TARGET.to_owned(), REPLACEMENT.to_owned()), ("이웃".to_owned(), "옆집".to_owned())]);

        // Both scopes are disclosed by address only, and only approved text is sent.
        let payloads = model.payloads.borrow();
        assert!(payloads[0].contains(r#""scopes""#) && !payloads[0].contains(TARGET) && !payloads[0].contains("이웃"));
        assert!(payloads[2].contains("이웃"));
        for payload in payloads.iter() {
            assert!(!payload.contains("PRIVATE_NEIGHBOR") && !payload.contains("앞 문장"));
        }
        assert!(payloads[3].contains(r#""verified":true"#));

        let committed = run.committed_all().to_vec();
        assert_eq!(committed.len(), 2);
        assert!(committed.iter().all(|edit| edit.verified()));
        assert_eq!(committed[0].applied, committed[1].applied);
        let applied = committed[0].applied;
        let record = run.record().unwrap();
        assert!(record.is_consistent());
        assert_eq!((record.edit, record.tools.as_slice()),
            (RunEdit::AppliedVerified, [ToolKind::Read, ToolKind::Read, ToolKind::ProposeEdit].as_slice()));
        assert_eq!(fixture.editor.paragraph(applied, FIRST), Ok(BODY.replace(TARGET, REPLACEMENT).as_str()));
        assert_eq!(fixture.editor.paragraph(applied, SECOND), Ok(NEIGHBOR.replace("이웃", "옆집").as_str()));

        // Both paragraphs come back with one undo.
        let undone = fixture.editor.undo(applied).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.paragraph(undone, SECOND), Ok(NEIGHBOR));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: two paragraphs read, one batch review, one commit, verified read-back, one undo");
    }
}

#[test]
fn n031_agent_loop_refuses_unsafe_multi_range_proposals_in_both_formats() {
    let unread_second = Ok(json!({ "action": "propose_edit", "edits": [{ "slot": 1, "replacement": "옆집" }] }).to_string());
    let foreign_slot = Ok(json!({ "action": "propose_edit", "edits": [{ "slot": 2, "replacement": "옆집" }] }).to_string());
    let repeated_slot = Ok(json!({ "action": "propose_edit", "edits": [
        { "slot": 0, "replacement": "가" }, { "slot": 0, "replacement": "나" },
    ] }).to_string());
    for format in FORMATS {
        // (script, reviewer answer, expected end, expected reviews)
        let cases: Vec<(Vec<Result<String, ModelFailure>>, bool, RunEnd, usize)> = vec![
            (vec![read_target(), unread_second.clone()], true, RunEnd::UnreadEdit, 0),
            (vec![foreign_slot.clone()], true, RunEnd::OutsideScope, 0),
            (vec![repeated_slot.clone()], true, RunEnd::InvalidResponse, 0),
            // The unnamed single form is ambiguous when a run has two ranges.
            (vec![read_target(), read_second(), propose(REPLACEMENT)], true, RunEnd::InvalidSequence, 0),
            // Declining one range of the batch declines all of it.
            (vec![read_target(), read_second(), propose_both(REPLACEMENT, "옆집")], false, RunEnd::EditDeclined, 1),
        ];
        for (index, (script, approve, expected, reviews)) in cases.into_iter().enumerate() {
            let mut fixture = open_fixture(format);
            let model = ScriptedModel::new(script);
            let mut run = two_range_run(RunLimits::DEFAULT);
            let asked = Cell::new(0);
            let mut session = ApprovedDocumentSession::new(
                &mut fixture.editor, fixture.version, vec![target(), second_target()], |_| {
                    asked.set(asked.get() + 1);
                    approve
                },
            ).unwrap();
            let end = drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || true);
            assert_eq!((end, asked.get(), model.unused()), (expected, reviews, 0), "case {index}");
            assert!(run.committed().is_none() && run.record().unwrap().is_consistent(), "case {index}");
            assert_unchanged(&mut fixture);
        }
        println!("{format:?}: unread slot, foreign slot, repeated slot, unnamed single form and a declined batch changed nothing");
    }
}

fn pasted(text: &str) -> (Jueony, DocumentVersion) {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let version = editor.paste_body(blank, at, at, text).unwrap().version;
    (editor, version)
}

#[test]
fn n031_window_span_cuts_into_the_ranges_a_run_can_start_with() {
    use jueony_editor_native::agent_scope::{SpanError, span_ranges};
    let at = |index, byte| TextPosition { paragraph: Paragraph { section: 0, index }, byte };

    // A span over three paragraphs: the empty middle one contributes no range.
    let (editor, version) = pasted("앞 문장 끝\n\n뒤 문장 끝");
    let ranges = span_ranges(&editor, version, at(0, "앞 ".len()), at(2, "뒤 문장".len())).unwrap();
    assert_eq!(ranges, [
        TextRange { paragraph: FIRST, bytes: "앞 ".len().."앞 문장 끝".len() },
        TextRange { paragraph: Paragraph { section: 0, index: 2 }, bytes: 0.."뒤 문장".len() },
    ]);
    // The same ranges start a run, so the window and the run agree on the limits.
    let texts = ["앞 문장 끝", "뒤 문장 끝"];
    let targets: Vec<(&str, TextRange)> = texts.into_iter().zip(ranges.iter().cloned()).collect();
    assert!(AgentLoop::with_ranges(AgentInstruction::new("요청").unwrap(), &targets, RunLimits::DEFAULT, TAB).is_ok());
    // A span that starts at a paragraph end skips that paragraph; a span inside one paragraph is one range.
    assert_eq!(span_ranges(&editor, version, at(0, "앞 문장 끝".len()), at(2, 3)).unwrap(),
        [TextRange { paragraph: Paragraph { section: 0, index: 2 }, bytes: 0..3 }]);
    assert_eq!(span_ranges(&editor, version, at(0, 0), at(0, 3)).unwrap(), [TextRange { paragraph: FIRST, bytes: 0..3 }]);

    // Refusals happen before a run, a request or a dialog.
    assert_eq!(span_ranges(&editor, version, at(0, 3), at(0, 3)), Err(SpanError::InvalidSpan));
    assert_eq!(span_ranges(&editor, version, at(2, 0), at(0, 3)), Err(SpanError::InvalidSpan));
    assert_eq!(span_ranges(&editor, version, at(0, 1), at(0, 3)), Err(SpanError::InvalidSpan));
    assert_eq!(span_ranges(&editor, version, at(0, 0),
        TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 }), Err(SpanError::OtherSection));
    assert_eq!(span_ranges(&editor, version, at(0, 0), at(40, 0)), Err(SpanError::TooManyParagraphs));
    let (nine, nine_version) = pasted("가\n나\n다\n라\n마\n바\n사\n아\n자");
    let nine_end = at(8, "자".len());
    assert_eq!(span_ranges(&nine, nine_version, at(0, 0), at(7, "아".len())).unwrap().len(), 8);
    assert_eq!(span_ranges(&nine, nine_version, at(0, 0), nine_end), Err(SpanError::TooManyRanges));
    let long = format!("{}\n{}", "가".repeat(2_001), "나".repeat(2_000));
    let (long_editor, long_version) = pasted(&long);
    assert_eq!(span_ranges(&long_editor, long_version, at(0, 0), at(1, "나".len() * 2_000)), Err(SpanError::TooManyCharacters));
    assert_eq!(span_ranges(&long_editor, long_version, at(0, "가".len()), at(1, "나".len() * 2_000)).unwrap().len(), 2);
}

/// Applies relative pieces right to left, as the engine's batch does.
fn written(before: &str, pieces: &[jueony_editor_native::agent_scope::ShapedPiece]) -> String {
    let mut text = before.to_owned();
    let mut ordered: Vec<_> = pieces.iter().collect();
    ordered.sort_by_key(|piece| std::cmp::Reverse(piece.bytes.start));
    for piece in ordered {
        text.replace_range(piece.bytes.clone(), &piece.replacement);
    }
    text
}

#[test]
fn n031_mixed_shape_split_inserts_every_new_character_inside_its_run() {
    use jueony_editor_native::agent_scope::{MAX_SHAPE_RUNS, ShapeRuns, ShapedPiece, SplitRefusal};
    let piece = |bytes: std::ops::Range<usize>, text: &str| ShapedPiece { bytes, replacement: text.to_owned() };
    // "나|다라|마": runs start at bytes 3 and 9 of the range.
    const BEFORE: &str = "나다라마";
    let runs = ShapeRuns::new(BEFORE, vec![3, 9], false, false).unwrap();
    assert!(runs.is_mixed());
    let cases: [(&str, Result<Vec<ShapedPiece>, SplitRefusal>); 10] = [
        (BEFORE, Ok(vec![])),
        // Inside one run, away from its start: one replacement.
        ("나다X마", Ok(vec![piece(6..9, "X")])),
        // At a run start: its first old character goes alone, the new text follows inside the run.
        ("나XY라마", Ok(vec![piece(3..6, ""), piece(6..6, "XY")])),
        // Pure insertion inside a run, and pure deletion across runs.
        ("나다XYZ라마", Ok(vec![piece(6..6, "XYZ")])),
        ("나마", Ok(vec![piece(3..9, "")])),
        // Across runs with the same character count: one piece per run, each inside its run.
        ("누XY무", Ok(vec![piece(0..3, "누"), piece(3..6, ""), piece(6..9, "XY"), piece(9..12, ""), piece(12..12, "무")])),
        // Refusals: new text where a run begins, a cross-run change of another length.
        ("나Q다라마", Err(SplitRefusal::InsertAtBoundary)),
        ("나다라Q마", Err(SplitRefusal::InsertAtBoundary)),
        ("누X마", Err(SplitRefusal::CrossesRuns)),
        ("나다라마바", Ok(vec![piece(12..12, "바")])),
    ];
    for (after, expected) in cases {
        let split = runs.split(BEFORE, after);
        assert_eq!(split, expected, "{after}");
        if let Ok(pieces) = split {
            assert_eq!(written(BEFORE, &pieces), after, "{after}");
            // The engine batch needs distinct starts and no overlap.
            assert!(pieces.windows(2).all(|pair| pair[0].bytes.end <= pair[1].bytes.start
                && pair[0].bytes.start != pair[1].bytes.start), "{after}");
        }
    }

    // One-character runs: an insertion before the next run's first-character deletion merges.
    let single = ShapeRuns::new("가나다", vec![3, 6], false, false).unwrap();
    let pieces = single.split("가나다", "XYZ").unwrap();
    assert_eq!(pieces, [piece(0..3, "X"), piece(3..6, ""), piece(6..9, "Y"), piece(9..9, "Z")]);
    assert_eq!(written("가나다", &pieces), "XYZ");

    // The range start: after another shape, and at the paragraph start.
    let after_shape = ShapeRuns::new("가나", vec![], true, false).unwrap();
    assert_eq!(after_shape.split("가나", "X나"), Ok(vec![piece(0..3, ""), piece(3..3, "X")]));
    assert_eq!(after_shape.split("가나", "Q가나"), Err(SplitRefusal::InsertAtBoundary));
    let at_start = ShapeRuns::new("가나", vec![], false, true).unwrap();
    assert_eq!(at_start.split("가나", "Q가나"), Ok(vec![piece(0..0, "Q")]));
    assert_eq!(at_start.split("가나", "X나"), Ok(vec![piece(0..3, ""), piece(3..3, "X")]));
    let inside = ShapeRuns::new("가나", vec![], false, false).unwrap();
    assert_eq!(inside.split("가나", "X나"), Ok(vec![piece(0..3, "X")]));

    // Runs given out of order, off a character boundary, or too many are refused.
    assert_eq!(ShapeRuns::new(BEFORE, vec![9, 3], false, false), Err(SplitRefusal::InvalidRange));
    assert_eq!(ShapeRuns::new(BEFORE, vec![4], false, false), Err(SplitRefusal::InvalidRange));
    assert_eq!(ShapeRuns::new(BEFORE, vec![0], false, false), Err(SplitRefusal::InvalidRange));
    let many = "가".repeat(MAX_SHAPE_RUNS + 1);
    let every = (1..=MAX_SHAPE_RUNS).map(|index| index * "가".len()).collect();
    assert_eq!(ShapeRuns::new(&many, every, false, false), Err(SplitRefusal::TooManyRuns));
}

#[test]
fn n031_mixed_shape_runs_are_read_from_stored_shapes_in_both_formats() {
    use jueony_editor_native::{CharacterFormat, FontWeight, FormatBodyText, agent_scope::ShapeRuns};
    let (mut seed, version) = pasted("가나다라마바");
    let styled = seed.set_body_character_format(FormatBodyText {
        version,
        range: TextRange { paragraph: FIRST, bytes: "가나".len().."가나다라".len() },
        format: CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
    }).unwrap();
    for format in FORMATS {
        let mut editor = open();
        let reopened = editor.open_document(&seed.encode_document(styled, format).unwrap()).unwrap();
        let range = |start: &str, end: &str| TextRange { paragraph: FIRST, bytes: start.len()..end.len() };
        // "나|다라|마" inside the paragraph; "다라" alone starts after another shape.
        let mixed = ShapeRuns::capture(&editor, reopened, &range("가", "가나다라마")).unwrap();
        assert_eq!(mixed.boundaries(), [3, 9]);
        assert_eq!(mixed, ShapeRuns::new("나다라마", vec![3, 9], false, false).unwrap());
        let bold = ShapeRuns::capture(&editor, reopened, &range("가나", "가나다라")).unwrap();
        assert_eq!(bold, ShapeRuns::new("다라", vec![], true, false).unwrap());
        let start = ShapeRuns::capture(&editor, reopened, &range("", "가나다")).unwrap();
        assert_eq!(start, ShapeRuns::new("가나다", vec![6], false, true).unwrap());
        println!("{format:?}: stored shape runs read back after reopen");
    }
}

#[test]
fn n031_story_run_names_its_story_and_reads_only_the_approved_cell_text() {
    use jueony_editor_native::{
        agent_context::{StoryKind, StoryLabel},
        agent_story::{ApprovedStoryContext, StoryReadFacade},
    };
    const CELL: &str = "셀 첫 문장";
    const PRIVATE: &str = "PRIVATE_CELL 둘째 문단";
    let story_first = Paragraph { section: 0, index: 0 };
    let range = TextRange { paragraph: story_first, bytes: "셀 ".len().."셀 첫".len() };
    let label = || StoryLabel::new(StoryKind::TableCell, "구역 1 · 문단 2의 표 · 1행 2열").unwrap();
    assert!(StoryLabel::new(StoryKind::Header, "").is_err());
    assert!(StoryLabel::new(StoryKind::Header, "줄\n바꿈").is_err());

    let (mut editor, version) = pasted("본문 PRIVATE_BODY");
    let mut context = ApprovedStoryContext::from_user_approval(
        &editor, version, label(), vec![CELL.to_owned(), PRIVATE.to_owned()], vec![range.clone()],
    ).unwrap();
    // A range outside the story's paragraphs never becomes an approval.
    assert!(ApprovedStoryContext::from_user_approval(&editor, version, label(), vec![CELL.to_owned()],
        vec![TextRange { paragraph: Paragraph { section: 0, index: 1 }, bytes: 0..1 }]).is_err());
    assert!(ApprovedStoryContext::from_user_approval(&editor, version, label(), vec![CELL.to_owned()],
        vec![TextRange { paragraph: Paragraph { section: 1, index: 0 }, bytes: 0..1 }]).is_err());

    let instruction = || AgentInstruction::new("이 셀 낱말을 다듬어 주세요.").unwrap();
    let mut run = AgentLoop::with_story(instruction(), label(), &[(CELL, range.clone())], RunLimits::DEFAULT, TAB).unwrap();
    assert_eq!(run.story().map(StoryLabel::kind), Some(StoryKind::TableCell));
    let elapsed = Duration::from_secs(1);
    let turn = |run: &mut AgentLoop, context: &mut ApprovedStoryContext, editor: &Jueony, reply: &str| {
        let payload = run.begin_turn(&StoryReadFacade::new(editor, context), false, TAB, elapsed, ModelPlanApproval::Initial).unwrap();
        let step = run.receive_reply(&mut StoryReadFacade::new(editor, context), false, TAB, Ok(reply));
        (payload, step)
    };
    let read = json!({ "action": "read", "paragraph": story_first, "start": 2, "count": 1 }).to_string();
    let (start, step) = turn(&mut run, &mut context, &editor, &read);
    // The payload names the story and its local address, and carries no text before a read.
    assert!(start.contains(r#""story""#) && start.contains(r#""table_cell""#) && start.contains("1행 2열"), "{start}");
    assert!(!start.contains('첫') && !start.contains("PRIVATE"));
    assert_eq!(step, LoopStep::Observed(ToolKind::Read));
    let (observed, step) = turn(&mut run, &mut context, &editor, &propose("처음").unwrap());
    assert!(observed.contains('첫') && !observed.contains("PRIVATE"), "{observed}");
    let LoopStep::EditProposed(edit) = step else { panic!("proposal: {step:?}") };
    assert_eq!((&edit.range, edit.replacement.as_str()), (&range, "처음"));
    let verified = AppliedEdit {
        original: version, applied: version, range: range.clone(),
        before: TextStamp::of("첫"), approved: TextStamp::of("처음"), read_back: Some(TextStamp::of("처음")),
    };
    assert_eq!(run.edit_resolved(EditResolution::Applied(verified)), LoopStep::Observed(ToolKind::ProposeEdit));
    let (applied, step) = turn(&mut run, &mut context, &editor, &complete("셀을 고쳤습니다.").unwrap());
    assert!(applied.contains(r#""kind":"applied""#) && applied.contains(r#""story""#));
    assert_eq!(step, LoopStep::Finished(RunEnd::Completed));

    // Reads outside the approved cell range, or in a body section, close the run unchanged.
    for outside in [
        json!({ "action": "read", "paragraph": { "section": 0, "index": 1 }, "start": 0, "count": 4 }),
        json!({ "action": "read", "paragraph": { "section": 1, "index": 0 }, "start": 0, "count": 1 }),
    ] {
        let mut context = ApprovedStoryContext::from_user_approval(
            &editor, version, label(), vec![CELL.to_owned(), PRIVATE.to_owned()], vec![range.clone()],
        ).unwrap();
        let mut run = AgentLoop::with_story(instruction(), label(), &[(CELL, range.clone())], RunLimits::DEFAULT, TAB).unwrap();
        let (_, step) = turn(&mut run, &mut context, &editor, &outside.to_string());
        assert_eq!(step, LoopStep::Finished(RunEnd::OutsideScope), "{outside}");
        assert_eq!(context.characters_read(), 0);
    }

    // A proposal before reading the range, and any later revision, close it too.
    let mut context = ApprovedStoryContext::from_user_approval(
        &editor, version, label(), vec![CELL.to_owned(), PRIVATE.to_owned()], vec![range.clone()],
    ).unwrap();
    let mut run = AgentLoop::with_story(instruction(), label(), &[(CELL, range.clone())], RunLimits::DEFAULT, TAB).unwrap();
    let (_, step) = turn(&mut run, &mut context, &editor, &propose("처음").unwrap());
    assert_eq!(step, LoopStep::Finished(RunEnd::UnreadEdit));
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    editor.paste_body(version, at, at, "!").unwrap();
    let mut run = AgentLoop::with_story(instruction(), label(), &[(CELL, range.clone())], RunLimits::DEFAULT, TAB).unwrap();
    let refused = run.begin_turn(&StoryReadFacade::new(&editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Initial);
    assert_eq!(refused, Err(TurnRefusal::Ended(RunEnd::Stale)));
}

/// G080 and N032 runs start from an unsaved edit of the same length as `TARGET`, so `target()`,
/// `first_character()` and `read_target()` keep naming the same range.
const DIRTY: &str = "미저장";

/// Makes the fixture's paragraph differ from the file on disk without saving.
fn dirty_fixture(format: DocumentFormat) -> (Fixture, DocumentVersion, String) {
    let mut fixture = open_fixture(format);
    let dirty = fixture.editor.replace_text(ReplaceText {
        version: fixture.version, range: target(), replacement: DIRTY,
    }).unwrap();
    (fixture, dirty, BODY.replace(TARGET, DIRTY))
}

fn lock_source(file: &std::path::Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(file).unwrap();
    assert!(std::fs::File::open(file).is_err(), "the source is locked for the whole run");
    lock
}

#[test]
fn g080_agent_run_reads_and_edits_the_unsaved_snapshot_while_the_disk_stays_untouched() {
    use jueony_editor_native::document_context::ContextError;
    for format in FORMATS {
        let (mut fixture, dirty, dirty_text) = dirty_fixture(format);
        // An approval of the saved revision no longer describes the document.
        assert_eq!(
            ApprovedDocumentContext::from_user_approval(&fixture.editor, fixture.version, vec![target()]).err(),
            Some(ContextError::Document(DocumentError::StaleVersion)),
        );
        // The engine owns the snapshot: the file stays locked and unread for the whole run.
        let lock = lock_source(&fixture.file);
        let model = ScriptedModel::new([read_target(), propose(REPLACEMENT), complete("미저장 문구를 고쳤습니다.")]);
        let mut run = AgentLoop::new(
            AgentInstruction::new("이 낱말을 다듬어 주세요.").unwrap(), &dirty_text, target(), RunLimits::DEFAULT, TAB,
        ).unwrap();
        let reviews = Cell::new(0);
        let end = {
            let mut session = ApprovedDocumentSession::new(&mut fixture.editor, dirty, vec![target()], |preview| {
                assert_eq!((preview.before, preview.version), (DIRTY, dirty));
                reviews.set(reviews.get() + 1);
                true
            }).unwrap();
            drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || true)
        };
        assert_eq!((end, reviews.get(), model.unused()), (RunEnd::Completed, 1, 0));

        // Only the unsaved text was read and sent; the saved text never was.
        let payloads = model.payloads.borrow();
        assert!(payloads[1].contains(DIRTY), "{}", payloads[1]);
        for payload in payloads.iter() {
            assert!(!payload.contains(TARGET) && !payload.contains("PRIVATE_NEIGHBOR"), "{payload}");
        }
        let committed = run.committed().unwrap();
        assert!(committed.verified());
        assert_eq!((committed.original, committed.before), (dirty, TextStamp::of(DIRTY)));
        let applied = committed.applied;
        let record = run.record().unwrap();
        assert!(record.is_consistent());
        assert_eq!(record.edit, RunEdit::AppliedVerified);
        assert_eq!(fixture.editor.paragraph(applied, FIRST), Ok(BODY.replace(TARGET, REPLACEMENT).as_str()));

        // Undo first takes back the agent's edit, then the user's unsaved one.
        let undone = fixture.editor.undo(applied).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(dirty_text.as_str()));
        let saved = fixture.editor.undo(undone).unwrap();
        assert_eq!(fixture.editor.paragraph(saved, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(saved), Err(DocumentError::HistoryUnavailable));
        drop(lock);
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: unsaved snapshot read, edited once and undone; disk untouched");
    }
}

#[test]
fn g080_revision_race_after_the_proposal_rejects_the_edit_and_keeps_the_users_change() {
    use jueony_editor_native::agent_ports::{ApprovedBodyEditFacade, DocumentEditFacade};
    let elapsed = Duration::from_secs(1);
    for format in FORMATS {
        let (mut fixture, dirty, dirty_text) = dirty_fixture(format);
        let mut context = ApprovedDocumentContext::from_user_approval(&fixture.editor, dirty, vec![target()]).unwrap();
        let mut run = AgentLoop::new(
            AgentInstruction::new("이 낱말을 다듬어 주세요.").unwrap(), &dirty_text, target(), RunLimits::DEFAULT, TAB,
        ).unwrap();
        // Read the unsaved range, then propose a replacement for it.
        let step = |run: &mut AgentLoop, context: &mut ApprovedDocumentContext, editor: &Jueony, reply: &str| {
            let payload = run.begin_turn(&ApprovedReadFacade::new(editor, context), false, TAB, elapsed, ModelPlanApproval::Initial)
                .unwrap();
            (payload, run.receive_reply(&mut ApprovedReadFacade::new(editor, context), false, TAB, Ok(reply)))
        };
        let (_, observed) = step(&mut run, &mut context, &fixture.editor, &read_target().unwrap());
        assert_eq!(observed, LoopStep::Observed(ToolKind::Read));
        let (read, proposed) = step(&mut run, &mut context, &fixture.editor, &propose(REPLACEMENT).unwrap());
        assert!(read.contains(DIRTY));
        let LoopStep::EditProposed(edit) = proposed else { panic!("proposal: {proposed:?}") };

        // The user edits another paragraph before the approval: the proposal no longer applies.
        let raced = fixture.editor.replace_text(ReplaceText {
            version: dirty, range: TextRange { paragraph: SECOND, bytes: NEIGHBOR.len()..NEIGHBOR.len() }, replacement: "!",
        }).unwrap();
        let asked = Cell::new(0);
        let resolution = ApprovedBodyEditFacade::new(&mut fixture.editor, dirty, vec![target()], |_| {
            asked.set(asked.get() + 1);
            true
        }).resolve(&edit);
        assert_eq!((resolution.clone(), asked.get()), (EditResolution::Rejected, 0), "the reviewer is never asked");
        assert_eq!(run.edit_resolved(resolution), LoopStep::Finished(RunEnd::EditRejected));
        let record = run.record().unwrap();
        assert!(record.is_consistent() && run.committed().is_none());
        assert_eq!(record.edit, RunEdit::Rejected);

        // Nothing of the agent's is in the document; undo takes back only the user's edits.
        assert_eq!(fixture.editor.paragraph(raced, FIRST), Ok(dirty_text.as_str()));
        let undone = fixture.editor.undo(raced).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, SECOND), Ok(NEIGHBOR));
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(dirty_text.as_str()));
        let saved = fixture.editor.undo(undone).unwrap();
        assert_eq!(fixture.editor.paragraph(saved, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(saved), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: a revision race after the proposal rejected it without asking or changing anything");
    }
}

#[test]
fn n032_replan_once_then_a_failure_after_the_commit_is_never_retried_and_the_partial_state_is_kept() {
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        // 503 before any change: one explicitly approved replan. 503 after the commit: the run stops.
        let model = ScriptedModel::new([Err(UNAVAILABLE), read_target(), propose(REPLACEMENT), Err(UNAVAILABLE)]);
        let mut run = new_run(RunLimits::DEFAULT);
        let replans = Cell::new(0);
        let end = {
            let mut session = ApprovedDocumentSession::new(&mut fixture.editor, fixture.version, vec![target()], |_| true).unwrap();
            drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || {
                replans.set(replans.get() + 1);
                true
            })
        };
        assert_eq!((end, replans.get(), model.turns(), model.unused()), (RunEnd::RequestFailed, 1, 4, 0));

        // The partial state is recorded: the one verified commit stays, with the replan and the failure.
        let record = run.record().unwrap();
        assert!(record.is_consistent(), "{record:?}");
        assert_eq!((record.replanned, record.model_turns, record.edit), (true, 4, RunEdit::AppliedVerified));
        assert_eq!(record.tools, [ToolKind::Read, ToolKind::ProposeEdit]);
        assert!(record.edit.changed_document() && run.progress().committed);
        assert!(record.summary().contains("편집 적용·확인"), "{}", record.summary());
        assert!(SessionRunRecords::default().record(&record).is_ok());
        let applied = run.committed().unwrap().applied;
        assert_eq!(fixture.editor.paragraph(applied, FIRST), Ok(BODY.replace(TARGET, REPLACEMENT).as_str()));

        // Nothing restarts a run that has changed the document: no replan, no reply, no resolution.
        let mut context = ApprovedDocumentContext::from_user_approval(&fixture.editor, applied, Vec::new()).unwrap();
        let retried = run.begin_turn(
            &ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, Duration::from_secs(1), ModelPlanApproval::Replan,
        );
        assert_eq!(retried, Err(TurnRefusal::Ended(RunEnd::RequestFailed)));
        let late = run.receive_reply(&mut ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, Ok(complete("늦은 답").unwrap().as_str()));
        assert_eq!(late, LoopStep::Finished(RunEnd::RequestFailed));
        assert_eq!(run.edit_resolved(EditResolution::Unchanged), LoopStep::Finished(RunEnd::RequestFailed));
        assert_eq!(run.committed_all().len(), 1);

        // The one change is one undo step; the disk is untouched.
        let undone = fixture.editor.undo(applied).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: one replan before the change, no retry after it, partial state recorded");
    }
}

#[test]
fn n032_tool_failures_and_revision_races_stop_the_run_without_retry_or_change() {
    let elapsed = Duration::from_secs(1);
    for format in FORMATS {
        // A tool call outside the approved range ends the run before any text is read.
        let mut fixture = open_fixture(format);
        let mut context = ApprovedDocumentContext::from_user_approval(&fixture.editor, fixture.version, vec![target()]).unwrap();
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Initial).unwrap();
        let outside = json!({ "action": "read", "paragraph": SECOND, "start": 0, "count": 4 }).to_string();
        let step = run.receive_reply(&mut ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, Ok(outside.as_str()));
        assert_eq!(step, LoopStep::Finished(RunEnd::OutsideScope));
        assert_eq!(context.characters_read(), 0);
        let record = run.record().unwrap();
        assert!(record.is_consistent() && record.tools.is_empty() && record.edit == RunEdit::None);
        let again = run.begin_turn(&ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Replan);
        assert_eq!(again, Err(TurnRefusal::Ended(RunEnd::OutsideScope)), "a failed tool call is not retried");
        assert_eq!(fixture.editor.undo(fixture.version), Err(DocumentError::HistoryUnavailable));

        // The user edits while a reply is pending: the reply is not acted on and nothing is retried.
        let mut context = ApprovedDocumentContext::from_user_approval(&fixture.editor, fixture.version, vec![target()]).unwrap();
        let mut run = new_run(RunLimits::DEFAULT);
        run.begin_turn(&ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Initial).unwrap();
        let raced = fixture.editor.replace_text(ReplaceText {
            version: fixture.version, range: TextRange { paragraph: SECOND, bytes: 0..0 }, replacement: "!",
        }).unwrap();
        let step = run.receive_reply(&mut ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, Ok(read_target().unwrap().as_str()));
        assert_eq!(step, LoopStep::Finished(RunEnd::Stale));
        assert_eq!(context.characters_read(), 0);
        let again = run.begin_turn(&ApprovedReadFacade::new(&fixture.editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Initial);
        assert_eq!(again, Err(TurnRefusal::Ended(RunEnd::Stale)));
        assert!(run.record().unwrap().is_consistent() && run.committed().is_none());

        // Only the user's own edit is in the history.
        let undone = fixture.editor.undo(raced).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, SECOND), Ok(NEIGHBOR));
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: tool failure and revision race stopped the run with nothing changed or retried");
    }
}

#[test]
fn n031_agent_positional_array_replies_end_the_run_unread_and_unchanged_in_both_formats() {
    // The same fields as a valid step, but as a positional array instead of one JSON object.
    let read_array = Ok(json!(["read", null, null, FIRST, first_character(), TARGET.chars().count(), null, null, null]).to_string());
    let unsupported_array = Ok(json!(["unsupported", null, null, null, null, null, null, "이유", null]).to_string());
    for format in FORMATS {
        for reply in [read_array.clone(), unsupported_array.clone()] {
            let mut fixture = open_fixture(format);
            let model = ScriptedModel::new([reply]);
            let (run, reviews) = run_script(&mut fixture, RunLimits::DEFAULT, &model, true, &Cancellation::default());
            // Not a read, and not a refusal either: the reply is unreadable and nothing ran.
            assert_eq!((run.end(), reviews, model.unused()), (Some(RunEnd::InvalidResponse), 0, 0));
            let record = run.record().unwrap();
            assert!(record.is_consistent() && record.tools.is_empty() && record.read_characters == 0);
            assert!(run.answer().is_none());
            assert_unchanged(&mut fixture);
        }
        println!("{format:?}: positional array replies ended the run as invalid with nothing read or changed");
    }
}

/// The data half of one turn's payload, after the fixed protocol text.
fn turn_data(payload: &str) -> serde_json::Value {
    serde_json::from_str(payload.rsplit_once("\n\n").unwrap().1).unwrap()
}

#[test]
fn n031_agent_lists_reads_edits_and_verifies_with_only_approved_addresses_in_both_formats() {
    let list = Ok(json!({ "action": "list", "section": 0, "offset": 0 }).to_string());
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([list.clone(), read_target(), propose(REPLACEMENT), complete("목록과 읽기 뒤 고쳤습니다.")]);
        let mut run = new_run(RunLimits::DEFAULT);
        let end = {
            let mut session = ApprovedDocumentSession::new(&mut fixture.editor, fixture.version, vec![target()], |_| true).unwrap();
            drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || true)
        };
        assert_eq!((end, model.unused()), (RunEnd::Completed, 0));

        // Observe: the listing names only the approved paragraph; the other one's address stays local.
        let payloads = model.payloads.borrow();
        let observed: Vec<_> = payloads.iter().map(|payload| turn_data(payload)["observation"].clone()).collect();
        assert_eq!(observed[0]["kind"], "start");
        assert_eq!((&observed[1]["kind"], &observed[1]["paragraphs"]), (&json!("list"), &json!([FIRST])));
        // Tool: the read returns the approved text with its character offsets.
        assert_eq!(observed[2]["kind"], "read");
        assert_eq!(observed[2]["text"], TARGET);
        assert_eq!(observed[2]["start"], first_character());
        // Verify: the commit is reported as read back, without its text.
        assert_eq!((&observed[3]["kind"], &observed[3]["verified"]), (&json!("applied"), &json!(true)));
        assert!(!payloads[3].contains(REPLACEMENT) && !payloads.iter().any(|payload| payload.contains("PRIVATE_NEIGHBOR")));
        // Every turn discloses the remaining budget.
        assert_eq!(turn_data(&payloads[3])["budget"]["tool_calls"], RunLimits::DEFAULT.tool_calls - 2);

        let record = run.record().unwrap();
        assert!(record.is_consistent());
        assert_eq!(record.tools, [ToolKind::List, ToolKind::Read, ToolKind::ProposeEdit]);
        assert_eq!((record.edit, record.read_characters, record.model_turns), (RunEdit::AppliedVerified, TARGET.chars().count(), 4));
        let progress = run.progress();
        assert_eq!((progress.model_turns, progress.tool_calls, progress.read_characters, progress.committed), (4, 2, 3, true));
        assert!(progress.describe().contains("모델 요청 4/6회") && progress.describe().contains("편집 적용됨"), "{}", progress.describe());

        let applied = run.committed().unwrap().applied;
        let undone = fixture.editor.undo(applied).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: list, read, edit and verify each observed once with only approved addresses");
    }
}

#[test]
fn n031_agent_story_run_lists_only_its_approved_story_paragraph() {
    use jueony_editor_native::{
        agent_context::{StoryKind, StoryLabel},
        agent_story::{ApprovedStoryContext, StoryReadFacade},
    };
    let story_first = Paragraph { section: 0, index: 0 };
    let range = TextRange { paragraph: story_first, bytes: 0.."머리".len() };
    let label = StoryLabel::new(StoryKind::Header, "1쪽 · 구역 1 · 전체 쪽 머리말").unwrap();
    let (editor, version) = pasted("본문");
    let mut context = ApprovedStoryContext::from_user_approval(
        &editor, version, label.clone(), vec!["머리말 줄".to_owned(), "PRIVATE 둘째".to_owned()], vec![range.clone()],
    ).unwrap();
    let mut run = AgentLoop::with_story(
        AgentInstruction::new("머리말을 다듬어 주세요.").unwrap(), label, &[("머리말 줄", range)], RunLimits::DEFAULT, TAB,
    ).unwrap();
    let elapsed = Duration::from_secs(1);
    run.begin_turn(&StoryReadFacade::new(&editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Initial).unwrap();
    let list = json!({ "action": "list", "section": 0, "offset": 0 }).to_string();
    let step = run.receive_reply(&mut StoryReadFacade::new(&editor, &mut context), false, TAB, Ok(list.as_str()));
    assert_eq!(step, LoopStep::Observed(ToolKind::List));
    let payload = run.begin_turn(&StoryReadFacade::new(&editor, &mut context), false, TAB, elapsed, ModelPlanApproval::Initial).unwrap();
    let data = turn_data(&payload);
    assert_eq!(data["observation"]["paragraphs"], json!([story_first]));
    assert_eq!(data["story"]["kind"], "header");
    assert!(!payload.contains("PRIVATE") && !payload.contains("머리말 줄"));
    // A body section is not this story's: listing it is outside the run.
    let body = json!({ "action": "list", "section": 1, "offset": 0 }).to_string();
    let step = run.receive_reply(&mut StoryReadFacade::new(&editor, &mut context), false, TAB, Ok(body.as_str()));
    assert_eq!(step, LoopStep::Finished(RunEnd::OutsideScope));
    assert_eq!(context.characters_read(), 0);
}

#[test]
fn n029_agent_batch_commit_reports_each_structure_and_keeps_one_undo_in_both_formats() {
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        // The second range is proposed unchanged: the result tells the two structures apart.
        let model = ScriptedModel::new([
            read_target(), read_second(), propose_both(REPLACEMENT, "이웃"), complete("한 곳만 바꿨습니다."),
        ]);
        let mut run = two_range_run(RunLimits::DEFAULT);
        let reviews = Cell::new(0);
        let mut session = ApprovedDocumentSession::new(
            &mut fixture.editor, fixture.version, vec![target(), second_target()], |_| {
                reviews.set(reviews.get() + 1);
                true
            },
        ).unwrap();
        let end = drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || true);
        assert_eq!((end, reviews.get(), model.unused()), (RunEnd::Completed, 2, 0));

        let payloads = model.payloads.borrow();
        assert_eq!(turn_data(&payloads[3])["observation"], json!({
            "kind": "applied", "verified": true, "characters_before": 5, "characters_after": 6,
            "structures": [
                { "slot": 0, "paragraph": FIRST, "changed": true, "verified": true },
                { "slot": 1, "paragraph": SECOND, "changed": false, "verified": true },
            ],
        }));
        assert!(!payloads[3].contains(REPLACEMENT), "the result names structures, not text");
        assert!(payloads[..3].iter().all(|payload| turn_data(payload)["observation"].get("structures").is_none()));

        let applied = run.committed_all()[0].applied;
        assert_eq!(fixture.editor.paragraph(applied, FIRST), Ok(BODY.replace(TARGET, REPLACEMENT).as_str()));
        assert_eq!(fixture.editor.paragraph(applied, SECOND), Ok(NEIGHBOR));
        let undone = fixture.editor.undo(applied).unwrap();
        assert_eq!(fixture.editor.paragraph(undone, FIRST), Ok(BODY));
        assert_eq!(fixture.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&fixture.file).unwrap(), fixture.original);
        println!("{format:?}: one batch commit reported slot 0 changed and slot 1 unchanged, both verified, one undo");
    }
}

#[test]
fn n029_agent_declined_batch_reports_no_structures_and_changes_nothing_in_both_formats() {
    for format in FORMATS {
        let mut fixture = open_fixture(format);
        let model = ScriptedModel::new([read_target(), read_second(), propose_both(REPLACEMENT, "옆집")]);
        let mut run = two_range_run(RunLimits::DEFAULT);
        let mut session = ApprovedDocumentSession::new(
            &mut fixture.editor, fixture.version, vec![target(), second_target()], |_| false,
        ).unwrap();
        let end = drive(&mut run, &mut session, &model, &Cancellation::default(), TIMEOUT, TAB, || true);
        assert_eq!((end, model.unused()), (RunEnd::EditDeclined, 0));
        assert_eq!(run.record().unwrap().edit, RunEdit::Declined);
        assert!(run.committed_all().is_empty());
        assert!(model.payloads.borrow().iter().all(|payload| turn_data(payload)["observation"].get("structures").is_none()));
        assert_unchanged(&mut fixture);
    }
}
