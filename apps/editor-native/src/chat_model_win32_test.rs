use super::*;
use crate::{chat_record::ChatModelContext, model_job::ModelJob};
use jueony_editor_native::{
    model_runtime::{Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ProviderPort},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore, WorkspaceStoreError},
};
use std::{sync::Arc, time::{Duration, Instant}};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, KillTimer,
    PostQuitMessage, SetTimer, WINDOW_EX_STYLE,
};

type ReviewEdit = Box<dyn FnOnce()>;

struct Driver {
    expected: Option<String>,
    selected: Option<String>,
    review_edit: Option<ReviewEdit>,
    titles: [Vec<u16>; 2],
    observed: Option<String>,
    reviewed: bool,
    accept: bool,
    deadline: Instant,
}

thread_local! {
    pub(crate) static FIXTURE_KEY: Cell<Option<&'static str>> = const { Cell::new(None) };
    static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) };
}

unsafe extern "system" fn drive_modal(owner: HWND, _: u32, timer: usize, _: u32) {
    DRIVER.with_borrow_mut(|driver| {
        let Some(driver) = driver else { return };
        let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| unsafe {
            if popup == owner || GetWindow(popup, GW_OWNER).ok() != Some(owner) {
                return false;
            }
            let mut title = [0u16; 128];
            let length = GetWindowTextW(popup, &mut title).max(0) as usize;
            driver.titles.iter().any(|expected| expected.as_slice() == &title[..=length])
        });
        if Instant::now() >= driver.deadline {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                if let Some(popup) = popup {
                    let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), Some(LPARAM(0)));
                } else {
                    PostQuitMessage(1);
                }
            }
            return;
        }
        let Some(popup) = popup else { return };
        let mut command = IDOK;
        if let Ok(model) = unsafe { GetDlgItem(Some(popup), i32::from(MODEL)) } {
            let mut text = [0u16; MAX_MODEL_UNITS + 1];
            let len = unsafe { GetWindowTextW(model, &mut text) } as usize;
            driver.observed = Some(String::from_utf16_lossy(&text[..len]));
            if let Ok(prompt) = unsafe { GetDlgItem(Some(popup), i32::from(PROMPT)) } {
                if unsafe { GetWindowTextLengthW(prompt) } == 0 {
                    let _ = unsafe { SetDlgItemTextW(popup, i32::from(PROMPT), w!("합성 질문")) };
                }
            }
            if let Some(key) = FIXTURE_KEY.take() {
                let key: Vec<_> = key.encode_utf16().chain([0]).collect();
                if unsafe { SetDlgItemTextW(popup, i32::from(KEY), PCWSTR(key.as_ptr())) }.is_err() {
                    return;
                }
            }
            if let Some(selected) = &driver.selected {
                let selected: Vec<_> = selected.encode_utf16().chain([0]).collect();
                if unsafe { SetDlgItemTextW(popup, i32::from(MODEL), PCWSTR(selected.as_ptr())) }.is_err() {
                    return;
                }
            }
        } else if unsafe { GetDlgItem(Some(popup), i32::from(DISPLAY_MODEL)) }.is_ok() {
            if let Some(edit) = driver.review_edit.take() {
                edit();
            }
            driver.reviewed = true;
            if !driver.accept {
                command = IDCANCEL;
            }
        } else {
            return;
        }
        unsafe { let _ = SendMessageW(popup, WM_COMMAND, Some(WPARAM(command.0 as usize)), Some(LPARAM(0))); }
    });
}

fn review(
    owner: HWND, provider: ProviderId, preferred: Option<&str>, chosen: Option<&str>,
    review_edit: Option<ReviewEdit>,
) -> ApprovedModelRequest {
    with_review_driver(owner, provider, preferred, chosen, review_edit, || {
        confirm_model_request(owner, provider, preferred, true, Some("합성 질문"))
    }).unwrap().unwrap()
}

pub(crate) fn with_review_driver<T>(
    owner: HWND, provider: ProviderId, preferred: Option<&str>, chosen: Option<&str>,
    review_edit: Option<ReviewEdit>, invoke: impl FnOnce() -> T,
) -> T {
    drive_review(owner, provider, preferred, chosen, review_edit, true, invoke)
}

