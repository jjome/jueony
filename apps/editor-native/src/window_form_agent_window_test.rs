//! N040 Agent window: menu 2320 fills the `{{항목}}` markers of the open synthetic form through
//! the OpenAI loopback. The structured review is declined once and approved once, the fill is
//! one undoable edit, and a locked form or a workspace that changes while the reply is pending
//! is refused with the document unchanged, in HWP and HWPX.

use super::*;
use super::g089_agent_window_test::{OPENED, SEEN_REVIEW, close_any_dialog, paragraphs, review_draft};
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
use crate::window::window_tabs_test::fail_on_modal_hook_failure;
use jueony_editor_native::{
    DocumentFormat, Paragraph, TextPosition,
    business_form::agent::{FORM_TOOL, FormAgentTarget, FormFacts},
    model_runtime::OPENAI_BOOKMARK_MODEL as MODEL,
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceMutations, WorkspaceStore},
};
use serde_json::{Value, json};

const FORM: &str = "수신 {{부서}}\n제목 합성 회의 안내\n안내 {{본문:안내}} · 담당 {{부서}}";
const ORIGINAL: [&str; 3] = ["수신 {{부서}}", "제목 합성 회의 안내", "안내 {{본문:안내}} · 담당 {{부서}}"];
const FILLED: [&str; 3] = ["수신 합성 협력과", "제목 합성 회의 안내", "안내 다음 주 월요일 회의 · 담당 합성 협력과"];
/// The facts the consent dialog opens with: one line per field (`start_form_agent_request`).
const PREFILLED_FACTS: &str = "부서: \r\n안내: ";
const DECLINED: &str = "AI 양식 채우기를 넣지 않았습니다. 문서는 바뀌지 않았습니다.";
const FILLED_NOTICE: &str = "AI가 양식 항목 2개를 채웠습니다. 실행 취소 한 번으로 되돌릴 수 있습니다.";
const LOCKED: &str = "편집 잠금이 있는 문서여서 AI 양식 채우기를 하지 않았습니다. 문서는 바뀌지 않았습니다.";
const CHANGED: &str = "응답을 기다리는 동안 문서, 탭, 캐럿 또는 업무가 바뀌어 AI 양식 채우기를 넣지 않았습니다. 문서는 바뀌지 않았습니다.";
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

fn form_bytes(format: DocumentFormat) -> Vec<u8> {
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let version = seed.paste_body(blank, start, start, FORM).unwrap().version;
    seed.encode_document(version, format).unwrap()
}

/// The window, its OpenAI preference and an approving transmission policy.
fn form_window(scratch: &std::path::Path, fixture: &std::path::Path) -> Window {
    use super::window_institution_policy_test::set_institutional_policy_fixture;
    MACRO_TEST_PROFILE.set(Some(scratch.to_owned()));
    let (fallback, _) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: fixture.to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
    let window = Window::create().unwrap();
    let (state, owner) = (&window.state, window.hwnd);
    state.enable_document_tabs(owner).unwrap();
    let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
    let provider = ProviderId::OpenAiResponses;
    state.last_provider.set(provider);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: MODEL.into(), key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let policy = scratch.join("policy.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":MODEL,"destination":ModelSelection::openai(MODEL.into()).unwrap().destination(),
        "uploads":["prompt"]
    }]}).to_string()).unwrap();
    set_institutional_policy_fixture(Some(policy.into_os_string()));
    window
}

fn end_form_window() {
    super::window_institution_policy_test::set_institutional_policy_fixture(None);
    FIXTURE.take();
    MACRO_TEST_PROFILE.take();
}

