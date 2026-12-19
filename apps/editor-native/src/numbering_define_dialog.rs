//! 문단 번호 사용자 정의 모양: the text and number kind of each of a numbering's ten levels and the
//! number its first level starts from. `^1` to `^9` in a level's text stand for the numbers of
//! levels 1 to 9 and `^:` for level 10's, as Hangul 2024 writes them.

use std::cell::{Cell, RefCell};

use jueony_editor_native::text_format::NumberingSpec;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EN_CHANGE, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LEVEL: u16 = 2101;
const TEXT: u16 = 2102;
const NUMBER: u16 = 2103;
const START: u16 = 2104;
/// The ten lines of 미리 보기.
const SHOWN: u16 = 2110;
const CBN_SELCHANGE: u16 = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// The number kinds in their stored order, with their first three numbers.
pub(crate) const NUMBER_KINDS: [&str; 15] = [
    "1, 2, 3", "①, ②, ③", "I, II, III", "i, ii, iii", "A, B, C", "a, b, c", "Ⓐ, Ⓑ, Ⓒ", "ⓐ, ⓑ, ⓒ", "가, 나, 다", "㉮, ㉯, ㉰",
    "ㄱ, ㄴ, ㄷ", "㉠, ㉡, ㉢", "일, 이, 삼", "一, 二, 三", "㊀, ㊁, ㊂",
];

static LAYOUT: Layout = Layout {
    width: 470,
    height: 392,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 340, 370])],
};

static CONTROLS: [Control; 23] = [
    c(SET, Kind::DefaultButton, [372, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [372, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 308, 16], "수준별 번호"),
    c(0, Kind::Label, [42, 48, 70, 23], "수준"),
    c(LEVEL, Kind::Combo, [118, 48, 120, 23], ""),
    c(0, Kind::Label, [42, 78, 70, 23], "번호 서식"),
    field(TEXT, [121, 81, 196, 18], ""),
    c(0, Kind::Label, [42, 108, 70, 23], "번호 모양"),
    c(NUMBER, Kind::Combo, [118, 108, 200, 23], ""),
    c(0, Kind::Label, [42, 138, 78, 23], "시작 번호"),
    field(START, [121, 141, 62, 18], ""),
    c(START + SPIN, Kind::Spin, [190, 137, 15, 25], ""),
    c(0, Kind::Section, [32, 172, 308, 16], "미리 보기"),
    c(SHOWN, Kind::Label, [42, 192, 290, 18], ""),
    c(SHOWN + 1, Kind::Label, [54, 210, 278, 18], ""),
    c(SHOWN + 2, Kind::Label, [66, 228, 266, 18], ""),
    c(SHOWN + 3, Kind::Label, [78, 246, 254, 18], ""),
    c(SHOWN + 4, Kind::Label, [90, 264, 242, 18], ""),
    c(SHOWN + 5, Kind::Label, [102, 282, 230, 18], ""),
    c(SHOWN + 6, Kind::Label, [114, 300, 218, 18], ""),
    c(SHOWN + 7, Kind::Label, [126, 318, 206, 18], ""),
    c(SHOWN + 8, Kind::Label, [138, 336, 194, 18], ""),
    c(SHOWN + 9, Kind::Label, [150, 354, 182, 18], ""),
];

struct State {
    spec: RefCell<NumberingSpec>,
    level: Cell<usize>,
    /// Set while the dialog itself writes 번호 서식, whose change is then not the user's.
    filling: Cell<bool>,
    done: Cell<bool>,
}

/// The first number of `code` after `skip` others, for the preview.
fn first_number(code: u8, number: u16) -> String {
    let kinds = NUMBER_KINDS.get(usize::from(code)).copied().unwrap_or(NUMBER_KINDS[0]);
    match (code, number) {
        (0, number) => number.to_string(),
        (_, 1..=3) => kinds.split(", ").nth(usize::from(number) - 1).unwrap_or_default().to_owned(),
        (_, number) => number.to_string(),
    }
}

/// A level's text with its `^n` written as numbers.
pub(crate) fn shown_level(spec: &NumberingSpec, level: usize) -> String {
    let mut shown = String::new();
    let mut chars = spec.levels[level].0.chars().peekable();
    while let Some(ch) = chars.next() {
        let named = chars.peek().filter(|_| ch == '^').and_then(|next| if *next == ':' { Some(10) } else { next.to_digit(10).filter(|digit| *digit > 0) });
        match named {
            Some(digit) => {
                chars.next();
                let index = digit as usize - 1;
                shown.push_str(&first_number(spec.levels[index].1, if index == 0 { spec.start } else { 1 }));
            }
            None => shown.push(ch),
        }
    }
    shown
}

/// Shows the dialog over `spec`; returns the numbering on 설정.
pub(crate) fn define(owner: HWND, spec: NumberingSpec) -> Option<NumberingSpec> {
    let state = State { spec: RefCell::new(spec), level: Cell::new(0), filling: Cell::new(false), done: Cell::new(false) };
    let template = hd::template("문단 번호 사용자 정의 모양", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.done.get().then(|| state.spec.into_inner())
}

fn text_of(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn show_level(window: HWND, state: &State) {
    const CB_SETCURSEL: u32 = 0x014E;
    let (text, code) = state.spec.borrow().levels[state.level.get()].clone();
    state.filling.set(true);
    set_text(window, TEXT, &text);
    state.filling.set(false);
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(NUMBER)) } {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(usize::from(code))), None) };
    }
}

