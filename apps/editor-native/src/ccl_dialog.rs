//! Hangul 2024's CCL 넣기 dialog: whether commercial use and changes are allowed, and how the
//! mark is shown: Jueony's own plain mark (`licence_mark`), the licence's short name, or both.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const COMMERCIAL: u16 = 3900;
const CHANGES: u16 = 3910;
const SHOW: u16 = 3920;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's CCL 넣기 (532 x 369 with its title bar).
static LAYOUT: Layout = Layout { width: 530, height: 338, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 15] = [
    c(INSERT, Kind::DefaultButton, [439, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [439, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 382, 16], "문서 저작물 영리 목적 허용 설정"),
    c(COMMERCIAL, Kind::Radio, [42, 45, 80, 20], "허용(&Y)"),
    c(COMMERCIAL + 1, Kind::Radio, [42, 69, 130, 20], "허용하지 않음(&N)"),
    c(0, Kind::Section, [32, 97, 382, 16], "저작물 변경 또는 2차 저작 허용 설정"),
    c(CHANGES, Kind::Radio, [42, 118, 80, 20], "허용(&B)"),
    c(CHANGES + 1, Kind::Radio, [42, 142, 372, 20], "원저작자가 제시한 동일한 이용 허락 조건을 적용하는 경우에만 허용(&A)"),
    c(CHANGES + 2, Kind::Radio, [42, 166, 130, 20], "허용하지 않음(&E)"),
    c(0, Kind::Section, [32, 194, 382, 16], "CCL 표시 방법"),
    c(SHOW, Kind::Radio, [42, 215, 170, 20], "그림과 글자 함께 표시(&G)"),
    c(SHOW + 1, Kind::Radio, [42, 239, 120, 20], "그림만 표시(&P)"),
    c(SHOW + 2, Kind::Radio, [42, 263, 120, 20], "글자만 표시(&T)"),
    off(0, Kind::Label, [42, 290, 78, 20], "그림 표시 형태"),
    off(3930, Kind::Combo, [120, 288, 281, 23], ""),
];

/// The licence's short name: attribution always, then the two conditions chosen.
pub(crate) fn licence(commercial: bool, changes: u8) -> String {
    let mut name = "CC BY".to_owned();
    if !commercial {
        name.push_str("-NC");
    }
    match changes {
        1 => name.push_str("-SA"),
        2 => name.push_str("-ND"),
        _ => {}
    }
    name
}

/// Shows CCL 넣기; returns the licence to put in.
pub(crate) fn choose(owner: HWND) -> Option<crate::licence_mark::LicenceChoice> {
    let state: Cell<Option<(bool, u8, u8)>> = Cell::new(None);
    let template = hd::template("CCL 넣기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const Cell<Option<(bool, u8, u8)>>) as isize),
        )
    };
    state.get().map(|(commercial, changes, show)| crate::licence_mark::LicenceChoice {
        text: licence(commercial, changes),
        show,
        label: licence(commercial, changes),
        terms: crate::licence_mark::ccl_terms(commercial, changes),
    })
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(COMMERCIAL), i32::from(COMMERCIAL + 1), i32::from(COMMERCIAL)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(CHANGES), i32::from(CHANGES + 2), i32::from(CHANGES)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(SHOW), i32::from(SHOW + 2), i32::from(SHOW)) };
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Cell<Option<(bool, u8, u8)>>).as_ref() }) else { return 0 };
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
    let checked = |id: u16| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (id @ COMMERCIAL..=3901, 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(COMMERCIAL), i32::from(COMMERCIAL + 1), i32::from(id)) };
        }
        (id @ CHANGES..=3912, 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(CHANGES), i32::from(CHANGES + 2), i32::from(id)) };
        }
        (id @ SHOW..=3922, 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(SHOW), i32::from(SHOW + 2), i32::from(id)) };
        }
        (INSERT, 0) => {
            let show = if checked(SHOW) { 0 } else if checked(SHOW + 1) { 1 } else { 2 };
            let changes = if checked(CHANGES + 1) { 1 } else if checked(CHANGES + 2) { 2 } else { 0 };
            state.set(Some((checked(COMMERCIAL), changes, show)));
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_short_name_follows_the_two_choices() {
        assert_eq!(super::licence(true, 0), "CC BY");
        assert_eq!(super::licence(false, 1), "CC BY-NC-SA");
        assert_eq!(super::licence(true, 2), "CC BY-ND");
    }
}
