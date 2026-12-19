//! Hangul 2024's 모양 복사 (Alt+C without a block): which shape of the caret position to copy.
//! With the caret in a table cell the cell's own shapes can be copied too.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use jueony_editor_native::clip_model::ShapeCopyParts;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const COPY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const PART: u16 = 3060;

static LAYOUT: Layout = Layout { width: 340, height: 282, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 12] = [
    c(COPY, Kind::DefaultButton, [249, 11, 80, 28], "복사(&D)"),
    c(CANCEL, Kind::Button, [249, 45, 80, 28], "취소"),
    c(0, Kind::Section, [20, 20, 215, 16], "본문 모양 복사"),
    c(PART, Kind::Radio, [30, 44, 200, 20], "글자 모양(&C)"),
    c(PART + 1, Kind::Radio, [30, 68, 200, 20], "문단 모양(&P)"),
    c(PART + 2, Kind::Radio, [30, 92, 214, 20], "글자 모양과 문단 모양 둘 다 복사(&B)"),
    c(PART + 3, Kind::Radio, [30, 116, 200, 20], "글자 스타일(&S)"),
    c(PART + 4, Kind::Radio, [30, 140, 200, 20], "문단 스타일(&T)"),
    c(0, Kind::Section, [20, 174, 215, 16], "셀 모양 복사"),
    c(PART + 5, Kind::Check, [30, 198, 200, 20], "셀 속성(&A)"),
    c(PART + 6, Kind::Check, [30, 222, 200, 20], "셀 테두리(&O)"),
    c(PART + 7, Kind::Check, [30, 246, 200, 20], "셀 배경(&G)"),
];

/// 글자 모양과 문단 모양 둘 다, the first choice.
const BOTH: ShapeCopyParts = ShapeCopyParts {
    characters: true, paragraphs: true, character_style: false, paragraph_style: false, cell_properties: false, cell_borders: false,
    cell_fill: false,
};

thread_local! {
    /// Hangul keeps the last choice until it quits; so does Jueony.
    static LAST: Cell<ShapeCopyParts> = const { Cell::new(BOTH) };
    static CHOSEN: Cell<Option<ShapeCopyParts>> = const { Cell::new(None) };
}

/// Shows 모양 복사; returns the parts to copy, or None when cancelled.
pub(crate) fn choose(owner: HWND, cell: bool) -> Option<ShapeCopyParts> {
    CHOSEN.set(None);
    let template = hd::template("모양 복사", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(if cell { 2 } else { 1 }),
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
        let last = LAST.get();
        let radio = match last {
            last if last.character_style => 3,
            last if last.paragraph_style => 4,
            last if last.characters && last.paragraphs => 2,
            last if last.paragraphs => 1,
            _ => 0,
        };
        let _ = unsafe { CheckRadioButton(window, i32::from(PART), i32::from(PART + 4), i32::from(PART + radio)) };
        for (index, on) in [(5, last.cell_properties), (6, last.cell_borders), (7, last.cell_fill)] {
            if parameter.0 != 2 {
                if let Ok(check) = unsafe { GetDlgItem(Some(window), i32::from(PART + index)) } {
                    let _ = unsafe { EnableWindow(check, false) };
                }
            } else if on {
                let _ = unsafe { CheckDlgButton(window, i32::from(PART + index), BST_CHECKED) };
            }
        }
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
            let cell = unsafe { GetWindowLongPtrW(window, STATE) } == 2;
            CHOSEN.set(Some(ShapeCopyParts {
                characters: checked(0) || checked(2), paragraphs: checked(1) || checked(2),
                character_style: checked(3), paragraph_style: checked(4),
                cell_properties: cell && checked(5), cell_borders: cell && checked(6), cell_fill: cell && checked(7),
            }));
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
    fn every_shape_of_hanguls_window_can_be_chosen() {
        assert!(CONTROLS.iter().all(|control| control.enabled));
        assert_eq!(LAST.get(), BOTH);
    }
}
