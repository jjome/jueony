use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_RETURN},
    WindowsAndMessaging::{GetWindowTextLengthW, GetWindowTextW, WM_IME_ENDCOMPOSITION, WM_IME_STARTCOMPOSITION, WM_KEYUP},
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

thread_local! {
    static DRIVER: Cell<Option<Driver>> = const { Cell::new(None) };
}

#[test]
#[ignore = "requires an isolated Windows desktop and WinHTTP loopback"]
fn native_model_prompt_enter_reviews_multiline_before_transfer() {
    on_test_desktop("ModelPromptKeys", |_| {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(owner, SW_SHOWNOACTIVATE); }
        let scratch = tempfile::tempdir().unwrap();
        let (fallback, _) = mpsc::channel();
        FIXTURE.set(Some(Fixture { directory: scratch.path().to_owned(), port: SyntheticPort(fallback), pdf_tool: None }));
        state.model_preferences.borrow_mut().push(ModelPreferences {
            provider: ProviderId::AnthropicMessages,
            model: "claude-synthetic".into(),
            key: Arc::new(ApiKey::new("synthetic-only".into()).unwrap()),
        });

        let blocked = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        blocked.set_nonblocking(true).unwrap();
        let blocked_port = blocked.local_addr().unwrap().port();
        CLAUDE_PORT.set(Some(blocked_port));
        drive(owner, false);
        assert_eq!(CLAUDE_PORT.take(), Some(blocked_port));
        assert!(matches!(blocked.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
        assert!(!state.model_session.has_request());

        let (port, received, server) = window_claude_agent_test::serve_wire_status(
            "POST /v1/messages HTTP/1.1", "503 Unavailable", "request-id: synthetic-only\r\n".to_owned(),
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
        let expected = format!("{} 요청 지문 (SHA-256) {:x}", ModelFailure::HttpStatus(503), Sha256::digest(b"synthetic-only"));
        assert_eq!(state.preview.borrow().notice(), Some(expected.as_str()));
        assert!(!state.model_session.has_request());
        FIXTURE.take();
    });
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
