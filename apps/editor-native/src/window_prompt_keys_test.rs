use super::*;
use crate::clipboard::{TextClipboard, WindowsClipboard};
use serde_json::json;
use sha2::{Digest, Sha256};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_RETURN},
    WindowsAndMessaging::{ES_READONLY, GetWindowLongPtrW, GWL_STYLE, GetWindowTextLengthW, GetWindowTextW, SetWindowPos,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, WM_CLOSE, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION, WM_KEYUP},
};

const PROMPT: i32 = 102;
const ERROR: i32 = 104;
const REVIEW_TEXT: i32 = 106;
const TEXT: &str = "첫\r\n둘";

struct Driver {
    approve: bool,
    input_checked: bool,
    review: Option<String>,
    deadline: Instant,
}

struct InspectedFailure {
    shown: String,
    selection: (u32, u32),
    clipboard: Option<(String, String)>,
}

thread_local! {
    static DRIVER: Cell<Option<Driver>> = const { Cell::new(None) };
    static INSPECTED_FAILURE: Cell<Option<InspectedFailure>> = const { Cell::new(None) };
    static COPY_ON_PRIVATE_STATION: Cell<bool> = const { Cell::new(false) };
    static DETAIL_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[test]
#[ignore = "requires an isolated Windows desktop and WinHTTP loopback"]
fn native_model_prompt_enter_reviews_multiline_before_transfer() {
    on_test_desktop("ModelPromptKeys", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::AnthropicMessages,
            model: "claude-synthetic".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });

        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "요청 소유 업무".into() }).unwrap()
        else { panic!("workspace") };
        let thread = store.state().workspace(workspace).unwrap().active_thread();
        let selection = crate::model_job::select_model(ProviderId::AnthropicMessages, "claude-synthetic".into()).unwrap();
        store.set_chat_model(workspace, thread, store.state().revision(), Some(selection)).unwrap();

        let blocked = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        blocked.set_nonblocking(true).unwrap();
        let blocked_port = blocked.local_addr().unwrap().port();
        CLAUDE_PORT.set(Some(blocked_port));
        drive(owner, false);
        assert_eq!(CLAUDE_PORT.take(), Some(blocked_port));
        assert!(matches!(blocked.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
        assert!(!state.model_session.has_request());

        let open = || menu(owner, MenuCommand::ModelShowRequestFailure);
        let error = ModelFailure::HttpStatus(503);
        unsafe { SetWindowPos(owner, None, 0, 0, 320, 250, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER) }.unwrap();
        for (headers, expected) in [
            ("request-id: synthetic-only\r\n", format!("{error}\r\n요청 지문 (SHA-256) {:x}", Sha256::digest(b"synthetic-only"))),
            ("", error.to_string()),
        ] {
            let (port, received, server) = window_claude_agent_test::serve_wire_status(
                "POST /v1/messages HTTP/1.1", "503 Unavailable", headers.to_owned(),
                json!({"error":"synthetic private details"}),
            );
            CLAUDE_PORT.set(Some(port));
            drive(owner, true);
            assert!(state.preview.borrow().notice().is_some_and(|notice| notice.contains("응답을 기다립니다")));
            let request = received.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(request["messages"][0]["content"], TEXT);
            server.join().unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            let id = loop {
                let worker = state.model_session.test_worker().unwrap();
                if worker.finished { break worker.id; }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            };
            unsafe { SendMessageW(owner, WM_TIMER, Some(WPARAM(id)), None); }
            let notice = if headers.is_empty() { error.to_string() } else { format!("{error} AI 메뉴에서 요청 오류 상세 보기를 여세요.") };
            assert_eq!(state.preview.borrow().notice(), Some(notice.as_str()));
            assert!(!state.model_session.has_request());
            assert!(owned_popup(owner).is_none());
            let observed = inspect_details(owner, open).expect("focused read-only error details");
            assert_eq!(observed.shown, expected);
            assert_eq!(observed.selection, (0, expected.encode_utf16().count() as u32));
            assert!(observed.clipboard.is_none());
        }

        let source_tab = state.active_document_tab().unwrap();
        assert!(state.create_document_tab(owner, None));
        assert_ne!(state.active_document_tab(), Some(source_tab));
        assert!(inspect_details(owner, open).is_none(), "another document showed the headerless failure");
        state.activate_document_tab(owner, source_tab).unwrap();
        assert_eq!(state.current_provider_failure().as_deref(), Some(error.to_string().as_str()));
        store.refresh().unwrap();
        store.apply(WorkspaceCommand::CreateThread { workspace, title: "다른 채팅" }).unwrap();
        assert!(inspect_details(owner, open).is_none(), "another chat showed the headerless failure");
        store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무".into() }).unwrap();
        assert!(inspect_details(owner, open).is_none(), "old provider error opened in another workspace");
        assert_eq!(state.preview.borrow().notice(), Some("현재 문서와 업무에서 확인할 요청 오류 상세가 없습니다."));
        FIXTURE.take();
    });
}

// Called only by the existing optional private-station clipboard roundtrip after its station check.
pub(in crate::window) fn verify_private_failure_copy(owner: HWND) {
    let expected = format!("{}\r\n요청 지문 (SHA-256) {:x}", ModelFailure::HttpStatus(503), Sha256::digest(b"synthetic-only"));
    WindowsClipboard(owner).write("unchanged before Ctrl+C").unwrap();
    COPY_ON_PRIVATE_STATION.set(true);
    let inspected = inspect_details(owner, || {
        crate::story_dialog::inspect_selected_text(owner, "요청 오류 상세 보기", "Ctrl+C", &expected).unwrap();
    });
    COPY_ON_PRIVATE_STATION.set(false);
    let (before, after) = inspected.expect("read-only error field").clipboard.expect("private clipboard copy");
    assert_eq!(before, "unchanged before Ctrl+C");
    assert_eq!(after, expected);
}

