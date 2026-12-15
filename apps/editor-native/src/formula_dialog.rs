//! Hangul 2024's 계산식 window (표 > 계산식, Ctrl+N,F, and 고치기 on a cell holding a 계산식), laid out
//! from Hangul's own (12-15, read from its accessibility tree): 계산식, 함수, 쉬운 범위, 형식, 세 자리마다
//! 쉼표로 자리 구분, 설정 and 취소.
//!
//! Measured in a private Hangul 2024: a new 계산식 starts as `=` with 기본 형식, and the 쉼표 box keeps
//! its last setting (on the first time). Choosing a 함수 puts `NAME()` in place of the formula's
//! selection with the caret between the brackets; choosing a 쉬운 범위 puts its LEFT, RIGHT, ABOVE or
//! BELOW at the caret, so 함수 then 쉬운 범위 gives `SUM(LEFT)`. 고치기 opens with the field's formula,
//! its 형식 chosen and the 쉼표 box as stored.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DLG_BUTTON_CHECK_STATE, EM_SETSEL, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const COMMA: u16 = 2820;
const FORMULA: u16 = 2821;
const FUNCTIONS: u16 = 2822;
const RANGES: u16 = 2823;
const FORMATS: u16 = 2824;
/// CBN_DROPDOWN, CBN_CLOSEUP and CBN_SELENDOK.
const LIST_OPENED: u16 = 7;
const LIST_CLOSED: u16 = 8;
const LIST_CHOSEN: u16 = 9;
const EM_GETSEL: u32 = 0x00B0;
const CB_SETCURSEL: u32 = 0x014E;

// Hangul's window is 452 x 216 with its title bar; these are client pixels.
static LAYOUT: Layout = Layout { width: 450, height: 185, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 11] = [
    c(SET, Kind::DefaultButton, [358, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [358, 45, 80, 28], "취소"),
    c(0, Kind::Label, [29, 24, 50, 24], "계산식"),
    field(FORMULA, [82, 24, 250, 24], ""),
    c(0, Kind::Label, [29, 54, 50, 24], "함수"),
    c(FUNCTIONS, Kind::Combo, [82, 54, 250, 24], ""),
    c(0, Kind::Label, [29, 84, 52, 24], "쉬운 범위"),
    c(RANGES, Kind::Combo, [82, 84, 250, 24], ""),
    c(0, Kind::Label, [29, 114, 50, 24], "형식"),
    c(FORMATS, Kind::Combo, [82, 114, 250, 24], ""),
    c(COMMA, Kind::Check, [29, 144, 200, 18], "세 자리마다 쉼표로 자리 구분"),
];

/// 함수: each entry as listed and the name it puts in the formula, in Hangul 2024's order. An
/// entry naming two functions puts in its first, and one listing two arguments puts in empty
/// brackets like the rest (12-16, chosen in the open list of a private Hangul: `AVG()`,
/// `DEGTORAD()`, `ROUND()`, `MOD()`, the caret between the brackets each time).
pub(crate) const FUNCTIONS_LIST: [(&str, &str); 25] = [
    ("SUM(..)", "SUM"), ("AVG(..) AVERAGE(..)", "AVG"), ("PRODUCT(..)", "PRODUCT"), ("MIN(..)", "MIN"), ("MAX(..)", "MAX"),
    ("COUNT(..)", "COUNT"), ("ROUND(x,y)", "ROUND"), ("MOD(x,y)", "MOD"), ("SQRT(x)", "SQRT"), ("DEGTORAD(x) RADIAN(x)", "DEGTORAD"),
    ("RADTODEG(x)", "RADTODEG"), ("COS(x)", "COS"), ("SIN(x)", "SIN"), ("TAN(x)", "TAN"), ("ACOS(x)", "ACOS"), ("ASIN(x)", "ASIN"),
    ("ATAN(x)", "ATAN"), ("ABS(x)", "ABS"), ("INT(x)", "INT"), ("SIGN(x)", "SIGN"), ("CEILING(x)", "CEILING"), ("FLOOR(x)", "FLOOR"),
    ("EXP(x)", "EXP"), ("LN(x)", "LN"), ("LOG(x)", "LOG"),
];

/// 쉬운 범위: each entry and the range it puts in the formula, in Hangul 2024's order.
pub(crate) const RANGES_LIST: [(&str, &str); 4] = [
    ("현재 칸의 왼쪽 모두 (LEFT)", "LEFT"), ("현재 칸의 오른쪽 모두 (RIGHT)", "RIGHT"),
    ("현재 칸의 위쪽 모두 (ABOVE)", "ABOVE"), ("현재 칸의 아래쪽 모두 (BELOW)", "BELOW"),
];

/// 형식's entries, in the order of [`jueony_editor_native::formula_formats`].
pub(crate) const FORMAT_NAMES: [&str; 6] = ["기본 형식", "정수형", "소수점 이하 한 자리", "소수점 이하 두 자리", "소수점 이하 세 자리", "소수점 이하 네 자리"];

/// 세 자리마다 쉼표 as last chosen; Hangul keeps it from one 계산식 to the next.
static LAST_COMMA: AtomicBool = AtomicBool::new(true);

/// What 설정 gives: the formula and the format to store (`%.2f,`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormulaChoice {
    pub(crate) formula: String,
    pub(crate) format: String,
}

