//! Hangul's small windows for a table's rows, columns and cells: 줄/칸 추가하기 (Alt+Insert),
//! 줄/칸 지우기 (Alt+Delete) and 셀 나누기 (S).
use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetDlgItemInt, GetWindowLongPtrW, IDCANCEL, IDOK, SetDlgItemInt,
    SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field};

const RUN: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// Hangul takes at most 63 rows or columns at a time.
const MOST: u32 = 63;

/// 위쪽에 줄, 아래쪽에 줄, 왼쪽에 칸, 오른쪽에 칸 추가하기.
const PLACE: u16 = 3360;
const COUNT: u16 = 3365;
const DELETE_ROWS: u16 = 3370;
const DELETE_COLUMNS: u16 = 3371;
const SPLIT_ROWS: u16 = 3375;
const ROWS: u16 = 3376;
const SPLIT_COLUMNS: u16 = 3377;
const COLUMNS: u16 = 3378;
const EQUAL: u16 = 3379;
const MERGE: u16 = 3380;

static INSERT: Layout = Layout { width: 346, height: 196, controls: &INSERT_CONTROLS, decor: &[] };
static INSERT_CONTROLS: [Control; 11] = [
    c(RUN, Kind::DefaultButton, [252, 14, 82, 28], "추가(&D)"),
    c(CANCEL, Kind::Button, [252, 48, 82, 28], "취소"),
    c(0, Kind::Section, [16, 14, 222, 16], "추가"),
    c(PLACE, Kind::Radio, [28, 38, 206, 20], "위쪽에 줄 추가하기(&U)"),
    c(PLACE + 1, Kind::Radio, [28, 62, 206, 20], "아래쪽에 줄 추가하기(&B)"),
    c(PLACE + 2, Kind::Radio, [28, 86, 206, 20], "왼쪽에 칸 추가하기(&L)"),
    c(PLACE + 3, Kind::Radio, [28, 110, 206, 20], "오른쪽에 칸 추가하기(&R)"),
    c(0, Kind::Label, [16, 150, 84, 22], "줄/칸 수(&N):"),
    field(COUNT, [104, 149, 60, 23], ""),
    c(COUNT + SPIN, Kind::Spin, [164, 149, 18, 23], ""),
    c(0, Kind::Label, [190, 150, 60, 22], "(1~63)"),
];

static DELETE: Layout = Layout { width: 300, height: 104, controls: &DELETE_CONTROLS, decor: &[] };
static DELETE_CONTROLS: [Control; 5] = [
    c(RUN, Kind::DefaultButton, [206, 14, 82, 28], "지우기(&D)"),
    c(CANCEL, Kind::Button, [206, 48, 82, 28], "취소"),
    c(0, Kind::Section, [16, 14, 176, 16], "지우기"),
    c(DELETE_ROWS, Kind::Radio, [28, 42, 76, 20], "줄(&R)"),
    c(DELETE_COLUMNS, Kind::Radio, [112, 42, 76, 20], "칸(&C)"),
];

static SPLIT: Layout = Layout { width: 346, height: 190, controls: &SPLIT_CONTROLS, decor: &[] };
static SPLIT_CONTROLS: [Control; 12] = [
    c(RUN, Kind::DefaultButton, [252, 14, 82, 28], "나누기(&D)"),
    c(CANCEL, Kind::Button, [252, 48, 82, 28], "취소"),
    c(0, Kind::Section, [16, 14, 222, 16], "줄/칸 나누기"),
    c(SPLIT_ROWS, Kind::Check, [28, 40, 100, 20], "줄 개수(&R):"),
    field(ROWS, [132, 38, 60, 23], ""),
    c(ROWS + SPIN, Kind::Spin, [192, 38, 18, 23], ""),
    c(SPLIT_COLUMNS, Kind::Check, [28, 68, 100, 20], "칸 개수(&C):"),
    field(COLUMNS, [132, 66, 60, 23], ""),
    c(COLUMNS + SPIN, Kind::Spin, [192, 66, 18, 23], ""),
    c(0, Kind::Section, [16, 102, 222, 16], "선택 사항"),
    c(EQUAL, Kind::Check, [28, 126, 220, 20], "줄 높이를 같게 나누기(&H)"),
    c(MERGE, Kind::Check, [28, 150, 220, 20], "셀을 합친 후 나누기(&M)"),
];

/// 줄/칸 추가하기's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Strips {
    pub(crate) rows: bool,
    pub(crate) after: bool,
    pub(crate) count: u16,
}

/// 셀 나누기's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Split {
    pub(crate) rows: u16,
    pub(crate) columns: u16,
    pub(crate) equal: bool,
    pub(crate) merge: bool,
}

enum Ask {
    Insert(Cell<Option<Strips>>),
    Delete(Cell<Option<bool>>),
    /// Also whether the block has several cells, which can be merged first.
    Split(Cell<Option<Split>>, bool),
}

impl Ask {
    fn layout(&self) -> &'static Layout {
        match self { Self::Insert(_) => &INSERT, Self::Delete(_) => &DELETE, Self::Split(..) => &SPLIT }
    }
}

thread_local! {
    /// What each window was left on, shown the next time.
    static LAST_INSERT: Cell<(u16, u32)> = const { Cell::new((1, 1)) };
    static LAST_SPLIT: Cell<(bool, u32, bool, u32, bool)> = const { Cell::new((false, 2, true, 2, false)) };
}

/// Tests answer the next window instead of opening it; with no answer it is cancelled.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum TestAnswer { Insert(Strips), Delete(bool), Split(Split) }

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_ANSWER: Cell<Option<TestAnswer>> = const { Cell::new(None) };
}

