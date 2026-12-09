//! 인쇄 › 고급 선택: tick the pages to print in a list; 일부분 then holds them as "1,3,5-7".

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_DELETESTRING, LB_GETCURSEL, LB_INSERTSTRING, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 2850;
const ALL: u16 = 2851;
const ODD: u16 = 2852;
const EVEN: u16 = 2853;
const NONE: u16 = 2854;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 330, height: 360, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 208, 339])] };

static CONTROLS: [Control; 8] = [
    c(SET, Kind::DefaultButton, [236, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [236, 45, 80, 28], "취소"),
    c(ALL, Kind::Button, [236, 93, 80, 26], "모든 쪽"),
    c(ODD, Kind::Button, [236, 125, 80, 26], "홀수 쪽"),
    c(EVEN, Kind::Button, [236, 157, 80, 26], "짝수 쪽"),
    c(NONE, Kind::Button, [236, 189, 80, 26], "모두 지우기"),
    c(0, Kind::Label, [28, 20, 180, 20], "인쇄할 쪽을 누르세요."),
    c(LIST, Kind::List, [28, 46, 184, 290], ""),
];

struct State {
    ticked: RefCell<Vec<bool>>,
    result: RefCell<Option<Vec<u32>>>,
}

/// Shows 고급 선택 over `page_count` pages with `chosen` (zero-based) ticked; returns the ticked
/// pages in order, or none when cancelled or nothing is ticked.
pub(crate) fn choose(owner: HWND, page_count: u32, chosen: &[u32]) -> Option<Vec<u32>> {
    let ticked = (0..page_count.min(4096)).map(|page| chosen.contains(&page)).collect();
    let state = State { ticked: RefCell::new(ticked), result: RefCell::new(None) };
    let template = hd::template("고급 선택", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner().filter(|pages| !pages.is_empty())
}

/// Pages (zero-based, in order) as 일부분's text: one-based, runs of three or more as "a-b".
pub(crate) fn range_text(pages: &[u32]) -> String {
    let mut parts = Vec::new();
    let mut index = 0;
    while index < pages.len() {
        let start = pages[index];
        let mut end = start;
        while index + 1 < pages.len() && pages[index + 1] == end + 1 {
            index += 1;
            end += 1;
        }
        match end - start {
            0 => parts.push((start + 1).to_string()),
            1 => parts.extend([(start + 1).to_string(), (end + 1).to_string()]),
            _ => parts.push(format!("{}-{}", start + 1, end + 1)),
        }
        index += 1;
    }
    parts.join(",")
}

fn row_text(page: usize, ticked: bool) -> Vec<u16> {
    format!("{} {}쪽", if ticked { "☑" } else { "☐" }, page + 1).encode_utf16().chain([0]).collect()
}

fn fill(window: HWND, state: &State) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (page, ticked) in state.ticked.borrow().iter().enumerate() {
        let text = row_text(page, *ticked);
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) };
    }
}

fn toggle(window: HWND, state: &State) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    let Ok(row) = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0) else { return };
    let ticked = {
        let mut rows = state.ticked.borrow_mut();
        let Some(slot) = rows.get_mut(row) else { return };
        *slot = !*slot;
        *slot
    };
    let text = row_text(row, ticked);
    unsafe {
        SendMessageW(list, LB_DELETESTRING, Some(WPARAM(row)), None);
        SendMessageW(list, LB_INSERTSTRING, Some(WPARAM(row)), Some(LPARAM(text.as_ptr() as isize)));
        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None);
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            fill(window, state);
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
        (SET, 0) => {
            let pages = state.ticked.borrow().iter().enumerate().filter(|(_, ticked)| **ticked).map(|(page, _)| page as u32).collect();
            *state.result.borrow_mut() = Some(pages);
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (id @ (ALL | ODD | EVEN | NONE), 0) => {
            for (page, ticked) in state.ticked.borrow_mut().iter_mut().enumerate() {
                // Pages count from one: 홀수 쪽 are the even zero-based places.
                *ticked = match id {
                    ALL => true,
                    ODD => page % 2 == 0,
                    EVEN => page % 2 == 1,
                    _ => false,
                };
            }
            fill(window, state);
        }
        // LBN_SELCHANGE: a click on a page ticks it or takes the tick away.
        (LIST, 1) => toggle(window, state),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn ticked_pages_become_ranges() {
        assert_eq!(super::range_text(&[0, 2, 4, 5, 6, 9]), "1,3,5-7,10");
        assert_eq!(super::range_text(&[3, 4]), "4,5");
        assert_eq!(super::range_text(&[]), "");
    }
}
