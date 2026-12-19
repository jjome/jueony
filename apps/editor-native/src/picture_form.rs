//! One modal Hangul-styled dialog run by closures, for the picture, video and gallery windows.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IDCANCEL,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Layout};

const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const CANCEL: u16 = IDCANCEL.0 as u16;
const LB_ADDSTRING: u32 = 0x0180;
const LB_SETSEL: u32 = 0x0185;
const LB_SETCURSEL: u32 = 0x0186;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_GETSEL: u32 = 0x0187;
const LB_GETCURSEL: u32 = 0x0188;

pub(crate) struct Form<'a> {
    pub(crate) title: &'a str,
    pub(crate) layout: &'static Layout,
    pub(crate) open: &'a dyn Fn(HWND),
    /// A control's id and notification; true when it was one of the form's.
    pub(crate) command: &'a dyn Fn(HWND, u16, u16) -> bool,
    /// Draws an owner-drawn control; true when it did.
    pub(crate) draw: &'a dyn Fn(HWND, &DRAWITEMSTRUCT) -> bool,
}

/// Runs the form; the value it was closed with (취소 is 2).
pub(crate) fn run(owner: HWND, form: &Form<'_>) -> isize {
    let template = hd::template(form.title, form.layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return CANCEL as isize };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(form_proc), LPARAM((form as *const Form<'_>) as isize),
        )
    }
}

pub(crate) fn close(window: HWND, value: u16) {
    let _ = unsafe { EndDialog(window, value as isize) };
}

unsafe extern "system" fn form_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        if let Some(form) = unsafe { (parameter.0 as *const Form<'_>).as_ref() } {
            hd::place(window, owner, form.layout);
            (form.open)(window);
        }
        return 1;
    }
    let Some(form) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Form<'_>).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM && (form.draw)(window, unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) }) {
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        close(window, CANCEL);
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    if (form.command)(window, id, code) {
        return 1;
    }
    if id == CANCEL && code == 0 {
        close(window, CANCEL);
        return 1;
    }
    0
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

pub(crate) fn set_text(window: HWND, id: u16, value: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

pub(crate) fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

pub(crate) fn set_checked(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

pub(crate) fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

pub(crate) fn repaint(window: HWND, id: u16) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
    }
}

/// Fills a list box; `selected` is the row it starts on.
pub(crate) fn fill_list(window: HWND, id: u16, rows: &[String], selected: Option<usize>) {
    let Some(list) = item(window, id) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in rows {
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if let Some(selected) = selected.filter(|row| *row < rows.len()) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(selected)), None) };
    }
}

pub(crate) fn list_row(window: HWND, id: u16) -> Option<usize> {
    let list = item(window, id)?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

/// The chosen rows of a list that takes several.
pub(crate) fn list_rows(window: HWND, id: u16, count: usize) -> Vec<usize> {
    let Some(list) = item(window, id) else { return Vec::new() };
    (0..count).filter(|row| unsafe { SendMessageW(list, LB_GETSEL, Some(WPARAM(*row)), None) }.0 > 0).collect()
}

pub(crate) fn choose_rows(window: HWND, id: u16, rows: &[usize]) {
    let Some(list) = item(window, id) else { return };
    for row in rows {
        unsafe { SendMessageW(list, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(*row as isize))) };
    }
}

/// 확인 in front of `owner`; true for 예.
pub(crate) fn confirm(owner: HWND, title: &str, question: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (title, question) = (wide(title), wide(question));
    unsafe { MessageBoxW(Some(owner), PCWSTR(question.as_ptr()), PCWSTR(title.as_ptr()), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) == IDYES }
}

/// Draws `pixels` inside `area`, keeping its shape, over white.
pub(crate) fn draw_fitted(item: &DRAWITEMSTRUCT, picture: Option<&crate::picture_files::Pixels>) {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, FillRect, GetStockObject, HALFTONE, HBRUSH, SRCCOPY, SetStretchBltMode,
        StretchDIBits, WHITE_BRUSH,
    };
    let area = item.rcItem;
    unsafe { FillRect(item.hDC, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0)) };
    let Some(picture) = picture else { return };
    let (width, height) = ((area.right - area.left - 8).max(1), (area.bottom - area.top - 8).max(1));
    let scale = (f64::from(width) / f64::from(picture.width)).min(f64::from(height) / f64::from(picture.height)).min(1.0);
    let (shown_width, shown_height) =
        ((f64::from(picture.width) * scale).max(1.0) as i32, (f64::from(picture.height) * scale).max(1.0) as i32);
    let opaque: Vec<u8> = picture.bgra.chunks_exact(4).flat_map(|pixel| {
        let alpha = u32::from(pixel[3]);
        let over = |part: u8| ((u32::from(part) * alpha + 255 * (255 - alpha)) / 255) as u8;
        [over(pixel[0]), over(pixel[1]), over(pixel[2]), 0]
    }).collect();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: picture.width as i32,
            biHeight: -(picture.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        SetStretchBltMode(item.hDC, HALFTONE);
        StretchDIBits(
            item.hDC, area.left + (area.right - area.left - shown_width) / 2, area.top + (area.bottom - area.top - shown_height) / 2,
            shown_width, shown_height, 0, 0, picture.width as i32, picture.height as i32,
            Some(opaque.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY,
        );
    }
}
