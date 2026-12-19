//! 개체 모양 복사: which parts of the chosen object's look to take along.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetParent, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// One check per part, as the bits `copy_object_look` takes.
const FIRST: u16 = 4001;

static CONTROLS: [Control; 11] = [
    c(OK, Kind::DefaultButton, [236, 14, 80, 28], "복사(&D)"),
    c(CANCEL, Kind::Button, [236, 48, 80, 28], "취소"),
    c(4000, Kind::Section, [16, 14, 204, 16], "복사할 모양"),
    c(FIRST, Kind::Check, [28, 40, 180, 18], "크기(&Z)"),
    c(FIRST + 1, Kind::Check, [28, 64, 190, 18], "배치와 바깥 여백(&W)"),
    c(FIRST + 2, Kind::Check, [28, 88, 180, 18], "선(&L)"),
    c(FIRST + 3, Kind::Check, [28, 112, 180, 18], "채우기(&F)"),
    c(FIRST + 4, Kind::Check, [28, 136, 180, 18], "그림자(&S)"),
    c(FIRST + 5, Kind::Check, [28, 160, 180, 18], "글상자 속성(&T)"),
    c(FIRST + 6, Kind::Check, [28, 184, 180, 18], "회전과 대칭(&R)"),
    c(FIRST + 7, Kind::Check, [28, 208, 180, 18], "그림 효과(&P)"),
];

static LAYOUT: Layout = Layout { width: 332, height: 242, controls: &CONTROLS, decor: &[] };

thread_local! {
    /// The parts taken last time: line, fill, shadow, text box and picture effects at first.
    static PARTS: Cell<u8> = const { Cell::new(0b1011_1100) };
}

/// The chosen parts as bits; `None` when cancelled or nothing is checked.
pub(crate) fn choose_parts(owner: HWND) -> Option<u8> {
    let chosen = Cell::new(None);
    let template = hd::template("개체 모양 복사", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&chosen as *const Cell<Option<u8>>) as isize),
        )
    };
    let parts = chosen.get().filter(|parts| *parts != 0)?;
    PARTS.set(parts);
    Some(parts)
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        for part in 0..8_u16 {
            let state = if (PARTS.get() >> part) & 1 != 0 { BST_CHECKED } else { BST_UNCHECKED };
            let _ = unsafe { CheckDlgButton(window, i32::from(FIRST + part), state) };
        }
        return 0;
    }
    let Some(chosen) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Cell<Option<u8>>).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
            }
            (OK, 0) => {
                let parts = (0..8_u16).filter(|part| (unsafe { IsDlgButtonChecked(window, i32::from(FIRST + part)) }) == BST_CHECKED.0)
                    .fold(0_u8, |parts, part| parts | 1 << part);
                chosen.set(Some(parts));
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}