/// The 형식 entry and 쉼표 box for a stored format; an unknown one shows 기본 형식.
pub(crate) fn format_choice(stored: &str) -> (usize, bool) {
    let comma = stored.ends_with(',');
    let base = stored.strip_suffix(',').unwrap_or(stored);
    (jueony_editor_native::formula_formats().iter().position(|format| *format == base).unwrap_or(0), comma)
}

/// The stored format for a 형식 entry and the 쉼표 box.
pub(crate) fn stored_format(index: usize, comma: bool) -> String {
    let formats = jueony_editor_native::formula_formats();
    let base = formats.get(index).or(formats.first()).copied().unwrap_or("%g");
    if comma { format!("{base},") } else { base.to_owned() }
}

/// `formula` (UTF-16) with `selection` replaced by `inserted`; the caret goes `back` units before
/// the end of what went in.
pub(crate) fn splice(formula: &[u16], selection: (usize, usize), inserted: &str, back: usize) -> (Vec<u16>, usize) {
    let end = selection.1.min(formula.len());
    let start = selection.0.min(end);
    let inserted: Vec<u16> = inserted.encode_utf16().collect();
    let mut text = formula[..start].to_vec();
    text.extend_from_slice(&inserted);
    text.extend_from_slice(&formula[end..]);
    (text, start + inserted.len() - back.min(inserted.len()))
}

/// The formula 설정 stores: `=` first (an `@` start, which Hangul also takes, becomes one). `=`
/// alone is stored too: Hangul 2024 puts in what it cannot calculate and shows 잘못된 계산식
/// (12-15: `=??%g;;잘못된 계산식`). Nothing only for text a command cannot hold.
pub(crate) fn finished_formula(text: &str) -> Option<String> {
    let text = text.trim();
    let body = text.strip_prefix('=').or_else(|| text.strip_prefix('@')).unwrap_or(text).trim();
    (!body.chars().any(char::is_control)).then(|| format!("={body}"))
}

struct State {
    initial: String,
    format: (usize, bool),
    /// A dropdown is open on 함수 or 쉬운 범위: its choice goes into the formula.
    open: RefCell<Option<u16>>,
    chosen: RefCell<Option<FormulaChoice>>,
}

/// 계산식: `current` is the cell's own 계산식 for 고치기 (its formula and stored format), `None` for a
/// new one. Returns what 설정 chose.
pub(crate) fn formula(owner: HWND, current: Option<(&str, &str)>) -> Option<FormulaChoice> {
    let (initial, format) = match current {
        Some((formula, stored)) => (formula.to_owned(), format_choice(stored)),
        None => ("=".to_owned(), (0, LAST_COMMA.load(Ordering::Relaxed))),
    };
    let state = State { initial, format, open: RefCell::new(None), chosen: RefCell::new(None) };
    crate::mail_merge_dialog::run(owner, "계산식", &LAYOUT, &state, dialog_proc);
    state.chosen.take()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, crate::mail_merge_dialog::STATE) as *const State).as_ref() }
}