#[cfg(test)]
fn run(_: HWND, _: &str, ask: &Ask) {
    match (ask, TEST_ANSWER.take()) {
        (Ask::Insert(answer), Some(TestAnswer::Insert(given))) => answer.set(Some(given)),
        (Ask::Delete(answer), Some(TestAnswer::Delete(given))) => answer.set(Some(given)),
        (Ask::Split(answer, _), Some(TestAnswer::Split(given))) => answer.set(Some(given)),
        _ => {}
    }
}

#[cfg(not(test))]
fn run(owner: HWND, title: &str, ask: &Ask) {
    let template = hd::template(title, ask.layout());
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
                LPARAM((ask as *const Ask) as isize),
            )
        };
    }
}

/// 줄/칸 추가하기; `None` when cancelled.
pub(crate) fn insert(owner: HWND) -> Option<Strips> {
    let ask = Ask::Insert(Cell::new(None));
    run(owner, "줄/칸 추가하기", &ask);
    if let Ask::Insert(answer) = ask { answer.get() } else { None }
}

/// 줄/칸 지우기: whether rows (or else columns) go.
pub(crate) fn delete(owner: HWND) -> Option<bool> {
    let ask = Ask::Delete(Cell::new(None));
    run(owner, "줄/칸 지우기", &ask);
    if let Ask::Delete(answer) = ask { answer.get() } else { None }
}

/// 셀 나누기 for one cell or, with `several`, a block.
pub(crate) fn split(owner: HWND, several: bool) -> Option<Split> {
    let ask = Ask::Split(Cell::new(None), several);
    run(owner, "셀 나누기", &ask);
    if let Ask::Split(answer, _) = ask { answer.get() } else { None }
}

fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { DLG_BUTTON_CHECK_STATE(0) }) };
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn number(window: HWND, id: u16) -> u32 {
    unsafe { GetDlgItemInt(window, i32::from(id), None, false) }
}

fn show_split_fields(window: HWND) {
    for (tick, box_id) in [(SPLIT_ROWS, ROWS), (SPLIT_COLUMNS, COLUMNS)] {
        let on = checked(window, tick);
        enable(window, box_id, on);
        enable(window, box_id + SPIN, on);
    }
    // 줄 높이를 같게 나누기 is about rows only.
    enable(window, EQUAL, checked(window, SPLIT_ROWS));
    enable(window, RUN, checked(window, SPLIT_ROWS) || checked(window, SPLIT_COLUMNS));
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(ask) = (unsafe { (parameter.0 as *const Ask).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, ask.layout());
        match ask {
            Ask::Insert(_) => {
                let (place, count) = LAST_INSERT.get();
                let _ = unsafe { CheckRadioButton(window, i32::from(PLACE), i32::from(PLACE + 3), i32::from(PLACE + place)) };
                let _ = unsafe { SetDlgItemInt(window, i32::from(COUNT), count, false) };
            }
            Ask::Delete(_) => {
                let _ = unsafe { CheckRadioButton(window, i32::from(DELETE_ROWS), i32::from(DELETE_COLUMNS), i32::from(DELETE_ROWS)) };
            }
            Ask::Split(_, several) => {
                let (split_rows, rows, split_columns, columns, equal) = LAST_SPLIT.get();
                check(window, SPLIT_ROWS, split_rows);
                check(window, SPLIT_COLUMNS, split_columns);
                check(window, EQUAL, equal);
                let _ = unsafe { SetDlgItemInt(window, i32::from(ROWS), rows, false) };
                let _ = unsafe { SetDlgItemInt(window, i32::from(COLUMNS), columns, false) };
                enable(window, MERGE, *several);
                show_split_fields(window);
            }
        }
        return 1;
    }
    let Some(ask) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Ask).as_ref() }) else { return 0 };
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
        id if (PLACE..PLACE + 4).contains(&id) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(PLACE), i32::from(PLACE + 3), i32::from(id)) };
        }
        id @ (DELETE_ROWS | DELETE_COLUMNS) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(DELETE_ROWS), i32::from(DELETE_COLUMNS), i32::from(id)) };
        }
        SPLIT_ROWS | SPLIT_COLUMNS => show_split_fields(window),
        RUN => {
            match ask {
                Ask::Insert(answer) => {
                    let count = number(window, COUNT).clamp(1, MOST);
                    let place = (0..4).find(|place| checked(window, PLACE + place)).unwrap_or(1);
                    LAST_INSERT.set((place, count));
                    answer.set(Some(Strips { rows: place < 2, after: place % 2 == 1, count: count as u16 }));
                }
                Ask::Delete(answer) => answer.set(Some(checked(window, DELETE_ROWS))),
                Ask::Split(answer, several) => {
                    let (split_rows, split_columns) = (checked(window, SPLIT_ROWS), checked(window, SPLIT_COLUMNS));
                    let (rows, columns) = (number(window, ROWS).clamp(1, MOST), number(window, COLUMNS).clamp(1, MOST));
                    let merge = *several && checked(window, MERGE);
                    let split = Split {
                        rows: if split_rows { rows as u16 } else { 1 }, columns: if split_columns { columns as u16 } else { 1 },
                        equal: checked(window, EQUAL), merge,
                    };
                    if split.rows == 1 && split.columns == 1 {
                        return 1;
                    }
                    LAST_SPLIT.set((split_rows, rows, split_columns, columns, split.equal));
                    answer.set(Some(split));
                }
            }
            let _ = unsafe { EndDialog(window, RUN as isize) };
        }
        _ => return 0,
    }
    1
}
