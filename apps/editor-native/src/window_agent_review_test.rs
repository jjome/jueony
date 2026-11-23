use super::*;
use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
use windows::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GW_OWNER, GetWindow, IDOK, WM_QUIT, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

#[derive(Clone, Copy, Debug)]
enum Scenario { Escape, Close, Stale, Apply, OwnerClose }

thread_local! {
    static DRIVER: Cell<Option<(Scenario, u16)>> = const { Cell::new(None) };
    static SENT: Cell<bool> = const { Cell::new(false) };
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn native_agent_review_queue_integration() {
    on_test_desktop("AgentReviewQueue", |_| {
        for scenario in [Scenario::Escape, Scenario::Close, Scenario::Stale, Scenario::Apply, Scenario::OwnerClose] {
            exercise(scenario);
            let mut message = MSG::default();
            unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
        }
    });
}

fn exercise(scenario: Scenario) {
    let window = Window::create().unwrap();
    let owner = window.hwnd;
    let state = &window.state;
    state.enable_document_tabs(owner).unwrap();
    let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("agent.hwpx");
    let paragraph = Paragraph { section: 0, index: 0 };
    let mut editor = jueony_editor_native::open();
    let empty = editor.create_document().unwrap();
    let authored = editor.replace_text(ReplaceText {
        version: empty, range: TextRange { paragraph, bytes: 0..0 }, replacement: "ABCD",
    }).unwrap();
    let original = editor.encode_document(authored, DocumentFormat::Hwpx).unwrap();
    std::fs::write(&input, &original).unwrap();
    state.open_document_path(owner, input.clone());
    for _ in 0..4 {
        shortcut(state, owner, VK_RIGHT.0, false, true);
    }
    let ranges = vec![TextRange { paragraph, bytes: 0..2 }, TextRange { paragraph, bytes: 2..4 }];
    let review = state.preview.borrow().capture_agent_tool_review(Some(ranges)).unwrap();
    let version = review.version();
    let field = unsafe {
        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!("Focus target"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP, 8, 8, 140, 22, Some(owner), None, Some(window.instance), None).unwrap()
    };
    unsafe {
        let _ = SetActiveWindow(owner);
        let _ = SetFocus(Some(field));
        assert_eq!(GetFocus(), field);
    }
    DRIVER.set(Some((scenario, 0)));
    SENT.set(false);
    assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive)) }, 0);
    // This is the same response entry point used by the Rewrite menu after the model job finishes.
    state.review_agent_tools(owner, review, ["한글", "변경"].into_iter().enumerate().map(|(slot, value)| AgentToolCall {
        id: format!("synthetic_{slot}"), name: REPLACE_BODY_TOOL.into(), slot, replacement: value.into(),
    }).collect());
    let _ = unsafe { KillTimer(Some(owner), 127) };
    assert!(SENT.get(), "{scenario:?}: no modal action was delivered");
    assert!(unsafe { IsWindowEnabled(owner) }.as_bool());
    assert_eq!(unsafe { GetFocus() }, field, "{scenario:?}: previous focus was not restored");
    assert!(state.preview.borrow().is_current_version(version));

    let mut event = MSG::default();
    let posted = unsafe { PeekMessageW(&mut event, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
    let confirmed = matches!(scenario, Scenario::Stale | Scenario::Apply | Scenario::OwnerClose);
    assert_eq!(posted, confirmed);
    assert_eq!(state.agent_review.borrow().is_some(), confirmed);
    let text = || state.preview.borrow().text_snapshot().unwrap().text.to_owned();
    match scenario {
        Scenario::Escape | Scenario::Close => assert_eq!(text(), "ABCD"),
        Scenario::Stale => {
            // A manual Windows character message is processed before the deferred reply.
            unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))) };
            assert_eq!(text(), "X");
            unsafe { DispatchMessageW(&event) };
            assert_eq!(text(), "X");
            assert!(state.agent_review.borrow().is_none());
            command(owner, MenuCommand::Undo);
            assert_eq!(text(), "ABCD");
        }
        Scenario::Apply => {
            unsafe { DispatchMessageW(&event) };
            assert_eq!(text(), "한글변경");
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().version.revision, version.revision + 1);
            unsafe { DispatchMessageW(&event) };
            command(owner, MenuCommand::Undo);
            assert_eq!(text(), "ABCD");
            assert!(state.agent_review.borrow().is_none());
            command(owner, MenuCommand::Undo);
            assert_eq!(text(), "ABCD");
        }
        Scenario::OwnerClose => {
            // Put the event back on the real queue and close the owner before it can execute.
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), event.message, event.wParam, event.lParam).unwrap();
                SendMessageW(owner, WM_CLOSE, None, None);
            }
            assert!(!unsafe { IsWindow(Some(owner)) }.as_bool());
            assert!(state.agent_review.borrow().is_none());
            assert_eq!(text(), "ABCD");
            assert_eq!(std::fs::read(input).unwrap(), original);
        }
    }
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((scenario, ticks)) = DRIVER.get() else { return };
    let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| {
        popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner)
    });
    if ticks >= 120 {
        DRIVER.set(None);
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            if let Some(dialog) = dialog {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
        return;
    }
    DRIVER.set(Some((scenario, ticks + 1)));
    let Some(dialog) = dialog else { return };
    DRIVER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        match scenario {
            Scenario::Escape => {
                let message = MSG { hwnd: GetFocus(), message: WM_KEYDOWN, wParam: WPARAM(VK_ESCAPE.0.into()), ..Default::default() };
                SENT.set(IsDialogMessageW(dialog, &message).as_bool());
                if !SENT.get() { SendMessageW(dialog, WM_CLOSE, None, None); }
            }
            Scenario::Close => {
                SendMessageW(dialog, WM_CLOSE, None, None);
                SENT.set(true);
            }
            _ => {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
                SENT.set(true);
            }
        }
    }
}
