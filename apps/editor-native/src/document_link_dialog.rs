//! 파일 › 문서 연결: the document this one goes on into, for 인쇄's 연결된 문서 포함.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const PATH: u16 = 2970;
const BROWSE: u16 = 2971;
const UNLINK: u16 = 2972;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 470, height: 170, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 7] = [
    c(SET, Kind::DefaultButton, [376, 14, 80, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [376, 46, 80, 26], "취소"),
    c(0, Kind::Label, [16, 16, 250, 20], "연결할 문서"),
    field(PATH, [20, 40, 300, 22], ""),
    c(BROWSE, Kind::Button, [326, 39, 32, 24], "..."),
    c(UNLINK, Kind::Button, [20, 72, 90, 26], "연결 해제"),
    c(0, Kind::Status, [16, 106, 440, 52],
        "연결한 문서는 인쇄의 '연결된 문서 포함'으로 이 문서 뒤에 이어서 인쇄됩니다. 연결은 HWP와 HWPX로 저장할 때 함께 저장됩니다."),
];

struct State {
    path: String,
    result: RefCell<Option<Option<String>>>,
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// Shows 문서 연결 with `current`; returns the new link on 설정 (`Some(None)` removes it).
pub(crate) fn show(owner: HWND, current: Option<&str>) -> Option<Option<String>> {
    let state = State { path: current.unwrap_or_default().to_owned(), result: RefCell::new(None) };
    let template = hd::template("문서 연결", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            set_text(window, PATH, &state.path);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (SET, 0) => {
            let typed = text(window, PATH).trim().to_owned();
            *state.result.borrow_mut() = Some((!typed.is_empty()).then_some(typed));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (BROWSE, 0) => {
            if let Ok(Some(path)) = crate::file_dialog::open_document(window) {
                set_text(window, PATH, &path.to_string_lossy());
            }
        }
        (UNLINK, 0) => set_text(window, PATH, ""),
        _ => return 0,
    }
    1
}
