//! A thin frame for Hangul-style modal dialogs (`hangul_dialog`): a dialog gives its layout, fills
//! its controls and answers its commands; the window procedure, Esc and the state pointer are here.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    MB_ICONWARNING, MessageBoxW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Layout};

pub(crate) const SET: u16 = IDOK.0 as u16;
pub(crate) const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;

/// What a command did to the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Stay,
    /// Closes the dialog; true for 설정.
    Close(bool),
}

pub(crate) trait Dialog {
    /// Fills the controls once they are placed.
    fn start(&self, window: HWND);
    /// Control `id` sent notification `code` (0 for a button press).
    fn command(&self, window: HWND, id: u16, code: u16) -> Answer;
    /// Draws an owner-drawn control; false leaves it to the common look.
    fn draw(&self, _window: HWND, _item: &DRAWITEMSTRUCT) -> bool {
        false
    }
    /// A tab of the strip was pressed.
    fn tab(&self, _window: HWND, _index: usize) {}
}

struct Opened<'a> {
    dialog: &'a dyn Dialog,
    layout: &'static Layout,
}

/// Shows the dialog; true when it closed with 설정.
pub(crate) fn run(owner: HWND, title: &str, layout: &'static Layout, dialog: &dyn Dialog) -> bool {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return false };
    let opened = Opened { dialog, layout };
    let answer = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&raw const opened) as isize),
        )
    };
    answer == IDOK.0 as isize
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let opened = unsafe { &*(parameter.0 as *const Opened<'_>) };
        hd::place(window, unsafe { GetParent(window) }.ok(), opened.layout);
        opened.dialog.start(window);
        return 1;
    }
    // `run` keeps the state until the modal loop ends.
    let Some(opened) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Opened<'_>).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if opened.dialog.draw(window, item) {
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    let answer = match message {
        WM_CLOSE => Answer::Close(false),
        WM_COMMAND => {
            let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
            if id == CANCEL && code == 0 { Answer::Close(false) } else { opened.dialog.command(window, id, code) }
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(index) = hd::tab_at(window, x, y) {
                hd::set_active_tab(window, index);
                opened.dialog.tab(window, index);
            }
            Answer::Stay
        }
        _ => return 0,
    };
    if let Answer::Close(set) = answer {
        let _ = unsafe { EndDialog(window, if set { IDOK.0 } else { IDCANCEL.0 } as isize) };
    }
    1
}

pub(crate) fn control(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

pub(crate) fn text(window: HWND, id: u16) -> String {
    let Some(control) = control(window, id) else { return String::new() };
    let mut buffer = [0_u16; 1024];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

pub(crate) fn set_text(window: HWND, id: u16, value: &str) {
    if let Some(control) = control(window, id) {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

pub(crate) fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

pub(crate) fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

/// Presses `chosen` among the radio buttons `ids` and lets the others go.
pub(crate) fn choose(window: HWND, ids: &[u16], chosen: u16) {
    for &id in ids {
        check(window, id, id == chosen);
    }
}

pub(crate) fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = control(window, id) {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
    }
}

pub(crate) fn repaint(window: HWND, id: u16) {
    if let Some(control) = control(window, id) {
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
    }
}

/// Puts `rows` in a list box and selects one.
pub(crate) fn fill_list(window: HWND, id: u16, rows: &[String], selected: Option<usize>) {
    let Some(list) = control(window, id) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in rows {
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if let Some(selected) = selected.filter(|selected| *selected < rows.len()) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(selected)), None) };
    }
}

pub(crate) fn list_selection(window: HWND, id: u16) -> Option<usize> {
    let list = control(window, id)?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

pub(crate) fn warn(window: HWND, message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("Jueony"), MB_ICONWARNING) };
}
