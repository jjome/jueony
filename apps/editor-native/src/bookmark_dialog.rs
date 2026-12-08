//! Hangul 2024's 책갈피 dialog: a name for a new bookmark at the caret, the document's
//! bookmarks by name or by position, and 이동 to the chosen one.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::CheckRadioButton;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const GO: u16 = 2800;
const NAME: u16 = 2801;
const BY_NAME: u16 = 2802;
const BY_PLACE: u16 = 2803;
const LIST: u16 = 2804;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 책갈피 (467 x 456 with its title bar).
static LAYOUT: Layout = Layout { width: 465, height: 425, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 348, 404])] };

static CONTROLS: [Control; 11] = [
    c(INSERT, Kind::DefaultButton, [374, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [374, 45, 80, 28], "취소"),
    c(GO, Kind::Button, [374, 93, 80, 28], "이동(&M)"),
    c(0, Kind::Section, [32, 24, 317, 16], "책갈피 이름"),
    field(NAME, [47, 49, 284, 18], ""),
    c(0, Kind::Section, [32, 79, 317, 16], "책갈피 목록"),
    c(BY_NAME, Kind::Radio, [42, 100, 60, 20], "이름(&A)"),
    c(BY_PLACE, Kind::Radio, [106, 100, 60, 20], "위치(&P)"),
    c(LIST, Kind::List, [39, 122, 300, 250], ""),
    off(0, Kind::Button, [42, 375, 24, 24], "가"),
    off(0, Kind::Button, [72, 375, 24, 24], "×"),
];

/// What the dialog was closed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// 넣기: a new bookmark of this name at the caret.
    Insert(String),
    /// 이동: go to the bookmark of this name.
    Go(String),
}

struct State {
    /// Bookmarks in document order: name and where it is.
    marks: Vec<(String, String)>,
    /// `marks` indexes in the order the list shows them.
    shown: RefCell<Vec<usize>>,
    can_insert: bool,
    result: RefCell<Option<Action>>,
    by_place: Cell<bool>,
}

/// Shows 책갈피 over `marks` (name, place) in document order. `can_insert` is whether the
/// caret can take a new bookmark.
pub(crate) fn choose(owner: HWND, marks: Vec<(String, String)>, can_insert: bool) -> Option<Action> {
    let state = State { marks, shown: RefCell::new(Vec::new()), can_insert, result: RefCell::new(None), by_place: Cell::new(false) };
    let template = hd::template("책갈피", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

/// The order the list shows `marks` in: by name, or as they stand in the document.
pub(crate) fn order(marks: &[(String, String)], by_place: bool) -> Vec<usize> {
    let mut shown: Vec<usize> = (0..marks.len()).collect();
    if !by_place {
        shown.sort_by(|left, right| marks[*left].0.cmp(&marks[*right].0));
    }
    shown
}

fn name(window: HWND) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(NAME)) }) else { return String::new() };
    let mut buffer = [0_u16; 128];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read]).trim().to_owned()
}

fn selected(window: HWND, state: &State) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    let row = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()?;
    state.shown.borrow().get(row).copied()
}

fn fill(window: HWND, state: &State) {
    let shown = order(&state.marks, state.by_place.get());
    if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for index in &shown {
            let (name, place) = &state.marks[*index];
            let wide: Vec<u16> = format!("{name}    ({place})").encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
    }
    *state.shown.borrow_mut() = shown;
}

/// 넣기 needs a new name and a caret that takes one; 이동 needs a bookmark of the typed name.
fn enable(window: HWND, state: &State) {
    let typed = name(window);
    let known = state.marks.iter().any(|(name, _)| *name == typed);
    for (id, on) in [(INSERT, state.can_insert && !typed.is_empty() && !known), (GO, known)] {
        if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { EnableWindow(button, on) };
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(BY_NAME), i32::from(BY_PLACE), i32::from(BY_NAME)) };
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            fill(window, state);
            enable(window, state);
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
        (id @ (BY_NAME | BY_PLACE), 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(BY_NAME), i32::from(BY_PLACE), i32::from(id)) };
            state.by_place.set(id == BY_PLACE);
            fill(window, state);
        }
        (NAME, EN_CHANGE) => enable(window, state),
        // LBN_SELCHANGE: the chosen bookmark's name goes to the name field.
        (LIST, 1) => {
            if let Some(index) = selected(window, state) {
                if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(NAME)) } {
                    let wide: Vec<u16> = state.marks[index].0.encode_utf16().chain([0]).collect();
                    let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
                }
                enable(window, state);
            }
        }
        (INSERT, 0) => {
            let typed = name(window);
            if state.can_insert && !typed.is_empty() && !state.marks.iter().any(|(name, _)| *name == typed) {
                *state.result.borrow_mut() = Some(Action::Insert(typed));
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        // 이동, or a double click in the list.
        (GO, 0) | (LIST, 2) => {
            let typed = name(window);
            let target = selected(window, state).map(|index| state.marks[index].0.clone())
                .filter(|_| (word.0 >> 16) as u16 == 2)
                .or_else(|| state.marks.iter().any(|(name, _)| *name == typed).then_some(typed));
            if let Some(target) = target {
                *state.result.borrow_mut() = Some(Action::Go(target));
                let _ = unsafe { EndDialog(window, GO as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_list_is_by_name_or_as_in_the_document() {
        let marks = [("나", "1"), ("가", "2"), ("다", "3")].map(|(name, place)| (name.to_owned(), place.to_owned()));
        assert_eq!(super::order(&marks, false), [1, 0, 2]);
        assert_eq!(super::order(&marks, true), [0, 1, 2]);
    }
}
