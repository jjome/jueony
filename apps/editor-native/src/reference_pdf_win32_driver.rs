use std::cell::{Cell, RefCell};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::WindowsAndMessaging::{
            CallNextHookEx, GW_OWNER, GetDlgItem, GetWindow,
            GetWindowTextLengthW, GetWindowTextW, HCBT_ACTIVATE, IDCANCEL, IDOK, LBN_SELCHANGE,
            LB_GETCOUNT, LB_GETTEXT, LB_SETCURSEL, LB_SETSEL, MSG, PostMessageW, SendMessageW,
            SetDlgItemTextW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT, WH_GETMESSAGE,
            WM_APP, WM_CLOSE, WM_COMMAND,
        },
    },
    core::{PCWSTR},
};

pub fn drive<T>(owner: HWND, multiple: bool, decide: impl FnMut() -> bool + 'static, invoke: impl FnOnce() -> T) -> (T, u8) {
    OWNER.set(owner);
    PASSED.set(0);
    DRIVE.set(Some((multiple, Box::new(decide))));
    let thread = unsafe { GetCurrentThreadId() };
    let activate_hook = unsafe { SetWindowsHookExW(WH_CBT, Some(activate), None, thread) }.unwrap();
    let message_hook = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(message), None, thread) }.unwrap();
    let result = invoke();
    unsafe {
        UnhookWindowsHookEx(message_hook).unwrap();
        UnhookWindowsHookEx(activate_hook).unwrap();
    }
    DRIVE.take();
    (result, PASSED.get())
}

const CHECK: u32 = WM_APP + 91;
pub const NEEDLE: &str = "둘째 쪽 한글";
thread_local! {
    static OWNER: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PASSED: Cell<u8> = const { Cell::new(0) };
    static DRIVE: RefCell<Option<(bool, Box<dyn FnMut() -> bool>)>> = const { RefCell::new(None) };
}

windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

fn control(dialog: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(Some(dialog), id) }.unwrap_or_default()
}

fn text(window: HWND) -> String {
    let mut buffer = vec![0; unsafe { GetWindowTextLengthW(window) } as usize + 1];
    let count = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..count])
}

fn command(dialog: HWND, id: i32, notification: u32) {
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM((notification as usize) << 16 | id as usize)),
        Some(LPARAM(control(dialog, id).0 as isize))) };
}

fn exercise(dialog: HWND) -> bool {
    let title = text(dialog);
    if title == "연결된 참고 문서 선택" {
        let files = control(dialog, 103);
        let expected = DRIVE.with_borrow(|driver| if driver.as_ref().unwrap().0 { 2 } else { 1 });
        if unsafe { SendMessageW(files, LB_GETCOUNT, None, None) }.0 != expected {
            return false;
        }
        unsafe { SendMessageW(files, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(-1))) };
        command(dialog, 103, LBN_SELCHANGE);
    } else if title == "참고 자료 인용문 선택" {
        let query: Vec<_> = NEEDLE.encode_utf16().chain([0]).collect();
        if unsafe { SetDlgItemTextW(dialog, 107, PCWSTR(query.as_ptr())) }.is_err() {
            return false;
        }
        command(dialog, 108, 0);
        let matches = control(dialog, 109);
        let expected = DRIVE.with_borrow(|driver| if driver.as_ref().unwrap().0 { 2 } else { 1 });
        if unsafe { SendMessageW(matches, LB_GETCOUNT, None, None) }.0 != expected {
            return false;
        }
        let mut row = [0u16; 256];
        let count = unsafe { SendMessageW(matches, LB_GETTEXT, Some(WPARAM((expected - 1) as usize)),
            Some(LPARAM(row.as_mut_ptr() as isize))) }.0;
        if count <= 0 || String::from_utf16_lossy(&row[..count as usize]) != "sample.pdf · 2쪽" {
            return false;
        }
        unsafe { SendMessageW(matches, LB_SETCURSEL, Some(WPARAM((expected - 1) as usize)), None) };
        command(dialog, 109, LBN_SELCHANGE);
        if text(control(dialog, 110)) != NEEDLE {
            return false;
        }
    } else if title == "참고 자료 인용문 전송 확인" {
        let excerpts = text(control(dialog, 102));
        if !excerpts.contains("sample.pdf") || !excerpts.contains("2쪽") || excerpts.matches(NEEDLE).count() != 1
            || excerpts.contains("other.pdf") || excerpts.contains("Gamma Three") || excerpts.contains("Alpha One") {
            return false;
        }
        PASSED.set(PASSED.get() + 1);
        command(dialog, if DRIVE.with_borrow_mut(|driver| (driver.as_mut().unwrap().1)()) { IDOK.0 } else { IDCANCEL.0 }, 0);
        return true;
    } else {
        return false;
    }
    PASSED.set(PASSED.get() + 1);
    command(dialog, IDOK.0, 0);
    true
}

unsafe extern "system" fn activate(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
    if code == HCBT_ACTIVATE as i32 {
        let dialog = HWND(word.0 as _);
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(OWNER.get())
            && matches!(text(dialog).as_str(),
                "연결된 참고 문서 선택" | "참고 자료 인용문 선택" | "참고 자료 인용문 전송 확인")
        {
            let _ = unsafe { PostMessageW(Some(dialog), CHECK, WPARAM(0), LPARAM(0)) };
        }
    }
    unsafe { CallNextHookEx(None, code, word, data) }
}

unsafe extern "system" fn message(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(message) = unsafe { (data.0 as *const MSG).as_ref() } {
            if message.message == CHECK && !exercise(message.hwnd) {
                let _ = unsafe { PostMessageW(Some(message.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
    }
    unsafe { CallNextHookEx(None, code, word, data) }
}
