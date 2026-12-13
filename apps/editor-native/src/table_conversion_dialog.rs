//! Hangul 2024's 문자열을 표로 and 표를 문자열로 dialogs. Positions follow Hangul's own (350 x 335
//! and 350 x 199 with their title bars), read through UI Automation and PrintWindow on 12-13.
//!
//! 문자열을 표로 offers 자동으로 넣기 or 분리 방법 지정 (탭, 쉼표, 3칸 이상의 빈칸, 선 그리기
//! 문자, 기타 문자 with one character, 문자열 with a word) and 구분자 유지. The options under 분리
//! 방법 지정 are greyed while 자동으로 넣기 is chosen. 선 그리기 문자 reads a Hangul 97 box drawn
//! with ─│┌┐└┘├┤┬┴┼. 표를 문자열로 offers 탭, 쉼표, 빈칸 and 기타 문자열.
//! Both remember the last choice while Jueony runs, as Hangul does.

use std::cell::RefCell;

use jueony_editor_native::TableDelimiter;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_INITDIALOG,
};
use windows::core::HSTRING;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const AUTO: u16 = 2700;
const SPLIT: u16 = 2701;
/// 분리 방법 radios of 문자열을 표로, in Hangul's order.
const TAB: u16 = 2710;
const COMMA: u16 = 2711;
const SPACES: u16 = 2712;
const LINES: u16 = 2713;
const CHARACTER: u16 = 2714;
const WORD: u16 = 2715;
const CHARACTER_TEXT: u16 = 2720;
const WORD_TEXT: u16 = 2721;
const KEEP: u16 = 2730;
/// 분리 방법 radios of 표를 문자열로.
const JOIN_TAB: u16 = 2740;
const JOIN_COMMA: u16 = 2741;
const JOIN_SPACE: u16 = 2742;
const JOIN_OTHER: u16 = 2743;
const JOIN_TEXT: u16 = 2750;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const EM_LIMITTEXT: u32 = 0x00C5;

static TEXT_TO_TABLE: Layout = Layout {
    width: 348,
    height: 304,
    controls: &TEXT_TO_TABLE_CONTROLS,
    decor: &[Decor::Frame([12, 11, 235, 280])],
};

// The heading radios come first and 선택 사항 separates them from the 분리 방법 radios, so the two
// sets are separate radio groups.
static TEXT_TO_TABLE_CONTROLS: [Control; 14] = [
    c(SET, Kind::DefaultButton, [256, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [256, 45, 80, 28], "취소"),
    c(AUTO, Kind::Radio, [29, 24, 96, 18], "자동으로 넣기"),
    c(SPLIT, Kind::SectionRadio, [29, 48, 201, 28], "분리 방법 지정"),
    c(0, Kind::Section, [30, 238, 200, 16], "선택 사항"),
    c(KEEP, Kind::Check, [41, 260, 85, 18], "구분자 유지"),
    c(TAB, Kind::Radio, [41, 79, 38, 18], "탭"),
    c(COMMA, Kind::Radio, [41, 103, 49, 18], "쉼표"),
    c(SPACES, Kind::Radio, [41, 127, 105, 18], "3칸 이상의 빈칸"),
    c(LINES, Kind::Radio, [41, 151, 100, 18], "선 그리기 문자"),
    c(CHARACTER, Kind::Radio, [41, 175, 72, 24], "기타 문자"),
    c(WORD, Kind::Radio, [41, 205, 58, 24], "문자열"),
    field(CHARACTER_TEXT, [119, 178, 95, 18], ""),
    field(WORD_TEXT, [105, 208, 109, 18], ""),
];

static TABLE_TO_TEXT: Layout = Layout {
    width: 348,
    height: 168,
    controls: &TABLE_TO_TEXT_CONTROLS,
    decor: &[Decor::Frame([12, 11, 235, 144])],
};

static TABLE_TO_TEXT_CONTROLS: [Control; 8] = [
    c(SET, Kind::DefaultButton, [256, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [256, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 24, 200, 16], "분리 방법 지정"),
    c(JOIN_TAB, Kind::Radio, [41, 46, 38, 18], "탭"),
    c(JOIN_COMMA, Kind::Radio, [41, 70, 49, 18], "쉼표"),
    c(JOIN_SPACE, Kind::Radio, [41, 94, 49, 18], "빈칸"),
    c(JOIN_OTHER, Kind::Radio, [41, 118, 85, 24], "기타 문자열"),
    field(JOIN_TEXT, [130, 121, 84, 18], ""),
];

/// What 문자열을 표로 was last set to: 분리 방법 지정 or not, the 분리 방법 radio (0 탭 … 5
/// 문자열), the two texts and 구분자 유지.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextToTable {
    pub(crate) split: bool,
    pub(crate) method: usize,
    pub(crate) character: String,
    pub(crate) word: String,
    pub(crate) keep: bool,
}

/// What 표를 문자열로 was last set to: the radio (0 탭, 1 쉼표, 2 빈칸, 3 기타 문자열) and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TableToText {
    pub(crate) method: usize,
    pub(crate) other: String,
}

