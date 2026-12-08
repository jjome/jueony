//! Hangul 2024's 현재 쪽만 감추기 dialog: what the page the caret is on leaves out.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// 머리말, 꼬리말, 쪽 번호, 쪽 테두리, 쪽 배경, 바탕쪽.
const FIRST: u16 = 2810;
const ALL: u16 = 2820;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 현재 쪽만 감추기 (449 x 248 with its title bar).
static LAYOUT: Layout = Layout { width: 447, height: 217, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 330, 196])] };

static CONTROLS: [Control; 11] = [
    c(SET, Kind::DefaultButton, [356, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [356, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 299, 16], "감출 내용"),
    c(FIRST, Kind::Check, [42, 46, 90, 20], "머리말(&H)"),
    c(FIRST + 1, Kind::Check, [141, 46, 90, 20], "꼬리말(&F)"),
    c(FIRST + 2, Kind::Check, [42, 70, 90, 20], "쪽 번호(&N)"),
    c(FIRST + 3, Kind::Check, [141, 70, 100, 20], "쪽 테두리(&B)"),
    c(FIRST + 4, Kind::Check, [42, 94, 90, 20], "쪽 배경(&G)"),
    c(FIRST + 5, Kind::Check, [141, 94, 90, 20], "바탕쪽(&M)"),
    c(ALL, Kind::Button, [42, 118, 66, 24], "모두 선택"),
    c(0, Kind::Status, [30, 158, 304, 36], "머리말이나 꼬리말, 바탕쪽에 삽입한 쪽 번호를 감추고 싶을 때에는 머리말이나 꼬리말, 바탕쪽을 감추어야 합니다."),
];

struct State {
    start: [bool; 6],
    result: Cell<Option<[bool; 6]>>,
}

/// Shows 현재 쪽만 감추기 with `start` ticked (머리말, 꼬리말, 쪽 번호, 쪽 테두리, 쪽 배경, 바탕쪽);
/// returns the boxes as 설정 left them.
pub(crate) fn choose_hidden(owner: HWND, start: [bool; 6]) -> Option<[bool; 6]> {
    let state = State { start, result: Cell::new(None) };
    let template = hd::template("현재 쪽만 감추기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            for (index, on) in state.start.iter().enumerate() {
                let _ = unsafe { CheckDlgButton(window, i32::from(FIRST) + index as i32, DLG_BUTTON_CHECK_STATE(u32::from(*on))) };
            }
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
        (ALL, 0) => {
            for index in 0..6 {
                let _ = unsafe { CheckDlgButton(window, i32::from(FIRST) + index, BST_CHECKED) };
            }
        }
        (SET, 0) => {
            let mut boxes = [false; 6];
            for (index, on) in boxes.iter_mut().enumerate() {
                *on = unsafe { IsDlgButtonChecked(window, i32::from(FIRST) + index as i32) } == BST_CHECKED.0;
            }
            state.result.set(Some(boxes));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        _ => return 0,
    }
    1
}