fn formula_text(window: HWND) -> Vec<u16> {
    let Ok(edit) = (unsafe { GetDlgItem(Some(window), i32::from(FORMULA)) }) else { return Vec::new() };
    let mut buffer = vec![0_u16; 1024];
    let length = unsafe { GetWindowTextW(edit, &mut buffer) } as usize;
    buffer.truncate(length);
    buffer
}

/// Puts `inserted` in place of the formula's selection, the caret `back` units before its end.
fn put_in_formula(window: HWND, inserted: &str, back: usize) {
    let Ok(edit) = (unsafe { GetDlgItem(Some(window), i32::from(FORMULA)) }) else { return };
    let (mut start, mut end) = (0_u32, 0_u32);
    unsafe {
        SendMessageW(edit, EM_GETSEL, Some(WPARAM((&mut start as *mut u32) as usize)), Some(LPARAM((&mut end as *mut u32) as isize)))
    };
    let (text, caret) = splice(&formula_text(window), (start as usize, end as usize), inserted, back);
    let wide: Vec<u16> = text.into_iter().chain([0]).collect();
    let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
    let _ = unsafe { SetFocus(Some(edit)) };
    unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(caret)), Some(LPARAM(caret as isize))) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, crate::mail_merge_dialog::STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let functions: Vec<&str> = FUNCTIONS_LIST.iter().map(|(shown, _)| *shown).collect();
        let ranges: Vec<&str> = RANGES_LIST.iter().map(|(shown, _)| *shown).collect();
        hd::fill_combo(window, FUNCTIONS, &functions, 0);
        hd::fill_combo(window, RANGES, &ranges, 0);
        // 함수 and 쉬운 범위 start with nothing chosen.
        for id in [FUNCTIONS, RANGES] {
            if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(usize::MAX)), None) };
            }
        }
        if let Some(state) = state(window) {
            hd::fill_combo(window, FORMATS, &FORMAT_NAMES, state.format.0);
            let _ = unsafe { CheckDlgButton(window, i32::from(COMMA), DLG_BUTTON_CHECK_STATE(u32::from(state.format.1))) };
            if let Ok(edit) = unsafe { GetDlgItem(Some(window), i32::from(FORMULA)) } {
                let wide: Vec<u16> = state.initial.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
                let _ = unsafe { SetFocus(Some(edit)) };
                // The whole formula chosen, as Hangul opens it.
                unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
            }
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
        (SET, 0) => {
            let text = String::from_utf16_lossy(&formula_text(window));
            let Some(formula) = finished_formula(&text) else {
                // Not a formula a field can hold: the window stays open for typing.
                if let Ok(edit) = unsafe { GetDlgItem(Some(window), i32::from(FORMULA)) } {
                    let _ = unsafe { SetFocus(Some(edit)) };
                }
                return 1;
            };
            let comma = (unsafe { IsDlgButtonChecked(window, i32::from(COMMA)) }) == BST_CHECKED.0;
            let format = stored_format(hd::combo_selection(window, FORMATS).unwrap_or(0), comma);
            LAST_COMMA.store(comma, Ordering::Relaxed);
            *state.chosen.borrow_mut() = Some(FormulaChoice { formula, format });
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (id @ (FUNCTIONS | RANGES), LIST_OPENED) => *state.open.borrow_mut() = Some(id),
        (id @ (FUNCTIONS | RANGES), LIST_CHOSEN) => {
            // Only a choice made in the open list goes in, as in Hangul; arrows on the closed
            // list only move its selection.
            if state.open.borrow_mut().take() == Some(id) {
                let index = hd::combo_selection(window, id);
                if id == FUNCTIONS {
                    if let Some((_, name)) = index.and_then(|index| FUNCTIONS_LIST.get(index)) {
                        put_in_formula(window, &format!("{name}()"), 1);
                    }
                } else if let Some((_, range)) = index.and_then(|index| RANGES_LIST.get(index)) {
                    put_in_formula(window, range, 0);
                }
            }
        }
        (FUNCTIONS | RANGES, LIST_CLOSED) => *state.open.borrow_mut() = None,
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// Hangul 2024 (12-15): with `=` chosen as the window opens, 함수 SQRT gave `SQRT()` and then
    /// COUNT `SQRT(COUNT())`; after typing `=1+`, MAX then RIGHT gave `=1+MAX(RIGHT)`.
    #[test]
    fn functions_and_ranges_go_in_as_hangul_puts_them() {
        let (text, caret) = splice(&wide("="), (0, 1), "SQRT()", 1);
        assert_eq!((String::from_utf16_lossy(&text), caret), ("SQRT()".to_owned(), 5));
        let (text, caret) = splice(&text, (caret, caret), "COUNT()", 1);
        assert_eq!((String::from_utf16_lossy(&text), caret), ("SQRT(COUNT())".to_owned(), 11));
        let (text, caret) = splice(&wide("=1+"), (3, 3), "MAX()", 1);
        let (text, caret) = splice(&text, (caret, caret), "RIGHT", 0);
        assert_eq!((String::from_utf16_lossy(&text), caret), ("=1+MAX(RIGHT)".to_owned(), 12));
        assert_eq!(FUNCTIONS_LIST.len(), 25);
        // Hangul 2024 (12-16): AVG(..) AVERAGE(..) put in `AVG()`, DEGTORAD(x) RADIAN(x) `DEGTORAD()`,
        // ROUND(x,y) `ROUND()` and MOD(x,y) `MOD()`; typing 7 next gave `AVG(7)`, `ROUND(7)`.
        assert_eq!(FUNCTIONS_LIST[1], ("AVG(..) AVERAGE(..)", "AVG"));
        assert_eq!(FUNCTIONS_LIST[6], ("ROUND(x,y)", "ROUND"));
        assert_eq!(FUNCTIONS_LIST[7], ("MOD(x,y)", "MOD"));
        assert_eq!(FUNCTIONS_LIST[9], ("DEGTORAD(x) RADIAN(x)", "DEGTORAD"));
        for (wanted, typed) in [("AVG", "AVG(7)"), ("ROUND", "ROUND(7)"), ("MOD", "MOD(7)"), ("DEGTORAD", "DEGTORAD(7)")] {
            let (_, name) = FUNCTIONS_LIST.iter().find(|(_, name)| *name == wanted).unwrap();
            let (text, caret) = splice(&wide("="), (0, 1), &format!("{name}()"), 1);
            let (text, _) = splice(&text, (caret, caret), "7", 0);
            assert_eq!(String::from_utf16_lossy(&text), typed);
        }
        assert_eq!(RANGES_LIST.map(|(_, range)| range), ["LEFT", "RIGHT", "ABOVE", "BELOW"]);
    }

    /// Hangul's stored formats: `%g` for 기본 형식, `%.0f` for 정수형, `%.1f` to `%.4f`, and `,` after
    /// it when 세 자리마다 쉼표 is on (12-15).
    #[test]
    fn formats_store_what_hangul_stores() {
        assert_eq!(FORMAT_NAMES.len(), jueony_editor_native::formula_formats().len());
        assert_eq!(stored_format(0, false), "%g");
        assert_eq!(stored_format(0, true), "%g,");
        assert_eq!(stored_format(1, true), "%.0f,");
        assert_eq!(stored_format(5, false), "%.4f");
        assert_eq!(format_choice("%.2f,"), (3, true));
        assert_eq!(format_choice("%.0f"), (1, false));
        assert_eq!(format_choice("%x"), (0, false));
        for index in 0..FORMAT_NAMES.len() {
            for comma in [false, true] {
                assert_eq!(format_choice(&stored_format(index, comma)), (index, comma));
            }
        }
    }

    /// Hangul 2024 (12-15) puts in `=` alone and unfinished formulas too; they show 잘못된 계산식.
    #[test]
    fn a_formula_goes_in_with_its_sign_even_when_nothing_follows() {
        assert_eq!(finished_formula(" =SUM(LEFT) "), Some("=SUM(LEFT)".to_owned()));
        assert_eq!(finished_formula("@SUM(LEFT)"), Some("=SUM(LEFT)".to_owned()));
        assert_eq!(finished_formula("SQRT(COUNT())"), Some("=SQRT(COUNT())".to_owned()));
        assert_eq!(finished_formula("=SUM("), Some("=SUM(".to_owned()));
        assert_eq!(finished_formula("="), Some("=".to_owned()));
        assert_eq!(finished_formula("  "), Some("=".to_owned()));
        assert_eq!(finished_formula("=1\t2"), None);
    }
}