impl Default for TextToTable {
    fn default() -> Self {
        Self { split: false, method: 0, character: String::new(), word: String::new(), keep: false }
    }
}

impl Default for TableToText {
    fn default() -> Self {
        Self { method: 0, other: String::new() }
    }
}

impl TextToTable {
    /// The delimiter and 구분자 유지 these settings convert with, or None when the chosen 기타
    /// 문자 or 문자열 is empty.
    pub(crate) fn choice(&self) -> Option<(TableDelimiter, bool)> {
        let delimiter = if !self.split {
            TableDelimiter::Auto
        } else {
            match self.method {
                0 => TableDelimiter::Tab,
                1 => TableDelimiter::Comma,
                2 => TableDelimiter::Spaces,
                3 => TableDelimiter::LineDrawing,
                4 => TableDelimiter::Text(self.character.chars().next()?.to_string()),
                5 if !self.word.is_empty() => TableDelimiter::Text(self.word.clone()),
                _ => return None,
            }
        };
        Some((delimiter, self.keep))
    }
}

impl TableToText {
    pub(crate) fn choice(&self) -> Option<TableDelimiter> {
        match self.method {
            0 => Some(TableDelimiter::Tab),
            1 => Some(TableDelimiter::Comma),
            2 => Some(TableDelimiter::Spaces),
            3 if !self.other.is_empty() => Some(TableDelimiter::Text(self.other.clone())),
            _ => None,
        }
    }
}

thread_local! {
    static LAST_TEXT_TO_TABLE: RefCell<TextToTable> = RefCell::new(TextToTable::default());
    static LAST_TABLE_TO_TEXT: RefCell<TableToText> = RefCell::new(TableToText::default());
    /// Answers the next dialog instead of showing it, for window tests.
    #[cfg(test)]
    pub(crate) static SCRIPTED_TEXT_TO_TABLE: RefCell<Option<TextToTable>> = const { RefCell::new(None) };
    #[cfg(test)]
    pub(crate) static SCRIPTED_TABLE_TO_TEXT: RefCell<Option<TableToText>> = const { RefCell::new(None) };
}

enum Settings {
    TextToTable(RefCell<TextToTable>),
    TableToText(RefCell<TableToText>),
}

struct State {
    settings: Settings,
    chosen: std::cell::Cell<bool>,
}

/// Shows 문자열을 표로; returns the delimiter and 구분자 유지 for 설정.
pub(crate) fn choose_text_to_table(owner: HWND) -> Option<(TableDelimiter, bool)> {
    #[cfg(test)]
    if let Some(scripted) = SCRIPTED_TEXT_TO_TABLE.take() {
        return scripted.choice();
    }
    let state = State {
        settings: Settings::TextToTable(RefCell::new(LAST_TEXT_TO_TABLE.with_borrow(Clone::clone))),
        chosen: std::cell::Cell::new(false),
    };
    show(owner, "문자열을 표로", &TEXT_TO_TABLE, &state);
    let Settings::TextToTable(settings) = state.settings else { return None };
    let settings = settings.into_inner();
    if !state.chosen.get() {
        return None;
    }
    LAST_TEXT_TO_TABLE.set(settings.clone());
    settings.choice()
}

/// Shows 표를 문자열로; returns the delimiter for 설정.
pub(crate) fn choose_table_to_text(owner: HWND) -> Option<TableDelimiter> {
    #[cfg(test)]
    if let Some(scripted) = SCRIPTED_TABLE_TO_TEXT.take() {
        return scripted.choice();
    }
    let state = State {
        settings: Settings::TableToText(RefCell::new(LAST_TABLE_TO_TEXT.with_borrow(Clone::clone))),
        chosen: std::cell::Cell::new(false),
    };
    show(owner, "표를 문자열로", &TABLE_TO_TEXT, &state);
    let Settings::TableToText(settings) = state.settings else { return None };
    let settings = settings.into_inner();
    if !state.chosen.get() {
        return None;
    }
    LAST_TABLE_TO_TEXT.set(settings.clone());
    settings.choice()
}

