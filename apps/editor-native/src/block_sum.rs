//! 블록 합계·블록 평균 for text (도구 > 블록 계산): the numbers in a selected part of the body,
//! leaving out words and anything in brackets, and Hangul's 블록 계산 결과 window with 복사 and 넣기
//! for each result.
use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const CLOSE: u16 = IDCANCEL.0 as u16;
const SUM: u16 = 3340;
const AVERAGE: u16 = 3341;
const COPY_SUM: u16 = 3342;
const PUT_SUM: u16 = 3343;
const COPY_AVERAGE: u16 = 3344;
const PUT_AVERAGE: u16 = 3345;

static LAYOUT: Layout = Layout { width: 396, height: 118, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 9] = [
    c(0, Kind::LabelRight, [14, 18, 52, 22], "합계:"),
    field(SUM, [74, 18, 152, 23], ""),
    c(COPY_SUM, Kind::Button, [236, 17, 68, 25], "복사"),
    c(PUT_SUM, Kind::Button, [312, 17, 68, 25], "넣기"),
    c(0, Kind::LabelRight, [14, 50, 52, 22], "평균:"),
    field(AVERAGE, [74, 50, 152, 23], ""),
    c(COPY_AVERAGE, Kind::Button, [236, 49, 68, 25], "복사"),
    c(PUT_AVERAGE, Kind::Button, [312, 49, 68, 25], "넣기"),
    c(CLOSE, Kind::DefaultButton, [312, 82, 68, 25], "닫기"),
];

/// A number of up to four decimals as 블록 계산 writes it: no separators, no trailing zeros.
fn plain(ten_thousandths: i128) -> String {
    let (whole, part) = (ten_thousandths.unsigned_abs() / 10_000, ten_thousandths.unsigned_abs() % 10_000);
    let part = format!("{part:04}");
    let part = part.trim_end_matches('0');
    let sign = if ten_thousandths < 0 { "-" } else { "" };
    if part.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{part}") }
}

/// The sum and average of the numbers in `text`; `None` without one. Commas inside a number are
/// its thousands separators, and brackets with what is in them count as nothing.
pub(crate) fn sum_and_average(text: &str) -> Option<(String, String)> {
    let mut depth = 0_usize;
    let open: String = text.chars().map(|ch| match ch {
        '(' | '[' | '{' => { depth += 1; ' ' }
        ')' | ']' | '}' => { depth = depth.saturating_sub(1); ' ' }
        _ if depth > 0 => ' ',
        _ => ch,
    }).collect();
    let letters: Vec<char> = open.chars().collect();
    let digit = |at: usize| letters.get(at).is_some_and(char::is_ascii_digit);
    let (mut total, mut count) = (0_i128, 0_i128);
    let mut at = 0;
    while at < letters.len() {
        let point = letters[at] == '.' && digit(at + 1);
        if !digit(at) && !point {
            at += 1;
            continue;
        }
        let minus = at > 0 && letters[at - 1] == '-';
        let mut value: i128 = 0;
        while digit(at) || (letters.get(at) == Some(&',') && digit(at + 1)) {
            if letters[at] != ',' {
                value = value.checked_mul(10)?.checked_add(i128::from(letters[at].to_digit(10)?))?;
            }
            at += 1;
        }
        value = value.checked_mul(10_000)?;
        if letters.get(at) == Some(&'.') && digit(at + 1) {
            at += 1;
            let mut place = 1_000;
            while digit(at) {
                value += i128::from(letters[at].to_digit(10)?) * place;
                place /= 10;
                at += 1;
            }
        }
        total = total.checked_add(if minus { -value } else { value })?;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let half = if total < 0 { -count / 2 } else { count / 2 };
    Some((plain(total), plain((total + half) / count)))
}

struct State {
    sum: String,
    average: String,
    put: Cell<Option<bool>>,
}

/// Shows the results; returns the one 넣기 asks to put after the selection.
pub(crate) fn show(owner: HWND, (sum, average): (String, String)) -> Option<String> {
    let state = State { sum, average, put: Cell::new(None) };
    let template = hd::template("블록 계산 결과", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.put.get().map(|sum| if sum { state.sum.clone() } else { state.average.clone() })
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    const EM_SETREADONLY: u32 = 0x00CF;
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        for (id, text) in [(SUM, &state.sum), (AVERAGE, &state.average)] {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            unsafe {
                let _ = SetDlgItemTextW(window, i32::from(id), PCWSTR(wide.as_ptr()));
                if let Ok(box_window) = GetDlgItem(Some(window), i32::from(id)) {
                    windows::Win32::UI::WindowsAndMessaging::SendMessageW(box_window, EM_SETREADONLY, Some(WPARAM(1)), None);
                }
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, 0) };
        return 1;
    }
    if message != WM_COMMAND || (word.0 >> 16) as u16 != 0 {
        return 0;
    }
    match word.0 as u16 {
        id @ (COPY_SUM | COPY_AVERAGE) => {
            use crate::clipboard::TextClipboard;
            let text = if id == COPY_SUM { &state.sum } else { &state.average };
            let _ = crate::clipboard::WindowsClipboard(window).write(text);
        }
        id @ (PUT_SUM | PUT_AVERAGE) => {
            state.put.set(Some(id == PUT_SUM));
            let _ = unsafe { EndDialog(window, 1) };
        }
        CLOSE | 1 => {
            let _ = unsafe { EndDialog(window, 0) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::sum_and_average;

    #[test]
    fn numbers_outside_brackets_are_added_and_averaged() {
        let read = |text: &str| sum_and_average(text).map(|(sum, average)| format!("{sum} {average}"));
        assert_eq!(read("10 4.0 5.5 -10 1,000 (-1,000)").as_deref(), Some("1009.5 201.9"));
        assert_eq!(read("사과 3개, 배 4개").as_deref(), Some("7 3.5"));
        assert_eq!(read("1 1 2").as_deref(), Some("4 1.3333"));
        assert_eq!(read("글자만"), None);
    }
}
