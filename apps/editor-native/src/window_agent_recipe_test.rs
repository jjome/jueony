//! G087 and G018 over the real menu, dialogs and a synthetic OpenAI loopback: the agent chooses a
//! saved workspace recipe (menu 2134) and only the recipe review applies it; a refusal from the
//! agent never reads as a success.
use super::*;
use super::window_institution_policy_test::set_institutional_policy_fixture;
use crate::file_dialog::modal_test::{ModalWatchdog, take_hook_failure};
use jueony_editor_native::{
    agent_context::AgentInstruction,
    agent_recipe::{RecipeCatalog, UNSUPPORTED},
    agent_run_record::{RunEdit, RunEnd},
    macro_store::MacroStore,
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore},
};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, HWND, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_CHILD, GW_HWNDNEXT, GetWindow, GetWindowTextW, IDCANCEL, IDNO, IDOK, KillTimer, SW_SHOWNOACTIVATE,
    SendMessageW, SetDlgItemTextW, SetTimer, ShowWindow, WM_COMMAND, WM_TIMER,
};
use windows::core::PCWSTR;

const RECIPE_BODY: &str = "기획 부서 PRIVATE_BODY 협의와 기획 부서";
const INSTRUCTION: &str = "부서 이름을 영업으로 바꿔 주세요.";
const DEPARTMENT: &str = "부서 이름 바꾸기";
const LOOP_BODY: &str = "뷁ABCD꿻";
const ANSWER_TIMER: usize = 2134;

/// Instruction, agent choice, recipe review, model response, run record: how often each appeared.
const INSTRUCTION_DIALOG: usize = 0;
const CHOICE_DIALOG: usize = 1;
const REVIEW_DIALOG: usize = 2;
const RESPONSE_DIALOG: usize = 3;
const RECORD_DIALOG: usize = 4;

thread_local! {
    static SEEN: Cell<[usize; 5]> = const { Cell::new([0; 5]) };
    /// Whether the recipe review approves.
    static APPROVE_REVIEW: Cell<bool> = const { Cell::new(false) };
    /// Every child text of the last model response dialog.
    static RESPONSE_TEXT: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn child_texts(dialog: HWND) -> String {
    let mut texts = String::new();
    let mut child = unsafe { GetWindow(dialog, GW_CHILD) }.ok();
    while let Some(window) = child {
        let mut units = [0u16; 1024];
        let length = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
        texts.push_str(&String::from_utf16_lossy(&units[..length]));
        texts.push('\n');
        child = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok();
    }
    texts
}

/// Answers this file's dialogs. The model request and transmission review are answered by
/// `with_review_driver`; anything else unanswered is cancelled and reported by the watchdog.
unsafe extern "system" fn answer_recipe_dialogs(owner: HWND, _: u32, _: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let mut title = [0u16; 128];
    let length = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
    let mut seen = SEEN.get();
    let command = match String::from_utf16_lossy(&title[..length]).as_str() {
        "AI로 업무 반복 명령 고르기" => {
            let text: Vec<u16> = INSTRUCTION.encode_utf16().chain([0]).collect();
            if unsafe { SetDlgItemTextW(dialog, i32::from(crate::story_dialog::EDIT), PCWSTR(text.as_ptr())) }.is_err() {
                return;
            }
            seen[INSTRUCTION_DIALOG] += 1;
            IDOK
        }
        "AI 반복 명령 확인" => { seen[CHOICE_DIALOG] += 1; IDOK }
        "본문 반복 치환 확인" => {
            seen[REVIEW_DIALOG] += 1;
            if APPROVE_REVIEW.get() { IDOK } else { IDCANCEL }
        }
        "문서 읽기 승인" => IDOK,
        "OpenAI 응답" => {
            RESPONSE_TEXT.set(Some(child_texts(dialog)));
            seen[RESPONSE_DIALOG] += 1;
            IDCANCEL
        }
        "AI 실행 기록 저장" => { seen[RECORD_DIALOG] += 1; IDNO }
        _ => return,
    };
    SEEN.set(seen);
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None); }
}

/// One plain Responses message whose text is the model's whole reply.
fn text_reply(text: &str) -> Vec<u8> {
    json!({"status":"completed","output":[{"type":"message","role":"assistant","status":"completed",
        "content":[{"type":"output_text","text":text}]}]}).to_string().into_bytes()
}

