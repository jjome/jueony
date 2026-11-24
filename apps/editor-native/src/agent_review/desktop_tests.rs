use super::*;
use crate::model_dialog::confirm_agent_edit;
use jueony_editor_native::{Paragraph, open};
use std::{cell::Cell, ffi::c_void, ptr::null};
use windows::{
    Win32::{
        Foundation::{HANDLE, HINSTANCE, HWND, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus, VK_ESCAPE},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GW_OWNER, GWLP_USERDATA,
                GetDlgItem, GetWindow, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
                IsDialogMessageW, KillTimer, MSG, PostQuitMessage, SendMessageW, SetTimer,
                SetWindowLongPtrW, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_KEYDOWN,
                WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::{BOOL, Error, PCWSTR, w},
};

windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
    mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);

#[derive(Clone, Copy, Debug)]
enum Action {
    Escape,
    Close,
    Apply,
}

struct Driver<'a> {
    action: Action,
    before: &'a str,
    after: &'a str,
    ticks: Cell<u16>,
    result: Cell<Option<Result<(), &'static str>>>,
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn owned_agent_review_returns_focus_and_dispatches_only_live_confirmations() {
    with_review_desktop(|| {
        exercise(Action::Escape, false);
        exercise(Action::Close, false);
        exercise(Action::Apply, true);
        exercise(Action::Apply, false);
    });
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn a043_local_wire_uses_the_native_agent_confirmation() {
    with_review_desktop(|| super::line_number_tests::exercise_line_number_wire(|review, confirmed| {
        let action = if confirmed { Action::Apply } else { Action::Escape };
        run_modal(action, &review.before, &review.after)
    }));
}

fn with_review_desktop(exercise: impl FnOnce() + Send + 'static) {
    let (desktop, result) = std::thread::spawn(move || {
        let name: Vec<_> = format!("Jueony-Agent-Review-{}", std::process::id())
            .encode_utf16().chain([0]).collect();
        // A new UI thread attaches to this desktop without switching the input desktop.
        let desktop = unsafe {
            CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null())
        };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(exercise));
        (desktop.0.addr(), result)
    }).join().unwrap();
    assert!(unsafe { CloseDesktop(HANDLE(desktop as *mut c_void)) }.as_bool(), "{}", Error::from_thread());
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

fn exercise(action: Action, change_document: bool) {
    let body = Paragraph { section: 0, index: 0 };
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let insert = TextRange { paragraph: body, bytes: 0..0 };
    let original = "원래 문장";
    let seeded = editor.replace_text(ReplaceText {
        version: blank, range: insert, replacement: original,
    }).unwrap();
    let encoded = editor.encode_document(seeded, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
    let version = editor.open_document(&encoded).unwrap();
    let ranges = [
        TextRange { paragraph: body, bytes: 0.."원래".len() },
        TextRange { paragraph: body, bytes: "원래 ".len()..original.len() },
    ];
    let mut port = AgentToolPort::default();
    let round = port.begin(&editor, version, &ranges).unwrap();
    port.receive(&round, ["검토한", "결과"].into_iter().enumerate().map(|(slot, replacement)| AgentToolCall {
        id: format!("call_{slot}"), name: REPLACE_BODY_TOOL.into(), slot, replacement: replacement.into(),
    }).collect()).unwrap();
    let (before, after): (Vec<_>, Vec<_>) = port.previews(&round).unwrap()
        .map(|edit| (edit.before.to_owned(), edit.after.to_owned())).unzip();
    let accepted = run_modal(action, &before.join("\r\n"), &after.join("\r\n"));

    if !accepted {
        port.cancel();
        assert_eq!(port.apply_confirmed(&round, &mut editor, version, &ranges), Err(AgentToolPortError::Cancelled));
        assert_eq!(editor.paragraph(version, body).unwrap(), original);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
        return;
    }
    port.confirm(&round).unwrap();
    if change_document {
        let current = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: body, bytes: original.len()..original.len() },
            replacement: " 수동",
        }).unwrap();
        assert_eq!(port.apply_confirmed(&round, &mut editor, current, &ranges),
                   Err(AgentToolPortError::Edit(AgentEditError::StaleRevision)));
        assert_eq!(editor.paragraph(current, body).unwrap(), "원래 문장 수동");
        let undone = editor.undo(current).unwrap();
        assert_eq!(editor.paragraph(undone, body).unwrap(), original);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        return;
    }
    let updated = port.apply_confirmed(&round, &mut editor, version, &ranges).unwrap();
    assert_eq!(editor.paragraph(updated, body).unwrap(), "검토한 결과");
    let undone = editor.undo(updated).unwrap();
    assert_eq!(editor.paragraph(undone, body).unwrap(), original);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
}