fn inspect_details(owner: HWND, open: impl FnOnce()) -> Option<InspectedFailure> {
    INSPECTED_FAILURE.take();
    DETAIL_DEADLINE.set(Some(Instant::now() + Duration::from_secs(5)));
    let timer = unsafe { SetTimer(Some(owner), 137, 25, Some(copy_details)) };
    assert_ne!(timer, 0);
    open();
    unsafe { let _ = KillTimer(Some(owner), timer); }
    INSPECTED_FAILURE.take()
}

unsafe extern "system" fn copy_details(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(dialog) = owned_popup(owner) else { return };
    let edit = unsafe { GetDlgItem(Some(dialog), crate::story_dialog::EDIT.into()) }.ok();
    if let Some(edit) = edit.filter(|&edit| unsafe { GetFocus() == edit
        && GetWindowLongPtrW(edit, GWL_STYLE) & ES_READONLY as isize != 0 })
    {
        let (mut start, mut end) = (0u32, 0u32);
        unsafe { SendMessageW(edit, windows::Win32::UI::Controls::EM_GETSEL,
            Some(WPARAM((&mut start as *mut u32) as usize)), Some(LPARAM((&mut end as *mut u32) as isize))); }
        let clipboard = COPY_ON_PRIVATE_STATION.get().then(|| {
            let mut clipboard = WindowsClipboard(owner);
            let before = clipboard.read().ok().flatten().unwrap_or_default();
            // The standard EDIT receives the translated Ctrl+C character on its focused selection.
            unsafe { SendMessageW(edit, WM_CHAR, Some(WPARAM(3)), Some(LPARAM(1))); }
            (before, clipboard.read().ok().flatten().unwrap_or_default())
        });
        INSPECTED_FAILURE.set(Some(InspectedFailure { shown: text(edit), selection: (start, end), clipboard }));
    } else if DETAIL_DEADLINE.get().is_some_and(|deadline| Instant::now() < deadline) {
        return;
    }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_CLOSE, None, None);
    }
}

fn drive(owner: HWND, approve: bool) {
    DRIVER.set(Some(Driver {
        approve, input_checked: false, review: None, deadline: Instant::now() + Duration::from_secs(8),
    }));
    let timer = unsafe { SetTimer(Some(owner), 133, 25, Some(drive_dialog)) };
    assert_ne!(timer, 0);
    menu(owner, MenuCommand::ModelClaude);
    unsafe { let _ = KillTimer(Some(owner), timer); }
    let driver = DRIVER.take().unwrap();
    assert!(driver.input_checked);
    assert_eq!(driver.review.as_deref(), Some(TEXT));
}

unsafe extern "system" fn drive_dialog(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(mut driver) = DRIVER.take() else { return };
    let popup = owned_popup(owner);
    if Instant::now() >= driver.deadline {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(dialog) = popup {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
            }
        }
    } else if let Some(dialog) = popup {
        if !driver.input_checked {
            if let Ok(prompt) = unsafe { GetDlgItem(Some(dialog), PROMPT) } {
                driver.input_checked = exercise_input(dialog, prompt);
            }
        } else if let Ok(review) = unsafe { GetDlgItem(Some(dialog), REVIEW_TEXT) } {
            driver.review = Some(text(review));
            let action = if driver.approve { IDOK } else { IDCANCEL };
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None); }
        }
    }
    DRIVER.set(Some(driver));
}

fn exercise_input(dialog: HWND, prompt: HWND) -> bool {
    let send = |message, value| unsafe {
        SendMessageW(prompt, message, Some(WPARAM(value)), Some(LPARAM(1)));
    };
    let enter = usize::from(VK_RETURN.0);
    unsafe { let _ = SetFocus(Some(prompt)); }
    let empty = text(prompt).is_empty();
    send(WM_CHAR, enter);
    let error = unsafe { GetDlgItem(Some(dialog), ERROR) }.ok().is_some_and(|field| !text(field).is_empty());
    send(WM_CHAR, '첫' as usize);
    let mut saved = [0; 256];
    if unsafe { GetKeyboardState(&mut saved) }.is_err() {
        return false;
    }
    let mut shift = saved;
    shift[usize::from(VK_SHIFT.0)] = 0x80;
    if unsafe { SetKeyboardState(&shift) }.is_err() {
        return false;
    }
    send(WM_KEYDOWN, enter);
    let _ = unsafe { SetKeyboardState(&saved) };
    send(WM_CHAR, enter);
    send(WM_KEYUP, enter);
    send(WM_CHAR, '둘' as usize);

    // The standard EDIT receives the compatibility composition messages from Windows.
    send(WM_IME_STARTCOMPOSITION, 0);
    send(WM_KEYDOWN, enter);
    send(WM_CHAR, enter);
    send(WM_IME_ENDCOMPOSITION, 0);
    send(WM_CHAR, enter);
    send(WM_KEYUP, enter);
    let unchanged = text(prompt) == TEXT;
    let down = MSG {
        hwnd: prompt, message: WM_KEYDOWN, wParam: WPARAM(enter),
        lParam: LPARAM(1), ..Default::default()
    };
    let routed = unsafe { IsDialogMessageW(dialog, &down) }.as_bool();
    empty && error && unchanged && routed
}

fn text(field: HWND) -> String {
    let mut buffer = vec![0; unsafe { GetWindowTextLengthW(field) }.max(0) as usize + 1];
    let length = unsafe { GetWindowTextW(field, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}
