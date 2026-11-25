use super::*;
use jueony_editor_native::{
    document_context::ApprovedDocumentContext,
    document_read_loop::{DocumentReadLoop, ModelPlanApproval, Observation, PlannerFailure, Progress, ReadAction, ReadLoopError},
    model_runtime::institutional_policy::check_configured_request,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

struct PendingReadJob {
    job: Option<ModelJob>,
    approval: ModelPlanApproval,
    span: (Paragraph, std::ops::Range<usize>),
}

impl PendingReadJob {
    fn poll(
        &mut self, run: &mut DocumentReadLoop, editor: &jueony_editor_native::Jueony,
        cancelled: &AtomicBool, tab: u64, span: &(Paragraph, std::ops::Range<usize>),
    ) -> std::result::Result<Option<Progress>, ReadLoopError> {
        if &self.span != span { cancelled.store(true, Ordering::Release); }
        if let Err(error) = run.prepare_model_plan(editor, cancelled, tab, self.approval) {
            if let Some(job) = &self.job { job.cancel(); }
            return Err(error);
        }
        let job = self.job.as_ref().ok_or(ReadLoopError::Closed)?;
        if !job.is_finished() { return Ok(None); }
        let result = self.job.take().unwrap().finish().unwrap_or(Err(ModelFailure::InvalidResponse));
        run.step_with_model_plan(editor, cancelled, tab, self.approval, |_| match result? {
            ModelOutput::Text(result) if result.text == "confirm" => Ok(ReadAction::Confirm),
            _ => Err(ModelFailure::InvalidResponse),
        }).map(Some)
    }
}

impl Drop for PendingReadJob {
    fn drop(&mut self) {
        if let Some(job) = &self.job { job.cancel(); }
    }
}

#[test]
#[ignore = "requires Windows localhost WinHTTP"]
fn n032_pending_worker_is_polled_without_waiting_in_the_foreground() {
    use jueony_editor_native::Jueony;
    let scratch = tempfile::tempdir().unwrap();
    let selection = ModelSelection::openai("gpt-4.1-mini".into()).unwrap();
    let policy = scratch.path().join("allow.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":selection.name(),"destination":selection.destination(),"uploads":["prompt","selected_body"]
    }]}).to_string()).unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let span = (paragraph, 1..5);
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let filled = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "zABCDq",
    }).unwrap();

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = seed.encode_document(filled, format).unwrap();
        for case in ["replan", "cancel", "different-selection", "different-tab", "revision"] {
            let file = scratch.path().join(format!("{case}.{ext}"));
            std::fs::write(&file, &bytes).unwrap();
            let mut editor = jueony_editor_native::open();
            let version = editor.open_file(file.clone()).unwrap();
            let mut run = DocumentReadLoop::new(ApprovedDocumentContext::from_user_approval(&editor, version, vec![]).unwrap());
            let cancelled = AtomicBool::new(false);
            run.step(&editor, &cancelled, |_| ReadAction::List { section: 0, offset: 0 }).unwrap();
            run.step(&editor, &cancelled, |_| ReadAction::Read { paragraph, start: 1, count: 4 }).unwrap();
            let start = |run: &mut DocumentReadLoop, editor: &Jueony, tab, current: &(Paragraph, std::ops::Range<usize>), approval, port| {
                if current != &span { cancelled.store(true, Ordering::Release); }
                let observed = run.prepare_model_plan(editor, &cancelled, tab, approval)?;
                let Observation::Read { paragraph, text, characters, .. } = observed else { panic!("missing approved text") };
                assert_eq!((*paragraph, characters.clone()), span);
                let grant = NetworkConsent::from_user_approval(&selection);
                let request = GenerationRequest { selection: &selection, prompt: text, consent: Some(&grant) };
                check_configured_request(Some(&policy), &request, true, false).unwrap();
                let job = ModelJob::spawn_with(OpenAiResponses::loopback(port), selection.clone(), text.clone(),
                    grant, Arc::new(ApiKey::new("synthetic-only".into()).unwrap()), None).unwrap();
                Ok::<_, ReadLoopError>(PendingReadJob { job: Some(job), approval, span: span.clone() })
            };
            let mut replies = vec![("503 Service Unavailable", Vec::new())];
            if case == "replan" {
                replies.push(("200 OK", json!({"status":"completed","output":[{
                    "type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"confirm"}]
                }]}).to_string().into_bytes()));
            }
            let (release, gate) = mpsc::channel();
            let (port, observed, server) = openai_server_with_statuses(replies, false, Some(gate));
            let mut pending = start(&mut run, &editor, 7, &span, ModelPlanApproval::Initial, port).unwrap();
            let first = observed.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&first).unwrap()["input"], "ABCD");
            assert_eq!(pending.poll(&mut run, &editor, &cancelled, 7, &span), Ok(None));
            if case == "replan" {
                let wait = |pending: &mut PendingReadJob, run: &mut DocumentReadLoop| {
                    let deadline = Instant::now() + Duration::from_secs(3);
                    loop {
                        if let Some(result) = pending.poll(run, &editor, &cancelled, 7, &span).unwrap() { return result; }
                        assert!(Instant::now() < deadline);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                };
                release.send(()).unwrap();
                assert_eq!(wait(&mut pending, &mut run), Progress::RetryPending);
                assert!(matches!(start(&mut run, &editor, 7, &span, ModelPlanApproval::Initial, port),
                    Err(ReadLoopError::ReplanApprovalRequired)));
                pending = start(&mut run, &editor, 7, &span, ModelPlanApproval::Replan, port).unwrap();
                assert_eq!(observed.recv_timeout(Duration::from_secs(3)).unwrap(), first);
                assert_eq!(pending.poll(&mut run, &editor, &cancelled, 7, &span), Ok(None));
                release.send(()).unwrap();
                assert_eq!(wait(&mut pending, &mut run), Progress::Confirmed);
            } else {
                if case == "cancel" { cancelled.store(true, Ordering::Release); }
                if case == "revision" {
                    editor.replace_text(ReplaceText {
                        version, range: TextRange { paragraph, bytes: 0..1 }, replacement: "x",
                    }).unwrap();
                }
                let tab = if case == "different-tab" { 8 } else { 7 };
                let changed_span = (paragraph, 2..5);
                let current = if case == "different-selection" { &changed_span } else { &span };
                let result = pending.poll(&mut run, &editor, &cancelled, tab, current);
                assert!(matches!(result, Err(ReadLoopError::Cancelled | ReadLoopError::TabChanged | ReadLoopError::Context(_))));
                let signal = pending.job.as_ref().unwrap().cancellation();
                assert!(signal.is_cancelled());
                drop(pending);
                release.send(()).unwrap();
                assert!(matches!(run.prepare_model_plan(&editor, &cancelled, tab, ModelPlanApproval::Replan), Err(ReadLoopError::Closed)));
            }
            server.join().unwrap();
            assert_eq!(std::fs::read(&file).unwrap(), bytes);
            println!("{ext}/{case}: verified");
        }
    }
}