/// Sends menu 2320 through the consent review and the OpenAI loopback, checks what went out
/// and waits for the reply. The caller dispatches the reply.
fn send_form_request(window: &Window, format: DocumentFormat) -> usize {
    let (state, owner) = (&window.state, window.hwnd);
    let arguments = json!({ "부서": "합성 협력과", "안내": "다음 주 월요일 회의" });
    let reply = json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":"n040","name":FORM_TOOL,"arguments":arguments.to_string(),
    }]}).to_string();
    let (port, wire, server) = openai_server(reply.into_bytes(), false);
    OPENAI_WIRE.set(Some(port));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(MODEL), None, None, || menu(owner, MenuCommand::ModelFormAgent));
    fail_on_modal_hook_failure();
    assert_eq!(OPENAI_WIRE.take(), None, "the strict tool port took the loopback");
    assert!(state.model_session.has_request(), "{:?}", state.preview.borrow().notice());

    // Only the instruction, the field names and kinds, and the reviewed facts go out.
    let payload: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    server.join().unwrap();
    let mut reader = jueony_editor_native::open();
    let opened = reader.open_document(&form_bytes(format)).unwrap();
    let target = FormAgentTarget::capture(&reader, opened, format).unwrap();
    assert_eq!(payload["input"], target.payload(&FormFacts::new(PREFILLED_FACTS).unwrap()));
    assert_eq!(payload["tools"][0]["name"], FORM_TOOL);
    assert_eq!(payload["tools"][0]["parameters"], target.tool().parameters);
    assert_eq!(payload["tool_choice"], json!({"type":"function","name":FORM_TOOL}));
    let sent = payload.to_string();
    assert!(!sent.contains("합성 회의 안내") && !sent.contains("수신") && !sent.contains("n040-form"), "no form text or file name is sent");

    wait_for_worker(state);
    state.model_session.test_worker().unwrap().id
}

/// Dispatches the reply with the structured review answered by `approve`; returns its title and rows.
fn review_reply(window: &Window, worker: usize, approve: bool) -> (String, Vec<String>) {
    let (state, owner) = (&window.state, window.hwnd);
    REVIEW_ACTION.set(Some((approve, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(review_draft)) };
    assert_ne!(timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), timer);
    }
    fail_on_modal_hook_failure();
    assert!(REVIEW_ACTION.take().is_none(), "the structured review opened and was answered");
    assert!(!state.model_session.has_request() && !state.model_session.has_review() && !state.agent_loop_busy());
    SEEN_REVIEW.take().expect("the structured review was read")
}

/// Dispatches the reply with any dialog closed and counted; a refused reply opens none.
fn refuse_reply(window: &Window, worker: usize) {
    let (state, owner) = (&window.state, window.hwnd);
    OPENED.set(0);
    let timer = unsafe { SetTimer(Some(owner), 128, 25, Some(close_any_dialog)) };
    assert_ne!(timer, 0);
    unsafe {
        SendMessageW(owner, WM_TIMER, Some(WPARAM(worker)), None);
        let _ = KillTimer(Some(owner), timer);
    }
    fail_on_modal_hook_failure();
    assert_eq!(OPENED.get(), 0, "a refused reply opens no review");
    assert!(!state.model_session.has_request() && !state.model_session.has_review() && !state.agent_loop_busy());
}

fn notice(state: &WindowState) -> String {
    state.preview.borrow().notice().unwrap_or_default().to_owned()
}

/// N040 Agent window: menu 2320 sends only the field names, kinds and the reviewed facts through
/// the strict tool loopback; a declined review changes nothing, an approved one fills every
/// marker as one edit, the saved copy keeps it and one Undo restores the markers.
#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n040_agent_window_fills_declines_approves_and_undoes_a_form_in_both_formats() {
    on_test_desktop("N040AgentWindow", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let window = form_window(scratch.path(), scratch.path());
        let (state, owner) = (&window.state, window.hwnd);
        let watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N040 agent window steps".to_owned());
        assert_eq!(MenuCommand::ModelFormAgent as u32, 2320);
        let mut reader = jueony_editor_native::open();
        for (format, ext) in FORMATS {
            let bytes = form_bytes(format);
            let source = scratch.path().join(format!("n040-form.{ext}"));
            std::fs::write(&source, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            assert_eq!(paragraphs(state), ORIGINAL, "{ext}");
            let before = state.preview.borrow().document_version();

            // Declined once: the staged fill is dropped and the document keeps its revision.
            let worker = send_form_request(&window, format);
            let (title, rows) = review_reply(&window, worker, false);
            assert_eq!(title, "AI 본문 변경 확인", "{ext}");
            assert_eq!(rows.len(), 2, "{ext}: one unit per filled paragraph: {rows:?}");
            assert!(rows[0].contains("[본문 문단] 구역 1 · 문단 1 — 변경"), "{ext}: {rows:?}");
            assert!(rows[1].contains("[본문 문단] 구역 1 · 문단 3 — 변경"), "{ext}: {rows:?}");
            assert_eq!(notice(state), DECLINED, "{ext}");
            assert!(state.preview.borrow().is_current_version(before), "{ext}: the declined fill changed nothing");
            assert_eq!(paragraphs(state), ORIGINAL, "{ext}");

            // Approved once: one edit fills every marker.
            let worker = send_form_request(&window, format);
            review_reply(&window, worker, true);
            assert_eq!(notice(state), FILLED_NOTICE, "{ext}");
            assert_eq!(state.preview.borrow().document_version().revision, before.revision + 1, "{ext}: one edit");
            assert_eq!(paragraphs(state), FILLED, "{ext}");

            // The saved copy keeps the fill, then one Undo restores every marker.
            for (phase, expected) in [("filled", FILLED), ("undone", ORIGINAL)] {
                if phase == "undone" {
                    menu(owner, MenuCommand::Undo);
                    assert_eq!(paragraphs(state), expected, "{ext}: one Undo restores the markers");
                }
                let copy = scratch.path().join(format!("n040-{phase}.{ext}"));
                state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                let saved = reader.open_file(copy).unwrap();
                let read: Vec<_> = (0..3)
                    .map(|index| reader.paragraph(saved, Paragraph { section: 0, index }).unwrap().to_owned())
                    .collect();
                assert_eq!(read, expected, "{ext} {phase}");
            }
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{ext}: the opened file is untouched");
            println!("{format:?} N040 agent window: verified");
        }
        drop(watchdog);
        end_form_window();
    });
}