/// One strict `agent_step` call in the Responses wire shape.
fn agent_step(call: &str, arguments: Value) -> Vec<u8> {
    let mut full = json!({
        "action": null, "section": null, "offset": null, "paragraph": null,
        "start": null, "count": null, "replacement": null, "answer": null,
    });
    for (field, value) in arguments.as_object().unwrap() {
        full[field] = value.clone();
    }
    json!({"status":"completed","output":[{
        "type":"function_call","status":"completed","call_id":call,"name":"agent_step",
        "arguments":full.to_string(),
    }]}).to_string().into_bytes()
}

/// A synthetic profile whose active workspace holds two saved recipes. Another workspace holds a
/// definition of the same name with other templates. Returns the active workspace, its store and
/// the approved-upload policy.
fn recipe_profile(scratch: &std::path::Path) -> (WorkspaceStore, WorkspaceId, MacroStore, PathBuf) {
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.to_owned()));
    let workspace_path = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
    let macro_path = ProfileDirectory::for_current_user(ProfileArea::MacroDefinitions).unwrap().ensure().unwrap();
    let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
    let store = MacroStore::open(&macro_path).unwrap();
    let mut create = |name: &'static str| match workspaces.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
        WorkspaceChange::WorkspaceCreated(workspace) => workspace,
        _ => panic!("workspace"),
    };
    // The workspace created last is the active one.
    let other = create("합성 회계 업무");
    let workspace = create("합성 보고 업무");
    store.save(other, DEPARTMENT, "${old} 팀", "${new} 팀").unwrap();
    store.save(workspace, DEPARTMENT, "${old} 부서", "${new} 부서").unwrap();
    store.save(workspace, "인사말", "안녕하세요", "반갑습니다").unwrap();
    let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
    let selection = ModelSelection::openai(model.into()).unwrap();
    let thread = workspaces.state().workspace(workspace).unwrap().active_thread();
    let revision = workspaces.state().revision();
    workspaces.set_chat_model(workspace, thread, revision, Some(selection.clone())).unwrap();
    let policy = scratch.join("policy.json");
    std::fs::write(&policy, json!({"version":1,"rules":[{
        "provider":"open_ai","model":model,"destination":selection.destination(),"uploads":["prompt","selected_body"]
    }]}).to_string()).unwrap();
    (workspaces, workspace, store, policy)
}

