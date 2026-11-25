use super::{TablePageBreak, TablePagination};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result, w};

pub(super) const ROWS: i32 = 640;
pub(super) const REPEAT: i32 = 641;
pub(super) const NONE: i32 = 642;
pub(super) const CELL: i32 = 643;
pub(super) const ROW: i32 = 644;
const STATUS: i32 = 645;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

pub(super) fn choose(owner: HWND, current: TablePagination) -> Result<Option<TablePagination>> {
    choose_options(owner, current, false)
}

pub(super) fn choose_break(owner: HWND, current: TablePagination) -> Result<Option<TablePageBreak>> {
    choose_options(owner, current, true).map(|options| options.map(|options| options.page_break))
}

struct Choice {
    options: TablePagination,
    break_only: bool,
}

fn choose_options(owner: HWND, current: TablePagination, break_only: bool) -> Result<Option<TablePagination>> {
    let mut choice = Choice { options: current, break_only };
    let template = template(break_only);
    let module = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut choice as *mut Choice) as isize))
    };
    match result {
        value if value == IDOK.0 as isize => Ok(Some(choice.options)),
        value if value == IDCANCEL.0 as isize => Ok(None),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let Some(choice) = (unsafe { (data.0 as *const Choice).as_ref() }) else { return 0 };
        let options = choice.options;
        unsafe {
            SetWindowLongPtrW(hwnd, STATE, data.0);
            let _ = SetDlgItemInt(hwnd, ROWS, u32::from(options.header_rows), false);
        }
        let mode = match options.page_break { TablePageBreak::None => NONE, TablePageBreak::Cell => CELL, TablePageBreak::Row => ROW };
        set_checked(hwnd, mode);
        if options.repeat_header { set_checked(hwnd, REPEAT); }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && word.0 == IDCANCEL.0 as usize) {
        let _ = unsafe { EndDialog(hwnd, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND || word.0 != IDOK.0 as usize { return 0; }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, STATE) } as *mut Choice;
    let Some(choice) = (unsafe { pointer.as_mut() }) else { return 1 };
    let page_break = if checked(hwnd, CELL) { TablePageBreak::Cell }
        else if checked(hwnd, ROW) { TablePageBreak::Row }
        else { TablePageBreak::None };
    if choice.break_only {
        choice.options.page_break = page_break;
        let _ = unsafe { EndDialog(hwnd, IDOK.0 as isize) };
        return 1;
    }
    let mut text = [0; 7];
    let count = unsafe { GetDlgItemTextW(hwnd, ROWS, &mut text) } as usize;
    let header_rows = (1..=5).contains(&count)
        .then(|| String::from_utf16_lossy(&text[..count]))
        .filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|value| value.parse().ok());
    let repeat_header = checked(hwnd, REPEAT);
    let Some(header_rows) = header_rows else {
        invalid(hwnd);
        return 1;
    };
    if repeat_header && header_rows == 0 {
        invalid(hwnd);
        return 1;
    }
    choice.options = TablePagination { page_break, header_rows, repeat_header };
    let _ = unsafe { EndDialog(hwnd, IDOK.0 as isize) };
    1
}

fn invalid(hwnd: HWND) {
    let _ = unsafe { SetDlgItemTextW(hwnd, STATUS, w!("제목행 수를 확인하세요. 반복하려면 한 행 이상이 필요합니다.")) };
}

fn checked(hwnd: HWND, id: i32) -> bool {
    unsafe { GetDlgItem(Some(hwnd), id) }.ok().is_some_and(|button| unsafe { SendMessageW(button, BM_GETCHECK, None, None) }.0 == 1)
}

fn set_checked(hwnd: HWND, id: i32) {
    if let Ok(button) = unsafe { GetDlgItem(Some(hwnd), id) } {
        unsafe { SendMessageW(button, BM_SETCHECK, Some(WPARAM(1)), None) };
    }
}

fn template(break_only: bool) -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const EDIT: u16 = 0x81;
    const STATIC: u16 = 0x82;
    let fields = [
        (u16::MAX, STATIC, [10, 12, 116, 12], 0, "표 맨 위 제목행 수"),
        (ROWS as u16, EDIT, [128, 9, 41, 15], (WS_BORDER | WS_TABSTOP).0 | ES_NUMBER as u32, ""),
        (REPEAT as u16, BUTTON, [10, 33, 205, 14], WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, "다음 쪽에 제목행 반복"),
        (u16::MAX, STATIC, [10, 54, 82, 12], 0, "쪽 나눔"),
        (NONE as u16, BUTTON, [10, 69, 64, 14], (WS_GROUP | WS_TABSTOP).0 | BS_AUTORADIOBUTTON as u32, "나누지 않음"),
        (CELL as u16, BUTTON, [86, 69, 64, 14], BS_AUTORADIOBUTTON as u32, "셀 단위"),
        (ROW as u16, BUTTON, [162, 69, 64, 14], BS_AUTORADIOBUTTON as u32, "행 단위"),
        (STATUS as u16, STATIC, [10, 88, 225, 13], WS_GROUP.0, ""),
        (IDOK.0 as u16, BUTTON, [106, 107, 60, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "적용"),
        (IDCANCEL.0 as u16, BUTTON, [174, 107, 60, 16], WS_TABSTOP.0, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 244, 133, 0, 0];
    let title = if break_only { "AI 표 쪽 나눔 모드 선택" } else { "표 제목행 및 쪽 나눔" };
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in fields {
        if units.len() % 2 != 0 { units.push(0); }
        let disabled = if break_only && (id == ROWS as u16 || id == REPEAT as u16) { WS_DISABLED.0 } else { 0 };
        let style = style | disabled | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}