fn show(owner: HWND, title: &str, layout: &'static Layout, state: &State) {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const State) as isize),
        )
    };
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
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
        let _ = unsafe { SetWindowTextW(control, &HSTRING::from(text)) };
    }
}

fn focus(window: HWND, id: u16) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { SetFocus(Some(control)) };
    }
}

/// Greys what does not apply: the 분리 방법 radios under 자동으로 넣기, and each text field unless
/// its radio is chosen.
fn refresh(window: HWND, settings: &Settings) {
    match settings {
        Settings::TextToTable(_) => {
            let split = checked(window, SPLIT);
            for id in [TAB, COMMA, SPACES, LINES, CHARACTER, WORD] {
                enable(window, id, split);
            }
            enable(window, CHARACTER_TEXT, split && checked(window, CHARACTER));
            enable(window, WORD_TEXT, split && checked(window, WORD));
        }
        Settings::TableToText(_) => enable(window, JOIN_TEXT, checked(window, JOIN_OTHER)),
    }
}

/// Reads the controls into the settings; returns the field to fix when the choice is incomplete.
fn read(window: HWND, settings: &Settings) -> Option<u16> {
    match settings {
        Settings::TextToTable(cell) => {
            let mut settings = cell.borrow_mut();
            settings.split = checked(window, SPLIT);
            settings.method = (TAB..=WORD).position(|id| checked(window, id)).unwrap_or(0);
            settings.character = text_of(window, CHARACTER_TEXT);
            settings.word = text_of(window, WORD_TEXT);
            settings.keep = checked(window, KEEP);
            settings.choice().is_none().then_some(if settings.method == 4 { CHARACTER_TEXT } else { WORD_TEXT })
        }
        Settings::TableToText(cell) => {
            let mut settings = cell.borrow_mut();
            settings.method = (JOIN_TAB..=JOIN_OTHER).position(|id| checked(window, id)).unwrap_or(0);
            settings.other = text_of(window, JOIN_TEXT);
            settings.choice().is_none().then_some(JOIN_TEXT)
        }
    }
}