fn recipe_window() -> Window {
    let window = Window::create().unwrap();
    let (owner, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();
    let provider = ProviderId::OpenAiResponses;
    state.last_provider.set(provider);
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL.into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    window
}

/// A one-paragraph synthetic file in a new document tab. Returns its path and original bytes.
fn open_body(window: &Window, scratch: &std::path::Path, body: &str, format: DocumentFormat, name: &str) -> (PathBuf, Vec<u8>) {
    let mut seed = jueony_editor_native::open();
    let blank = seed.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let filled = seed.replace_text(ReplaceText { version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: body }).unwrap();
    let original = seed.encode_document(filled, format).unwrap();
    let ext = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
    let file = scratch.join(format!("{name}.{ext}"));
    std::fs::write(&file, &original).unwrap();
    assert!(window.state.create_document_tab(window.hwnd, Some(file.clone())));
    (file, original)
}

/// Sends one request from menu 2134, answered by `reply`, and completes it. Returns its body.
fn recipe_round(window: &Window, reply: &str) -> Value {
    let (owner, state) = (window.hwnd, &window.state);
    let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
    let (port, observed, server) = openai_server_with_statuses(vec![("200 OK", text_reply(reply))], false, None);
    OPENAI_WIRE.set(Some(port));
    with_review_driver(owner, ProviderId::OpenAiResponses, Some(model), None, None, || menu(owner, MenuCommand::ModelAgentRecipe));
    assert!(state.model_session.has_request(), "menu 2134 sent nothing: {:?}", state.preview.borrow().notice());
    let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
    server.join().unwrap();
    wait_for_worker(state);
    let id = state.model_session.test_worker().unwrap().id;
    unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
    assert!(!state.model_session.has_request() && !state.model_session.has_review());
    request
}

fn body_text(window: &Window) -> String {
    window.state.preview.borrow().text_snapshot().unwrap().text.to_owned()
}

fn notice(window: &Window) -> String {
    window.state.preview.borrow().notice().unwrap_or_default().to_owned()
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g087_agent_window_menu_reruns_a_saved_recipe_through_its_review_and_undo_in_both_formats() {
    on_test_desktop("G087AgentRecipe", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        let (_workspaces, workspace, store, policy) = recipe_profile(scratch.path());
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = recipe_window();
        let owner = window.hwnd;
        // A dialog nothing answers for 20 s is cancelled and reported instead of hanging the run.
        let _watchdog = ModalWatchdog::start(owner, || "G087 menu 2134 steps: instruction, request, choice, review".to_owned());
        let timer = unsafe { SetTimer(Some(owner), ANSWER_TIMER, 20, Some(answer_recipe_dialogs)) };
        assert_ne!(timer, 0);
        // The exact request the person approves: the instruction and this workspace's definitions.
        let expected = RecipeCatalog::new(workspace, &store.list(workspace).unwrap()).unwrap()
            .request(&AgentInstruction::new(INSTRUCTION).unwrap());
        let choose = |old: &str, new: &str| json!({
            "action": "run_recipe", "name": DEPARTMENT, "variables": { "old": old, "new": new },
        }).to_string();
        let sales = RECIPE_BODY.replace("기획", "영업");
        let general = RECIPE_BODY.replace("기획", "총무");

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (file, original) = open_body(&window, scratch.path(), RECIPE_BODY, format, "agent-recipe");
            let before = window.state.preview.borrow().document_version();

            // Declined review: the agent's choice reaches the recipe review and nothing changes.
            SEEN.set([0; 5]);
            APPROVE_REVIEW.set(false);
            let request = recipe_round(&window, &choose("기획", "영업"));
            assert_eq!(request["input"], json!(expected), "{format:?}");
            assert_eq!(request["store"], json!(false));
            let wire = request.to_string();
            assert!(!wire.contains("PRIVATE_BODY") && !wire.contains("agent-recipe") && !wire.contains("${old} 팀"), "{wire}");
            assert_eq!(SEEN.get(), [1, 1, 1, 0, 0], "{format:?} declined: {}", notice(&window));
            assert!(window.state.preview.borrow().is_current_version(before), "{format:?}: a declined review changed the document");
            assert_eq!(body_text(&window), RECIPE_BODY);
            assert!(notice(&window).contains("실행하지 않았습니다"), "{}", notice(&window));

            // Approved review: one replacement edit.
            SEEN.set([0; 5]);
            APPROVE_REVIEW.set(true);
            recipe_round(&window, &choose("기획", "영업"));
            assert_eq!(SEEN.get(), [1, 1, 1, 0, 0], "{format:?} approved: {}", notice(&window));
            assert_eq!(body_text(&window), sales, "{format:?}: {}", notice(&window));
            assert!(notice(&window).contains(DEPARTMENT) && notice(&window).contains("검토·승인한 대로 실행했습니다"), "{}", notice(&window));

            // Rerun: the same saved definition with the agent's new values, reviewed again.
            SEEN.set([0; 5]);
            recipe_round(&window, &choose("영업", "총무"));
            assert_eq!(SEEN.get(), [1, 1, 1, 0, 0], "{format:?} rerun: {}", notice(&window));
            assert_eq!(body_text(&window), general, "{format:?}: {}", notice(&window));

            // One Undo removes only the rerun.
            menu(owner, MenuCommand::Undo);
            assert_eq!(body_text(&window), sales, "{format:?}: Undo did not restore the first run");
            assert_eq!(std::fs::read(&file).unwrap(), original, "{format:?}: the file on disk was written");
            assert_eq!(take_hook_failure(), None);
            println!("{format:?}: menu 2134 declined once, approved once, reran once and undid the rerun");
        }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        set_institutional_policy_fixture(None);
    });
}

