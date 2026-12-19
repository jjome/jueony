//! A modal dialog in Hangul's look from a layout and two functions: what to show first and what a
//! control does. 취소 and the close button always close it.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, LB_ADDSTRING, LB_GETCOUNT, LB_GETCURSEL, LB_GETSEL, LB_RESETCONTENT, LB_SETCURSEL, LB_SETSEL, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Layout};

const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const CANCEL: u16 = IDCANCEL.0 as u16;

/// What a control's notification does to the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum After {
    Stay,
    Close,
}

pub(crate) trait QuickDialog {
    /// Fills the controls.
    fn open(&self, window: HWND);
    /// A control said something: its ID and notification code (0 for a pressed button).
    fn command(&self, window: HWND, id: u16, code: u16) -> After;
}

/// Shows `dialog`; true when it closed by [`After::Close`] rather than 취소.
pub(crate) fn run(owner: HWND, title: &str, layout: &'static Layout, dialog: &dyn QuickDialog) -> bool {
    let state = Shown { layout, dialog };
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return false };
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const Shown<'_>) as isize),
        )
    };
    result == 1
}

struct Shown<'a> {
    layout: &'static Layout,
    dialog: &'a dyn QuickDialog,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const Shown<'_>).as_ref() }) else { return 0 };
        hd::place(window, unsafe { GetParent(window) }.ok(), state.layout);
        state.dialog.open(window);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Shown<'_>).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, 0) };
            1
        }
        WM_COMMAND => {
            let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
            if id == CANCEL && code == 0 {
                let _ = unsafe { EndDialog(window, 0) };
                return 1;
            }
            if state.dialog.command(window, id, code) == After::Close {
                let _ = unsafe { EndDialog(window, 1) };
            }
            1
        }
        _ => 0,
    }
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

pub(crate) fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

pub(crate) fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

pub(crate) fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

pub(crate) fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

pub(crate) fn set_checked(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

pub(crate) fn fill_list(window: HWND, id: u16, rows: &[String], selected: Option<usize>) {
    let Some(list) = item(window, id) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in rows {
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if let Some(selected) = selected.filter(|selected| *selected < rows.len()) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(selected)), None) };
    }
}

pub(crate) fn list_row(window: HWND, id: u16) -> Option<usize> {
    let list = item(window, id)?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

/// The chosen rows of a `MultiList`.
pub(crate) fn chosen_rows(window: HWND, id: u16) -> Vec<usize> {
    let Some(list) = item(window, id) else { return Vec::new() };
    let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0.max(0) as usize;
    (0..count).filter(|row| unsafe { SendMessageW(list, LB_GETSEL, Some(WPARAM(*row)), None) }.0 > 0).collect()
}

/// Turns every row of a `MultiList` on or off.
pub(crate) fn choose_all(window: HWND, id: u16, on: bool) {
    if let Some(list) = item(window, id) {
        unsafe { SendMessageW(list, LB_SETSEL, Some(WPARAM(usize::from(on))), Some(LPARAM(-1))) };
    }
}

/// Puts the list's chosen row, or the given one.
pub(crate) fn select_row(window: HWND, id: u16, row: usize) {
    if let Some(list) = item(window, id) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
    }
}

pub(crate) fn warn(window: HWND, message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    let text: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(text.as_ptr()), windows::core::w!("Jueony"), MB_OK | MB_ICONINFORMATION) };
}
