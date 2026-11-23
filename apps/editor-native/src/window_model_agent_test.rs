use super::*;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_claude_agent_test.rs"]
mod window_claude_agent_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_gemini_agent_test.rs"]
mod window_gemini_agent_test;
use crate::model_dialog::chat_model_win32_test::with_review_driver;
use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange,
    model_runtime::{Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, NetworkConsent, OpenAiResponses, ProviderPort},
    workspaces::{WorkspaceChange, WorkspaceCommand},
};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetWindow, IDOK, IDCANCEL, LB_SETCURSEL,
    PM_REMOVE, PeekMessageW, PostQuitMessage, SW_SHOWNOACTIVATE, SendMessageW, WM_CLOSE,
};

struct Fixture {
    directory: PathBuf,
    port: SyntheticPort,
}

thread_local! {
    static FIXTURE: RefCell<Option<Fixture>> = const { RefCell::new(None) };
    static REVIEW_ACTION: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    static CHAT_SWITCH: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
    static OPENAI_WIRE: RefCell<Option<OpenAiWire>> = const { RefCell::new(None) };
    #[cfg(feature = "model-loopback-tests")]
    static CLAUDE_PORT: Cell<Option<u16>> = const { Cell::new(None) };
    #[cfg(feature = "model-loopback-tests")]
    static GEMINI_PORT: Cell<Option<u16>> = const { Cell::new(None) };
}

#[cfg(feature = "model-loopback-tests")]
pub(super) fn take_claude_loopback_port() -> Option<u16> {
    CLAUDE_PORT.take()
}

#[cfg(feature = "model-loopback-tests")]
pub(super) fn take_gemini_loopback_port() -> Option<u16> {
    GEMINI_PORT.take()
}

