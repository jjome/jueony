//! 환경 설정 › 글꼴 › 글꼴 목록 설정: which installed fonts the format bar's 글꼴 list shows. A
//! document's own fonts are always listed.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SHOWN: u16 = 2960;
const HIDDEN: u16 = 2961;
const HIDE: u16 = 2962;
const SHOW: u16 = 2963;
const SHOW_ALL: u16 = 2964;
/// LBN_DBLCLK: a double click moves the font across.
const DOUBLE_CLICK: u16 = 2;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 560, height: 420, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 9] = [
    c(SET, Kind::DefaultButton, [466, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [466, 45, 80, 28], "취소"),
    c(0, Kind::Section, [16, 14, 200, 16], "목록에 보일 글꼴"),
    c(SHOWN, Kind::List, [16, 38, 190, 330], ""),
    c(HIDE, Kind::Button, [214, 150, 36, 28], "→"),
    c(SHOW, Kind::Button, [214, 190, 36, 28], "←"),
    c(0, Kind::Section, [258, 14, 200, 16], "숨길 글꼴"),
    c(HIDDEN, Kind::List, [258, 38, 190, 330], ""),
    c(SHOW_ALL, Kind::Button, [16, 378, 120, 28], "모두 보이기"),
];

/// The installed fonts split into those listed and those hidden, each sorted.
pub(crate) fn split_fonts(installed: &[String], hidden: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut gone, mut kept): (Vec<String>, Vec<String>) = installed.iter().cloned().partition(|name| hidden.contains(name));
    kept.sort();
    gone.sort();
    (kept, gone)
}

struct State {
    lists: RefCell<(Vec<String>, Vec<String>)>,
    result: RefCell<Option<Vec<String>>>,
}

/// Shows 글꼴 목록 설정 with `hidden` hidden; returns the fonts to hide on 설정.
pub(crate) fn show(owner: HWND, hidden: &[String]) -> Option<Vec<String>> {
    let installed = crate::font_check::installed_families();
    // A hidden font no longer installed stays hidden, so it does not come back if reinstalled.
    let gone: Vec<String> = hidden.iter().filter(|name| !installed.contains(name)).cloned().collect();
    let state = State { lists: RefCell::new(split_fonts(&installed, hidden)), result: RefCell::new(None) };
    let template = hd::template("글꼴 목록 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner().map(|mut chosen| {
        chosen.extend(gone);
        chosen
    })
}

fn fill(window: HWND, state: &State) {
    let lists = state.lists.borrow();
    for (id, names) in [(SHOWN, &lists.0), (HIDDEN, &lists.1)] {
        let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { continue };
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for name in names {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
    }
}

/// Moves the font chosen in `from` to the other list; true when one moved.
fn move_across(window: HWND, state: &State, from: u16) -> bool {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(from)) }) else { return false };
    let Ok(index) = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0) else { return false };
    {
        let mut guard = state.lists.borrow_mut();
        let (shown, hidden) = &mut *guard;
        let (source, target) = if from == SHOWN { (shown, hidden) } else { (hidden, shown) };
        if index >= source.len() {
            return false;
        }
        let name = source.remove(index);
        target.push(name);
        target.sort();
    }
    fill(window, state);
    // The next font in the same list stays chosen, so several can be moved in a row.
    let remaining = if from == SHOWN { state.lists.borrow().0.len() } else { state.lists.borrow().1.len() };
    if remaining > 0 {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index.min(remaining - 1))), None) };
    }
    true
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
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
            *state.result.borrow_mut() = Some(state.lists.borrow().1.clone());
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (HIDE, 0) | (SHOWN, DOUBLE_CLICK) => {
            move_across(window, state, SHOWN);
        }
        (SHOW, 0) | (HIDDEN, DOUBLE_CLICK) => {
            move_across(window, state, HIDDEN);
        }
        (SHOW_ALL, 0) => {
            {
                let mut lists = state.lists.borrow_mut();
                let hidden = std::mem::take(&mut lists.1);
                lists.0.extend(hidden);
                lists.0.sort();
            }
            fill(window, state);
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn fonts_split_into_listed_and_hidden_sorted() {
        let installed: Vec<String> = ["Batang", "Arial", "맑은 고딕", "Courier New"].map(str::to_owned).to_vec();
        let hidden: Vec<String> = ["Courier New", "Arial", "Gone Font"].map(str::to_owned).to_vec();
        let (kept, gone) = super::split_fonts(&installed, &hidden);
        assert_eq!(kept, ["Batang", "맑은 고딕"]);
        assert_eq!(gone, ["Arial", "Courier New"]);
    }
}
