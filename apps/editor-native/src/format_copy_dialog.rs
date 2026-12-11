//! Hangul 2024's 모양 복사 (Alt+C without a block): which shape of the caret position to copy.
//! Jueony copies the body's 글자 모양 and 문단 모양; 스타일 and 셀 모양 stay greyed.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, off};

const COPY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const PART: u16 = 3060;

/// What 모양 복사 takes from the caret position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parts {
    Characters,
    Paragraphs,
    Both,
}

impl Parts {
    pub(crate) const fn flags(self) -> (bool, bool) {
        match self {
            Self::Characters => (true, false),
            Self::Paragraphs => (false, true),
            Self::Both => (true, true),
        }
    }

    const fn index(self) -> u16 {
        match self {
            Self::Characters => 0,
            Self::Paragraphs => 1,
            Self::Both => 2,
        }
    }
}

static LAYOUT: Layout = Layout { width: 340, height: 282, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 12] = [
    c(COPY, Kind::DefaultButton, [249, 11, 80, 28], "복사(&D)"),
    c(CANCEL, Kind::Button, [249, 45, 80, 28], "취소"),
    c(0, Kind::Section, [20, 20, 215, 16], "본문 모양 복사"),
    c(PART, Kind::Radio, [30, 44, 200, 20], "글자 모양(&C)"),
    c(PART + 1, Kind::Radio, [30, 68, 200, 20], "문단 모양(&P)"),
    c(PART + 2, Kind::Radio, [30, 92, 214, 20], "글자 모양과 문단 모양 둘 다 복사(&B)"),
    off(PART + 3, Kind::Radio, [30, 116, 200, 20], "글자 스타일(&S)"),
    off(PART + 4, Kind::Radio, [30, 140, 200, 20], "문단 스타일(&T)"),
    c(0, Kind::Section, [20, 174, 215, 16], "셀 모양 복사"),
    off(PART + 5, Kind::Check, [30, 198, 200, 20], "셀 속성(&A)"),
    off(PART + 6, Kind::Check, [30, 222, 200, 20], "셀 테두리(&O)"),
    off(PART + 7, Kind::Check, [30, 246, 200, 20], "셀 배경(&G)"),
];

thread_local! {
    /// Hangul keeps the last choice until it quits; so does Jueony.
    static LAST: Cell<Parts> = const { Cell::new(Parts::Both) };
    static CHOSEN: Cell<Option<Parts>> = const { Cell::new(None) };
}

/// Shows 모양 복사; returns the parts to copy, or None when cancelled.
pub(crate) fn choose(owner: HWND) -> Option<Parts> {
    CHOSEN.set(None);
    let template = hd::template("모양 복사", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(1),
        )
    };
    let chosen = CHOSEN.take();
    if let Some(parts) = chosen {
        LAST.set(parts);
    }
    chosen
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(PART), i32::from(PART + 4), i32::from(PART + LAST.get().index())) };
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
    if message == WM_COMMAND && (word.0 >> 16) as u16 == 0 && matches!(word.0 as u16, COPY | CANCEL) {
        if word.0 as u16 == COPY {
            let checked = |index: u16| unsafe { IsDlgButtonChecked(window, i32::from(PART + index)) } == BST_CHECKED.0;
            CHOSEN.set([Parts::Characters, Parts::Paragraphs, Parts::Both].into_iter().find(|parts| checked(parts.index())));
        }
        let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_names_the_shapes_it_copies() {
        assert_eq!(Parts::Characters.flags(), (true, false));
        assert_eq!(Parts::Paragraphs.flags(), (false, true));
        assert_eq!(Parts::Both.flags(), (true, true));
        assert_eq!(LAST.get(), Parts::Both);
        let greyed: Vec<&str> = CONTROLS.iter().filter(|control| !control.enabled).map(|control| control.text).collect();
        assert_eq!(greyed, ["글자 스타일(&S)", "문단 스타일(&T)", "셀 속성(&A)", "셀 테두리(&O)", "셀 배경(&G)"]);
    }
}
