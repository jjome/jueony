//! Hangul 2024's 원고지 dialog: the manuscript sheets by size and colour, a drawn preview,
//! and 열기. The sheets are Jueony's own grids of the same common sizes.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::Controls::{BST_CHECKED, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const OPEN: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SHEETS: u16 = 3200;
const PREVIEW: u16 = 3201;
const FILL: u16 = 3202;
const LBN_SELCHANGE: u16 = 1;
const LBN_DBLCLK: u16 = 2;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// One sheet: its name, paper in mm, the grid and the ruling colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sheet {
    pub(crate) name: &'static str,
    pub(crate) paper: (f32, f32),
    pub(crate) columns: u16,
    pub(crate) rows: u16,
    pub(crate) color: [u8; 3],
}

const RED: [u8; 3] = [230, 40, 40];
const BLACK: [u8; 3] = [0, 0, 0];
const GREEN: [u8; 3] = [30, 150, 60];
const B5: (f32, f32) = (182.0, 257.0);
const A4: (f32, f32) = (210.0, 297.0);
const A3: (f32, f32) = (297.0, 420.0);
const B4: (f32, f32) = (257.0, 364.0);

const fn sheet(name: &'static str, paper: (f32, f32), columns: u16, rows: u16, color: [u8; 3]) -> Sheet {
    Sheet { name, paper, columns, rows, color }
}

/// The sheets in Hangul's order, then the same counts on other papers.
pub(crate) const SHEET_LIST: [Sheet; 33] = [
    sheet("200자 원고지(B5 용지)-빨강", B5, 20, 10, RED),
    sheet("200자 원고지(B5 용지)-검정", B5, 20, 10, BLACK),
    sheet("200자 원고지(B5 용지)-녹색", B5, 20, 10, GREEN),
    sheet("200자 원고지(A4 용지)-빨강", A4, 20, 10, RED),
    sheet("200자 원고지(A4 용지)-검정", A4, 20, 10, BLACK),
    sheet("200자 원고지(A4 용지)-녹색", A4, 20, 10, GREEN),
    sheet("400자 원고지 1-빨강", A4, 20, 20, RED),
    sheet("400자 원고지 1-검정", A4, 20, 20, BLACK),
    sheet("400자 원고지 1-녹색", A4, 20, 20, GREEN),
    sheet("400자 원고지 2-빨강", A4, 25, 16, RED),
    sheet("400자 원고지 2-검정", A4, 25, 16, BLACK),
    sheet("400자 원고지 2-녹색", A4, 25, 16, GREEN),
    sheet("1000자 원고지(A3 용지)-빨강", A3, 25, 40, RED),
    sheet("1000자 원고지(A3 용지)-검정", A3, 25, 40, BLACK),
    sheet("1000자 원고지(A3 용지)-녹색", A3, 25, 40, GREEN),
    sheet("200자 원고지(B4 용지)-빨강", B4, 20, 10, RED),
    sheet("200자 원고지(B4 용지)-검정", B4, 20, 10, BLACK),
    sheet("200자 원고지(B4 용지)-녹색", B4, 20, 10, GREEN),
    sheet("400자 원고지(B5 용지)-빨강", B5, 20, 20, RED),
    sheet("400자 원고지(B5 용지)-검정", B5, 20, 20, BLACK),
    sheet("400자 원고지(B5 용지)-녹색", B5, 20, 20, GREEN),
    sheet("400자 원고지(B4 용지)-빨강", B4, 20, 20, RED),
    sheet("400자 원고지(B4 용지)-검정", B4, 20, 20, BLACK),
    sheet("400자 원고지(B4 용지)-녹색", B4, 20, 20, GREEN),
    sheet("600자 원고지(B4 용지)-빨강", B4, 20, 30, RED),
    sheet("600자 원고지(B4 용지)-검정", B4, 20, 30, BLACK),
    sheet("600자 원고지(B4 용지)-녹색", B4, 20, 30, GREEN),
    sheet("1000자 원고지(A4 용지)-빨강", A4, 25, 40, RED),
    sheet("1000자 원고지(A4 용지)-검정", A4, 25, 40, BLACK),
    sheet("1000자 원고지(A4 용지)-녹색", A4, 25, 40, GREEN),
    sheet("1000자 원고지(B4 용지)-빨강", B4, 25, 40, RED),
    sheet("1000자 원고지(B4 용지)-검정", B4, 25, 40, BLACK),
    sheet("1000자 원고지(B4 용지)-녹색", B4, 25, 40, GREEN),
];

static LAYOUT: Layout = Layout { width: 596, height: 480, controls: &CONTROLS, decor: &DECOR };

static DECOR: [Decor; 1] = [Decor::Frame([14, 14, 482, 452])];