fn run_modal(action: Action, before: &str, after: &str) -> bool {
    let driver = Driver { action, before, after, ticks: Cell::new(0), result: Cell::new(None) };
    unsafe {
        let instance = Some(HINSTANCE(GetModuleHandleW(None).unwrap().0));
        let owner = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Agent review fixture"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 340, 180, None, None, instance, None).unwrap();
        let field = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!("Original focus"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP, 8, 8, 240, 24, Some(owner), None, instance, None).unwrap();
        let _ = SetActiveWindow(owner);
        let _ = SetFocus(Some(field));
        assert_eq!(GetFocus(), field);
        SetWindowLongPtrW(owner, GWLP_USERDATA, (&raw const driver) as isize);
        assert_ne!(SetTimer(Some(owner), 1, 25, Some(drive)), 0);
        let accepted = confirm_agent_edit(owner, before, after);
        let _ = KillTimer(Some(owner), 1);
        let enabled = IsWindowEnabled(owner).as_bool();
        // The shell knows this field is still a child of the re-enabled owner.
        if enabled {
            let _ = SetFocus(Some(field));
        }
        let focus = GetFocus();
        DestroyWindow(owner).unwrap();
        driver.result.get().expect("Win32 modal driver ran").unwrap();
        assert!(enabled, "{action:?} left the owner disabled");
        assert_eq!(focus, field, "{action:?} did not restore the original focus");
        let accepted = accepted.unwrap();
        assert_eq!(accepted, matches!(action, Action::Apply));
        accepted
    }
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(driver) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const Driver<'_>).as_ref() })
        else { return };
    let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&window| {
        window != owner && unsafe { GetWindow(window, GW_OWNER) }.ok() == Some(owner)
    });
    driver.ticks.set(driver.ticks.get() + 1);
    if driver.ticks.get() >= 120 {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            driver.result.set(Some(Err("owned modal fixture timed out")));
            if let Some(dialog) = dialog {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
        return;
    }
    let Some(dialog) = dialog else { return };
    if driver.result.get().is_some() {
        return;
    }
    let result = unsafe { drive_dialog(owner, dialog, driver) };
    driver.result.set(Some(result));
    if result.is_err() {
        unsafe { SendMessageW(dialog, WM_CLOSE, None, None) };
    }
}

unsafe fn drive_dialog(owner: HWND, dialog: HWND, driver: &Driver<'_>) -> Result<(), &'static str> {
    if unsafe { IsWindowEnabled(owner) }.as_bool() {
        return Err("modal did not disable its owner");
    }
    for (id, expected) in [(108, driver.before), (109, driver.after)] {
        let field = unsafe { GetDlgItem(Some(dialog), id) }.map_err(|_| "missing preview control")?;
        let mut units = vec![0; expected.encode_utf16().count() + 2];
        let length = unsafe { GetWindowTextW(field, &mut units) } as usize;
        if String::from_utf16_lossy(&units[..length]) != expected {
            return Err("preview differs from the approved batch");
        }
    }
    match driver.action {
        Action::Escape => {
            let focus = unsafe { GetFocus() };
            let cancel = unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.map_err(|_| "missing cancel control")?;
            if focus != cancel {
                return Err("cancel did not get initial focus");
            }
            let message = MSG { hwnd: focus, message: WM_KEYDOWN, wParam: WPARAM(VK_ESCAPE.0.into()), ..Default::default() };
            if !unsafe { IsDialogMessageW(dialog, &message) }.as_bool() {
                return Err("dialog manager rejected Escape");
            }
        }
        Action::Close => { unsafe { SendMessageW(dialog, WM_CLOSE, None, None) }; }
        Action::Apply => { unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None) }; }
    }
    Ok(())
}
