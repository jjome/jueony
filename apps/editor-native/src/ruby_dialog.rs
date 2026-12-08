//! Hangul 2024's 덧말 넣기 dialog: the main text, the small text that goes with it, where it
//! sits and its style. Jueony cannot set text above or below a line yet, so the result goes
//! in as 본말(덧말) and the placement and style choices are greyed.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const MAIN: u16 = 2990;
const RUBY: u16 = 2991;
const STYLE: u16 = 2994;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 덧말 넣기 (360 x 282 with its title bar).
static LAYOUT: Layout = Layout { width: 358, height: 251, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 12] = [
    c(INSERT, Kind::DefaultButton, [265, 11, 82, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [265, 45, 82, 28], "취소"),
    c(0, Kind::Label, [30, 26, 28, 20], "본말"),
    field(MAIN, [63, 27, 171, 18], ""),
    c(0, Kind::Label, [30, 56, 28, 20], "덧말"),
    field(RUBY, [63, 57, 171, 18], ""),
    c(0, Kind::Section, [32, 84, 208, 16], "덧말 위치"),
    off(2992, Kind::Button, [45, 106, 84, 64], "위"),
    off(2993, Kind::Button, [140, 106, 84, 64], "아래"),
    c(0, Kind::Section, [32, 179, 208, 16], "덧말 스타일"),
    off(0, Kind::Label, [42, 203, 74, 20], "적용할 스타일"),
    off(STYLE, Kind::Combo, [117, 201, 110, 23], ""),
];

struct State {
    main: String,
    result: RefCell<Option<String>>,
}

/// What goes into the document for `main` with `ruby` beside it.
pub(crate) fn combined(main: &str, ruby: &str) -> Option<String> {
    let (main, ruby) = (main.trim(), ruby.trim());
    (!main.is_empty() && !ruby.is_empty()).then(|| format!("{main}({ruby})"))
}

/// Shows 덧말 넣기 with `main` as 본말; returns the text to put in.
pub(crate) fn choose(owner: HWND, main: &str) -> Option<String> {
    let state = State { main: main.to_owned(), result: RefCell::new(None) };
    let template = hd::template("덧말 넣기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 256];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn enable(window: HWND) {
    let ready = combined(&text(window, MAIN), &text(window, RUBY)).is_some();
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(INSERT)) } {
        let _ = unsafe { EnableWindow(button, ready) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::fill_combo(window, STYLE, &["바탕글"], 0);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(MAIN)) } {
                let wide: Vec<u16> = state.main.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
            }
        }
        enable(window);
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
        (MAIN | RUBY, EN_CHANGE) => enable(window),
        (INSERT, 0) => {
            if let Some(text) = combined(&text(window, MAIN), &text(window, RUBY)) {
                *state.result.borrow_mut() = Some(text);
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn main_text_takes_its_ruby_in_brackets() {
        assert_eq!(super::combined(" 漢字 ", "한자").as_deref(), Some("漢字(한자)"));
        assert_eq!(super::combined("본말", " "), None);
        assert_eq!(super::combined("", "덧말"), None);
    }
}