pub(super) fn spawn_gemini_fixture(
    port: SyntheticPort, selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> std::io::Result<ModelJob> {
    ModelJob::spawn_tool_rewrite_with(selection, prompt, consent, move |request, _| {
        port.0.send((request.selection.clone(), request.prompt.to_owned())).unwrap();
        Ok(serde_json::to_vec(&serde_json::json!({
            "candidates":[{"finishReason":"STOP","content":{"role":"model","parts":[
                {"functionCall":{"name":REPLACE_BODY_TOOL,"args":{"slot":0,"replacement":"합성 변경"}}}
            ]}}]
        })).unwrap())
    })
}

struct OpenAiWire {
    sent: Sender<Vec<u8>>,
    response: Vec<u8>,
}

pub(super) fn spawn_openai_fixture(
    selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> std::io::Result<ModelJob> {
    let wire = OPENAI_WIRE.take()
        .ok_or_else(|| std::io::Error::other("missing synthetic OpenAI transport"))?;
    ModelJob::spawn_tool_rewrite_with(selection, prompt, consent, move |request, cancellation| {
        OpenAiResponses::new().generate_body_tools_with(request, cancellation, |payload| {
            wire.sent.send(payload).unwrap();
            Ok(wire.response)
        })
    })
}

pub(super) fn fixture_active() -> bool {
    FIXTURE.with_borrow(|fixture| fixture.is_some())
}

pub(super) fn fixture_directory() -> Option<PathBuf> {
    FIXTURE.with_borrow(|fixture| fixture.as_ref().map(|fixture| fixture.directory.clone()))
}

pub(super) fn fixture_port() -> Option<SyntheticPort> {
    FIXTURE.with_borrow(|fixture| fixture.as_ref().map(|fixture| fixture.port.clone()))
}

#[derive(Clone)]
pub(super) struct SyntheticPort(Sender<(ModelSelection, String)>);

impl ProviderPort for SyntheticPort {
    fn generate(
        &self, request: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
    ) -> std::result::Result<GenerationOutcome, ModelFailure> {
        assert!(request.consent.is_some());
        self.0.send((request.selection.clone(), request.prompt.to_owned())).unwrap();
        Ok(GenerationOutcome { selection: request.selection.clone(), text: "합성 변경".into() })
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_model_agent_menu_integration() {
    on_test_desktop("ModelAgentMenu", |_| exercise_menu());
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_openai_rewrite_wire_integration() {
    on_test_desktop("OpenAiRewriteWire", |_| {
        use serde_json::{Value, json};
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback) }));
        let provider = ProviderId::OpenAiResponses;
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: "synthetic-openai".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
            replacement: "ABCD",
        }).unwrap();
        let original = editor.encode_document(version, DocumentFormat::Hwpx).unwrap();
        let call = |name: &str, slot: usize, status: &str| json!({
            "type": "function_call", "call_id": "call_synthetic", "name": name, "status": status,
            "arguments": json!({"slot": slot, "replacement":"합성 변경"}).to_string(),
        });
        for (scenario, output, review) in [
            ("decline", vec![call(REPLACE_BODY_TOOL, 0, "completed")], Some(false)),
            ("stale", vec![call(REPLACE_BODY_TOOL, 0, "completed")], None),
            ("cancel", vec![call(REPLACE_BODY_TOOL, 0, "completed")], None),
            ("partial", vec![call(REPLACE_BODY_TOOL, 0, "completed"), call(REPLACE_BODY_TOOL, 0, "in_progress")], None),
            ("unsupported", vec![call("delete_document", 0, "completed")], None),
            ("scope", vec![call(REPLACE_BODY_TOOL, 1, "completed")], None),
            ("apply", vec![call(REPLACE_BODY_TOOL, 0, "completed")], Some(true)),
        ] {
            let input = scratch.path().join(format!("{scenario}.hwpx"));
            std::fs::write(&input, &original).unwrap();
            state.open_document_path(owner, input);
            for _ in 0..4 {
                window_tabs_test::shortcut(state, owner, VK_RIGHT.0, false, true);
            }
            let response = serde_json::to_vec(&json!({"status":"completed","output":output})).unwrap();
            let (sent, observed) = mpsc::channel();
            OPENAI_WIRE.set(Some(OpenAiWire { sent, response }));
            with_review_driver(owner, provider, Some("synthetic-openai"), None, None, || {
                menu(owner, MenuCommand::ModelRewrite);
            });
            let request: Value = serde_json::from_slice(&observed.recv_timeout(Duration::from_secs(2)).unwrap()).unwrap();
            assert_eq!(request["model"], "synthetic-openai");
            assert!(request["input"].as_str().unwrap().ends_with("ABCD"));
            assert_eq!(request["tools"].as_array().unwrap().len(), 1);
            let tool = &request["tools"][0];
            assert_eq!(tool["type"], "function");
            assert_eq!(tool["name"], REPLACE_BODY_TOOL);
            assert_eq!(tool["strict"], true);
            assert_eq!(tool["parameters"], json!({
                "type":"object", "properties":{"slot":{"type":"integer","enum":[0]},"replacement":{"type":"string"}},
                "required":["slot","replacement"], "additionalProperties":false,
            }));
            assert_eq!(request["tool_choice"], json!({"type":"function","name":REPLACE_BODY_TOOL}));
            for flag in ["parallel_tool_calls", "store", "stream"] {
                assert_eq!(request[flag], false);
            }
            wait_for_worker(state);
            if scenario == "stale" {
                unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
            }
            if scenario == "cancel" {
                state.model_job.borrow().as_ref().unwrap().worker.cancel();
            }
            let timer = review.map(|accept| {
                REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
                let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
                assert_ne!(timer, 0);
                timer
            });
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(MODEL_TIMER)), None); }
            if let Some(timer) = timer {
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(REVIEW_ACTION.take().is_none());
            }
            let current = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            assert_eq!(current(), if scenario == "stale" { "X" } else { "ABCD" });
            let mut message = MSG::default();
            let queued = unsafe {
                PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
            }.as_bool();
            assert_eq!(queued, review == Some(true), "{scenario}");
            if queued {
                unsafe { DispatchMessageW(&message); }
                assert_eq!(current(), "합성 변경");
                menu(owner, MenuCommand::Undo);
                assert_eq!(current(), "ABCD");
            }
        }
        FIXTURE.take();
    });
}