fn show_preview(window: HWND, state: &State) {
    let lines: Vec<String> = {
        let spec = state.spec.borrow();
        (0..10).map(|level| shown_level(&spec, level)).collect()
    };
    for (line, shown) in lines.iter().enumerate() {
        set_text(window, SHOWN + line as u16, &format!("{shown} {}수준", line + 1));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::fill_combo(window, LEVEL, &["1 수준", "2 수준", "3 수준", "4 수준", "5 수준", "6 수준", "7 수준", "8 수준", "9 수준", "10 수준"], 0);
        hd::fill_combo(window, NUMBER, &NUMBER_KINDS, 0);
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            // Writing the field reports its change at once, which borrows the numbering again.
            let start = state.spec.borrow().start.to_string();
            set_text(window, START, &start);
            show_level(window, state);
            show_preview(window, state);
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
        (LEVEL, CBN_SELCHANGE) => {
            state.level.set(hd::combo_selection(window, LEVEL).unwrap_or(0).min(9));
            show_level(window, state);
        }
        (NUMBER, CBN_SELCHANGE) => {
            if let Some(code) = hd::combo_selection(window, NUMBER).and_then(|code| u8::try_from(code).ok()) {
                state.spec.borrow_mut().levels[state.level.get()].1 = code;
                show_preview(window, state);
            }
        }
        (TEXT, code) if u32::from(code) == EN_CHANGE && !state.filling.get() => {
            state.spec.borrow_mut().levels[state.level.get()].0 = text_of(window, TEXT);
            show_preview(window, state);
        }
        (START, code) if u32::from(code) == EN_CHANGE => {
            if let Some(start) = crate::new_number_dialog::parse_start(&text_of(window, START)) {
                state.spec.borrow_mut().start = start;
                show_preview(window, state);
            }
        }
        (SET, 0) => {
            let Some(start) = crate::new_number_dialog::parse_start(&text_of(window, START)) else {
                // The dialog stays open on a bad 시작 번호, as Hangul's does.
                if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(START)) } {
                    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(field)) };
                }
                return 1;
            };
            state.spec.borrow_mut().start = start;
            state.done.set(true);
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_shows_the_numbers_it_names() {
        let levels = [("제^1장", 0), ("^1.^2", 8), ("^3", 1), ("^4)", 5), ("", 0), ("^^6", 0), ("^0", 0)];
        let mut spec = NumberingSpec { start: 3, ..NumberingSpec::of_seven(levels) };
        spec.levels[9] = ("^:)".to_owned(), 4);
        assert_eq!(shown_level(&spec, 0), "제3장");
        assert_eq!(shown_level(&spec, 1), "3.가");
        assert_eq!(shown_level(&spec, 2), "①");
        assert_eq!(shown_level(&spec, 4), "");
        assert_eq!(shown_level(&spec, 6), "^0");
        assert_eq!(shown_level(&spec, 9), "A)");
    }
}
