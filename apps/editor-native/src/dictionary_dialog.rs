//! 낱말 사전: Hangul opens its own online dictionary program here. Jueony asks for the word and,
//! only when 찾기 is pressed, opens 국립국어원 표준국어대사전's search for it in the browser.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const FIND: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const WORD: u16 = 2900;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 420, height: 150, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 5] = [
    c(FIND, Kind::DefaultButton, [322, 14, 86, 26], "찾기(&F)"),
    c(CLOSE, Kind::Button, [322, 46, 86, 26], "닫기"),
    c(0, Kind::Label, [16, 16, 200, 20], "찾을 낱말"),
    field(WORD, [20, 40, 288, 22], ""),
    c(0, Kind::Status, [16, 82, 392, 52],
        "찾기를 누르면 기본 브라우저에서 국립국어원 표준국어대사전으로 이 낱말을 찾습니다. 낱말 말고 문서 내용은 보내지 않습니다."),
];

/// The 표준국어대사전 search page for `word`.
pub(crate) fn lookup_url(word: &str) -> String {
    let mut query = String::new();
    for byte in word.trim().bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            query.push(char::from(byte));
        } else {
            query.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("https://kdict.korean.go.kr/standard/search/searchResult.do?searchKeyword={query}")
}

struct State {
    word: String,
    result: RefCell<Option<String>>,
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

/// Shows 낱말 사전 with `word` prefilled; returns the word to look up when 찾기 is pressed.
pub(crate) fn ask_word(owner: HWND, word: &str) -> Option<String> {
    let state = State { word: word.to_owned(), result: RefCell::new(None) };
    let template = hd::template("낱말 사전", &LAYOUT);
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
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(WORD)) } {
                let wide: Vec<u16> = state.word.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        (FIND, 0) => {
            let typed = text(window, WORD).trim().to_owned();
            if !typed.is_empty() {
                *state.result.borrow_mut() = Some(typed);
                let _ = unsafe { EndDialog(window, FIND as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn dictionary_lookup_encodes_the_word() {
        assert_eq!(
            super::lookup_url(" 사과 "),
            "https://kdict.korean.go.kr/standard/search/searchResult.do?searchKeyword=%EC%82%AC%EA%B3%BC",
        );
        assert!(super::lookup_url("a b&c").ends_with("=a%20b%26c"));
    }
}