#[test]
#[ignore = "requires an isolated Win32 desktop and localhost WinHTTP"]
fn g018_agent_window_refusals_show_no_success_and_change_nothing() {
    on_test_desktop("G018AgentRefusal", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut c_void)) }.as_bool());
        let scratch = tempfile::tempdir().unwrap();
        let (_workspaces, _workspace, _store, policy) = recipe_profile(scratch.path());
        set_institutional_policy_fixture(Some(policy.into_os_string()));
        let window = recipe_window();
        let (owner, state) = (window.hwnd, &window.state);
        let _watchdog = ModalWatchdog::start(owner, || "G018 agent refusal steps: request, response, record".to_owned());
        let timer = unsafe { SetTimer(Some(owner), ANSWER_TIMER, 20, Some(answer_recipe_dialogs)) };
        assert_ne!(timer, 0);
        let reason = "표를 만드는 저장 정의는 없습니다.";

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            // Menu 2134: an explicit refusal and a foreign command both end as a refusal, before any
            // choice or review, and the document stays as it was.
            let (file, original) = open_body(&window, scratch.path(), RECIPE_BODY, format, "agent-refusal");
            let before = state.preview.borrow().document_version();
            for (reply, expected) in [
                (json!({ "action": "unsupported", "answer": reason }).to_string(), format!("{UNSUPPORTED} 모델이 밝힌 이유: {reason}")),
                (json!({ "action": "insert_table", "rows": 2 }).to_string(), UNSUPPORTED.to_owned()),
            ] {
                SEEN.set([0; 5]);
                recipe_round(&window, &reply);
                assert_eq!(SEEN.get(), [1, 0, 0, 0, 0], "{format:?} {reply}");
                assert_eq!(notice(&window), expected);
                assert!(!notice(&window).contains("실행했습니다"));
                assert!(state.preview.borrow().is_current_version(before), "{format:?} {reply}: the document changed");
            }
            assert_eq!(std::fs::read(&file).unwrap(), original);

            // The N031 step menu: an `unsupported` step ends the run as a refusal. The response the
            // window shows starts with the refusal, and the status line never reads as completed.
            let (file, original) = open_body(&window, scratch.path(), LOOP_BODY, format, "agent-loop-refusal");
            {
                use crate::selection::Direction::{Left, Right};
                let mut preview = state.preview.borrow_mut();
                for _ in 0..8 { preview.move_horizontal(Left, false); }
                preview.move_horizontal(Right, false);
                for _ in 0..4 { preview.move_horizontal(Right, true); }
            }
            let before = state.preview.borrow().document_version();
            SEEN.set([0; 5]);
            RESPONSE_TEXT.set(None);
            let refusal = agent_step("step-refuse", json!({ "action": "unsupported", "answer": reason }));
            let (port, wire, server) = openai_server_with_statuses(vec![("200 OK", refusal)], false, None);
            OPENAI_WIRE.set(Some(port));
            let model = jueony_editor_native::model_runtime::OPENAI_BOOKMARK_MODEL;
            with_review_driver(owner, ProviderId::OpenAiResponses, Some(model), None, None, || menu(owner, MenuCommand::ModelAgentLoop));
            assert!(state.has_active_agent_run(), "{format:?}: {}", notice(&window));
            let body: Value = serde_json::from_slice(&wire.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
            assert!(body["tools"][0]["parameters"]["properties"]["action"]["enum"].as_array()
                .is_some_and(|actions| actions.contains(&json!("unsupported"))), "{body}");
            wait_for_worker(state);
            let id = state.model_session.test_worker().unwrap().id;
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
            server.join().unwrap();

            let record = state.last_agent_run_record().unwrap();
            assert!(record.is_consistent(), "{record:?}");
            assert_eq!((record.end, record.edit, record.model_turns), (RunEnd::Unsupported, RunEdit::None, 1));
            assert!(!state.has_active_agent_run() && !state.model_session.has_request());
            let refused = RunEnd::Unsupported.describe();
            assert_eq!(SEEN.get()[RESPONSE_DIALOG], 1, "{format:?}: {}", notice(&window));
            let shown = RESPONSE_TEXT.take().unwrap();
            assert!(shown.contains(&format!("{refused} 모델이 밝힌 이유: {reason}")), "{shown}");
            assert!(notice(&window).starts_with(refused), "{}", notice(&window));
            assert!(!notice(&window).contains(RunEnd::Completed.describe()), "{}", notice(&window));
            assert!(state.preview.borrow().is_current_version(before), "{format:?}: the refused run changed the document");
            assert_eq!(body_text(&window), LOOP_BODY);
            assert_eq!(std::fs::read(&file).unwrap(), original);
            assert_eq!(take_hook_failure(), None);
            println!("{format:?}: menu 2134 and the step menu refused without a success or a change");
        }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        set_institutional_policy_fixture(None);
    });
}
