//! Hangul 2024's 한자 부수/총획수로 입력 (Ctrl+F9) and 한자 새김 입력 (Ctrl+Shift+F9) dialogs, laid
//! out from Hangul's own. Hangul draws its radical and Hanja lists as glyph grids; Jueony lists
//! them in rows. The details under the lists come from the Unihan and libhangul tables.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};
use crate::hanja_dictionary::{self as dictionary, RadicalEntry};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// CBN_SELCHANGE, LBN_SELCHANGE and LBN_DBLCLK.
const SELECTION_CHANGED: u16 = 1;
const LIST_DOUBLE: u16 = 2;
/// EN_CHANGE
const EDIT_CHANGED: u16 = 0x0300;

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 256];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length]).trim().to_owned()
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn fill_list(window: HWND, id: u16, rows: &[String]) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in rows {
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if !rows.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
    }
}

fn list_selection(window: HWND, id: u16) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn run<T>(owner: HWND, title: &str, layout: &'static Layout, state: &T, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize) {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(proc),
            LPARAM((state as *const T) as isize),
        )
    };
}

/// The line under the lists: 韓 (한) 나라 이름 한, 한나라 한 · 韋부 8획, 총 17획.
pub(crate) fn describe(entry: RadicalEntry) -> String {
    let reading = crate::hanja::reading(entry.hanja).map(|reading| format!(" ({reading})")).unwrap_or_default();
    let meaning = dictionary::meaning(entry.hanja).map(|meaning| format!(" {meaning}")).unwrap_or_default();
    let radical = dictionary::radical_glyph(entry.radical).map(String::from).unwrap_or_default();
    format!("{}{reading}{meaning} · {radical}부 {}획, 총 {}획", entry.hanja, entry.extra, entry.total)
}

