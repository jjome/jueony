use super::*;
use crate::model_dialog::chat_model_win32_test::decline_network_review;
use super::super::window_institution_policy_test::set_institutional_policy_fixture;
use serde_json::{Value, json};

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_menu_winhttp_roundtrip() {
    candidate_menu_roundtrip::<false, false, false, false, ALL_CASES>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_menu_delayed_document_identity() {
    candidate_menu_roundtrip::<true, false, false, false, ALL_CASES>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_menu_bounded_calls() {
    candidate_menu_roundtrip::<false, true, false, false, ALL_CASES>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_menu_stops_when_policy_revoked() {
    candidate_menu_roundtrip::<false, true, false, false, POLICY_REVOKED>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_menu_stops_on_output_overreport() {
    candidate_menu_roundtrip::<false, true, false, false, OUTPUT_OVERREPORT>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_activity_save_dialog() {
    candidate_menu_roundtrip::<false, true, true, false, ALL_CASES>();
}

#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn native_agent_candidate_record_busy_does_not_replay_applied_edit() {
    candidate_menu_roundtrip::<false, true, true, true, ALL_CASES>();
}

const ALL_CASES: u8 = 0;
const POLICY_REVOKED: u8 = 1;
const OUTPUT_OVERREPORT: u8 = 2;

enum ModalAction {
    Escape,
    DefaultReject,
    Approve,
    PrepareThenApprove(Box<dyn FnOnce() -> bool>),
}

struct ActivityModalProbe {
    action: Option<ModalAction>,
    seen: usize,
    default_no: bool,
    dispatched: bool,
    timed_out: bool,
    close_deadline: Option<Instant>,
}

thread_local! {
    static ACTIVITY_MODAL: RefCell<Option<ActivityModalProbe>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive_activity_modal(owner: HWND, _: u32, _: usize, _: u32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindow, GetWindowTextW, GW_OWNER, IDCANCEL, IDNO, IDYES, PostMessageW, WM_KEYDOWN, WM_USER,
    };
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0; 64];
    let count = unsafe { GetWindowTextW(dialog, &mut title) };
    if count <= 0 || String::from_utf16_lossy(&title[..count as usize]) != "실행 요약 저장"
        || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner)
    {
        return;
    }
    ACTIVITY_MODAL.with_borrow_mut(|slot| {
        let Some(probe) = slot.as_mut() else { return };
        if let Some(action) = probe.action.take() {
            probe.seen += 1;
            // DM_GETDEFID uses WM_USER, with DC_HASDEFID in the high word.
            let default = unsafe { SendMessageW(dialog, WM_USER, None, None) }.0 as u32;
            probe.default_no = (default >> 16, default & 0xffff) == (0x534b, IDNO.0 as u32);
            probe.close_deadline = Some(Instant::now() + Duration::from_secs(2));
            let (message, key, ready) = match action {
                ModalAction::Escape => (WM_KEYDOWN, usize::from(VK_ESCAPE.0), true),
                ModalAction::DefaultReject => (WM_KEYDOWN, usize::from(VK_RETURN.0), true),
                ModalAction::Approve => (WM_COMMAND, IDYES.0 as usize, true),
                ModalAction::PrepareThenApprove(prepare) => (WM_COMMAND, IDYES.0 as usize, prepare()),
            };
            probe.dispatched = unsafe { PostMessageW(Some(dialog), message, WPARAM(key), LPARAM(0)) }.is_ok() && ready;
        } else if probe.close_deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            probe.timed_out = true;
            unsafe { let _ = PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0)); }
        }
    });
}

fn select_middle(state: &WindowState) {
    use crate::selection::Direction::{Left, Right};
    let mut preview = state.preview.borrow_mut();
    for _ in 0..8 { preview.move_horizontal(Left, false); }
    preview.move_horizontal(Right, false);
    for _ in 0..4 { preview.move_horizontal(Right, true); }
}

fn candidate_menu_roundtrip<
    const IDENTITY_ONLY: bool, const BOUNDED: bool, const REAL_RECORD_MODAL: bool, const RECORD_BUSY: bool,
    const FOCUSED_CASE: u8,
