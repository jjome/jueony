use super::*;
use crate::model_dialog::chat_model_win32_test::with_review_driver;
use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange,
    model_runtime::{Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ProviderPort},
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

#[path = "reference_pdf_win32_driver.rs"]
mod pdf_driver;
#[path = "../tests/support/word_fixture.rs"]
mod word_fixture;

struct Fixture {
    directory: PathBuf,
    port: SyntheticPort,
    pdf_tool: Option<PathBuf>,
}

thread_local! {
    static FIXTURE: RefCell<Option<Fixture>> = const { RefCell::new(None) };
    static REVIEW_ACTION: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    static CHAT_SWITCH: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
}

pub(super) fn fixture_active() -> bool {
    FIXTURE.with_borrow(|fixture| fixture.is_some())
}

pub(super) fn fixture_directory() -> Option<PathBuf> {
    FIXTURE.with_borrow(|fixture| fixture.as_ref().map(|fixture| fixture.directory.clone()))
}

pub(super) fn fixture_reference_source() -> Option<(PathBuf, Option<PathBuf>)> {
    FIXTURE.with_borrow(|fixture| {
        let fixture = fixture.as_ref()?;
        Some((fixture.directory.clone(), fixture.pdf_tool.clone()))
    })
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

    fn generate_with_references(
        &self, request: GenerationRequest<'_>, _: ModelReferenceData, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration,
    ) -> std::result::Result<GenerationOutcome, ModelFailure> {
        let mut result = self.generate(request, key, cancellation, timeout)?;
        result.text = "합성 참고 응답".into();
        Ok(result)
    }
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_model_agent_menu_integration() {
    on_test_desktop("ModelAgentMenu", |_| exercise_menu());
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PdfDispatchCase { Approved, Cancelled, OtherChat, ChangedModel, ChangedDestination, ReplacedSource }

#[test]
#[ignore = "requires isolated Win32 desktop, JUEONY_PDFTOTEXT and JUEONY_PDF_UI_FIXTURE"]
fn native_pdf_chat_model_dispatch() {
    on_test_desktop("PdfChatModel", |_| exercise_pdf_dispatch());
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WordDispatchCase { Approved, Cancelled, OtherChat, ReplacedSource, InvalidDocument }

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn native_word_reference_dispatch() {
    on_test_desktop("WordReference", |_| exercise_word_dispatch());
}

fn exercise_word_dispatch() {
    use WordDispatchCase::*;

    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let path = linked.join("sample.docx");
    let document = word_fixture::package(word_fixture::XML);
    let updated_document = word_fixture::package(&word_fixture::XML.replace("미선택", "갱신"));
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));

    let provider = ProviderId::AnthropicMessages;
    let model = ModelSelection::anthropic("claude-word-synthetic".into()).unwrap();
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: "unused-session-model".into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "Word 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
    else { panic!("thread") };
    store.attach_folder(workspace, &linked).unwrap();
    let scenario = pdf_driver::Scenario {
        files: 1, hits: 2, needle: "예산 & 😀", label: "sample.docx",
        location: "3번째 문단", excluded: &["미선택", "다음 줄", "삭제됨"],
    };

    for case in [Approved, Cancelled, OtherChat, ReplacedSource, InvalidDocument] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        if case == InvalidDocument {
            let invalid = word_fixture::package("<document><body /></document>");
            std::fs::write(&path, &invalid).unwrap();
            let (_, visited) = pdf_driver::drive_reference(owner, scenario, || false,
                || menu(owner, MenuCommand::ModelWithReference));
            assert_eq!(visited, 1);
            assert!(state.model_job.borrow().is_none());
            assert!(observed.try_recv().is_err());
            assert_eq!(std::fs::read(&path).unwrap(), invalid);
            continue;
        }
        std::fs::write(&path, &document).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let source = path.clone();
        let replacement = updated_document.clone();
        let mutation = std::rc::Rc::new(Cell::new(false));
        let observed_mutation = mutation.clone();
        let decide = move || {
            let succeeded = match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread {
                    workspace, thread: second,
                }).is_ok(),
                ReplacedSource => std::fs::write(&source, &replacement).is_ok(),
                _ => true,
            };
            observed_mutation.set(succeeded);
            case != Cancelled
        };
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive_reference(owner, scenario, decide, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{case:?}");
        assert!(mutation.get(), "{case:?}");
        if case == Approved {
            let pending = state.model_job.borrow_mut().take().expect("approved Word worker");
            unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
            assert_eq!(pending.worker.finish().unwrap().unwrap().text, "합성 참고 응답");
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                (model.clone(), "합성 질문".to_owned()));
        } else {
            assert!(state.model_job.borrow().is_none(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
        let expected = if case == ReplacedSource { &updated_document } else { &document };
        assert_eq!(&std::fs::read(&path).unwrap(), expected);
    }
    FIXTURE.take();
}

fn exercise_pdf_dispatch() {
    use PdfDispatchCase::*;

    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }

    let scratch = tempfile::tempdir().unwrap();
    let linked = scratch.path().join("linked");
    std::fs::create_dir(&linked).unwrap();
    let pdf = std::fs::read(std::env::var_os("JUEONY_PDF_UI_FIXTURE").unwrap()).unwrap();
    let path = linked.join("sample.pdf");
    std::fs::write(linked.join("other.pdf"), &pdf).unwrap();

    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture {
        directory: scratch.path().to_owned(),
        port: SyntheticPort(sent),
        pdf_tool: Some(PathBuf::from(std::env::var_os("JUEONY_PDFTOTEXT").unwrap())),
    }));
    let provider = ProviderId::AnthropicMessages;
    let model = ModelSelection::anthropic("claude-synthetic".into()).unwrap();
    let changed_model = ModelSelection::anthropic("claude-later".into()).unwrap();
    let changed_destination = ModelSelection::gemini("claude-synthetic".into()).unwrap();
    assert_eq!(changed_model.destination(), model.destination());
    assert_ne!(changed_destination.destination(), model.destination());
    state.model_preferences.borrow_mut().push(ModelPreferences {
        provider, model: "unused-session-model".into(),
        key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
    });

    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "PDF 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap()
    else { panic!("thread") };
    store.attach_folder(workspace, &linked).unwrap();

    for case in [Approved, Cancelled, OtherChat, ChangedModel, ChangedDestination, ReplacedSource] {
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
        store.set_chat_model(workspace, first, store.state().revision(), Some(model.clone())).unwrap();
        std::fs::write(&path, &pdf).unwrap();
        let mut competing = WorkspaceStore::open(scratch.path()).unwrap();
        let replacement = path.clone();
        let updated = std::rc::Rc::new(Cell::new(false));
        let signalled = updated.clone();
        let changed = match case {
            ChangedModel => Some(changed_model.clone()),
            ChangedDestination => Some(changed_destination.clone()),
            _ => None,
        };
        let decide = move || {
            let succeeded = match case {
                OtherChat => competing.apply(WorkspaceCommand::SwitchThread {
                    workspace, thread: second,
                }).is_ok(),
                ChangedModel | ChangedDestination => competing.set_chat_model(
                    workspace, first, competing.state().revision(), changed.clone(),
                ).is_ok(),
                ReplacedSource => std::fs::write(&replacement, b"replaced while reviewing").is_ok(),
                _ => true,
            };
            signalled.set(succeeded);
            case != Cancelled
        };
        let (_, visited) = with_review_driver(owner, provider, Some(model.name()), None, None, || {
            pdf_driver::drive(owner, true, decide, || menu(owner, MenuCommand::ModelWithReference))
        });
        assert_eq!(visited, 3, "{case:?}");
        assert!(updated.get(), "{case:?}");
        if case == Approved {
            let pending = state.model_job.borrow_mut().take().expect("approved PDF worker");
            unsafe { let _ = KillTimer(Some(owner), MODEL_TIMER); }
            let outcome = pending.worker.finish().unwrap().unwrap();
            assert_eq!(outcome.text, "합성 참고 응답");
            assert_eq!(observed.recv_timeout(Duration::from_secs(2)).unwrap(),
                (model.clone(), "합성 질문".to_owned()));
        } else {
            assert!(state.model_job.borrow().is_none(), "{case:?}");
            assert!(observed.try_recv().is_err(), "{case:?}");
        }
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"replaced while reviewing");
    assert_eq!(std::fs::read(linked.join("other.pdf")).unwrap(), pdf);
    FIXTURE.take();
}

fn exercise_menu() {
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }

    let scratch = tempfile::tempdir().unwrap();
    let (sent, observed) = mpsc::channel();
    FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(sent), pdf_tool: None }));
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
    let result = pending.worker.finish().unwrap().unwrap();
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
