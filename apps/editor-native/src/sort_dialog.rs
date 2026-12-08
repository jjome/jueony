//! Hangul 2024's 정렬 for the selected paragraphs: ascending or descending, compared as text
//! (가나다 order) or by the number each line starts with.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const RUN: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const ASCENDING: u16 = 2760;
const DESCENDING: u16 = 2761;
const AS_TEXT: u16 = 2762;
const AS_NUMBER: u16 = 2763;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 380, height: 176, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 9] = [
    c(RUN, Kind::DefaultButton, [286, 14, 82, 26], "실행(&D)"),
    c(CANCEL, Kind::Button, [286, 46, 82, 26], "취소"),
    c(0, Kind::Section, [16, 14, 256, 16], "정렬 방식"),
    c(ASCENDING, Kind::Radio, [28, 38, 110, 20], "오름차순(&A)"),
    c(DESCENDING, Kind::Radio, [150, 38, 110, 20], "내림차순(&E)"),
    c(0, Kind::Section, [16, 72, 256, 16], "비교 기준"),
    c(AS_TEXT, Kind::Radio, [28, 96, 110, 20], "글자(&T)"),
    c(AS_NUMBER, Kind::Radio, [150, 96, 110, 20], "숫자(&N)"),
    c(0, Kind::Status, [16, 132, 352, 32], "선택한 문단을 문단 단위로 정렬합니다."),
];

/// What 실행 asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) descending: bool,
    pub(crate) numeric: bool,
}

/// Shows 정렬; returns the order when 실행 is chosen.
pub(crate) fn choose_order(owner: HWND) -> Option<Order> {
    let state: Cell<Option<Order>> = Cell::new(None);
    let template = hd::template("정렬", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const Cell<Option<Order>>) as isize),
        )
    };
    state.get()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(ASCENDING), i32::from(DESCENDING), i32::from(ASCENDING)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(AS_TEXT), i32::from(AS_NUMBER), i32::from(AS_TEXT)) };
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Cell<Option<Order>>).as_ref() }) else { return 0 };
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
        (id @ (ASCENDING | DESCENDING), 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(ASCENDING), i32::from(DESCENDING), i32::from(id)) };
        }
        (id @ (AS_TEXT | AS_NUMBER), 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(AS_TEXT), i32::from(AS_NUMBER), i32::from(id)) };
        }
        (RUN, 0) => {
            let checked = |id: u16| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
            state.set(Some(Order { descending: checked(DESCENDING), numeric: checked(AS_NUMBER) }));
            let _ = unsafe { EndDialog(window, RUN as isize) };
        }
        _ => return 0,
    }
    1
}

/// `lines` in the asked order. Numbers are read from the start of each line; a line without
/// one sorts as zero, and equal keys keep their order.
pub(crate) fn sorted(lines: &[String], order: Order) -> Vec<String> {
    let number = |line: &str| {
        let digits: String = line.trim_start().chars().enumerate()
            .take_while(|(at, ch)| ch.is_ascii_digit() || *ch == '.' || *ch == ',' || (*at == 0 && *ch == '-'))
            .map(|(_, ch)| ch).filter(|ch| *ch != ',').collect();
        digits.parse::<f64>().unwrap_or(0.0)
    };
    let mut out = lines.to_vec();
    if order.numeric {
        out.sort_by(|left, right| number(left).total_cmp(&number(right)));
    } else {
        out.sort_by(|left, right| left.trim().cmp(right.trim()));
    }
    if order.descending {
        out.reverse();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Order, sorted};

    #[test]
    fn lines_sort_as_text_or_by_their_leading_number() {
        let lines = ["다람쥐", "10 사과", "가위", "9 배", "1,200 감"].map(str::to_owned);
        let text = sorted(&lines, Order { descending: false, numeric: false });
        assert_eq!(text, ["1,200 감", "10 사과", "9 배", "가위", "다람쥐"].map(str::to_owned));
        let numbers = sorted(&lines[..].iter().filter(|line| line.starts_with(|ch: char| ch.is_ascii_digit())).cloned().collect::<Vec<_>>(), Order { descending: true, numeric: true });
        assert_eq!(numbers, ["1,200 감", "10 사과", "9 배"].map(str::to_owned));
    }
}
