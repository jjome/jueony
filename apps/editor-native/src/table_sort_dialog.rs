//! 정렬 for a cell block: up to three keys, each a column of the block with Hangul's 형식 (글자,
//! 숫자, 날짜, 코드) and a direction.
use std::cell::Cell;
use std::cmp::Ordering;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const RUN: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// Key n has its 위치, 형식 and 순서 at `KEY + n * 3`.
const KEY: u16 = 3390;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyKind { Text, Number, Date, Code }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    /// The cell of the block's row, from the left.
    pub(crate) column: usize,
    pub(crate) kind: KeyKind,
    pub(crate) descending: bool,
}

static LAYOUT: Layout = Layout { width: 470, height: 170, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 16] = [
    c(RUN, Kind::DefaultButton, [376, 14, 82, 28], "실행(&D)"),
    c(CANCEL, Kind::Button, [376, 48, 82, 28], "취소"),
    c(0, Kind::Section, [16, 14, 346, 16], "정렬 기준"),
    c(0, Kind::Label, [28, 42, 60, 22], "첫 번째"),
    c(KEY, Kind::Combo, [90, 40, 90, 23], ""),
    c(KEY + 1, Kind::Combo, [186, 40, 90, 23], ""),
    c(KEY + 2, Kind::Combo, [282, 40, 80, 23], ""),
    c(0, Kind::Label, [28, 72, 60, 22], "두 번째"),
    c(KEY + 3, Kind::Combo, [90, 70, 90, 23], ""),
    c(KEY + 4, Kind::Combo, [186, 70, 90, 23], ""),
    c(KEY + 5, Kind::Combo, [282, 70, 80, 23], ""),
    c(0, Kind::Label, [28, 102, 60, 22], "세 번째"),
    c(KEY + 6, Kind::Combo, [90, 100, 90, 23], ""),
    c(KEY + 7, Kind::Combo, [186, 100, 90, 23], ""),
    c(KEY + 8, Kind::Combo, [282, 100, 80, 23], ""),
    c(0, Kind::Label, [16, 138, 350, 22], "셀 블록의 줄을 통째로 옮깁니다."),
];

struct State { columns: usize, keys: Cell<[Option<Key>; 3]> }

/// Shows 정렬 for a block `columns` cells wide; the keys in order, or nothing when cancelled.
pub(crate) fn choose(owner: HWND, columns: usize) -> Vec<Key> {
    let state = State { columns, keys: Cell::new([None; 3]) };
    let template = hd::template("정렬", &LAYOUT);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
                LPARAM((&state as *const State) as isize),
            )
        };
    }
    state.keys.get().into_iter().flatten().collect()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        let names: Vec<String> = (1..=state.columns).map(|place| format!("{place}번째 칸")).collect();
        for key in 0..3 {
            let mut places: Vec<&str> = if key == 0 { Vec::new() } else { vec!["(없음)"] };
            places.extend(names.iter().map(String::as_str));
            let id = KEY + key * 3;
            hd::fill_combo(window, id, &places, 0);
            hd::fill_combo(window, id + 1, &["글자(가나다)", "숫자", "날짜", "코드"], 0);
            hd::fill_combo(window, id + 2, &["오름차순", "내림차순"], 0);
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
    if message != WM_COMMAND || (word.0 >> 16) as u16 != 0 {
        return 0;
    }
    match word.0 as u16 {
        CANCEL => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        RUN => {
            let mut keys = [None; 3];
            for (at, key) in keys.iter_mut().enumerate() {
                let id = KEY + at as u16 * 3;
                let chosen = |offset: u16| hd::combo_selection(window, id + offset).unwrap_or(0);
                let column = if at == 0 { Some(chosen(0)) } else { chosen(0).checked_sub(1) };
                *key = column.map(|column| Key {
                    column, descending: chosen(2) == 1,
                    kind: [KeyKind::Text, KeyKind::Number, KeyKind::Date, KeyKind::Code][chosen(1).min(3)],
                });
            }
            state.keys.set(keys);
            let _ = unsafe { EndDialog(window, RUN as isize) };
        }
        _ => return 0,
    }
    1
}

/// The number a text starts with, its thousands separators left out.
fn number(text: &str) -> f64 {
    let digits: String = text.trim().chars().enumerate()
        .take_while(|(at, ch)| ch.is_ascii_digit() || matches!(ch, '.' | ',') || (*at == 0 && matches!(ch, '-' | '+')))
        .map(|(_, ch)| ch).filter(|ch| *ch != ',').collect();
    digits.parse().unwrap_or(0.0)
}

/// 년-월-일 or 월/일/년; two-digit years count from 1930 to 2029, as Hangul starts out.
fn date(text: &str) -> (i32, i32, i32) {
    let parts: Vec<i32> = text.split(|ch: char| !ch.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect();
    let whole = |year: i32| if year >= 100 { year } else if year >= 30 { 1900 + year } else { 2000 + year };
    match parts.as_slice() {
        [month, day, year, ..] if text.contains('/') && *month <= 12 => (whole(*year), *month, *day),
        [year, month, day, ..] => (whole(*year), *month, *day),
        [year, month] => (whole(*year), *month, 0),
        [year] => (whole(*year), 0, 0),
        [] => (0, 0, 0),
    }
}

fn compare(left: &str, right: &str, kind: KeyKind) -> Ordering {
    // 글자 leaves blanks out and puts capitals beside small letters.
    let letters = |text: &str| text.chars().filter(|ch| !ch.is_whitespace()).flat_map(char::to_lowercase).collect::<String>();
    match kind {
        KeyKind::Text => letters(left).cmp(&letters(right)),
        KeyKind::Number => number(left).total_cmp(&number(right)),
        KeyKind::Date => date(left).cmp(&date(right)),
        KeyKind::Code => left.cmp(right),
    }
}

/// The places of `rows` in the asked order; rows alike in every key keep theirs.
pub(crate) fn order(rows: &[Vec<String>], keys: &[Key]) -> Vec<usize> {
    let mut places: Vec<usize> = (0..rows.len()).collect();
    places.sort_by(|&left, &right| {
        keys.iter().map(|key| {
            let text = |row: usize| rows[row].get(key.column).map_or("", String::as_str);
            let found = compare(text(left), text(right), key.kind);
            if key.descending { found.reverse() } else { found }
        }).find(|found| *found != Ordering::Equal).unwrap_or(Ordering::Equal)
    });
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_sort_by_several_keys() {
        let rows: Vec<Vec<String>> = [["나", "10"], ["가", "2"], ["가", "1,000"], ["다", "2"]].iter()
            .map(|row| row.iter().map(|text| (*text).to_owned()).collect()).collect();
        let key = |column, kind, descending| Key { column, kind, descending };
        assert_eq!(order(&rows, &[key(0, KeyKind::Text, false)]), [1, 2, 0, 3]);
        assert_eq!(order(&rows, &[key(1, KeyKind::Number, true), key(0, KeyKind::Text, false)]), [2, 0, 1, 3]);
        assert_eq!(compare("12/31/99", "2000-01-01", KeyKind::Date), Ordering::Less);
    }
}
