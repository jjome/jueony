use std::sync::atomic::{AtomicBool, Ordering};

use jueony_editor_native::{
    DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange, open,
    document_context::{ApprovedDocumentContext, ContextError},
    document_read_loop::{DocumentReadLoop, MAX_TOOL_CALLS, Observation, PlannerFailure, Progress, ReadAction, ReadLoopError},
};

const FIRST: Paragraph = Paragraph { section: 0, index: 0 };
const LIST: ReadAction = ReadAction::List { section: 0, offset: 0 };

fn read(start: usize, count: usize) -> ReadAction {
    ReadAction::Read { paragraph: FIRST, start, count }
}

#[test]
fn local_read_loop_is_bounded_and_read_only_in_both_formats() {
    let mut seed = open();
    let blank = seed.create_document().unwrap();
    let text = format!("가🧩e\u{301}{}", "x".repeat(4001));
    let at = TextPosition { paragraph: FIRST, byte: 0 };
    let filled = seed.paste_body(blank, at, at, &format!("{text}\nUNREAD")).unwrap().version;

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(match format {
            DocumentFormat::Hwp => "approved.hwp",
            DocumentFormat::Hwpx => "approved.hwpx",
        });
        let original = seed.encode_document(filled, format).unwrap();
        std::fs::write(&file, &original).unwrap();
        let mut editor = open();
        let version = editor.open_file(file.clone()).unwrap();
        let new_loop = |editor: &jueony_editor_native::Jueony| DocumentReadLoop::new(
            ApprovedDocumentContext::from_user_approval(editor, version, vec![]).unwrap()
        );
        let cancelled = AtomicBool::new(false);
        let mut run = new_loop(&editor);
        assert_eq!(run.step(&editor, &cancelled, |observed| {
            assert_eq!(*observed, Observation::Start);
            LIST
        }), Ok(Progress::AwaitingAction));
        assert_eq!(run.step(&editor, &cancelled, |observed| {
            let Observation::Listed(list) = observed else { panic!("expected address list") };
            assert_eq!(list.paragraphs, [FIRST, Paragraph { section: 0, index: 1 }]);
            read(1, 3)
        }), Ok(Progress::AwaitingAction));
        assert_eq!(run.step(&editor, &cancelled, |observed| {
            assert_eq!(*observed, Observation::Read {
                paragraph: FIRST, text: "🧩e\u{301}".into(), characters: 1..4, next_offset: Some(4),
            });
            ReadAction::Confirm
        }), Ok(Progress::Confirmed));
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("closed")), Err(ReadLoopError::Closed));

        let mut run = new_loop(&editor);
        assert_eq!(run.step(&editor, &cancelled, |_| read(0, 1)), Err(ReadLoopError::InvalidSequence));
        let mut run = new_loop(&editor);
        run.step(&editor, &cancelled, |_| LIST).unwrap();
        run.step(&editor, &cancelled, |_| read(0, 1)).unwrap();
        assert_eq!(run.step(&editor, &cancelled, |_| read(0, 1)), Err(ReadLoopError::Duplicate));
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("duplicate closed")), Err(ReadLoopError::Closed));

        let mut run = new_loop(&editor);
        run.step(&editor, &cancelled, |_| LIST).unwrap();
        run.step(&editor, &cancelled, |_| read(0, 4000)).unwrap();
        assert_eq!(run.step(&editor, &cancelled, |_| read(3999, 2)),
            Err(ReadLoopError::Context(ContextError::BudgetExceeded)));
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("budget closed")), Err(ReadLoopError::Closed));

        let mut run = new_loop(&editor);
        run.step(&editor, &cancelled, |_| LIST).unwrap();
        for start in 0..MAX_TOOL_CALLS - 1 {
            run.step(&editor, &cancelled, |_| read(start, 1)).unwrap();
        }
        assert_eq!(run.step(&editor, &cancelled, |_| read(MAX_TOOL_CALLS, 1)), Err(ReadLoopError::CallLimit));

        let mut run = new_loop(&editor);
        run.step(&editor, &cancelled, |_| LIST).unwrap();
        run.step(&editor, &cancelled, |_| read(0, 1)).unwrap();
        cancelled.store(true, Ordering::Release);
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("cancelled before delivery")), Err(ReadLoopError::Cancelled));
        cancelled.store(false, Ordering::Release);
        let mut run = new_loop(&editor);
        assert_eq!(run.step(&editor, &cancelled, |_| {
            cancelled.store(true, Ordering::Release);
            LIST
        }), Err(ReadLoopError::Cancelled));
        cancelled.store(false, Ordering::Release);
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("cancelled closed")), Err(ReadLoopError::Closed));
        assert_eq!(editor.paragraph(version, FIRST), Ok(text.as_str()));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&file).unwrap(), original);

        let mut retry = new_loop(&editor);
        retry.step(&editor, &cancelled, |_| LIST).unwrap();
        let transient = PlannerFailure::TemporarilyUnavailable;
        assert_eq!(retry.step_with_planner(&editor, &cancelled, |observation| {
            assert!(matches!(observation, Observation::Listed(_)));
            Err(transient)
        }), Ok(Progress::RetryPending));
        retry.step(&editor, &cancelled, |observation| {
            assert!(matches!(observation, Observation::Listed(_)));
            read(0, 4000)
        }).unwrap();
        assert_eq!(retry.step(&editor, &cancelled, |_| read(3999, 2)),
            Err(ReadLoopError::Context(ContextError::BudgetExceeded)));
        assert_eq!(retry.step(&editor, &cancelled, |_| panic!("budget closed")), Err(ReadLoopError::Closed));

        let mut retry = new_loop(&editor);
        assert_eq!(retry.step_with_planner(&editor, &cancelled, |_| Err(transient)), Ok(Progress::RetryPending));
        retry.step(&editor, &cancelled, |_| LIST).unwrap();
        assert_eq!(retry.step_with_planner(&editor, &cancelled, |_| Err(transient)), Err(ReadLoopError::RetryLimit));
        assert_eq!(retry.step(&editor, &cancelled, |_| panic!("retry exhausted")), Err(ReadLoopError::Closed));

        let mut retry = new_loop(&editor);
        retry.step(&editor, &cancelled, |_| LIST).unwrap();
        for start in 0..MAX_TOOL_CALLS - 1 {
            retry.step(&editor, &cancelled, |_| read(start, 1)).unwrap();
        }
        assert_eq!(retry.step_with_planner(&editor, &cancelled, |_| Err(transient)), Ok(Progress::RetryPending));
        assert_eq!(retry.step(&editor, &cancelled, |_| read(MAX_TOOL_CALLS, 1)), Err(ReadLoopError::CallLimit));

        for failure in [PlannerFailure::InvalidResponse, PlannerFailure::Refused] {
            let mut run = new_loop(&editor);
            assert_eq!(run.step_with_planner(&editor, &cancelled, |_| Err(failure)), Err(ReadLoopError::PlannerFailed(failure)));
            assert_eq!(run.step(&editor, &cancelled, |_| panic!("terminal planner failure")), Err(ReadLoopError::Closed));
        }
        let mut run = new_loop(&editor);
        run.step(&editor, &cancelled, |_| LIST).unwrap();
        assert_eq!(run.step(&editor, &cancelled, |_| read(0, 0)),
            Err(ReadLoopError::Context(ContextError::InvalidRange)));
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("invalid range closed")), Err(ReadLoopError::Closed));

        let mut run = new_loop(&editor);
        assert_eq!(run.step_with_planner(&editor, &cancelled, |_| {
            cancelled.store(true, Ordering::Release);
            Err(transient)
        }), Err(ReadLoopError::Cancelled));
        cancelled.store(false, Ordering::Release);
        assert_eq!(run.step(&editor, &cancelled, |_| panic!("cancellation won")), Err(ReadLoopError::Closed));

        assert_eq!(editor.paragraph(version, FIRST), Ok(text.as_str()));
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(&file).unwrap(), original);

        let mut stale = new_loop(&editor);
        stale.step(&editor, &cancelled, |_| LIST).unwrap();
        stale.step(&editor, &cancelled, |_| read(0, 1)).unwrap();
        assert_eq!(stale.step_with_planner(&editor, &cancelled, |_| Err(transient)), Ok(Progress::RetryPending));
        let updated = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: FIRST, bytes: 0.."가".len() }, replacement: "나",
        }).unwrap();
        assert_eq!(stale.step(&editor, &cancelled, |_| panic!("stale observation delivered")),
            Err(ReadLoopError::Context(ContextError::Document(DocumentError::StaleVersion))));
        assert_eq!(editor.paragraph(updated, FIRST).unwrap().chars().next(), Some('나'));
        assert_eq!(std::fs::read(&file).unwrap(), original);
        println!("{format:?}: list/read/confirm; duplicates, read budget, call cap, cancellation and stale observations closed; one transient replan, refusal and malformed output terminal");
    }
}
