use super::*;
use jueony_editor_native::{
    document_context::ApprovedDocumentContext,
    document_read_loop::{DocumentReadLoop, ModelPlanApproval, Observation, PlannerFailure, Progress, ReadAction, ReadLoopError},
    model_runtime::institutional_policy::check_configured_request,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static READ_DIALOGS: Cell<(usize, usize, usize)> = const { Cell::new((0, 0, 0)) };
    static DECLINE_REPLAN: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn answer_n032_dialog(owner: HWND, _: u32, _: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let mut seen = READ_DIALOGS.get();
    let action = match String::from_utf16_lossy(&title[..len]).as_str() {
        "문서 읽기 승인" => { seen.0 += 1; IDOK }
        "본문 읽기 제안 재계획" => { seen.1 += 1; if DECLINE_REPLAN.get() { IDCANCEL } else { IDOK } }
        "OpenAI 응답" => { seen.2 += 1; IDCANCEL }
        _ => return,
    };
    READ_DIALOGS.set(seen);
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None); }
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n032_regular_menu_reads_and_replans_without_document_edits() {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};
    on_test_desktop("N032ReadSuggestion", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let without_workspace = scratch.path().join("without-workspace");
        std::fs::create_dir(&without_workspace).unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = crate::profile_directory::ProfileDirectory::for_current_user(
            crate::profile_directory::ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(other) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap() else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(initial) = store.apply(
            WorkspaceCommand::CreateWorkspace { name: "원래 합성 업무" }).unwrap() else { panic!("workspace") };
        let window = Window::create().unwrap();
        let state = &window.state;
        let owner = window.hwnd;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let provider = ProviderId::OpenAiResponses;
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let selection = ModelSelection::openai(model.into()).unwrap();
        // A real active chat supplies the preferred model independently of the session key.
        let thread = store.state().workspace(initial).unwrap().active_thread();
        store.set_chat_model(initial, thread, store.state().revision(), Some(selection.clone())).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let policy = scratch.path().join("allow.json");
        let denied = scratch.path().join("prompt-only.json");
        std::fs::write(&policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt","selected_body"]
        }]}).to_string()).unwrap();
        std::fs::write(&denied, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"]
        }]}).to_string()).unwrap();
        let mut seed = jueony_editor_native::open();
        let blank = seed.create_document().unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let filled = seed.replace_text(ReplaceText { version: blank, range: TextRange { paragraph, bytes: 0..0 },
            replacement: "zABCDq" }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = seed.encode_document(filled, format).unwrap();
            for case in ["policy-changed-during-approval", "success", "workspace-success", "second-503", "decline", "policy-replan", "cancel", "stale", "stale-workspace"] {
                let profile_root = if case == "success" { without_workspace.clone() }
                    else { scratch.path().to_owned() };
                crate::profile_directory::MACRO_TEST_PROFILE.set(Some(profile_root));
                let file = scratch.path().join(format!("menu-{case}.{ext}"));
                std::fs::write(&file, &original).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                {
                    use crate::selection::Direction::{Left, Right};
                    let mut preview = state.preview.borrow_mut();
                    for _ in 0..8 { preview.move_horizontal(Left, false); }
                    preview.move_horizontal(Right, false);
                    for _ in 0..4 { preview.move_horizontal(Right, true); }
                }
                let original_version = state.preview.borrow().document_version();
                READ_DIALOGS.set((0, 0, 0));
                DECLINE_REPLAN.set(case == "decline");
                let timer = unsafe { SetTimer(Some(owner), 772, 20, Some(answer_n032_dialog)) };
                assert_ne!(timer, 0);
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                if case == "policy-changed-during-approval" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    let replaced_policy = policy.clone();
                    let mut updated = std::fs::read(&policy).unwrap();
                    updated.push(b'\n');
                    with_review_driver(owner, provider, Some(model), None, Some(Box::new(move || {
                        std::fs::write(replaced_policy, updated).unwrap();
                    })), || menu(owner, MenuCommand::ModelReadSuggestion));
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    set_institutional_policy_fixture(None);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(READ_DIALOGS.get(), (1, 0, 0));
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    assert_eq!(state.preview.borrow().notice(),
                        Some("선택 본문의 기관 전송 정책이 바뀌어 전송하지 않았습니다."));
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(original_version));
                    assert_eq!(std::fs::read(&file).unwrap(), original);
                    continue;
                }
                let (release, gate) = mpsc::channel();
                let first_response = if case == "stale-workspace" {
                    ("200 OK", json!({"status":"completed","output":[{
                        "type":"message","role":"assistant","status":"completed",
                        "content":[{"type":"output_text","text":"다른 업무에 표시하면 안 되는 합성 의견"}]
                    }]}).to_string().into_bytes())
                } else { ("503 Service Unavailable", Vec::new()) };
                let (port, wire, server) = openai_server_with_statuses(vec![first_response], false, Some(gate));
                OPENAI_WIRE.set(Some(port));
                println!("{ext}/{case}: first approval");
                with_review_driver(owner, provider, Some(model), None, None, || menu(owner, MenuCommand::ModelReadSuggestion));
                let first = wire.recv_timeout(Duration::from_secs(3)).unwrap();
                let payload: Value = serde_json::from_slice(&first).unwrap();
                assert!(payload["input"].as_str().unwrap().ends_with("\n\nABCD"));
                assert!(payload.get("tools").is_none());
                if case == "cancel" { assert!(state.model_session.cancel_request()); }
                if case == "stale" {
                    state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false);
                }
                if case == "stale-workspace" {
                    let mut peer = WorkspaceStore::open(&profile).unwrap();
                    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: initial }).unwrap();
                }
                release.send(()).unwrap();
                server.join().unwrap();
                wait_for_worker(state);
                let poll = || {
                    let id = state.model_session.test_worker().unwrap().id;
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
                };
                let successful = matches!(case, "success" | "workspace-success");
                if successful || case == "second-503" {
                    let response = if successful {
                        ("200 OK", json!({"status":"completed","output":[{
                            "type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"합성 읽기 의견"}]
                        }]}).to_string().into_bytes())
                    } else { ("503 Service Unavailable", Vec::new()) };
                    let (port, wire, server) = openai_server_with_statuses(vec![response], false, None);
                    OPENAI_WIRE.set(Some(port));
                    println!("{ext}/{case}: replan approval");
                    with_review_driver(owner, provider, Some(model), None, None, poll);
                    assert_eq!(wire.recv_timeout(Duration::from_secs(3)).unwrap(), first);
                    server.join().unwrap();
                    wait_for_worker(state);
                    poll();
                } else if case == "policy-replan" {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    set_institutional_policy_fixture(Some(denied.clone().into_os_string()));
                    println!("{ext}/{case}: replan approval under changed policy");
                    with_review_driver(owner, provider, Some(model), None, None, poll);
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert_eq!(state.preview.borrow().notice(), Some("기관 정책에서 이 자료 유형의 전송을 허용하지 않습니다."));
                } else {
                    poll();
                }
                if case == "stale-workspace" {
                    assert_eq!(state.preview.borrow().notice(), Some("검토 대상 문서 또는 선택 범위가 바뀌었습니다."));
                }
                unsafe { let _ = KillTimer(Some(owner), timer); }
                set_institutional_policy_fixture(None);
                let replans = usize::from(successful || matches!(case, "second-503" | "decline" | "policy-replan"));
                assert_eq!(READ_DIALOGS.get(), (1, replans, usize::from(successful)));
                assert!(!state.model_session.has_request());
                assert!(!state.model_session.has_review());
                let snapshot = state.preview.borrow().text_snapshot().unwrap().version;
                assert_eq!(snapshot, original_version);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "zABCDq");
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(snapshot));
                assert_eq!(std::fs::read(file).unwrap(), original);
                println!("{ext}/{case}: verified");
            }
        }
    });
}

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
