//! Hangul 2024's 글자 상용구 등록 dialog (Alt+I over a block): the 준말 starts as the block's first
//! letter and the 설명 (본말) as the block; 등록 saves the pair in the 상용구 list.
//!
//! Hangul offers 글자 속성 유지 (a 본문 상용구 that keeps the formatting) and 글자 속성 유지하지 않음
//! (a 글자 상용구, text only). Jueony's 상용구 hold text only, so the first is shown off.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::CheckRadioButton;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const REGISTER: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SHORT: u16 = 2210;
const TEXT: u16 = 2211;
const KEEP: u16 = 2212;
const PLAIN: u16 = 2213;
const STATUS: u16 = 2214;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// Hangul's 준말 limit.
pub(crate) const SHORT_LIMIT: usize = 10;

// Positions from Hangul 2024's dialog (UI Automation, client coordinates).
static LAYOUT: Layout = Layout { width: 472, height: 228, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 10] = [
    c(REGISTER, Kind::DefaultButton, [379, 11, 80, 28], "등록(&D)"),
    c(CANCEL, Kind::Button, [379, 45, 80, 28], "취소"),
    c(0, Kind::LabelRight, [16, 26, 36, 20], "준말(&S)"),
    field(SHORT, [58, 25, 295, 22], ""),
    c(0, Kind::LabelRight, [16, 56, 36, 20], "설명(&B)"),
    field(TEXT, [58, 55, 295, 22], ""),
    off(KEEP, Kind::Radio, [30, 91, 200, 18], "글자 속성 유지(&M)"),
    c(0, Kind::Label, [48, 113, 300, 34], "Jueony의 상용구는 글자만 담습니다."),
    c(PLAIN, Kind::Radio, [30, 151, 200, 18], "글자 속성 유지하지 않음(&N)"),
    c(STATUS, Kind::Status, [30, 186, 420, 20], ""),
];

struct State {
    short: String,
    text: String,
    chosen: RefCell<Option<(String, String)>>,
}

/// The 준말 Hangul proposes for a block: its first letter.
pub(crate) fn proposed_short(block: &str) -> String {
    block.trim().chars().next().map(String::from).unwrap_or_default()
}

/// Checks the typed pair as Hangul's 등록 does; returns the message when it is refused.
pub(crate) fn check(short: &str, text: &str) -> Result<(), &'static str> {
    if short.is_empty() || short.chars().any(char::is_whitespace) {
        return Err("띄어쓰기 없는 준말을 적으세요.");
    }
    if short.chars().count() > SHORT_LIMIT {
        return Err("준말은 10글자까지 적을 수 있습니다.");
    }
    if text.trim().is_empty() {
        return Err("본말(설명)을 적으세요.");
    }
    Ok(())
}

/// Shows 글자 상용구 등록 for `block`; returns the 준말 and 본말 when 등록 is chosen.
pub(crate) fn register(owner: HWND, block: &str) -> Option<(String, String)> {
    let state = State { short: proposed_short(block), text: block.to_owned(), chosen: RefCell::new(None) };
    let template = hd::template("글자 상용구 등록", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.into_inner()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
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

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(KEEP), i32::from(PLAIN), i32::from(PLAIN)) };
        if let Some(state) = state(window) {
            set_text(window, SHORT, &state.short);
            set_text(window, TEXT, &state.text);
        }
        // The 준말 field has the focus, as in Hangul.
        if let Ok(short) = unsafe { GetDlgItem(Some(window), i32::from(SHORT)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(short)) };
        }
        return 0;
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
        (REGISTER, 0) => {
            let (short, body) = (text(window, SHORT).trim().to_owned(), text(window, TEXT));
            match check(&short, &body) {
                Ok(()) => {
                    *state.chosen.borrow_mut() = Some((short, body));
                    let _ = unsafe { EndDialog(window, REGISTER as isize) };
                }
                Err(message) => set_text(window, STATUS, message),
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{check, proposed_short};

    #[test]
    fn the_short_form_starts_as_the_first_letter_of_the_block() {
        // Hangul proposes 한 for a block over 한글과컴퓨터.
        assert_eq!(proposed_short("한글과컴퓨터"), "한");
        assert_eq!(proposed_short("  가나다라"), "가");
        assert_eq!(proposed_short("\u{20000}x"), "\u{20000}");
        assert_eq!(proposed_short(""), "");
    }

    #[test]
    fn registering_keeps_hangul_limits() {
        assert_eq!(check("한컴", "한글과컴퓨터"), Ok(()));
        assert_eq!(check("열글자까지됩니다요", "본말"), Ok(()));
        assert!(check("열한글자는너무깁니다요", "본말").is_err());
        assert!(check("", "본말").is_err());
        assert!(check("한 컴", "본말").is_err());
        assert!(check("한컴", "  ").is_err());
    }
}