#[test]
#[ignore = "requires Windows localhost WinHTTP"]
fn n032_explicit_replan_uses_only_the_approved_local_span() {
    let scratch = tempfile::tempdir().unwrap();
    let selection = ModelSelection::openai("gpt-4.1-mini".into()).unwrap();
    let policy = scratch.path().join("allow.json");
    let prompt_only = scratch.path().join("prompt-only.json");
    for (path, uploads) in [(&policy, json!(["prompt", "selected_body"])), (&prompt_only, json!(["prompt"]))] {
        std::fs::write(path, json!({"version":1,"rules":[{
            "provider":"open_ai","model":selection.name(),"destination":selection.destination(),"uploads":uploads
        }]}).to_string()).unwrap();
    }
    let paragraph = Paragraph { section: 0, index: 0 };
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let filled = seed.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "zABCDq",
    }).unwrap();

    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let original = seed.encode_document(filled, format).unwrap();
        for case in ["local-only", "policy", "permit", "exhausted", "policy-replan", "cancel", "tab", "revision"] {
            let file = scratch.path().join(format!("{case}.{ext}"));
            std::fs::write(&file, &original).unwrap();
            let mut editor = jueony_editor_native::open();
            let version = editor.open_file(file.clone()).unwrap();
            let mut run = DocumentReadLoop::new(ApprovedDocumentContext::from_user_approval(&editor, version, vec![]).unwrap());
            let cancelled = AtomicBool::new(false);
            run.step(&editor, &cancelled, |_| ReadAction::List { section: 0, offset: 0 }).unwrap();
            run.step(&editor, &cancelled, |_| ReadAction::Read { paragraph, start: 1, count: 4 }).unwrap();
            let plan = |observed: &Observation, path: &std::path::Path, allowed: bool, port: u16| {
                let Observation::Read { paragraph: observed_paragraph, text, characters, .. } = observed
                else { panic!("expected the existing read observation") };
                assert_eq!((*observed_paragraph, characters.clone(), text.as_str()), (paragraph, 1..5, "ABCD"));
                let consent = allowed.then(|| NetworkConsent::from_user_approval(&selection));
                let request = GenerationRequest { selection: &selection, prompt: text, consent: consent.as_ref() };
                check_configured_request(Some(path), &request, true, false).map_err(|_| ModelFailure::ConsentRequired)?;
                let job = ModelJob::spawn_with(
                    OpenAiResponses::loopback(port), selection.clone(), text.clone(), consent.unwrap(),
                    Arc::new(ApiKey::new("synthetic-only".into()).unwrap()), None,
                ).unwrap();
                let ModelOutput::Text(result) = job.finish().unwrap()? else { panic!("expected text output") };
                if result.text == "confirm" { Ok(ReadAction::Confirm) } else { Err(ModelFailure::InvalidResponse) }
            };
            if matches!(case, "local-only" | "policy") {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                listener.set_nonblocking(true).unwrap();
                let path = if case == "policy" { &prompt_only } else { &policy };
                let result = run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Initial,
                    |observed| plan(observed, path, case == "policy", listener.local_addr().unwrap().port()));
                assert_eq!(result, Err(ReadLoopError::PlannerFailed(PlannerFailure::RequestFailed)));
                assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
            } else {
                let mut replies = vec![("503 Service Unavailable", Vec::new())];
                if case == "permit" {
                    replies.push(("200 OK", json!({"status":"completed","output":[{
                        "type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"confirm"}]
                    }]}).to_string().into_bytes()));
                } else if case == "exhausted" {
                    replies.push(("503 Service Unavailable", Vec::new()));
                }
                let expected_calls = replies.len();
                let (port, wire, server) = openai_server_with_statuses(replies, false, None);
                assert_eq!(run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Initial,
                    |observed| plan(observed, &policy, true, port)), Ok(Progress::RetryPending));
                assert_eq!(run.step(&editor, &cancelled, |_| panic!("local step bypass")),
                    Err(ReadLoopError::ModelPlanRequired));
                assert_eq!(run.step_with_planner(&editor, &cancelled, |_| panic!("local planner bypass")),
                    Err(ReadLoopError::ModelPlanRequired));
                assert_eq!(run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Initial,
                    |_| panic!("replan requires explicit approval")), Err(ReadLoopError::ReplanApprovalRequired));
                match case {
                    "permit" | "exhausted" => {
                        let result = run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Replan,
                            |observed| plan(observed, &policy, true, port));
                        assert_eq!(result, if case == "permit" { Ok(Progress::Confirmed) } else { Err(ReadLoopError::RetryLimit) });
                    }
                    "cancel" => {
                        cancelled.store(true, Ordering::Release);
                        assert_eq!(run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Replan,
                            |_| panic!("cancelled")), Err(ReadLoopError::Cancelled));
                    }
                    "policy-replan" => assert_eq!(run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Replan,
                        |observed| plan(observed, &prompt_only, true, port)),
                        Err(ReadLoopError::PlannerFailed(PlannerFailure::RequestFailed))),
                    "tab" => assert_eq!(run.step_with_model_plan(&editor, &cancelled, 8, ModelPlanApproval::Replan,
                        |_| panic!("other tab")), Err(ReadLoopError::TabChanged)),
                    "revision" => {
                        editor.replace_text(ReplaceText {
                            version, range: TextRange { paragraph, bytes: 0..1 }, replacement: "x",
                        }).unwrap();
                        assert!(matches!(run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Replan,
                            |_| panic!("stale revision")), Err(ReadLoopError::Context(_))));
                    }
                    _ => unreachable!(),
                }
                server.join().unwrap();
                let sent: Vec<_> = wire.try_iter().collect();
                assert_eq!(sent.len(), expected_calls);
                for bytes in sent {
                    let request: Value = serde_json::from_slice(&bytes).unwrap();
                    assert_eq!(request["input"], "ABCD");
                    assert!(request.get("tools").is_none());
                }
            }
            assert_eq!(run.step_with_model_plan(&editor, &cancelled, 7, ModelPlanApproval::Replan, |_| panic!("closed")), Err(ReadLoopError::Closed));
            if case != "revision" {
                assert_eq!(editor.paragraph(version, paragraph), Ok("zABCDq"));
                assert_eq!(editor.undo(version), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
            }
            assert_eq!(std::fs::read(&file).unwrap(), original);
            println!("{ext}/{case}: verified");
        }
    }
}
