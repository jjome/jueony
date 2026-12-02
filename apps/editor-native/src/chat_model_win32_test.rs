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

#[cfg(feature = "native-isolated-desktop-tests")]
pub(crate) fn with_copy_password_driver<T>(owner: HWND, mismatch: bool, invoke: impl FnOnce() -> T) -> T {
    thread_local! {
        static COPY_DRIVER: Cell<(bool, bool)> = const { Cell::new((false, false)) };
        static COPY_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        if COPY_DEADLINE.get().is_some_and(|deadline| Instant::now() >= deadline) {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                PostQuitMessage(1);
            }
            return;
        }
        let Ok(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if popup == owner || unsafe { GetWindow(popup, GW_OWNER) }.ok() != Some(owner)
            || unsafe { GetDlgItem(Some(popup), i32::from(PASSWORD_CONFIRMATION)) }.is_err()
        {
            return;
        }
        unsafe { let _ = KillTimer(Some(owner), timer); }
        let mismatch = COPY_DRIVER.get().0;
        let first = Zeroizing::new([u16::from(b'a'); 17]);
        let mut first = first;
        first[16] = 0;
        let mut second = Zeroizing::new(*first);
        if mismatch { second[0] = u16::from(b'b'); }
        unsafe {
            let _ = SetDlgItemTextW(popup, i32::from(COPY_PASSWORD), PCWSTR(first.as_ptr()));
            let _ = SetDlgItemTextW(popup, i32::from(PASSWORD_CONFIRMATION), PCWSTR(second.as_ptr()));
            SendMessageW(popup, WM_COMMAND, Some(WPARAM(usize::from(ACTION))), None);
        }
        // A mismatch must leave the owned dialog open and show its validation message.
        let rejected = if mismatch {
            let visible = unsafe { GetDlgItem(Some(popup), i32::from(INPUT_ERROR)) }.ok()
                .is_some_and(|label| unsafe { GetWindowTextLengthW(label) } > 0);
            unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(usize::from(CANCEL))), None); }
            visible
        } else { false };
        COPY_DRIVER.set((mismatch, rejected));
    }
    COPY_DRIVER.set((mismatch, false));
    COPY_DEADLINE.set(Some(Instant::now() + Duration::from_secs(15)));
    let timer = unsafe { SetTimer(Some(owner), 130, 20, Some(drive)) };
    assert_ne!(timer, 0);
    let result = invoke();
    unsafe { let _ = KillTimer(Some(owner), timer); }
    COPY_DEADLINE.set(None);
    assert_eq!(COPY_DRIVER.get().1, mismatch);
    result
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
        confirm_model_request(owner, provider, preferred, crate::model_dialog::RequestCredential::ApiKey, Some("합성 질문"))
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

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
#[ignore = "requires isolated Win32 desktop access"]
fn n030_read_seed_scope_review_produces_only_current_body_addresses() {
    crate::window::on_test_desktop("N030ReadSeed", |_| {
        use jueony_editor_native::{
            DocumentFormat, DocumentSourceLocation, Paragraph, TextPosition,
            document_context::{ApprovedDocumentContext, ContextError},
            document_read_seed::{ApprovedReadSeed, ReadSeedError, ReadSeedScope},
            model_runtime::ChatModelSettings,
        };
        use serde_json::{Value, json};
        use std::sync::atomic::AtomicBool;
        thread_local! {
            static SEED_REVIEW: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
            static SEED_REVIEW_SEEN: Cell<bool> = const { Cell::new(false) };
        }
        unsafe extern "system" fn drive_seed(owner: HWND, _: u32, timer: usize, _: u32) {
            let Some((allow, deadline)) = SEED_REVIEW.get() else { return };
            if let Some(dialog) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()
                .filter(|&dialog| dialog != owner && unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner))
            {
                let mut title = [0u16; 64];
                let len = unsafe { GetWindowTextW(dialog, &mut title) }.max(0) as usize;
                if String::from_utf16_lossy(&title[..len]) == "본문 읽기 범위 확인" {
                    let displayed = read_text(dialog, DISPLAY_TEXT, MAX_RESPONSE_UNITS).ok();
                    let seen = displayed.is_some_and(|text| text.contains("2구역") && text.contains("40개")
                        && text.contains("4000자") && !text.contains("IDENTICAL SECRET"));
                    SEED_REVIEW_SEEN.set(seen);
                    let id = if allow && seen { IDOK } else { IDCANCEL };
                    unsafe { let _ = SendMessageW(dialog, WM_COMMAND, Some(WPARAM(id.0 as usize)), None); }
                    return;
                }
            }
            if Instant::now() >= deadline {
                unsafe { let _ = KillTimer(Some(owner), timer); PostQuitMessage(1); }
            }
        }
        let owner = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("N030 synthetic scope owner"),
                WS_POPUP, 0, 0, 200, 100, None, None, None, None)
        }.unwrap();
        let approve = |allow| {
            SEED_REVIEW_SEEN.set(false);
            SEED_REVIEW.set(Some((allow, Instant::now() + Duration::from_secs(5))));
            let timer = unsafe { SetTimer(Some(owner), 143, 25, Some(drive_seed)) };
            assert_ne!(timer, 0);
            let answer = confirm_read_seed_scope(owner, 1).unwrap();
            unsafe { let _ = KillTimer(Some(owner), timer); }
            SEED_REVIEW.take();
            assert!(SEED_REVIEW_SEEN.get());
            answer
        };
        let (workspace, thread, other_thread) = serde_json::from_value(json!([1, 2, 3])).unwrap();
        let selection = ModelSelection::openai("synthetic-read-only".into()).unwrap();
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let repeated = format!("IDENTICAL SECRET {}🧭", "가".repeat(4100));
        let mut body = format!("{repeated}{repeated}");
        body.push_str(&"\nUNREAD TAIL".repeat(46));
        let authored = editor.paste_body(blank, start, start, &body).unwrap().version;
        let authored = editor.insert_section_break(authored, TextPosition { byte: repeated.len(), ..start }).unwrap().version;
        let authored = editor.insert_table(authored, TextPosition { paragraph: Paragraph { section: 1, index: 4 }, byte: 1 }, 1, 1).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = editor.encode_document(authored, format).unwrap();
            let mut reopened = jueony_editor_native::open();
            let version = reopened.open_document(&bytes).unwrap();
            let before_approval = reopened.encode_document(version, format).unwrap();
            assert!(reopened.source_locations(version).unwrap()
                .any(|location| matches!(location, DocumentSourceLocation::Cell(_))));
            let scope = ReadSeedScope { tab: 7, version, workspace_revision: 11,
                chat: ChatModelSettings::new(workspace, thread, selection.clone()) };
            let token = |allow| approve(allow).then(|| {
                ApprovedReadSeed::after_user_approval(&reopened, scope.clone(), 1).unwrap()
            });
            assert!(token(false).is_none());
            let result = token(true).unwrap().into_seed_payload(&reopened, &scope, &AtomicBool::new(false)).unwrap();
            let addresses = reopened.source_locations(version).unwrap().filter_map(|location| match location {
                DocumentSourceLocation::Body(address) if address.section == 1 =>
                    Some(json!({"section":address.section,"paragraph":address.index})),
                _ => None,
            }).take(40).collect::<Vec<_>>();
            assert_eq!(addresses.len(), 40);
            assert_eq!(serde_json::from_slice::<Value>(&result).unwrap(), json!({
                "type":"jueony_read_only_seed", "addresses":addresses,
                "max_characters":4000, "max_paragraphs":40,
                "proposal_instruction":"Optionally suggest one listed address as JSON only: {\"action\":\"read\",\"paragraph\":{\"section\":0,\"index\":0},\"start\":0,\"count\":4000}. Replace section and index with the listed section and paragraph."
            }));
            let changed_chat = ReadSeedScope { chat: ChatModelSettings::new(workspace, other_thread, selection.clone()), ..scope.clone() };
            assert_eq!(token(true).unwrap().into_seed_payload(&reopened, &changed_chat, &AtomicBool::new(false)),
                Err(ReadSeedError::ScopeChanged));
            let changed_revision = ReadSeedScope { workspace_revision: 12, ..scope.clone() };
            assert_eq!(token(true).unwrap().into_seed_payload(&reopened, &changed_revision, &AtomicBool::new(false)),
                Err(ReadSeedError::ScopeChanged));
            let changed_tab = ReadSeedScope { tab: 8, ..scope.clone() };
            assert_eq!(token(true).unwrap().into_seed_payload(&reopened, &changed_tab, &AtomicBool::new(false)),
                Err(ReadSeedError::ScopeChanged));
            assert_eq!(token(true).unwrap().into_seed_payload(&reopened, &scope, &AtomicBool::new(true)),
                Err(ReadSeedError::Cancelled));
            let mut read = ApprovedDocumentContext::from_user_approval(&reopened, version, Vec::new()).unwrap();
            let paragraph = read.list(&reopened, 1, 0).unwrap().paragraphs.into_iter().find(|&address| {
                reopened.paragraph(version, address).is_ok_and(|text| text.chars().count() > 4000)
            }).expect("long body paragraph in the approved section");
            assert_eq!(read.read(&reopened, paragraph, 0, 4000).unwrap().text.chars().count(), 4000);
            assert!(matches!(read.read(&reopened, paragraph, 4000, 1), Err(ContextError::BudgetExceeded)));
            assert!(reopened.encode_document(version, format).unwrap() == before_approval,
                "approval changed the reopened document");
            let approved = token(true).unwrap();
            let replacement = reopened.open_document(&bytes).unwrap();
            let reopened_scope = ReadSeedScope { version: replacement, ..scope };
            assert_eq!(approved.into_seed_payload(&reopened, &reopened_scope, &AtomicBool::new(false)),
                Err(ReadSeedError::ScopeChanged));
        }
        unsafe { DestroyWindow(owner).unwrap(); }
    });
}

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