fn exercise_menu() {
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }

    let scratch = tempfile::tempdir().unwrap();
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent) }));
    for provider in [ProviderId::GeminiGenerateContent, ProviderId::AnthropicMessages] {
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider, model: "unused-session-model".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });
    }
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "둘째 채팅" }).unwrap()
    else { panic!("thread") };

    let gemini = ProviderId::GeminiGenerateContent;
    let claude = ProviderId::AnthropicMessages;
    with_review_driver(owner, gemini, None, Some("gemini-synthetic"), None, || {
        menu(owner, MenuCommand::ModelGemini);
    });
    assert_prompt_job(state, owner, &observed, gemini, "gemini-synthetic");
    store.refresh().unwrap();
    assert_eq!(store.state().thread(workspace, second).unwrap().model_settings().unwrap().selection().name(),
        "gemini-synthetic");
    switch_chat(owner, 0);
    store.refresh().unwrap();
    assert_eq!(store.state().workspace(workspace).unwrap().active_thread(), first);
    with_review_driver(owner, claude, None, Some("claude-synthetic"), None, || {
        menu(owner, MenuCommand::ModelClaude);
    });
    assert_prompt_job(state, owner, &observed, claude, "claude-synthetic");
    store.refresh().unwrap();
    switch_chat(owner, 1);
    store.refresh().unwrap();
    assert_eq!(store.state().workspace(workspace).unwrap().active_thread(), second);

    let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
    let changed = std::rc::Rc::new(Cell::new(false));
    let recorded = changed.clone();
    with_review_driver(owner, gemini, Some("gemini-synthetic"), None, Some(Box::new(move || {
        let result = ModelSelection::gemini("gemini-later".into()).ok().and_then(|model| {
            competing.set_chat_model(workspace, second, competing.state().revision(), Some(model)).ok()
        });
        recorded.set(result == Some(WorkspaceChange::Updated));
    })), || menu(owner, MenuCommand::ModelPrompt));
    assert!(changed.get());
    assert!(state.model_job.borrow().is_none());
    assert!(observed.try_recv().is_err());

    let input = scratch.path().join("synthetic.hwpx");
    let mut editor = jueony_editor_native::open();
    let version = editor.create_document().unwrap();
    let version = editor.replace_text(ReplaceText {
        version, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
        replacement: "ABCD",
    }).unwrap();
    std::fs::write(&input, editor.encode_document(version, DocumentFormat::Hwpx).unwrap()).unwrap();
    state.open_document_path(owner, input);
    for _ in 0..4 {
        window_tabs_test::shortcut(state, owner, VK_RIGHT.0, false, true);
    }

    for accept in [false, true] {
        with_review_driver(owner, gemini, Some("gemini-later"), None, None, || {
            menu(owner, MenuCommand::ModelRewrite);
        });
        let (model, prompt) = observed.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!((model.provider(), model.name()), (gemini, "gemini-later"));
        assert!(prompt.ends_with("ABCD"));
        wait_for_worker(state);
        REVIEW_ACTION.set(Some((accept, Instant::now() + Duration::from_secs(5))));
        let timer = unsafe { SetTimer(Some(owner), 127, 25, Some(drive_tool_review)) };
        assert_ne!(timer, 0);
        unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(MODEL_TIMER)), None); }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        assert!(REVIEW_ACTION.take().is_none());
        let mut message = MSG::default();
        let queued = unsafe {
            PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE)
        }.as_bool();
        assert_eq!(queued, accept);
        if queued {
            unsafe { DispatchMessageW(&message); }
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "합성 변경");
            menu(owner, MenuCommand::Undo);
        }
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "ABCD");
    }
    FIXTURE.take();
}

fn menu(owner: HWND, command: MenuCommand) {
    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), None); }
}

fn assert_prompt_job(
    state: &WindowState, owner: HWND, observed: &Receiver<(ModelSelection, String)>,
    provider: ProviderId, name: &str,
) {
    let pending = state.model_job.borrow_mut().take().unwrap();
    unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
    let ModelOutput::Text(result) = pending.worker.finish().unwrap().unwrap() else { panic!("expected text") };
    let (selection, prompt) = observed.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!((selection.provider(), selection.name()), (provider, name));
    assert_eq!(selection, result.selection);
    assert_eq!(prompt, "합성 질문");
}

fn wait_for_worker(state: &WindowState) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !state.model_job.borrow().as_ref().unwrap().worker.is_finished() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

unsafe extern "system" fn drive_tool_review(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((accept, deadline)) = REVIEW_ACTION.get() else { return };
    let Some(dialog) = owned_popup(owner) else {
        if Instant::now() >= deadline {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                PostQuitMessage(1);
            }
        }
        return;
    };
    REVIEW_ACTION.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        let command = if accept { IDOK } else { IDCANCEL };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
    }
}


fn switch_chat(owner: HWND, index: usize) {
    CHAT_SWITCH.set(Some((index, Instant::now() + Duration::from_secs(5))));
    let timer = unsafe { SetTimer(Some(owner), 128, 25, Some(drive_chat_switch)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::Workspaces);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    assert!(CHAT_SWITCH.take().is_none());
}

fn owned_popup(owner: HWND) -> Option<HWND> {
    unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| {
        popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner)
    })
}

unsafe extern "system" fn drive_chat_switch(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((index, deadline)) = CHAT_SWITCH.get() else { return };
    let popup = owned_popup(owner);
    if let Some((dialog, threads)) = popup.and_then(|dialog| {
        // THREADS and SWITCH_THREAD in the native workspace dialog.
        unsafe { GetDlgItem(Some(dialog), 301) }.ok().map(|threads| (dialog, threads))
    }) {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if SendMessageW(threads, LB_SETCURSEL, Some(WPARAM(index)), None).0 == index as isize {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(309)), None);
                CHAT_SWITCH.set(None);
            }
            SendMessageW(dialog, WM_CLOSE, None, None);
        }
    } else if Instant::now() >= deadline {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(dialog) = popup {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
    }
}