/// 복사하기: the chosen Hanja onto the clipboard, as Hangul's button does.
fn copy_to_clipboard(window: HWND, hanja: char) {
    let wide: Vec<u16> = hanja.to_string().encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(window)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let pointer = GlobalLock(global);
            if !pointer.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer.cast::<u16>(), wide.len());
                let _ = GlobalUnlock(global);
                // CF_UNICODETEXT
                let _ = SetClipboardData(13, Some(windows::Win32::Foundation::HANDLE(global.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

// 한자 부수/총획수로 입력

const TAB_LABELS: [&str; 2] = ["부수로 입력", "총획수로 입력"];
const RADICAL_STROKES: u16 = 2501;
const EXTRA_STROKES: u16 = 2502;
const RADICALS: u16 = 2503;
const BY_RADICAL: u16 = 2504;
const TOTAL_STROKES: u16 = 2601;
const BY_TOTAL: u16 = 2602;
const DETAILS: u16 = 2700;
const COPY: u16 = 2701;

static RADICAL_LAYOUT: Layout = Layout { width: 565, height: 490, controls: &RADICAL_CONTROLS, decor: &RADICAL_DECOR };

static RADICAL_DECOR: [Decor; 2] = [Decor::Tabs { x: 26, y: 14, labels: &TAB_LABELS }, Decor::Frame([15, 40, 447, 305])];

static RADICAL_CONTROLS: [Control; 17] = [
    c(OK, Kind::DefaultButton, [473, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [473, 45, 80, 28], "취소"),
    // 부수로 입력
    c(2510, Kind::Label, [32, 57, 50, 24], "부수 획수"),
    c(RADICAL_STROKES, Kind::Combo, [85, 57, 91, 24], ""),
    c(2511, Kind::Label, [241, 57, 60, 24], "나머지 획수"),
    c(EXTRA_STROKES, Kind::Combo, [305, 57, 91, 24], ""),
    c(2512, Kind::Label, [32, 87, 60, 24], "부수 목록"),
    c(RADICALS, Kind::List, [32, 117, 203, 186], ""),
    c(2513, Kind::Label, [241, 87, 80, 24], "찾을 한자 선택"),
    c(BY_RADICAL, Kind::List, [241, 117, 203, 186], ""),
    off(2514, Kind::Check, [345, 309, 110, 18], "선택 문자 확대"),
    // 총획수로 입력
    c(2610, Kind::Label, [32, 57, 50, 24], "총획수"),
    c(TOTAL_STROKES, Kind::Combo, [85, 57, 91, 24], ""),
    c(2611, Kind::Label, [32, 87, 80, 24], "찾을 한자 선택"),
    c(BY_TOTAL, Kind::List, [32, 117, 412, 186], ""),
    // Both
    c(DETAILS, Kind::Label, [20, 352, 438, 90], ""),
    c(COPY, Kind::Button, [405, 450, 56, 24], "복사하기"),
];

struct RadicalState {
    tab: Cell<usize>,
    /// The radicals listed now, and the Hanja listed under the chosen one or stroke count.
    radicals: RefCell<Vec<u8>>,
    shown: RefCell<Vec<RadicalEntry>>,
    chosen: Cell<Option<char>>,
}

/// 한자 부수/총획수로 입력: the chosen Hanja, or `None` when cancelled.
pub(crate) fn choose_by_radical(owner: HWND) -> Option<char> {
    let state = RadicalState { tab: Cell::new(0), radicals: RefCell::new(Vec::new()), shown: RefCell::new(Vec::new()), chosen: Cell::new(None) };
    run(owner, "한자 부수/총획수로 입력", &RADICAL_LAYOUT, &state, radical_proc);
    state.chosen.get()
}

fn radical_state(window: HWND) -> Option<&'static RadicalState> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const RadicalState).as_ref() }
}

fn tab_of(id: u16) -> Option<usize> {
    match id {
        2500..=2599 => Some(0),
        2600..=2699 => Some(1),
        _ => None,
    }
}

fn show_tab(window: HWND, tab: usize) {
    for control in &RADICAL_CONTROLS {
        let Some(owner) = tab_of(control.id) else { continue };
        if let Ok(child) = unsafe { GetDlgItem(Some(window), i32::from(control.id)) } {
            let _ = unsafe { ShowWindow(child, if owner == tab { SW_SHOW } else { SW_HIDE }) };
        }
    }
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(window), None, true) };
}

/// The radicals of the chosen stroke count.
fn fill_radicals(window: HWND, state: &RadicalState) {
    let strokes = hd::combo_selection(window, RADICAL_STROKES).map_or(1, |index| index as u8 + 1);
    let radicals: Vec<u8> = (1..=214).filter(|&number| dictionary::radical_strokes(number) == Some(strokes)).collect();
    let rows: Vec<String> = radicals.iter().map(|&number| {
        format!("{}  ({number})", dictionary::radical_glyph(number).unwrap_or(' '))
    }).collect();
    fill_list(window, RADICALS, &rows);
    *state.radicals.borrow_mut() = radicals;
    fill_by_radical(window, state);
}

/// The Hanja under the chosen radical, with the chosen remaining strokes.
fn fill_by_radical(window: HWND, state: &RadicalState) {
    let radical = list_selection(window, RADICALS).and_then(|index| state.radicals.borrow().get(index).copied());
    let extra = hd::combo_selection(window, EXTRA_STROKES).filter(|&index| index > 0).map(|index| index as u8 - 1);
    let shown = radical.map(|radical| dictionary::by_radical(radical, extra)).unwrap_or_default();
    fill_entries(window, state, BY_RADICAL, shown);
}

fn fill_by_total(window: HWND, state: &RadicalState) {
    let total = hd::combo_selection(window, TOTAL_STROKES).map_or(1, |index| index as u8 + 1);
    fill_entries(window, state, BY_TOTAL, dictionary::by_total_strokes(total));
}

fn fill_entries(window: HWND, state: &RadicalState, list: u16, shown: Vec<RadicalEntry>) {
    let rows: Vec<String> = shown.iter().map(|entry| {
        let reading = crate::hanja::reading(entry.hanja).map(String::from).unwrap_or_default();
        format!("{}  {reading}", entry.hanja)
    }).collect();
    fill_list(window, list, &rows);
    *state.shown.borrow_mut() = shown;
    show_details(window, state, list);
}

fn selected_entry(window: HWND, state: &RadicalState, list: u16) -> Option<RadicalEntry> {
    list_selection(window, list).and_then(|index| state.shown.borrow().get(index).copied())
}

fn show_details(window: HWND, state: &RadicalState, list: u16) {
    let entry = selected_entry(window, state, list);
    set_text(window, DETAILS, &entry.map(describe).unwrap_or_default());
    enable(window, OK, entry.is_some());
    enable(window, COPY, entry.is_some());
}

fn active_list(state: &RadicalState) -> u16 {
    if state.tab.get() == 0 { BY_RADICAL } else { BY_TOTAL }
}

unsafe extern "system" fn radical_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &RADICAL_LAYOUT);
        let strokes: Vec<String> = (1..=17).map(|count| count.to_string()).collect();
        let strokes: Vec<&str> = strokes.iter().map(String::as_str).collect();
        hd::fill_combo(window, RADICAL_STROKES, &strokes, 0);
        let extra: Vec<String> = std::iter::once("전체".to_owned()).chain((0..=30).map(|count| count.to_string())).collect();
        let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
        hd::fill_combo(window, EXTRA_STROKES, &extra, 0);
        let totals: Vec<String> = (1..=64).map(|count| count.to_string()).collect();
        let totals: Vec<&str> = totals.iter().map(String::as_str).collect();
        hd::fill_combo(window, TOTAL_STROKES, &totals, 0);
        if let Some(state) = radical_state(window) {
            fill_radicals(window, state);
        }
        hd::set_active_tab(window, 0);
        show_tab(window, 0);
        return 0;
    }
    let Some(state) = radical_state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
                if tab == 0 { fill_by_radical(window, state) } else { fill_by_total(window, state) }
            }
            1
        }
        WM_COMMAND => {
            match (word.0 as u16, (word.0 >> 16) as u16) {
                (CANCEL, 0) => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                }
                (OK, 0) | (BY_RADICAL | BY_TOTAL, LIST_DOUBLE) => {
                    if let Some(entry) = selected_entry(window, state, active_list(state)) {
                        state.chosen.set(Some(entry.hanja));
                        let _ = unsafe { EndDialog(window, OK as isize) };
                    }
                }
                (COPY, 0) => {
                    if let Some(entry) = selected_entry(window, state, active_list(state)) {
                        copy_to_clipboard(window, entry.hanja);
                    }
                }
                (RADICAL_STROKES, SELECTION_CHANGED) => fill_radicals(window, state),
                (RADICALS | EXTRA_STROKES, SELECTION_CHANGED) => fill_by_radical(window, state),
                (TOTAL_STROKES, SELECTION_CHANGED) => fill_by_total(window, state),
                (list @ (BY_RADICAL | BY_TOTAL), SELECTION_CHANGED) => show_details(window, state, list),
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

// 한자 새김 입력

const MEANING: u16 = 2801;
const MEANING_ADD: u16 = 2802;

static MEANING_LAYOUT: Layout = Layout { width: 377, height: 140, controls: &MEANING_CONTROLS, decor: &[Decor::Frame([12, 11, 251, 117])] };

static MEANING_CONTROLS: [Control; 6] = [
    c(OK, Kind::DefaultButton, [285, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [285, 45, 80, 28], "취소"),
    c(2810, Kind::Label, [29, 27, 40, 24], "뜻과 음"),
    field(MEANING, [76, 30, 148, 18], ""),
    off(MEANING_ADD, Kind::Button, [235, 27, 24, 24], "+"),
    c(2811, Kind::Label, [29, 87, 232, 24], "뜻과 음은 붙여서 입력합니다. (예) 하늘천"),
];

/// The Hanja whose 새김 is `typed` (meaning and reading written together, such as 하늘천):
/// first those whose 새김 says exactly that, then those that contain it.
pub(crate) fn meaning_matches(typed: &str) -> Vec<char> {
    let typed: String = typed.chars().filter(|ch| !ch.is_whitespace()).collect();
    if typed.chars().count() < 2 {
        return Vec::new();
    }
    let reading = typed.chars().last();
    let mut exact = Vec::new();
    let mut partial = Vec::new();
    for (hanja, meaning) in dictionary::by_meaning(&typed[..typed.len() - reading.map_or(0, char::len_utf8)], usize::MAX) {
        let joined: Vec<String> = meaning.split(',').map(|part| part.chars().filter(|ch| !ch.is_whitespace()).collect()).collect();
        if joined.iter().any(|part| *part == typed) {
            exact.push(hanja);
        } else if crate::hanja::reading(hanja) == reading {
            partial.push(hanja);
        }
    }
    exact.extend(partial);
    exact
}

struct MeaningState {
    chosen: Cell<Option<char>>,
}

/// 한자 새김 입력: the Hanja for the typed meaning and reading, or `None`.
pub(crate) fn choose_by_meaning(owner: HWND) -> Option<char> {
    let state = MeaningState { chosen: Cell::new(None) };
    run(owner, "한자 새김 입력", &MEANING_LAYOUT, &state, meaning_proc);
    state.chosen.get()
}

unsafe extern "system" fn meaning_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &MEANING_LAYOUT);
        enable(window, OK, false);
        return 0;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const MeaningState).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_COMMAND => {
            match (word.0 as u16, (word.0 >> 16) as u16) {
                (CANCEL, 0) => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                }
                (OK, 0) => {
                    let matches = meaning_matches(&text(window, MEANING));
                    let chosen = match matches.as_slice() {
                        [] => None,
                        [only] => Some(*only),
                        many => {
                            // Several Hanja share the 새김: Hangul's 한자로 바꾸기 list picks one.
                            let written: Vec<String> = many.iter().map(char::to_string).collect();
                            crate::hanja_dialog::choose_hanja_word(window, &text(window, MEANING), written)
                                .and_then(|(hanja, _)| hanja.chars().next())
                        }
                    };
                    if let Some(hanja) = chosen {
                        state.chosen.set(Some(hanja));
                        let _ = unsafe { EndDialog(window, OK as isize) };
                    } else {
                        set_text(window, 2811, "그 뜻과 음의 한자를 찾지 못했습니다. (예) 하늘천");
                    }
                }
                (MEANING, EDIT_CHANGED) => enable(window, OK, text(window, MEANING).chars().count() >= 2),
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{describe, meaning_matches};

    #[test]
    fn meaning_and_reading_written_together_find_their_hanja() {
        assert_eq!(meaning_matches("하늘천").first(), Some(&'天'));
        assert!(meaning_matches("나라이름한").contains(&'韓'));
        assert!(meaning_matches("가").is_empty());
        let entry = crate::hanja_dictionary::by_radical(178, Some(8)).into_iter().find(|entry| entry.hanja == '韓').unwrap();
        assert_eq!(describe(entry), "韓 (한) 나라 이름 한, 한나라 한 · ⾱부 8획, 총 17획");
    }
}