fn initialize(window: HWND, settings: &Settings) {
    match settings {
        Settings::TextToTable(cell) => {
            let settings = cell.borrow();
            let _ = unsafe { CheckRadioButton(window, i32::from(AUTO), i32::from(SPLIT), i32::from(if settings.split { SPLIT } else { AUTO })) };
            let method = TAB + settings.method.min(5) as u16;
            let _ = unsafe { CheckRadioButton(window, i32::from(TAB), i32::from(WORD), i32::from(method)) };
            let _ = unsafe { CheckDlgButton(window, i32::from(KEEP), if settings.keep { BST_CHECKED } else { BST_UNCHECKED }) };
            set_text(window, CHARACTER_TEXT, &settings.character);
            set_text(window, WORD_TEXT, &settings.word);
            // 기타 문자 is one character.
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(CHARACTER_TEXT)) } {
                unsafe { SendMessageW(control, EM_LIMITTEXT, Some(WPARAM(1)), Some(LPARAM(0))) };
            }
        }
        Settings::TableToText(cell) => {
            let settings = cell.borrow();
            let method = JOIN_TAB + settings.method.min(3) as u16;
            let _ = unsafe { CheckRadioButton(window, i32::from(JOIN_TAB), i32::from(JOIN_OTHER), i32::from(method)) };
            set_text(window, JOIN_TEXT, &settings.other);
        }
    }
    refresh(window, settings);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = state(window) else { return 1 };
        let layout = match state.settings {
            Settings::TextToTable(_) => &TEXT_TO_TABLE,
            Settings::TableToText(_) => &TABLE_TO_TEXT,
        };
        hd::place(window, unsafe { GetParent(window) }.ok(), layout);
        initialize(window, &state.settings);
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
        (SET, 0) => {
            if let Some(field) = read(window, &state.settings) {
                // An empty 기타 문자 or 문자열 keeps the dialog open on its field.
                focus(window, field);
                return 1;
            }
            state.chosen.set(true);
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (AUTO | SPLIT | TAB..=WORD | JOIN_TAB..=JOIN_OTHER, 0) => refresh(window, &state.settings),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_to_table_settings_choose_hanguls_delimiters() {
        let auto = TextToTable::default();
        assert_eq!(auto.choice(), Some((TableDelimiter::Auto, false)));
        let split = |method, keep| TextToTable { split: true, method, character: "|".into(), word: "XY".into(), keep };
        assert_eq!(split(0, false).choice(), Some((TableDelimiter::Tab, false)));
        assert_eq!(split(1, true).choice(), Some((TableDelimiter::Comma, true)));
        assert_eq!(split(2, false).choice(), Some((TableDelimiter::Spaces, false)));
        assert_eq!(split(3, false).choice(), Some((TableDelimiter::LineDrawing, false)), "선 그리기 문자");
        assert_eq!(split(4, false).choice(), Some((TableDelimiter::Text("|".into()), false)));
        assert_eq!(split(5, true).choice(), Some((TableDelimiter::Text("XY".into()), true)));
        assert_eq!(TextToTable { word: String::new(), ..split(5, false) }.choice(), None);
        assert_eq!(TextToTable { character: String::new(), ..split(4, false) }.choice(), None);
        // A greyed 분리 방법 does not matter under 자동으로 넣기.
        assert_eq!(TextToTable { split: false, ..split(3, true) }.choice(), Some((TableDelimiter::Auto, true)));
    }

    #[test]
    fn table_to_text_settings_choose_hanguls_delimiters() {
        let other = |method| TableToText { method, other: "XY".into() };
        assert_eq!(TableToText::default().choice(), Some(TableDelimiter::Tab));
        assert_eq!(other(1).choice(), Some(TableDelimiter::Comma));
        assert_eq!(other(2).choice(), Some(TableDelimiter::Spaces));
        assert_eq!(other(3).choice(), Some(TableDelimiter::Text("XY".into())));
        assert_eq!(TableToText { method: 3, other: String::new() }.choice(), None);
    }

    /// Hangul's controls, read through UI Automation (window coordinates less the 1 pixel border
    /// and the 31 pixel title bar) and, for the 분리 방법 radios UI Automation does not report,
    /// from the radio circles and field boxes of a PrintWindow capture.
    #[test]
    fn dialogs_place_controls_where_hangul_does() {
        let at = |controls: &[Control], id: u16| controls.iter().find(|control| control.id == id).map(|control| control.rect);
        let text_to_table = &TEXT_TO_TABLE_CONTROLS;
        assert_eq!((TEXT_TO_TABLE.width, TEXT_TO_TABLE.height), (350 - 2, 335 - 31));
        assert_eq!(at(text_to_table, SET), Some([256, 11, 80, 28]));
        assert_eq!(at(text_to_table, CANCEL), Some([256, 45, 80, 28]));
        assert_eq!(at(text_to_table, AUTO), Some([29, 24, 96, 18]));
        assert_eq!(at(text_to_table, SPLIT).map(|rect| rect[1]), Some(48));
        assert_eq!(at(text_to_table, KEEP), Some([41, 260, 85, 18]));
        let circles: Vec<i32> = (TAB..=WORD).filter_map(|id| at(text_to_table, id)).map(|rect| rect[1] + (rect[3] - 14) / 2).collect();
        // Circle tops in Hangul's capture: 112, 136, 160, 184, 211, 241 less 31.
        assert_eq!(circles, [81, 105, 129, 153, 180, 210]);
        assert_eq!((TABLE_TO_TEXT.width, TABLE_TO_TEXT.height), (350 - 2, 199 - 31));
        let table_to_text = &TABLE_TO_TEXT_CONTROLS;
        for (id, rect) in [(JOIN_TAB, [41, 46, 38, 18]), (JOIN_COMMA, [41, 70, 49, 18]), (JOIN_SPACE, [41, 94, 49, 18]), (JOIN_OTHER, [41, 118, 85, 24])] {
            assert_eq!(at(table_to_text, id), Some(rect));
        }
        // Field boxes are painted 4 pixels left and 3 above the edit, as Hangul's boxes at
        // (115, 175), (101, 205) and (126, 118).
        let boxed = |controls: &[Control], id: u16| at(controls, id).map(|[x, y, w, h]| [x - 4, y - 3, w + 8, h + 6]);
        assert_eq!(boxed(text_to_table, CHARACTER_TEXT), Some([115, 175, 103, 24]));
        assert_eq!(boxed(text_to_table, WORD_TEXT), Some([101, 205, 117, 24]));
        assert_eq!(boxed(table_to_text, JOIN_TEXT), Some([126, 118, 92, 24]));
    }
}