#[cfg(feature = "model-loopback-tests")]
pub(crate) fn decline_network_review<T>(
    owner: HWND, provider: ProviderId, preferred: &str, invoke: impl FnOnce() -> T,
) -> T {
    drive_review(owner, provider, Some(preferred), None, None, false, invoke)
}

fn drive_review<T>(
    owner: HWND, provider: ProviderId, preferred: Option<&str>, chosen: Option<&str>,
    review_edit: Option<ReviewEdit>, accept: bool, invoke: impl FnOnce() -> T,
) -> T {
    let label = provider_label(provider);
    let titles = [format!("{label} 요청"), format!("{label} 외부 전송 확인")]
        .map(|title| title.encode_utf16().chain([0]).collect());
    DRIVER.set(Some(Driver {
        expected: preferred.map(str::to_owned), selected: chosen.map(str::to_owned),
        review_edit, titles, observed: None, reviewed: false, accept, deadline: Instant::now() + Duration::from_secs(15),
    }));
    let timer = unsafe { SetTimer(Some(owner), 129, 20, Some(drive_modal)) };
    assert_ne!(timer, 0);
    let result = invoke();
    unsafe { let _ = KillTimer(Some(owner), timer); }
    let driver = DRIVER.take().unwrap();
    assert_eq!(driver.observed, Some(driver.expected.unwrap_or_default()));
    assert!(driver.reviewed);
    result
}

struct DummyProvider;

#[test]
fn local_model_port_requires_explicit_ascii_nonzero_u16() {
    for bad in ["", "0", "00000", "65536", "000001", "+80", "80 ", "１２３", "127.0.0.1:80", "http://localhost"] {
        assert!(parse_local_port(bad).is_none(), "{bad:?}");
    }
    assert_eq!(parse_local_port("1").unwrap().get(), 1);
    assert_eq!(parse_local_port("65535").unwrap().get(), 65535);
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
#[ignore = "requires Win32 isolated desktop access"]
fn local_model_hwnd_rejects_bad_port_and_cancel_preserves_selection() {
    crate::window::on_test_desktop("LocalModelSettings", |_| {
        thread_local! {
            static STEP: Cell<u8> = const { Cell::new(0) };
            static EXPIRED: Cell<bool> = const { Cell::new(false) };
            static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
        }
        unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
            // Test callbacks do not panic across the Win32 boundary.
            let expired = DEADLINE.get().is_some_and(|deadline| Instant::now() >= deadline);
            let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()
                .filter(|&popup| popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner));
            if expired {
                EXPIRED.set(true);
                unsafe { let _ = KillTimer(Some(owner), timer); }
            }
            let Some(popup) = popup else {
                if expired { unsafe { PostQuitMessage(1); } }
                return;
            };
            let send = |command| unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), Some(LPARAM(0))) };
            if expired {
                send(usize::from(CANCEL));
                return;
            }
            if unsafe { GetDlgItem(Some(popup), i32::from(KEY)) }.is_ok() {
                EXPIRED.set(true);
                send(usize::from(CANCEL));
                return;
            }
            match STEP.get() {
                0 => {
                    unsafe {
                        let _ = SetDlgItemTextW(popup, i32::from(MODEL), w!("synthetic-local"));
                        let _ = SetDlgItemTextW(popup, i32::from(LOCAL_PORT), w!("655360"));
                    }
                    send(usize::from(ACTION));
                    STEP.set(1);
                }
                1 if read_text(popup, INPUT_ERROR, 96).is_ok_and(|hint| hint.contains("65535")) => {
                    unsafe { let _ = SetDlgItemTextW(popup, i32::from(LOCAL_PORT), w!("42351")); }
                    send(usize::from(ACTION));
                    STEP.set(2);
                }
                2 if read_text(popup, LOCAL_PORT, 5).is_ok_and(|port| port == "42351") => {
                    unsafe { let _ = SetDlgItemTextW(popup, i32::from(LOCAL_PORT), w!("42352")); }
                    send(usize::from(CANCEL));
                    STEP.set(3);
                }
                _ => {}
            }
        }
        let owner = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Synthetic local-model owner"),
                WS_POPUP, 0, 0, 200, 100, None, None, None, None)
        }.unwrap();
        DEADLINE.set(Some(Instant::now() + Duration::from_secs(10)));
        let timer = unsafe { SetTimer(Some(owner), 133, 20, Some(drive)) };
        assert_ne!(timer, 0);
        let selected = choose_local_model(owner, None).unwrap().unwrap();
        assert_eq!(selected.name(), "synthetic-local");
        assert_eq!(selected.destination(), "http://127.0.0.1:42351/v1/chat/completions");
        assert!(choose_local_model(owner, Some(&selected)).unwrap().is_none());
        assert_eq!(selected.destination(), "http://127.0.0.1:42351/v1/chat/completions");
        assert_eq!(STEP.get(), 3);
        assert!(!EXPIRED.get());
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            DestroyWindow(owner).unwrap();
        }
    });
}