static CONTROLS: [Control; 7] = [
    c(OPEN, Kind::DefaultButton, [504, 14, 82, 28], "열기(&D)"),
    c(CANCEL, Kind::Button, [504, 48, 82, 28], "취소"),
    c(0, Kind::Label, [30, 26, 120, 20], "원고지 목록"),
    c(SHEETS, Kind::List, [30, 50, 220, 380], ""),
    c(0, Kind::Label, [260, 26, 120, 20], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [260, 50, 222, 380], ""),
    c(FILL, Kind::Check, [30, 446, 300, 20], "현재 문서에서 내용을 가져다 채움"),
];

struct State {
    result: Cell<Option<(Sheet, bool)>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Shows 원고지; returns the chosen sheet for 열기, and whether to fill it with the current text.
pub(crate) fn choose_sheet(owner: HWND) -> Option<(Sheet, bool)> {
    let state = State { result: Cell::new(None) };
    let template = hd::template("원고지", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

fn selected(window: HWND) -> Option<Sheet> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(SHEETS)) }.ok()?;
    let index = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()?;
    SHEET_LIST.get(index).copied()
}

/// The page with its grid, in the sheet's colour, scaled into the preview.
fn draw_preview(item: &DRAWITEMSTRUCT, sheet: Option<Sheet>) {
    let hdc = item.hDC;
    let area = item.rcItem;
    unsafe {
        FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let Some(sheet) = sheet else { return };
    let (box_width, box_height) = ((area.right - area.left - 20) as f32, (area.bottom - area.top - 20) as f32);
    let scale = (box_width / sheet.paper.0).min(box_height / sheet.paper.1);
    let left = area.left as f32 + (area.right - area.left) as f32 / 2.0 - sheet.paper.0 * scale / 2.0;
    let top = area.top as f32 + (area.bottom - area.top) as f32 / 2.0 - sheet.paper.1 * scale / 2.0;
    let page = RECT { left: left as i32, top: top as i32, right: (left + sheet.paper.0 * scale) as i32, bottom: (top + sheet.paper.1 * scale) as i32 };
    // Hangul's default body margins: 30 mm at the sides, 35 mm above (with the header) and 30 below.
    let cell = ((sheet.paper.0 - 60.0) / f32::from(sheet.columns)).min((sheet.paper.1 - 67.0) / f32::from(sheet.rows));
    let side = (sheet.paper.0 - cell * f32::from(sheet.columns)) / 2.0;
    let rows = sheet.rows;
    let [r, g, b] = sheet.color;
    unsafe {
        let ink = CreateSolidBrush(COLORREF(0x0000_0000));
        FrameRect(hdc, &page, ink);
        let _ = DeleteObject(HGDIOBJ(ink.0));
        let ruling = CreateSolidBrush(COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)));
        for row in 0..rows {
            for column in 0..sheet.columns {
                let x = left + (side + cell * f32::from(column)) * scale;
                let y = top + (35.0 + cell * f32::from(row)) * scale;
                let box_rect = RECT { left: x as i32, top: y as i32, right: (x + cell * scale) as i32 + 1, bottom: (y + cell * scale) as i32 + 1 };
                FrameRect(hdc, &box_rect, ruling);
            }
        }
        let _ = DeleteObject(HGDIOBJ(ruling.0));
    }
}

fn redraw_preview(window: HWND) {
    if let Ok(preview) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let _ = unsafe { InvalidateRect(Some(preview), None, true) };
    }
}

fn accept(window: HWND, state: &State) {
    if let Some(sheet) = selected(window) {
        let fill = unsafe { IsDlgButtonChecked(window, i32::from(FILL)) } == BST_CHECKED.0;
        state.result.set(Some((sheet, fill)));
        let _ = unsafe { EndDialog(window, OPEN as isize) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(SHEETS)) } {
            for sheet in SHEET_LIST {
                let wide: Vec<u16> = sheet.name.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            draw_preview(item, selected(window));
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
                1
            }
            (OPEN, 0) | (SHEETS, LBN_DBLCLK) => {
                accept(window, state);
                1
            }
            (SHEETS, LBN_SELCHANGE) => {
                redraw_preview(window);
                1
            }
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::SHEET_LIST;

    #[test]
    fn every_manuscript_sheet_has_a_grid_that_fits_its_paper() {
        for sheet in SHEET_LIST {
            let cell = (sheet.paper.0 - 60.0) / f32::from(sheet.columns);
            assert!(cell > 5.0, "{}", sheet.name);
            assert!(sheet.paper.1 - 65.0 >= cell * f32::from(sheet.rows.min(10)), "{}", sheet.name);
        }
    }
}
