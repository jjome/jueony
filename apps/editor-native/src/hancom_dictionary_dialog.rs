//! 한컴 사전 (Shift+F6 · F12) and 유의어/반의어 사전 (Ctrl+F12).
//!
//! Hangul starts its own dictionary program (HncDic.exe) for these keys. Without dictionary data
//! that program still opens: the word box and 찾기 at the top, a row of dictionary buttons that are
//! all greyed, the headword list on the left, the explanation box on the right and the
//! 유의어/반의어 box below it. Jueony has no Korean, English or thesaurus data of its own and may not
//! copy Hancom's, and Windows offers programs no offline dictionary or thesaurus (its spelling
//! API only checks spelling). So this window is laid out the same way and says so plainly; its
//! 한자 button opens Jueony's Hanja dictionary and 인터넷 사전 opens 표준국어대사전 in the browser,
//! only when pressed, as Hangul's 인터넷 사전 opens a web dictionary.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const FIND: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const WORD: u16 = 2970;
const INTERNET: u16 = 2971;
const ENGLISH: u16 = 2972;
const KOREAN: u16 = 2973;
const HANJA: u16 = 2974;
const LIST: u16 = 2975;
const EXPLAIN: u16 = 2976;
const THESAURUS: u16 = 2977;
const STATUS: u16 = 2978;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 680, height: 448, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 14] = [
    field(WORD, [20, 18, 196, 22], ""),
    c(FIND, Kind::DefaultButton, [230, 16, 60, 26], "찾기(&F)"),
    c(INTERNET, Kind::Button, [300, 16, 84, 26], "인터넷 사전"),
    off(ENGLISH, Kind::Button, [394, 16, 48, 26], "영어"),
    off(KOREAN, Kind::Button, [446, 16, 48, 26], "국어"),
    c(HANJA, Kind::Button, [498, 16, 48, 26], "한자(&J)"),
    c(CLOSE, Kind::Button, [584, 16, 84, 26], "닫기"),
    c(0, Kind::Section, [16, 60, 220, 16], "표제어"),
    c(LIST, Kind::List, [16, 84, 220, 322], ""),
    c(0, Kind::Section, [252, 60, 416, 16], "설명"),
    c(EXPLAIN, Kind::TextArea, [256, 84, 408, 190], ""),
    c(0, Kind::Section, [252, 290, 416, 16], "유의어/반의어 사전"),
    c(THESAURUS, Kind::TextArea, [256, 314, 408, 92], ""),
    c(STATUS, Kind::Status, [16, 418, 652, 24], ""),
];

/// What the window was closed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// 한자: look the word up in Jueony's Hanja dictionary.
    Hanja(String),
    /// 인터넷 사전: look the word up in the browser.
    Internet(String),
}

/// The explanation box: there is no dictionary to answer from, and where to look instead.
pub(crate) fn explanation(word: &str) -> String {
    let word = word.trim();
    let mut lines = Vec::new();
    if word.is_empty() {
        lines.push("이 컴퓨터에는 국어·영어 사전 자료가 없어 뜻풀이를 보여 줄 수 없습니다.".to_owned());
    } else {
        lines.push(format!("'{word}'의 뜻풀이를 보여 줄 국어·영어 사전 자료가 이 컴퓨터에 없습니다."));
        let hanja = crate::hanja_lookup_dialog::lookup(word).len();
        if hanja > 0 {
            lines.push(String::new());
            lines.push(format!("한자 사전에는 표제어 {hanja}개가 있습니다. [한자]를 누르면 볼 수 있습니다."));
        }
    }
    lines.push(String::new());
    lines.push("한자와 한자어는 [한자] 단추로 Jueony의 한자 사전에서 찾습니다.".to_owned());
    lines.push("[인터넷 사전]을 누르면 기본 브라우저에서 국립국어원 표준국어대사전으로 찾습니다. 낱말 말고 문서 내용은 보내지 않습니다.".to_owned());
    lines.join("\r\n")
}

/// The 유의어/반의어 box.
pub(crate) const THESAURUS_TEXT: &str =
    "유의어/반의어 사전 자료가 없습니다. Windows도 프로그램이 쓸 수 있는 오프라인 유의어 사전을 제공하지 않습니다.";

struct State {
    word: String,
    thesaurus: bool,
    result: RefCell<Option<Choice>>,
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

/// Shows 한컴 사전 with `word` in the box (`thesaurus` for 유의어/반의어 사전).
pub(crate) fn show(owner: HWND, word: &str, thesaurus: bool) -> Option<Choice> {
    let state = State { word: word.to_owned(), thesaurus, result: RefCell::new(None) };
    let template = hd::template("한컴 사전", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn refresh(window: HWND, state: &State) {
    let word = text(window, WORD);
    set_text(window, EXPLAIN, &explanation(&word));
    set_text(window, THESAURUS, THESAURUS_TEXT);
    let status = if state.thesaurus { "유의어/반의어 사전: 자료 없음" } else { "한컴 사전: 국어·영어 사전 자료 없음" };
    set_text(window, STATUS, status);
}

fn finish(window: HWND, state: &State, choice: fn(String) -> Choice) {
    let word = text(window, WORD).trim().to_owned();
    *state.result.borrow_mut() = Some(choice(word));
    let _ = unsafe { EndDialog(window, IDOK.0 as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        for id in [EXPLAIN, THESAURUS] {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                // EM_SETREADONLY
                unsafe { SendMessageW(control, 0x00CF, Some(WPARAM(1)), None) };
            }
        }
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            set_text(window, WORD, &state.word);
            refresh(window, state);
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
        (FIND, 0) => refresh(window, state),
        (HANJA, 0) => finish(window, state, Choice::Hanja),
        (INTERNET, 0) => {
            if !text(window, WORD).trim().is_empty() {
                finish(window, state, Choice::Internet);
            } else {
                set_text(window, STATUS, "인터넷 사전에서 찾을 낱말을 넣으세요.");
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{THESAURUS_TEXT, explanation};

    #[test]
    fn dictionary_window_says_there_is_no_data_and_where_to_look() {
        let empty = explanation("");
        assert!(empty.starts_with("이 컴퓨터에는 국어·영어 사전 자료가 없어"));
        assert!(empty.contains("[인터넷 사전]"));
        let word = explanation(" 한국 ");
        assert!(word.starts_with("'한국'의 뜻풀이"));
        assert!(word.contains("한자 사전에는 표제어"), "한국 has Hanja words: {word}");
        assert!(!explanation("hello").contains("한자 사전에는"));
        assert!(THESAURUS_TEXT.contains("유의어/반의어 사전 자료가 없습니다"));
    }
}
