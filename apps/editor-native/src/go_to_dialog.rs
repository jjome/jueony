//! Hangul 2024's 찾아가기 (Alt+G), laid out as Hangul measures it (470 x 396 with its title bar).
//! 쪽, 구역 and 책갈피 move the caret; 줄, 스타일 and 조판 부호 need lookups Jueony does not
//! have yet, so they stay greyed.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const GO: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const MODE: u16 = 3040;
const VALUE: u16 = 3047;
const LIST: u16 = 3048;

static LAYOUT: Layout = Layout { width: 468, height: 365, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 10] = [
    c(GO, Kind::DefaultButton, [376, 11, 80, 28], "가기(&D)"),
    c(CANCEL, Kind::Button, [376, 45, 80, 28], "취소"),
    c(MODE, Kind::Radio, [29, 24, 70, 18], "쪽(&P)"),
    c(MODE + 1, Kind::Radio, [29, 48, 70, 18], "구역(&A)"),
    off(MODE + 2, Kind::Radio, [29, 72, 70, 18], "줄(&L)"),
    off(MODE + 3, Kind::Radio, [29, 96, 70, 18], "스타일(&S)"),
    off(MODE + 4, Kind::Radio, [29, 120, 77, 18], "조판 부호(&R)"),
    c(MODE + 5, Kind::Radio, [29, 144, 70, 18], "책갈피(&B)"),
    field(VALUE, [109, 24, 241, 22], ""),
    c(LIST, Kind::List, [106, 51, 247, 294], ""),
];

/// Where 찾아가기 should take the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A page, counted from 0.
    Page(u32),
    /// A section, counted from 0.
    Section(usize),
    Bookmark(String),
}

/// What the document has to go to.
pub(crate) struct Places {
    pub(crate) pages: u32,
    pub(crate) current_page: u32,
    pub(crate) sections: usize,
    pub(crate) bookmarks: Vec<String>,
}

thread_local! {
    static PLACES: RefCell<Option<Places>> = const { RefCell::new(None) };
    static CHOSEN: RefCell<Option<Target>> = const { RefCell::new(None) };
}

/// Rows the list shows for a mode: page and section numbers, or bookmark names.
fn rows(places: &Places, mode: u16) -> Vec<String> {
    match mode {
        0 => (1..=places.pages).map(|page| page.to_string()).collect(),
        1 => (1..=places.sections).map(|section| section.to_string()).collect(),
        _ => places.bookmarks.clone(),
    }
}

/// Reads the box for a mode. Numbers count from 1 and must be in range.
pub(crate) fn target(places: &Places, mode: u16, text: &str) -> Option<Target> {
    let text = text.trim();
    match mode {
        0 => text.parse::<u32>().ok().filter(|page| (1..=places.pages).contains(page)).map(|page| Target::Page(page - 1)),
        1 => text.parse::<usize>().ok().filter(|section| (1..=places.sections).contains(section)).map(|section| Target::Section(section - 1)),
        _ => places.bookmarks.iter().find(|name| name.as_str() == text).cloned().map(Target::Bookmark),
    }
}

/// Shows 찾아가기; returns where to go, or None when cancelled or nothing valid was given.
pub(crate) fn choose(owner: HWND, places: Places) -> Option<Target> {
    PLACES.set(Some(places));
    CHOSEN.set(None);
    let template = hd::template("찾아가기", &LAYOUT);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(1),
            )
        };
    }
    PLACES.set(None);
    CHOSEN.take()
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn mode(window: HWND) -> u16 {
    [0, 1, 5].into_iter().find(|mode| unsafe { IsDlgButtonChecked(window, i32::from(MODE + mode)) } == BST_CHECKED.0).unwrap_or(0)
}

