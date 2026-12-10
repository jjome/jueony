//! 환경 설정 › 글꼴 › 글꼴 목록 설정: as Hangul's help puts it, gather often used fonts into a
//! list of your own and name it. 탭별 목록 shows it as a tab of the format bar's 글꼴 list.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const ALL: u16 = 2960;
const MINE: u16 = 2961;
const ADD: u16 = 2962;
const REMOVE: u16 = 2963;
const CLEAR: u16 = 2964;
const NAME: u16 = 2965;
/// LBN_DBLCLK: a double click moves the font across.
const DOUBLE_CLICK: u16 = 2;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 560, height: 440, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 11] = [
    c(SET, Kind::DefaultButton, [466, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [466, 45, 80, 28], "취소"),
    c(0, Kind::Section, [16, 14, 200, 16], "모든 글꼴"),
    c(ALL, Kind::List, [16, 38, 190, 350], ""),
    c(ADD, Kind::Button, [214, 160, 36, 28], "→"),
    c(REMOVE, Kind::Button, [214, 200, 36, 28], "←"),
    c(0, Kind::Label, [258, 16, 70, 20], "목록 이름"),
    field(NAME, [330, 16, 118, 20], ""),
    c(0, Kind::Section, [258, 44, 190, 16], "목록에 넣은 글꼴"),
    c(MINE, Kind::List, [258, 66, 190, 322], ""),
    c(CLEAR, Kind::Button, [258, 398, 100, 28], "모두 빼기"),
];

/// The fonts the left list offers: every installed one not yet in `mine`, sorted.
pub(crate) fn offered(installed: &[String], mine: &[String]) -> Vec<String> {
    let mut left: Vec<String> = installed.iter().filter(|name| !mine.contains(name)).cloned().collect();
    left.sort();
    left
}

struct State {
    installed: Vec<String>,
    name: String,
    mine: RefCell<Vec<String>>,
    result: RefCell<Option<(String, Vec<String>)>>,
}

/// Shows 글꼴 목록 설정 with the list `name` holding `mine`; returns the list's name and fonts on 설정.
pub(crate) fn show(owner: HWND, name: &str, mine: &[String]) -> Option<(String, Vec<String>)> {
    let state = State {
        installed: crate::font_check::installed_families(),
        name: name.to_owned(),
        mine: RefCell::new(mine.to_vec()),
        result: RefCell::new(None),
    };
    let template = hd::template("글꼴 목록 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn fill(window: HWND, state: &State) {
    let mine = state.mine.borrow();
    for (id, names) in [(ALL, offered(&state.installed, &mine)), (MINE, mine.clone())] {
        let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { continue };
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for name in &names {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
    }
}

fn chosen(window: HWND, id: u16) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn reselect(window: HWND, id: u16, index: usize, count: usize) {
    if let (Ok(list), true) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }, count > 0) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index.min(count - 1))), None) };
    }
}

/// → puts the chosen font at the end of the list; ← takes the chosen one out.
fn move_font(window: HWND, state: &State, adding: bool) {
    if adding {
        let left = offered(&state.installed, &state.mine.borrow());
        let Some(index) = chosen(window, ALL).filter(|index| *index < left.len()) else { return };
        state.mine.borrow_mut().push(left[index].clone());
        fill(window, state);
        reselect(window, ALL, index, left.len() - 1);
    } else {
        let Some(index) = chosen(window, MINE).filter(|index| *index < state.mine.borrow().len()) else { return };
        state.mine.borrow_mut().remove(index);
        fill(window, state);
        let count = state.mine.borrow().len();
        reselect(window, MINE, index, count);
    }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(NAME)) } {
                let wide: Vec<u16> = state.name.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
            }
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
            *state.result.borrow_mut() = Some((text(window, NAME).trim().to_owned(), state.mine.borrow().clone()));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (ADD, 0) | (ALL, DOUBLE_CLICK) => move_font(window, state, true),
        (REMOVE, 0) | (MINE, DOUBLE_CLICK) => move_font(window, state, false),
        (CLEAR, 0) => {
            state.mine.borrow_mut().clear();
            fill(window, state);
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_left_list_offers_what_the_user_list_lacks() {
        let installed: Vec<String> = ["Batang", "Arial", "맑은 고딕"].map(str::to_owned).to_vec();
        let mine: Vec<String> = ["맑은 고딕"].map(str::to_owned).to_vec();
        assert_eq!(super::offered(&installed, &mine), ["Arial", "Batang"]);
        assert_eq!(super::offered(&installed, &[]), ["Arial", "Batang", "맑은 고딕"]);
    }
}