/// N040 Agent window: a protected workspace file is refused before anything is sent, and a
/// workspace that changes while the reply is pending drops the reply before any review. The
/// document keeps its revision and the file its bytes.
#[test]
#[ignore = "requires an inactive Win32 desktop and local WinHTTP"]
fn n040_agent_window_refuses_a_locked_form_and_a_workspace_change_in_both_formats() {
    on_test_desktop("N040AgentWindowRefusals", |_| {
        let scratch = tempfile::tempdir().unwrap();
        let fixture = scratch.path().join("fixture-workspaces");
        std::fs::create_dir(&fixture).unwrap();
        let window = form_window(scratch.path(), &fixture);
        let (state, owner) = (&window.state, window.hwnd);
        let watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(owner, || "N040 agent window refusal steps".to_owned());

        // The profile workspace whose work root holds the form, for the lock.
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(locked_workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "양식 잠금" }).unwrap() else { panic!() };
        store.set_work_root(locked_workspace, Some(&root)).unwrap();
        // The workspace the request is bound to, in the window's workspace fixture.
        WorkspaceStore::open(&fixture).unwrap().apply(WorkspaceCommand::CreateWorkspace { name: "양식 업무" }).unwrap();

        for (format, ext) in FORMATS {
            let bytes = form_bytes(format);
            let filename = format!("n040-form.{ext}");
            let source = root.join(&filename);
            std::fs::write(&source, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(source.clone())));
            let before = state.preview.borrow().document_version();

            // Locked: refused when the form is read, before any dialog or request.
            let relative = FolderRelativePath::parse(std::path::Path::new(&filename)).unwrap();
            let work_root = store.state().workspace(locked_workspace).unwrap().work_root().unwrap();
            let policy = WorkspaceMutations::for_workspace(work_root, store.directory(), locked_workspace).unwrap();
            policy.protect_file(&relative, true).unwrap();
            OPENED.set(0);
            let timer = unsafe { SetTimer(Some(owner), 128, 25, Some(close_any_dialog)) };
            assert_ne!(timer, 0);
            menu(owner, MenuCommand::ModelFormAgent);
            let _ = unsafe { KillTimer(Some(owner), timer) };
            fail_on_modal_hook_failure();
            assert_eq!(OPENED.get(), 0, "{ext}: a locked form opens no dialog");
            assert_eq!(notice(state), LOCKED, "{ext}");
            assert!(!state.model_session.has_request() && !state.agent_loop_busy(), "{ext}: nothing was sent");
            policy.protect_file(&relative, false).unwrap();

            // The workspace changes while the reply is pending: the reply is dropped before review.
            let worker = send_form_request(&window, format);
            let other = format!("다른 업무 {ext}");
            WorkspaceStore::open(&fixture).unwrap().apply(WorkspaceCommand::CreateWorkspace { name: &other }).unwrap();
            refuse_reply(&window, worker);
            assert_eq!(notice(state), CHANGED, "{ext}");

            assert!(state.preview.borrow().is_current_version(before), "{ext}: the document changed");
            assert_eq!(paragraphs(state), ORIGINAL, "{ext}");
            assert_eq!(std::fs::read(&source).unwrap(), bytes, "{ext}");
            println!("{format:?} N040 agent window refusals: verified");
        }
        drop(watchdog);
        end_form_window();
    });
}