/// Fills the list for the chosen mode and puts its first value (or the current page) in the box.
fn show_mode(window: HWND, mode: u16) {
    const LB_RESETCONTENT: u32 = 0x0184;
    const LB_ADDSTRING: u32 = 0x0180;
    const LB_SETCURSEL: u32 = 0x0186;
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    let (entries, selected) = PLACES.with_borrow(|places| {
        places.as_ref().map_or((Vec::new(), 0), |places| (rows(places, mode), if mode == 0 { places.current_page as usize } else { 0 }))
    });
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for entry in &entries {
        let wide: Vec<u16> = entry.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if !entries.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(selected.min(entries.len() - 1))), None) };
    }
    set_text(window, VALUE, entries.get(selected.min(entries.len().saturating_sub(1))).map_or("", String::as_str));
}

fn list_text(window: HWND) -> Option<String> {
    const LB_GETCURSEL: u32 = 0x0188;
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    let index = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()?;
    PLACES.with_borrow(|places| places.as_ref().and_then(|places| rows(places, mode(window)).get(index).cloned()))
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(MODE), i32::from(MODE + 5), i32::from(MODE)) };
        let no_bookmarks = PLACES.with_borrow(|places| places.as_ref().is_none_or(|places| places.bookmarks.is_empty()));
        if no_bookmarks {
            if let Ok(radio) = unsafe { GetDlgItem(Some(window), i32::from(MODE + 5)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(radio, false) };
            }
        }
        show_mode(window, 0);
        return 1;
    }
    if unsafe { GetWindowLongPtrW(window, STATE) } == 0 {
        return 0;
    }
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
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    const LBN_SELCHANGE: u16 = 1;
    const LBN_DBLCLK: u16 = 2;
    match id {
        LIST if code == LBN_SELCHANGE || code == LBN_DBLCLK => {
            if let Some(text) = list_text(window) {
                set_text(window, VALUE, &text);
            }
            if code == LBN_DBLCLK {
                go(window);
            }
            1
        }
        id if code == 0 && [MODE, MODE + 1, MODE + 5].contains(&id) => {
            show_mode(window, id - MODE);
            1
        }
        GO if code == 0 => {
            go(window);
            1
        }
        CANCEL if code == 0 => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        _ => 0,
    }
}

/// 가기: closes with the place the box names; a value that names nothing keeps the dialog open.
fn go(window: HWND) {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(VALUE)) }) else { return };
    let mut buffer = [0_u16; 256];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    let text = String::from_utf16_lossy(&buffer[..length]);
    let chosen = PLACES.with_borrow(|places| places.as_ref().and_then(|places| target(places, mode(window), &text)));
    if let Some(chosen) = chosen {
        CHOSEN.set(Some(chosen));
        let _ = unsafe { EndDialog(window, GO as isize) };
    } else {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(control)) };
        unsafe { SendMessageW(control, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1))) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places { pages: 3, current_page: 1, sections: 2, bookmarks: vec!["결재".to_owned(), "부록".to_owned()] }
    }

    #[test]
    fn the_box_names_pages_sections_and_bookmarks_counted_from_one() {
        let places = places();
        assert_eq!(target(&places, 0, " 3 "), Some(Target::Page(2)));
        assert_eq!(target(&places, 0, "4"), None);
        assert_eq!(target(&places, 0, "0"), None);
        assert_eq!(target(&places, 1, "2"), Some(Target::Section(1)));
        assert_eq!(target(&places, 1, "3"), None);
        assert_eq!(target(&places, 5, "부록"), Some(Target::Bookmark("부록".to_owned())));
        assert_eq!(target(&places, 5, "없음"), None);
        assert_eq!(rows(&places, 0), ["1", "2", "3"]);
        assert_eq!(rows(&places, 1), ["1", "2"]);
        assert_eq!(rows(&places, 5), ["결재", "부록"]);
    }

    #[test]
    fn the_layout_follows_hangul_and_greys_what_jueony_cannot_find() {
        let greyed: Vec<&str> = CONTROLS.iter().filter(|control| !control.enabled).map(|control| control.text).collect();
        assert_eq!(greyed, ["줄(&L)", "스타일(&S)", "조판 부호(&R)"]);
        assert!(CONTROLS.iter().any(|control| control.id == GO && control.text == "가기(&D)"));
    }
}
