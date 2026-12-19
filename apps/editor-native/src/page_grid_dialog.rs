//! 여러 쪽: how many pages the preview puts on one screen, chosen on a small grid.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, HGDIOBJ, InvalidateRect, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetCursorPos, GetDlgItem, GetParent, GetWindowLongPtrW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_SETCURSOR,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const GRID: u16 = 3901;
const SHOWN: u16 = 3902;
/// Cells across and down, and their size.
const ACROSS: i32 = 8;
const DOWN: i32 = 4;
const CELL: (i32, i32) = (26, 32);
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 336, height: 184, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 4] = [
    c(OK, Kind::DefaultButton, [244, 12, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [244, 46, 80, 28], "취소"),
    c(GRID, Kind::OwnerStatic, [16, 12, ACROSS * CELL.0, DOWN * CELL.1], ""),
    c(SHOWN, Kind::Label, [16, 148, 208, 22], ""),
];

struct State {
    chosen: Cell<(u32, u32)>,
    done: Cell<bool>,
}

thread_local! {
    static LAST: Cell<(u32, u32)> = const { Cell::new((2, 2)) };
}

/// The pages across and down, or `None` when cancelled.
pub(crate) fn choose(owner: HWND) -> Option<(u32, u32)> {
    let state = State { chosen: Cell::new(LAST.get()), done: Cell::new(false) };
    let template = hd::template("여러 쪽", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    if !state.done.get() {
        return None;
    }
    LAST.set(state.chosen.get());
    Some(state.chosen.get())
}

fn cell_under_pointer(window: HWND) -> Option<(u32, u32)> {
    let grid = unsafe { GetDlgItem(Some(window), i32::from(GRID)) }.ok()?;
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.ok()?;
    let _ = unsafe { ScreenToClient(grid, &mut point) };
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let (x, y) = (point.x * 96 / dpi, point.y * 96 / dpi);
    (x >= 0 && y >= 0 && x < ACROSS * CELL.0 && y < DOWN * CELL.1).then(|| ((x / CELL.0 + 1) as u32, (y / CELL.1 + 1) as u32))
}

fn show(window: HWND, state: &State) {
    let (columns, rows) = state.chosen.get();
    let text: Vec<u16> = format!("{columns} × {rows} ({}쪽)", columns * rows).encode_utf16().chain([0]).collect();
    unsafe {
        if let Ok(label) = GetDlgItem(Some(window), i32::from(SHOWN)) {
            let _ = SetWindowTextW(label, PCWSTR(text.as_ptr()));
        }
        if let Ok(grid) = GetDlgItem(Some(window), i32::from(GRID)) {
            let _ = InvalidateRect(Some(grid), None, false);
        }
    }
}

fn draw(item: &DRAWITEMSTRUCT, (columns, rows): (u32, u32), dpi: i32) {
    let s = |value: i32| value * dpi / 96;
    let fill = |rect: &RECT, colour: u32, frame: bool| unsafe {
        let brush = CreateSolidBrush(COLORREF(colour));
        if frame {
            FrameRect(item.hDC, rect, brush);
        } else {
            FillRect(item.hDC, rect, brush);
        }
        let _ = DeleteObject(HGDIOBJ(brush.0));
    };
    fill(&item.rcItem, 0x00FF_FFFF, false);
    for row in 0..DOWN {
        for column in 0..ACROSS {
            let cell = RECT { left: s(column * CELL.0 + 2), top: s(row * CELL.1 + 2), right: s((column + 1) * CELL.0 - 2), bottom: s((row + 1) * CELL.1 - 2) };
            let chosen = column < columns as i32 && row < rows as i32;
            fill(&cell, if chosen { 0x00F6_E2D9 } else { 0x00FF_FFFF }, false);
            fill(&cell, if chosen { 0x00E3_C2B5 } else { 0x00CC_CCCC }, true);
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        hd::place(window, unsafe { GetParent(window) }.ok(), &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const State).as_ref() } {
            show(window, state);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM && word.0 == usize::from(GRID) {
        if let Some(item) = unsafe { (parameter.0 as *const DRAWITEMSTRUCT).as_ref() } {
            draw(item, state.chosen.get(), unsafe { GetDpiForWindow(window) }.max(96) as i32);
        }
        return 1;
    }
    // The grid follows the pointer, as a table's grid does.
    if message == WM_SETCURSOR {
        if let Some(cell) = cell_under_pointer(window).filter(|cell| *cell != state.chosen.get()) {
            state.chosen.set(cell);
            show(window, state);
        }
        return 0;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, 0) };
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (OK | GRID, 0) => {
                state.done.set(true);
                let _ = unsafe { EndDialog(window, 1) };
            }
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, 0) };
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}
