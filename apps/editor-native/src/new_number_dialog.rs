//! Hangul 2024's 새 번호로 시작 dialog: which numbering to restart and the number it starts from.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::w;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// Radios in the engine's kind order: 쪽, 각주, 미주, 그림, 표, 수식 번호.
const PAGE: u16 = 1900;
const EQUATION: u16 = 1905;
const START: u16 = 1910;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 326,
    height: 171,
    controls: &CONTROLS,
    decor: &[Decor::Frame([19, 25, 204, 132])],
};

// Hangul shows the six kinds in two columns: 쪽/그림, 각주/표, 미주/수식.
static CONTROLS: [Control; 12] = [
    c(INSERT, Kind::DefaultButton, [234, 18, 77, 25], "넣기(&D)"),
    c(CANCEL, Kind::Button, [234, 50, 77, 25], "취소"),
    c(0, Kind::Section, [30, 33, 186, 16], "번호 종류"),
    c(PAGE, Kind::Radio, [46, 56, 80, 20], "쪽 번호"),
    c(PAGE + 1, Kind::Radio, [46, 80, 80, 20], "각주 번호"),
    c(PAGE + 2, Kind::Radio, [46, 104, 80, 20], "미주 번호"),
    c(PAGE + 3, Kind::Radio, [127, 56, 80, 20], "그림 번호"),
    c(PAGE + 4, Kind::Radio, [127, 80, 80, 20], "표 번호"),
    c(EQUATION, Kind::Radio, [127, 104, 80, 20], "수식 번호"),
    c(0, Kind::Label, [30, 134, 50, 20], "시작 번호"),
    field(START, [86, 135, 56, 18], ""),
    c(START + SPIN, Kind::Spin, [146, 131, 15, 25], ""),
];

struct State {
    choice: Cell<Option<(u8, u16)>>,
}

/// Shows 새 번호로 시작; returns the kind (engine order) and starting number for 넣기.
pub(crate) fn choose_new_number(owner: HWND) -> Option<(u8, u16)> {
    let state = State { choice: Cell::new(None) };
    let template = hd::template("새 번호로 시작", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.choice.get()
}

/// The starting number typed in the field, from 1 to 65535.
pub(crate) fn parse_start(text: &str) -> Option<u16> {
    text.trim().parse::<u16>().ok().filter(|number| *number >= 1)
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn start_text(window: HWND) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(START)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(PAGE), i32::from(EQUATION), i32::from(PAGE)) };
        if let Ok(start) = unsafe { GetDlgItem(Some(window), i32::from(START)) } {
            let _ = unsafe { SetWindowTextW(start, w!("1")) };
        }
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
        (INSERT, 0) => {
            let kind = (PAGE..=EQUATION)
                .position(|id| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0)
                .unwrap_or(0) as u8;
            let Some(start) = parse_start(&start_text(window)) else {
                // Hangul keeps the dialog open on an invalid number.
                if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(START)) } {
                    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(field)) };
                }
                return 1;
            };
            state.choice.set(Some((kind, start)));
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn start_numbers_are_positive_sixteen_bit_values() {
        assert_eq!(super::parse_start(" 7 "), Some(7));
        assert_eq!(super::parse_start("0"), None);
        assert_eq!(super::parse_start("70000"), None);
        assert_eq!(super::parse_start("x"), None);
    }
}
