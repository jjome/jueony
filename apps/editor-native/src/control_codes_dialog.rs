//! Hangul 2024's 조판 부호 지우기 dialog: a checked list of control codes to remove, 모두 선택,
//! and 지우기, which stays off until something is checked.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const REMOVE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FIRST: u16 = 2000;
const ALL: u16 = 2010;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 300,
    height: 262,
    controls: &CONTROLS,
    decor: &[Decor::Frame([12, 14, 194, 236])],
};

/// The kinds in the engine's order, which is also Hangul's 가나다 order.
static CONTROLS: [Control; 10] = [
    off(REMOVE, Kind::DefaultButton, [214, 14, 76, 25], "지우기(&D)"),
    c(CANCEL, Kind::Button, [214, 46, 76, 25], "취소"),
    c(0, Kind::Section, [22, 22, 176, 16], "조판 부호 목록"),
    c(FIRST, Kind::Check, [30, 48, 160, 22], "각주"),
    c(FIRST + 1, Kind::Check, [30, 74, 160, 22], "그림"),
    c(FIRST + 2, Kind::Check, [30, 100, 160, 22], "새 번호"),
    c(FIRST + 3, Kind::Check, [30, 126, 160, 22], "수식"),
    c(FIRST + 4, Kind::Check, [30, 152, 160, 22], "양식 개체"),
    c(FIRST + 5, Kind::Check, [30, 178, 160, 22], "하이퍼링크"),
    c(ALL, Kind::Button, [22, 214, 70, 24], "모두 선택"),
];

struct State {
    kinds: Cell<u8>,
}

/// Shows 조판 부호 지우기; returns the chosen kinds as bits (각주 = bit 0 … 하이퍼링크 = bit 5).
pub(crate) fn choose_control_codes(owner: HWND) -> Option<u8> {
    let state = State { kinds: Cell::new(0) };
    let template = hd::template("조판 부호 지우기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    (result == REMOVE as isize && state.kinds.get() != 0).then(|| state.kinds.get())
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn checked(window: HWND) -> u8 {
    (0..6).filter(|index| unsafe { IsDlgButtonChecked(window, i32::from(FIRST + index)) } == BST_CHECKED.0)
        .fold(0, |kinds, index| kinds | (1 << index))
}

/// 지우기 is on only while something is checked, as in Hangul.
fn refresh(window: HWND) {
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(REMOVE)) } {
        let _ = unsafe { EnableWindow(button, checked(window) != 0) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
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
        (REMOVE, 0) => {
            state.kinds.set(checked(window));
            let _ = unsafe { EndDialog(window, REMOVE as isize) };
        }
        (ALL, 0) => {
            // 모두 선택 checks every kind; pressed again with all checked, it clears them.
            let mark = if checked(window) == 0b11_1111 { BST_UNCHECKED } else { BST_CHECKED };
            for index in 0..6 {
                let _ = unsafe { CheckDlgButton(window, i32::from(FIRST + index), mark) };
            }
            refresh(window);
        }
        (id, 0) if (FIRST..FIRST + 6).contains(&id) => refresh(window),
        _ => return 0,
    }
    1
}
