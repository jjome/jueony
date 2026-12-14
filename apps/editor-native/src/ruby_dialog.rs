//! Hangul 2024's 덧말 넣기 and 덧말 편집 dialogs: the main text, the small text that goes with
//! it, whether it sits over or under the main text, and its style. 덧말 편집 (덧말 고치기) has
//! 고치기 and 덧말 지움 in place of 넣기. Only 바탕글 is offered as the style, which is what
//! Hangul stores by default (style 0).

use std::cell::{Cell, RefCell};

use jueony_editor_native::BodyRuby;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_chrome::icons::Icon;
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const MAIN: u16 = 2990;
const RUBY: u16 = 2991;
const ABOVE: u16 = 2992;
const BELOW: u16 = 2993;
const STYLE: u16 = 2994;
const REMOVE: u16 = 2995;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 덧말 넣기 (360 x 282 with its title bar).
static INSERT_LAYOUT: Layout = Layout { width: 358, height: 251, controls: &INSERT_CONTROLS, decor: &[] };
static EDIT_LAYOUT: Layout = Layout { width: 358, height: 251, controls: &EDIT_CONTROLS, decor: &[] };

const FIELDS: [Control; 12] = [
    c(0, Kind::Label, [30, 26, 28, 20], "본말"),
    field(MAIN, [63, 27, 171, 18], ""),
    c(0, Kind::Label, [30, 56, 28, 20], "덧말"),
    field(RUBY, [63, 57, 171, 18], ""),
    c(0, Kind::Section, [32, 84, 208, 16], "덧말 위치"),
    c(ABOVE, Kind::IconButton(Icon::RubyAbove), [65, 106, 44, 44], "위"),
    c(0, Kind::Caption, [57, 152, 60, 18], "위"),
    c(BELOW, Kind::IconButton(Icon::RubyBelow), [160, 106, 44, 44], "아래"),
    c(0, Kind::Caption, [152, 152, 60, 18], "아래"),
    c(0, Kind::Section, [32, 179, 208, 16], "덧말 스타일"),
    off(0, Kind::Label, [42, 203, 74, 20], "적용할 스타일"),
    off(STYLE, Kind::Combo, [117, 201, 110, 23], ""),
];

static INSERT_CONTROLS: [Control; 14] = {
    let mut all = [c(0, Kind::Label, [0, 0, 0, 0], ""); 14];
    all[0] = c(INSERT, Kind::DefaultButton, [265, 11, 82, 28], "넣기(&D)");
    all[1] = c(CANCEL, Kind::Button, [265, 45, 82, 28], "취소");
    let mut index = 0;
    while index < FIELDS.len() {
        all[index + 2] = FIELDS[index];
        index += 1;
    }
    all
};

static EDIT_CONTROLS: [Control; 15] = {
    let mut all = [c(0, Kind::Label, [0, 0, 0, 0], ""); 15];
    all[0] = c(INSERT, Kind::DefaultButton, [265, 11, 82, 28], "고치기(&D)");
    all[1] = c(REMOVE, Kind::Button, [265, 45, 82, 28], "덧말 지움(&R)");
    all[2] = c(CANCEL, Kind::Button, [265, 79, 82, 28], "취소");
    let mut index = 0;
    while index < FIELDS.len() {
        all[index + 3] = FIELDS[index];
        index += 1;
    }
    all
};

/// What the dialog asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RubyChoice {
    /// 넣기 or 고치기 with these texts and placement.
    Put(BodyRuby),
    /// 덧말 지움: the 본말 stays as plain text.
    Remove,
}

struct State {
    initial: BodyRuby,
    below: Cell<bool>,
    result: RefCell<Option<RubyChoice>>,
}

/// The 덧말 the fields describe; None while either text is blank (넣기 stays greyed).
pub(crate) fn ruby_from(main: &str, ruby: &str, below: bool) -> Option<BodyRuby> {
    (!main.trim().is_empty() && !ruby.trim().is_empty())
        .then(|| BodyRuby { main: main.trim().to_owned(), ruby: ruby.trim().to_owned(), below })
}

/// Shows 덧말 넣기 (or 덧말 편집 when `editing`) filled from `initial`.
pub(crate) fn choose(owner: HWND, initial: BodyRuby, editing: bool) -> Option<RubyChoice> {
    let below = initial.below;
    let state = State { initial, below: Cell::new(below), result: RefCell::new(None) };
    let (title, layout) = if editing { ("덧말 편집", &EDIT_LAYOUT) } else { ("덧말 넣기", &INSERT_LAYOUT) };
    let template = hd::template(title, layout);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize = if editing { edit_proc } else { insert_proc };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(proc), LPARAM((&state as *const State) as isize),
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

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn enable(window: HWND, state: &State) {
    let ready = ruby_from(&text(window, MAIN), &text(window, RUBY), state.below.get()).is_some();
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(INSERT)) } {
        let _ = unsafe { EnableWindow(button, ready) };
    }
}

fn show_position(window: HWND, below: bool) {
    hd::set_pressed(window, ABOVE, !below);
    hd::set_pressed(window, BELOW, below);
}

unsafe extern "system" fn insert_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    unsafe { dialog_proc(window, message, word, parameter, &INSERT_LAYOUT) }
}

unsafe extern "system" fn edit_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    unsafe { dialog_proc(window, message, word, parameter, &EDIT_LAYOUT) }
}

unsafe fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM, layout: &'static Layout) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, layout);
        hd::fill_combo(window, STYLE, &["바탕글"], 0);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            set_text(window, MAIN, &state.initial.main);
            set_text(window, RUBY, &state.initial.ruby);
            show_position(window, state.below.get());
            enable(window, state);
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
        (MAIN | RUBY, EN_CHANGE) => enable(window, state),
        (ABOVE | BELOW, 0) => {
            state.below.set(word.0 as u16 == BELOW);
            show_position(window, state.below.get());
        }
        (REMOVE, 0) => {
            *state.result.borrow_mut() = Some(RubyChoice::Remove);
            let _ = unsafe { EndDialog(window, REMOVE as isize) };
        }
        (INSERT, 0) => {
            if let Some(ruby) = ruby_from(&text(window, MAIN), &text(window, RUBY), state.below.get()) {
                *state.result.borrow_mut() = Some(RubyChoice::Put(ruby));
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use jueony_editor_native::BodyRuby;

    #[test]
    fn both_texts_are_needed_and_the_placement_goes_with_them() {
        assert_eq!(super::ruby_from(" 漢字 ", "한자", true), Some(BodyRuby { main: "漢字".into(), ruby: "한자".into(), below: true }));
        assert_eq!(super::ruby_from("본말", " ", false), None);
        assert_eq!(super::ruby_from("", "덧말", false), None);
    }

    #[test]
    fn both_dialogs_keep_hanguls_fields_and_buttons() {
        let names = |controls: &[super::Control]| controls.iter().map(|control| control.text).filter(|text| !text.is_empty()).collect::<Vec<_>>();
        assert_eq!(names(&super::INSERT_CONTROLS), ["넣기(&D)", "취소", "본말", "덧말", "덧말 위치", "위", "위", "아래", "아래", "덧말 스타일", "적용할 스타일"]);
        assert_eq!(names(&super::EDIT_CONTROLS)[..3], ["고치기(&D)", "덧말 지움(&R)", "취소"]);
    }
}