>() {
    on_test_desktop("AgentCandidateWinHttp", |_| {
        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
        let provider = ProviderId::OpenAiResponses;
        let selection = ModelSelection::openai(model.into()).unwrap();
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: model.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        use super::super::window_candidate_activity::TEST_RECORD_DECISION;
        use jueony_editor_native::{model_runtime::BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL, workspaces::{ActivityEditOutcome, ActivityEnd}};
        let activity_owner = BOUNDED.then(|| {
            let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&directory).unwrap();
            let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(
                WorkspaceCommand::CreateWorkspace { name: "합성 후보 업무" }).unwrap() else { panic!("workspace") };
            let WorkspaceChange::WorkspaceCreated(other) = store.apply(
                WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap() else { panic!("workspace") };
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            let chat = store.state().workspace(workspace).unwrap().active_thread();
            store.set_chat_model(workspace, chat, store.state().revision(), Some(selection.clone())).unwrap();
            (directory, workspace, chat, other)
        });
        let policy = scratch.path().join("policy.json");
        let denied_policy = scratch.path().join("prompt-only.json");
        std::fs::write(&denied_policy, json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt"],
        }]}).to_string()).unwrap();
        let allowed_policy = json!({"version":1,"rules":[{
            "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt","selected_body"],
        }]}).to_string();
        std::fs::write(&policy, &allowed_policy).unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut source = jueony_editor_native::open();
        let blank = source.create_document().unwrap();
        let original = source.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "zABCDq",
        }).unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let cases: &[&str] = if FOCUSED_CASE == POLICY_REVOKED {
                &["policy-revoked"]
            } else if FOCUSED_CASE == OUTPUT_OVERREPORT {
                &["output-overreport"]
            } else if RECORD_BUSY {
                &["apply"]
            } else if REAL_RECORD_MODAL {
                &["decline", "converge-apply", "apply", "converge-decline"]
            } else {
                match (BOUNDED, IDENTITY_ONLY, format) {
                    (true, _, _) => &["no-consent", "policy-denied", "duplicate", "converge-apply", "converge-decline", "cancel-wire", "workspace-switch", "stale-wire", "revision-race", "stale-third", "stale-inflight", "nested-borrow", "failure", "decline", "apply"],
                    (false, true, DocumentFormat::Hwp) => &["revision-race"],
                    (false, true, DocumentFormat::Hwpx) => &["tab-race"],
                    (false, false, _) => &["no-consent", "policy-denied", "duplicate", "cancel-wire", "stale-wire", "decline", "apply"],
                }
            };
            let bytes = source.encode_document(original, format).unwrap();
            for &case in cases {
                let count_activity = || activity_owner.as_ref().map_or(0, |(directory, workspace, chat, _)| {
                    let store = WorkspaceStore::open(directory).unwrap();
                    store.state().thread(*workspace, *chat).unwrap().activity().len()
                });
                let saved_before = count_activity();
                let workspace_history = || {
                    let (directory, workspace, chat, other) = activity_owner.as_ref().unwrap();
                    let store = WorkspaceStore::open(directory).unwrap();
                    let other_chat = store.state().workspace(*other).unwrap().active_thread();
                    (
                        store.state().thread(*workspace, *chat).unwrap().activity().to_vec(),
                        store.state().thread(*other, other_chat).unwrap().activity().to_vec(),
                    )
                };
                let guarded_stale = BOUNDED && matches!(case, "revision-race" | "stale-third" | "stale-inflight" | "nested-borrow");
                let history_before = (case == "workspace-switch" || guarded_stale).then(|| workspace_history());
                let reviewed = std::rc::Rc::new(Cell::new(0));
                if BOUNDED && !REAL_RECORD_MODAL {
                    let reviewed = std::rc::Rc::clone(&reviewed);
                    let scope = activity_owner.as_ref().unwrap().clone();
                    TEST_RECORD_DECISION.replace(Some(Box::new(move |record, text| {
                        reviewed.set(reviewed.get() + 1);
                        assert!(text.contains("실행 요약을 저장"));
                        for private in ["zABCDq", "첫 후보", "둘째 후보", "synthetic-only"] {
                            assert!(!text.contains(private));
                        }
                        match case {
                            "cancel-wire" => assert_eq!(record.end, ActivityEnd::Cancelled),
                            "failure" => assert_eq!(record.end, ActivityEnd::InvalidResponse),
                            "policy-revoked" => {
                                assert_eq!(record.end, ActivityEnd::RequestFailed);
                                assert_eq!(record.edit, ActivityEditOutcome::NotApplied);
                                assert_eq!(record.calls.len(), 1);
                            }
                            "output-overreport" => {
                                assert_eq!(record.end, ActivityEnd::InvalidResponse);
                                assert_eq!(record.edit, ActivityEditOutcome::NotApplied);
                                assert_eq!(record.calls.len(), 1);
                            }
                            "apply" => assert_eq!(record.edit, ActivityEditOutcome::Applied),
                            "decline" => assert_eq!(record.edit, ActivityEditOutcome::NotApplied),
                            _ => {}
                        }
                        if case == "converge-decline" {
                            let (directory, workspace, _, other) = &scope;
                            let mut store = WorkspaceStore::open(directory).unwrap();
                            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: *other }).unwrap();
                            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: *workspace }).unwrap();
                            return true;
                        }
                        matches!(case, "cancel-wire" | "failure" | "apply")
                    })));
                }
                let file = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&file, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(file.clone())));
                select_middle(state);
                let run_menu = || menu(owner, MenuCommand::ModelBodyCandidates);
                let rounds = if case == "decline" { 2 } else { 3 };
                if BOUNDED { CANDIDATE_ROUNDS.set(Some(rounds)); }
                if matches!(case, "no-consent" | "policy-denied") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let port = listener.local_addr().unwrap().port();
                    OPENAI_WIRE.set(Some(port));
                    if case == "no-consent" {
                        decline_network_review(owner, provider, model, run_menu);
                    } else {
                        set_institutional_policy_fixture(Some(denied_policy.clone().into_os_string()));
                        with_review_driver(owner, provider, Some(model), None, None, run_menu);
                        assert_eq!(state.preview.borrow().notice(), Some("기관 정책에서 이 자료 유형의 전송을 허용하지 않습니다."));
                        set_institutional_policy_fixture(None);
                    }
                    assert_eq!(OPENAI_WIRE.take(), Some(port));
                    assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
                    assert!(!state.model_session.has_request());
                    assert!(!state.model_session.has_review());
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "zABCDq");
                    assert_eq!(std::fs::read(file).unwrap(), bytes);
                    println!("{ext}/{case}: verified");
                    continue;
                }
                let candidates: &[&str] = match case {
                    "duplicate" => &["첫 후보", "첫 후보", "셋째 후보"],
                    "decline" => &["첫 후보", "둘째 후보"],
                    _ => &["첫 후보", "둘째 후보", "셋째 후보"],
                };
                let output_tokens = if case == "output-overreport" { BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL + 1 } else { 3 };
                let reply = |text: Value| {
                    let reported = text == json!("\"첫 후보\"");
                    let mut body = json!({"status":"completed","output":[{
                    "type":"message","role":"assistant","status":"completed","content":[{
                        "type":"output_text","text":text
                    }]
                    }]});
                    if reported {
                        body["usage"] = json!({"input_tokens": 12, "output_tokens": output_tokens, "total_tokens": 12 + output_tokens});
                    }
                    body.to_string().into_bytes()
                };
                let responses = if BOUNDED {
                    match case {
                        "duplicate" => vec![reply(json!("\"첫 후보\"")), reply(json!("\"둘째 후보\"")), reply(json!("\"첫 후보\""))],
                        "converge-apply" | "converge-decline" => vec![reply(json!("\"첫 후보\"")), reply(json!("\"첫 후보\""))],
                        "failure" => vec![reply(json!("\"첫 후보\"")), b"{".to_vec()],
                        "policy-revoked" | "output-overreport" => vec![reply(json!("\"첫 후보\""))],
                        "cancel-wire" => vec![reply(json!("\"첫 후보\"")), reply(json!("\"둘째 후보\""))],
                        "stale-wire" | "revision-race" | "nested-borrow" | "workspace-switch" => vec![reply(json!("\"첫 후보\""))],
                        "stale-third" | "stale-inflight" => vec![reply(json!("\"첫 후보\"")), reply(json!("\"둘째 후보\""))],
                        "decline" => candidates.iter().map(|value| reply(json!(serde_json::to_string(value).unwrap()))).collect(),
                        _ => ["첫 후보", "둘째 후보", "셋째 후보"].iter()
                            .map(|value| reply(json!(serde_json::to_string(value).unwrap()))).collect(),
                    }
                } else {
                    vec![reply(json!(serde_json::to_string(&candidates).unwrap()))]
                };
                let request_count = responses.len();
                let (release, gate) = mpsc::channel();
                let cancellation_cause = match (BOUNDED, case) {
                    (true, "cancel-wire") => Some(CandidateCancellation::Explicit),
                    (true, "workspace-switch") => Some(CandidateCancellation::WorkspaceSwitch),
                    (true, "revision-race") => Some(CandidateCancellation::DocumentRevision),
                    (true, "stale-third") => Some(CandidateCancellation::DocumentTab),
                    (true, "stale-inflight") => Some(CandidateCancellation::InFlightSelection),
                    (true, "nested-borrow") => Some(CandidateCancellation::UnobservableTarget),
                    _ => None,
                };
                let cancelled_wire: Option<CancelledCandidateWire> =
                    cancellation_cause.as_ref().map(|_| Arc::new(std::sync::OnceLock::new()));
                let mut early_stop_probe = None;
                let (port, wire, server, cancel_worker_finished) = if matches!(case, "policy-revoked" | "output-overreport") {
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    early_stop_probe = Some(listener.try_clone().unwrap());
                    let responses = responses.into_iter().map(|body| ("200 OK", body)).collect();
                    let (port, wire, server) = synthetic_model_server_on(listener, responses, false, Some(gate), false, String::new());
                    (port, wire, server, None)
                } else if let (Some(cause), Some(proof)) = (cancellation_cause, &cancelled_wire) {
                    assert_eq!(request_count, cause.response_round());
                    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    let (worker_finished, observe_finished) = mpsc::channel();
                    let responses = responses.into_iter().map(|body| ("200 OK", body)).collect();
                    let (port, wire, server) = synthetic_model_server_with_cancel_proof(
                        listener, responses, case == "stale-inflight", Some(gate), false, String::new(),
                        Some((cause, Arc::clone(proof), observe_finished)), |_, body| body,
                    );
                    (port, wire, server, Some(worker_finished))
                } else {
                    let (port, wire, server) = openai_server_with_responses(responses, case == "stale-inflight", Some(gate));
                    (port, wire, server, None)
                };
                OPENAI_WIRE.set(Some(port));
                set_institutional_policy_fixture(Some(policy.clone().into_os_string()));
                let check_review = BOUNDED.then(|| -> Box<dyn FnOnce()> {
                    Box::new(move || {
                        let popup = owned_popup(owner).unwrap();
                        let mut text = [0u16; 512];
                        let len = unsafe { GetDlgItemTextW(popup, 106, &mut text) } as usize;
                        let shown = String::from_utf16(&text[..len]).unwrap();
                        assert!(shown.contains(&format!("OpenAI에 최대 {rounds}회")));
                        assert!(shown.contains("전체 입력 최대 12000자, 전체 대기 최대 120초"));
                        assert!(shown.contains(&format!("요청 출력 한도 합계 {}토큰", rounds as u32 * BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL)));
                        assert!(shown.ends_with("ABCD"));
                    })
                });
                with_review_driver(owner, provider, Some(model), None, check_review, run_menu);
                set_institutional_policy_fixture(None);
                let request_body = wire.recv_timeout(Duration::from_secs(3)).unwrap();
                let payload: Value = serde_json::from_slice(&request_body).unwrap();
                let request_version = state.preview.borrow().text_snapshot().unwrap().version;
                let request_tab = state.active_document_tab();
                let worker_id = state.model_session.test_worker().unwrap().id;
                let prompt = payload["input"].as_str().unwrap();
                if BOUNDED {
                    assert!(prompt.starts_with(&format!("아래 선택 본문을 OpenAI에 최대 {rounds}회 보냅니다.")));
                    assert!(prompt.contains("전체 입력 최대 12000자, 전체 대기 최대 120초"));
                    assert_eq!(payload["max_output_tokens"], BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL);
                    for index in 1..request_count {
                        assert!(!state.model_session.has_review());
                        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "zABCDq");
                        release.send(()).unwrap();
                        let deadline = Instant::now() + Duration::from_secs(3);
                        let observed = loop {
                            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker_id)), None); }
                            match wire.recv_timeout(Duration::from_millis(10)) {
                                Ok(bytes) => break bytes,
                                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                                Err(error) => panic!("follow-up request did not arrive: {error}"),
                            }
                        };
                        assert_eq!(observed, request_body);
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker_id)), None); }
                        let status = state.preview.borrow().notice().unwrap().to_owned();
                        assert!(status.contains(&format!("{}/{}회 시작", index + 1, rounds)));
                        assert!(status.contains("공급자 사용량 보고"));
                    }
                } else {
                    assert!(prompt.starts_with("이 요청은 아래 선택 본문만 전송합니다."));
                }
                assert!(prompt.ends_with("\n\nABCD"));
                assert!(payload.get("tools").is_none());
                let live_stale_worker = guarded_stale.then(|| {
                    let worker = state.model_session.test_worker().unwrap();
                    assert_eq!(worker.id, worker_id);
                    assert!(!worker.cancellation.is_cancelled());
                    worker
                });
                if case == "stale-wire" {
                    state.preview.borrow_mut().move_horizontal(crate::selection::Direction::Left, false);
                }
                if case == "stale-inflight" {
                    unsafe { SendMessageW(owner, WM_KEYDOWN, Some(WPARAM(VK_LEFT.0 as usize)), Some(LPARAM(1))); }
                    assert!(state.model_session.test_worker().unwrap().cancellation.is_cancelled());
                }
                if case == "nested-borrow" {
                    let _preview = state.preview.borrow_mut();
                    unsafe { SendMessageW(owner, WM_MOVE, None, None); }
                    assert!(state.model_session.test_worker().unwrap().cancellation.is_cancelled());
                }
                if case == "stale-third" {
                    let other = scratch.path().join(format!("stale-third-other.{ext}"));
                    std::fs::write(&other, &bytes).unwrap();
                    assert!(state.create_document_tab(owner, Some(other.clone())));
                    select_middle(state);
                    assert_ne!(state.active_document_tab(), request_tab);
                    let current = state.preview.borrow().document_version();
                    assert_ne!(current.document, request_version.document);
                    assert_eq!(current.revision, request_version.revision);
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker_id)), None); }
                    assert!(!state.preview.borrow().notice().unwrap_or_default().contains("회 시작"));
                    assert_eq!(std::fs::read(other).unwrap(), bytes);
                }
                if case == "workspace-switch" {
                    assert_eq!(request_count, 1);
                    let worker = state.model_session.test_worker().unwrap();
                    assert_eq!(worker.id, worker_id);
                    assert!(!worker.cancellation.is_cancelled());
                    state.show_candidate_progress(owner, worker_id);
                    assert!(state.preview.borrow().notice().unwrap().contains("1/3회 시작"));
                    let (directory, workspace, _, other) = activity_owner.as_ref().unwrap();
                    let mut store = WorkspaceStore::open(directory).unwrap();
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: *other }).unwrap();
                    assert_eq!(store.state().active_workspace(), Some(*other));
                    state.candidate_workspace_changed(owner);
                    assert_eq!(state.model_session.test_worker().unwrap().id, worker_id);
                    assert!(worker.cancellation.is_cancelled());
                    assert!(cancelled_wire.as_ref().unwrap().set(worker.cancellation).is_ok());
                    assert_eq!(state.active_document_tab(), request_tab);
                    assert!(state.preview.borrow().is_current_version(request_version));
                    store.apply(WorkspaceCommand::SwitchWorkspace { workspace: *workspace }).unwrap();
                    state.show_candidate_progress(owner, worker_id);
                    assert_eq!(state.preview.borrow().notice(), Some("업무 또는 채팅이 바뀌어 AI 후보 요청을 중지했습니다."));
                }
                if case == "revision-race" {
                    use crate::selection::Direction::Right;
                    for _ in 0..3 { state.preview.borrow_mut().move_horizontal(Right, false); }
                    unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
                    select_middle(state);
                    let current = state.preview.borrow().document_version();
                    assert_eq!(state.active_document_tab(), request_tab);
                    assert_eq!(current.document, request_version.document);
                    assert_ne!(current.revision, request_version.revision);
                    assert_eq!(state.preview.borrow().capture_agent_tool_review(None).unwrap().selected_text(), "ABCD");
                }
                if case == "tab-race" {
                    let captured = state.preview.borrow().capture_agent_tool_review(None).unwrap();
                    let other = scratch.path().join("identical-other-tab.hwpx");
                    std::fs::write(&other, &bytes).unwrap();
                    assert!(state.create_document_tab(owner, Some(other.clone())));
                    select_middle(state);
                    assert_ne!(state.active_document_tab(), request_tab);
                    let preview = state.preview.borrow();
                    let current = preview.document_version();
                    assert_ne!(current.document, request_version.document);
                    assert_eq!(current.revision, request_version.revision);
                    assert!(!preview.matches_agent_review_selection(&captured));
                    assert_eq!(preview.capture_agent_tool_review(None).unwrap().selected_text(), "ABCD");
                    assert_eq!(std::fs::read(other).unwrap(), bytes);
                }
                if case == "cancel-wire" {
                    let worker = state.model_session.test_worker().unwrap();
                    assert_eq!(worker.id, worker_id);
                    assert!(!worker.cancellation.is_cancelled());
                    assert!(state.model_session.cancel_request());
                    assert!(worker.cancellation.is_cancelled());
                    if let Some(proof) = &cancelled_wire {
                        assert_eq!(request_count, 2);
                        assert!(proof.set(worker.cancellation).is_ok());
                    }
                }
                if let Some(worker) = live_stale_worker {
                    assert!(worker.cancellation.is_cancelled());
                    if let Some(active) = state.model_session.test_worker() {
                        assert_eq!(active.id, worker_id);
                    } else {
                        let summary = state.model_session.candidate_summary(worker_id).unwrap();
                        assert_eq!(summary.end, Some(crate::model_job::CandidateEnd::Stale));
                    }
                    assert!(cancelled_wire.as_ref().unwrap().set(worker.cancellation).is_ok());
                }
                if BOUNDED {
                    let cancelled = state.model_session.test_worker()
                        .is_some_and(|worker| worker.cancellation.is_cancelled());
                    eprintln!("{ext}/{case}: releasing final response gate after {request_count} request bodies, worker cancelled={cancelled}");
                }
                if case == "policy-revoked" {
                    std::fs::copy(&denied_policy, &policy).unwrap();
                }
                release.send(()).unwrap();
                let notified_server = if let Some(finished) = &cancel_worker_finished {
                    eprintln!("{ext}/{case}: waiting for cancelled candidate worker");
                    let deadline = Instant::now() + Duration::from_secs(2);
                    while let Some(active) = state.model_session.test_worker() {
                        assert_eq!(active.id, worker_id);
                        if active.finished { break; }
                        assert!(Instant::now() < deadline, "{ext}/{case}: cancelled candidate worker did not finish");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    eprintln!("{ext}/{case}: candidate worker finished");
                    finished.send(()).is_ok()
                } else {
                    true
                };
                let join_deadline = Instant::now() + Duration::from_secs(6);
                while !server.is_finished() {
                    assert!(Instant::now() < join_deadline, "{ext}/{case}: loopback worker did not finish");
                    std::thread::sleep(Duration::from_millis(5));
                }
                server.join().unwrap_or_else(|_| panic!("{ext}/{case}: loopback worker failed"));
                assert!(notified_server, "{ext}/{case}: loopback server stopped before extra-call check");
                if cancel_worker_finished.is_some() {
                    eprintln!("{ext}/{case}: loopback worker joined");
                }
                if let Some(probe) = early_stop_probe {
                    let deadline = Instant::now() + Duration::from_secs(3);
                    while state.model_session.has_request() && Instant::now() < deadline {
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker_id)), None); }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    assert!(!state.model_session.has_request() && !state.model_session.has_review());
                    // Set nonblocking on the actual clone, independent of the server socket.
                    probe.set_nonblocking(true).unwrap();
                    assert!(matches!(probe.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                    let summary = state.model_session.candidate_summary(worker_id).unwrap();
                    assert_eq!(summary.calls, [Some(jueony_editor_native::model_runtime::OpenAiUsage::Reported {
                        input_tokens: 12, output_tokens: u64::from(output_tokens),
                    })]);
                    use crate::model_job::CandidateEnd;
                    let (end, notice) = if case == "policy-revoked" {
                        let error = jueony_editor_native::model_runtime::institutional_policy::PolicyError::UploadDenied;
                        (CandidateEnd::RequestFailed, error.to_string())
                    } else {
                        (CandidateEnd::InvalidResponse, "공급자가 요청 한도보다 많은 출력 토큰을 보고해 후보 생성을 중지했습니다.".into())
                    };
                    assert_eq!(summary.end, Some(end));
                    assert_eq!(summary.review, None);
                    assert_eq!(state.preview.borrow().notice(), Some(notice.as_str()));
                    let mut msg = MSG::default();
                    assert!(!unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(request_version));
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "zABCDq");
                    assert_eq!(std::fs::read(file).unwrap(), bytes);
                    assert_eq!(reviewed.get(), 1);
                    assert_eq!(count_activity(), saved_before);
                    let _ = TEST_RECORD_DECISION.take();
                    std::fs::write(&policy, &allowed_policy).unwrap();
                    println!("{ext}/{case}: stopped the next call before transmission");
                    continue;
                }
                if BOUNDED && matches!(case, "stale-wire" | "revision-race" | "stale-third" | "stale-inflight" | "nested-borrow") {
                    let deadline = Instant::now() + Duration::from_secs(3);
                    while state.model_session.has_request() && Instant::now() < deadline {
                        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker_id)), None); }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    assert!(!state.model_session.has_request());
                    assert!(!state.model_session.has_review());
                    let mut msg = MSG::default();
                    assert!(!unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool());
                    let summary = state.model_session.candidate_summary(worker_id).unwrap();
                    assert_eq!(summary.calls.len(), request_count);
                    assert_eq!(summary.end, Some(crate::model_job::CandidateEnd::Stale));
                    assert_eq!(state.preview.borrow().notice(), Some("검토 대상 문서 또는 선택 범위가 바뀌었습니다."));
                    let body = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                    if case == "revision-race" {
                        assert_eq!(body(), "zABCDqX");
                        menu(owner, MenuCommand::Undo);
                    }
                    assert_eq!(body(), "zABCDq");
                    let unchanged = state.preview.borrow().text_snapshot().unwrap().version;
                    menu(owner, MenuCommand::Undo);
                    assert!(state.preview.borrow().is_current_version(unchanged));
                    assert_eq!(std::fs::read(file).unwrap(), bytes);
                    if let Some(before) = history_before {
                        assert_eq!(workspace_history(), before);
                    }
                    println!("{ext}/{case}: blocked next request");
                    continue;
                }
                wait_for_worker(state);
                let worker = state.model_session.test_worker().unwrap().id;
                CASE.set(case);
                STEPS.set(0);
                DISPLAYED.with_borrow_mut(Vec::clear);
                let writer_lock = std::rc::Rc::new(RefCell::new(None));
                let activity_timer = REAL_RECORD_MODAL.then(|| {
                    assert!(TEST_RECORD_DECISION.with_borrow(Option::is_none));
                    let action = match case {
                        "decline" => ModalAction::Escape,
                        "converge-apply" => ModalAction::DefaultReject,
                        "apply" if RECORD_BUSY => {
                            let directory = activity_owner.as_ref().unwrap().0.clone();
                            let held = writer_lock.clone();
                            ModalAction::PrepareThenApprove(Box::new(move || {
                                let Ok(file) = std::fs::OpenOptions::new().read(true).write(true)
                                    .open(directory.join("workspaces.lock")) else { return false };
                                if file.try_lock().is_err() { return false; }
                                held.replace(Some(file));
                                true
                            }))
                        }
                        "apply" => ModalAction::Approve,
                        "converge-decline" => {
                            let (directory, workspace, _, other) = activity_owner.as_ref().unwrap().clone();
                            ModalAction::PrepareThenApprove(Box::new(move || {
                                let Ok(mut store) = WorkspaceStore::open(&directory) else { return false };
                                store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).is_ok()
                                    && store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).is_ok()
                            }))
                        }
                        _ => unreachable!(),
                    };
                    ACTIVITY_MODAL.replace(Some(ActivityModalProbe {
                        action: Some(action), seen: 0, default_no: false, dispatched: false, timed_out: false, close_deadline: None,
                    }));
                    let timer = unsafe { SetTimer(Some(owner), 140, 25, Some(drive_activity_modal)) };
                    assert_ne!(timer, 0);
                    timer
                });
                let timer = unsafe { SetTimer(Some(owner), 139, 25, Some(drive_candidates)) };
                assert_ne!(timer, 0);
                if cancel_worker_finished.is_some() {
                    eprintln!("{ext}/{case}: dispatching cancelled completion timer");
                }
                unsafe {
                    SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                    let _ = KillTimer(Some(owner), timer);
                }
                if cancel_worker_finished.is_some() {
                    eprintln!("{ext}/{case}: cancelled completion timer returned");
                }
                let shown = matches!(case, "apply" | "decline");
                let converged = matches!(case, "converge-apply" | "converge-decline");
                if BOUNDED {
                    use crate::model_job::{CandidateEnd, CandidateReviewEnd};
                    use jueony_editor_native::model_runtime::OpenAiUsage;
                    let summary = state.model_session.candidate_summary(worker_id).unwrap();
                    assert_eq!(summary.limit, rounds);
                    assert_eq!(summary.calls.len(), request_count);
                    if case != "workspace-switch" {
                        assert_eq!(summary.calls[0], Some(OpenAiUsage::Reported { input_tokens: 12, output_tokens: 3 }));
                    }
                    let end = match case {
                        "cancel-wire" => { assert_eq!(summary.calls[1], None); CandidateEnd::Cancelled }
                        "workspace-switch" => { assert_eq!(summary.calls, vec![None]); CandidateEnd::Cancelled }
                        "failure" => { assert_eq!(summary.calls[1], None); CandidateEnd::InvalidResponse }
                        "duplicate" => CandidateEnd::InvalidResponse,
                        _ if converged => CandidateEnd::Converged,
                        _ => { assert_eq!(summary.calls[1], Some(OpenAiUsage::Missing)); CandidateEnd::Ready }
                    };
                    assert_eq!(summary.end, Some(end));
                    let expected_review = match case {
                        "apply" | "converge-apply" => Some(CandidateReviewEnd::Approved),
                        "decline" | "converge-decline" => Some(CandidateReviewEnd::Cancelled),
                        _ => None,
                    };
                    assert_eq!(summary.review, expected_review);
                    if let Some(review) = expected_review {
                        let expected = if review == CandidateReviewEnd::Approved {
                            "AI 제안 편집을 승인했습니다. 적용을 기다립니다."
                        } else { "AI 제안 적용을 취소했습니다." };
                        assert_eq!(state.preview.borrow().notice(), Some(expected));
                    }
                }
                assert_eq!(STEPS.get(), if shown { candidates.len() + 10 } else if converged { 10 } else { 0 });
                let displayed = DISPLAYED.take();
                if converged {
                    assert_eq!(displayed.len(), 1);
                    assert_eq!(displayed[0].0, "AI 본문 변경 확인");
                    assert!(displayed[0].1.ends_with("\r\n첫 후보"));
                } else if shown {
                    assert_eq!(displayed.len(), candidates.len() + 1);
                    for (index, ((title, text), candidate)) in displayed.iter().zip(candidates).enumerate() {
                        assert_eq!(title, &format!("AI 본문 후보 검토 {}/{}", index + 1, candidates.len()));
                        assert!(text.ends_with(&format!("\r\n{candidate}")));
                    }
                    assert!(displayed.last().unwrap().1.ends_with("\r\n둘째 후보"));
                } else {
                    assert!(displayed.is_empty());
                    let invalid = ModelFailure::InvalidResponse.to_string();
                    let message = match case {
                        "duplicate" if !BOUNDED => "같은 문구의 후보가 둘 이상 있습니다.",
                        "duplicate" | "failure" => invalid.as_str(),
                        "cancel-wire" | "workspace-switch" => "AI 요청을 취소했습니다.",
                        "stale-wire" | "revision-race" | "tab-race" => "검토 대상 문서 또는 선택 범위가 바뀌었습니다.",
                        _ => unreachable!(),
                    };
                    assert_eq!(state.preview.borrow().notice(), Some(message));
                }
                let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
                assert_eq!(text(), if case == "revision-race" { "zABCDqX" } else { "zABCDq" });
                let mut msg = MSG::default();
                let queued = unsafe { PeekMessageW(&mut msg, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
                assert_eq!(queued, matches!(case, "apply" | "converge-apply"));
                if cancel_worker_finished.is_some() {
                    let (directory, workspace, chat, _) = activity_owner.as_ref().unwrap();
                    let store = WorkspaceStore::open(directory).unwrap();
                    assert_eq!(store.state().active_workspace(), Some(*workspace));
                    assert_eq!(store.state().workspace(*workspace).unwrap().active_thread(), *chat);
                    assert_eq!(state.active_document_tab(), request_tab);
                    assert!(state.preview.borrow().is_current_version(request_version));
                }
                if queued {
                    unsafe { DispatchMessageW(&msg); }
                    let expected = if converged { "z첫 후보q" } else { "z둘째 후보q" };
                    assert_eq!(text(), expected);
                    if REAL_RECORD_MODAL && case == "converge-apply" {
                        assert_eq!(state.preview.borrow().notice(),
                            Some("AI 편집을 적용했습니다. 실행 요약 저장을 취소했습니다."));
                    }
                    if RECORD_BUSY {
                        assert!(writer_lock.borrow().is_some());
                        let notice = "AI 편집을 적용했습니다. 실행 요약을 저장하지 못했습니다. 다른 창에서 업무를 저장하고 있습니다.";
                        assert_eq!(state.preview.borrow().notice(), Some(notice));
                        assert_eq!(count_activity(), saved_before);
                        drop(writer_lock.borrow_mut().take());
                        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let unused_port = listener.local_addr().unwrap().port();
                        OPENAI_WIRE.set(Some(unused_port));
                        let applied = state.preview.borrow().document_version();
                        unsafe {
                            DispatchMessageW(&msg);
                            SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
                        }
                        assert_eq!(OPENAI_WIRE.take(), Some(unused_port));
                        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
                        assert!(!state.model_session.has_request() && !state.model_session.has_review());
                        assert_eq!(state.preview.borrow().document_version(), applied);
                        assert_eq!(text(), expected);
                        assert_eq!(state.preview.borrow().notice(), Some(notice));
                        assert_eq!(count_activity(), saved_before);
                    } else {
                        unsafe { DispatchMessageW(&msg); }
                    }
                    let output = scratch.path().join(format!("{case}-approved.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut saved = jueony_editor_native::open();
                    let version = saved.open_file(output).unwrap();
                    assert_eq!(saved.paragraph(version, paragraph), Ok(expected));
                }
                if BOUNDED {
                    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None); }
                    let shown = matches!(case, "duplicate" | "converge-apply" | "converge-decline"
                        | "cancel-wire" | "failure" | "decline" | "apply");
                    if let Some(timer) = activity_timer {
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                        let probe = ACTIVITY_MODAL.take().unwrap();
                        assert_eq!(probe.seen, 1, "{ext}/{case}");
                        assert!(probe.default_no && probe.dispatched && !probe.timed_out, "{ext}/{case}");
                    } else {
                        assert_eq!(reviewed.get(), usize::from(shown), "{ext}/{case}");
                        let _ = TEST_RECORD_DECISION.take();
                    }
                    assert_eq!(count_activity(), saved_before + usize::from(!RECORD_BUSY && matches!(case, "cancel-wire" | "failure" | "apply")));
                    if REAL_RECORD_MODAL && !RECORD_BUSY && saved_before == 0 && case == "converge-apply" {
                        let [_, _, transcript] = super::super::read_active_history(owner);
                        assert_eq!(transcript, "저장된 메시지가 없습니다.", "declined activity must stay out of chat history");
                    }
                    if REAL_RECORD_MODAL && !RECORD_BUSY && case == "apply" {
                        let (directory, workspace, chat, other) = activity_owner.as_ref().unwrap();
                        let mut reopened = WorkspaceStore::open(directory).unwrap();
                        let records = reopened.state().thread(*workspace, *chat).unwrap().activity();
                        let saved = &records[saved_before];
                        assert_eq!(saved.end, ActivityEnd::Completed);
                        assert_eq!(saved.edit, ActivityEditOutcome::Applied);
                        assert_eq!(saved.calls.len(), rounds);
                        let [name, _, transcript] = super::super::read_active_history(owner);
                        assert_eq!(name, "합성 후보 업무");
                        let (_, summary) = transcript.split_once("저장된 AI 실행 요약").unwrap();
                        assert!(summary.contains("후보 생성 완료 · 편집 적용 완료"));
                        assert!(summary.contains(&format!("시작한 요청 {rounds}/{rounds}회")));
                        assert!(summary.contains("공급자 보고 입력 12 · 출력 3 토큰"));
                        assert!(summary.contains("사용량 미보고"));
                        for private in ["zABCDq", "첫 후보", "둘째 후보", "synthetic-only"] {
                            assert!(!summary.contains(private));
                        }
                        reopened.apply(WorkspaceCommand::SwitchWorkspace { workspace: *other }).unwrap();
                        let [name, _, transcript] = super::super::read_active_history(owner);
                        assert_eq!(name, "다른 합성 업무");
                        assert_eq!(transcript, "저장된 메시지가 없습니다.");
                        reopened.apply(WorkspaceCommand::SwitchWorkspace { workspace: *workspace }).unwrap();
                    }
                }
                if queued || case == "revision-race" { menu(owner, MenuCommand::Undo); }
                assert_eq!(text(), "zABCDq");
                let restored = state.preview.borrow().text_snapshot().unwrap().version;
                menu(owner, MenuCommand::Undo);
                assert!(state.preview.borrow().is_current_version(restored));
                assert!(!state.model_session.has_review());
                assert_eq!(std::fs::read(file).unwrap(), bytes);
                if let Some(before) = history_before {
                    assert_eq!(workspace_history(), before);
                }
                println!("{ext}/{case}: verified");
            }
        }
    });
}
