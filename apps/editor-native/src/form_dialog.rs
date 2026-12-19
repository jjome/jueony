//! A plain modal dialog in Hangul's look (`hangul_dialog`) driven by two closures, with the small
//! helpers such dialogs need. PDF·그림 저장, 저장 설정, 문서 시작 도우미, 도움말 and App 정보 use it.

use std::cell::Cell;
use std::ops::RangeInclusive;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, MB_ICONWARNING, MessageBoxW, SW_HIDE, SW_SHOW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Layout};

const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// What a command closure asks for.
pub(crate) enum Reply {
    /// Not a command the dialog acts on.
    Pass,
    Done,
    /// Ends the dialog with this value.
    Close(isize),
}

pub(crate) struct Form<'a> {
    pub(crate) title: &'a str,
    pub(crate) layout: &'static Layout,
    /// The control IDs of each tab of the layout's `Decor::Tabs`; empty without tabs.
    pub(crate) tabs: &'a [RangeInclusive<u16>],
    pub(crate) start: &'a dyn Fn(HWND),
    /// Called with the control's ID and notification code.
    pub(crate) command: &'a dyn Fn(HWND, u16, u16) -> Reply,
}

struct State<'a, 'b> {
    form: &'b Form<'a>,
    tab: Cell<usize>,
}

/// Shows the dialog; the value it was closed with, 0 for 취소.
pub(crate) fn run(owner: HWND, form: &Form<'_>) -> isize {
    let state = State { form, tab: Cell::new(0) };
    let template = hd::template(form.title, form.layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return 0 };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&raw const state) as isize),
        )
    }
}

fn show_tab(window: HWND, form: &Form<'_>, tab: usize) {
    for (index, ids) in form.tabs.iter().enumerate() {
        for id in ids.clone() {
            if let Some(control) = item(window, id) {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    hd::set_active_tab(window, tab);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State<'_, '_>).as_ref() }) else { return 0 };
        hd::place(window, unsafe { GetParent(window) }.ok(), state.form.layout);
        (state.form.start)(window);
        if !state.form.tabs.is_empty() {
            show_tab(window, state.form, 0);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State<'_, '_>).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, 0) };
            1
        }
        WM_LBUTTONDOWN if !state.form.tabs.is_empty() => {
            let (x, y) = (i32::from(parameter.0 as u16 as i16), i32::from((parameter.0 >> 16) as u16 as i16));
            if let Some(tab) = hd::tab_at(window, x, y).filter(|tab| *tab != state.tab.get()) {
                state.tab.set(tab);
                show_tab(window, state.form, tab);
            }
            1
        }
        WM_COMMAND => {
            let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
            match (state.form.command)(window, id, code) {
                Reply::Close(value) => {
                    let _ = unsafe { EndDialog(window, value) };
                    1
                }
                Reply::Done => 1,
                Reply::Pass if i32::from(id) == IDCANCEL.0 && code == 0 => {
                    let _ = unsafe { EndDialog(window, 0) };
                    1
                }
                Reply::Pass => 0,
            }
        }
        _ => 0,
    }
}

pub(crate) fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(crate) fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let text = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
        let _ = unsafe { SetWindowTextW(control, PCWSTR(text.as_ptr())) };
    }
}

pub(crate) fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

pub(crate) fn number(window: HWND, id: u16) -> Option<i64> {
    text(window, id).trim().parse().ok()
}

pub(crate) fn ticked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

pub(crate) fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

/// Chooses radio `id` among `first..=last`.
pub(crate) fn choose(window: HWND, first: u16, last: u16, id: u16) {
    let _ = unsafe { CheckRadioButton(window, i32::from(first), i32::from(last), i32::from(id)) };
}

pub(crate) fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

/// Shows a password field's characters as dots.
pub(crate) fn hide_characters(window: HWND, id: u16) {
    const EM_SETPASSWORDCHAR: u32 = 0x00CC;
    if let Some(control) = item(window, id) {
        unsafe { SendMessageW(control, EM_SETPASSWORDCHAR, Some(WPARAM(0x25CF)), None) };
    }
}

/// Keeps a text box from being typed in.
pub(crate) fn read_only(window: HWND, id: u16) {
    const EM_SETREADONLY: u32 = 0x00CF;
    if let Some(control) = item(window, id) {
        unsafe { SendMessageW(control, EM_SETREADONLY, Some(WPARAM(1)), None) };
    }
}

/// Fills a list and selects its first row.
pub(crate) fn fill_list(window: HWND, id: u16, rows: &[String]) {
    let Some(list) = item(window, id) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in rows {
        let row = wide(row);
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
    }
    if !rows.is_empty() {
        select_row(window, id, 0);
    }
}

pub(crate) fn select_row(window: HWND, id: u16, row: usize) {
    if let Some(list) = item(window, id) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
    }
}

pub(crate) fn selected_row(window: HWND, id: u16) -> Option<usize> {
    usize::try_from(unsafe { SendMessageW(item(window, id)?, LB_GETCURSEL, None, None) }.0).ok()
}

pub(crate) fn warn(window: HWND, title: &str, message: &str) {
    let (title, message) = (wide(title), wide(message));
    unsafe { MessageBoxW(Some(window), PCWSTR(message.as_ptr()), PCWSTR(title.as_ptr()), MB_ICONWARNING) };
}