impl ProviderPort for DummyProvider {
    fn generate(
        &self, request: GenerationRequest<'_>, _: &ApiKey, _: &Cancellation, _: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        assert!(request.consent.is_some());
        assert_eq!(request.prompt, "합성 질문");
        Ok(GenerationOutcome { selection: request.selection.clone(), text: "합성 응답".into() })
    }
}

#[test]
#[ignore = "requires Win32 desktop access"]
fn chat_record_win32_model_selection_and_stale_review() {
    let owner = unsafe {
        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("NR-20 synthetic owner"),
            WS_POPUP, 0, 0, 200, 100, None, None, None, None)
    }.unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut store = WorkspaceStore::open(scratch.path()).unwrap();
    let WorkspaceChange::WorkspaceCreated(workspace) =
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap()
    else { panic!("workspace") };
    let first = store.state().workspace(workspace).unwrap().active_thread();
    let WorkspaceChange::ThreadCreated(second) =
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "둘째 채팅" }).unwrap()
    else { panic!("thread") };
    let default = ProviderId::OpenAiResponses;
    let gemini = ProviderId::GeminiGenerateContent;
    let claude = ProviderId::AnthropicMessages;

    let mut chat = ChatModelContext::open(scratch.path()).unwrap().unwrap();
    let (provider, model) = chat.preferred_model(Some(gemini), default);
    assert_eq!((provider, model), (gemini, None));
    let approved = review(owner, provider, model, Some("gemini-synthetic"), None);
    let (selection, consent) = chat.confirm(approved.selection).unwrap();
    let output = ModelJob::spawn_with(DummyProvider, selection, approved.prompt, consent,
        Arc::new(ApiKey::new("synthetic-only".into()).unwrap()), None).unwrap().finish().unwrap().unwrap();
    let crate::model_job::ModelOutput::Text(output) = output else { panic!("expected text output") };
    assert_eq!(output.selection.provider(), gemini);
    assert_eq!(output.text, "합성 응답");

    store.refresh().unwrap();
    store.apply(WorkspaceCommand::SwitchThread { workspace, thread: first }).unwrap();
    let mut chat = ChatModelContext::open(scratch.path()).unwrap().unwrap();
    assert_eq!(chat.preferred_model(None, default), (default, None));
    let approved = review(owner, claude, None, Some("claude-synthetic"), None);
    assert_eq!(chat.confirm(approved.selection).unwrap().0.provider(), claude);
    store.refresh().unwrap();
    store.apply(WorkspaceCommand::SwitchThread { workspace, thread: second }).unwrap();
    let mut chat = ChatModelContext::open(scratch.path()).unwrap().unwrap();
    let (provider, model) = chat.preferred_model(None, default);
    assert_eq!((provider, model), (gemini, Some("gemini-synthetic")));

    let mut other = WorkspaceStore::open(scratch.path()).unwrap();
    let concurrent_result = std::rc::Rc::new(Cell::new(false));
    let observed_result = concurrent_result.clone();
    let approved = review(owner, provider, model, None, Some(Box::new(move || {
        let changed = ModelSelection::gemini("gemini-later".into()).ok().and_then(|selection| {
            other.set_chat_model(workspace, second, other.state().revision(), Some(selection)).ok()
        });
        observed_result.set(changed == Some(WorkspaceChange::Updated));
    })));
    assert!(concurrent_result.get());
    assert!(matches!(chat.confirm(approved.selection), Err(WorkspaceStoreError::StaleState)));
    let reopened = ChatModelContext::open(scratch.path()).unwrap().unwrap();
    assert_eq!(reopened.preferred_model(None, default), (gemini, Some("gemini-later")));
    unsafe { DestroyWindow(owner).unwrap(); }
}
