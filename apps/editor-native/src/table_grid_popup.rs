//! 표 만들기's drop-down grid: the pointer marks rows × columns and a click makes the table, as
//! Hangul 2024's 표 button does. Dragging works too. The bottom row opens the 표 만들기 window.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    EndPaint, FillRect, FrameRect, HGDIOBJ, InvalidateRect, LOGFONTW, PAINTSTRUCT, SelectObject, SetBkMode, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DLGC_WANTALLKEYS, DialogBoxIndirectParamW, EndDialog, GWLP_USERDATA, GetWindowLongPtrW, IDCANCEL, SWP_NOZORDER,
    SetWindowLongPtrW, SetWindowPos, WINDOW_LONG_PTR_INDEX, WM_ACTIVATE, WM_COMMAND, WM_GETDLGCODE, WM_INITDIALOG, WM_KEYDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
};

const ROWS: i32 = 10;
const COLUMNS: i32 = 10;
const LEFT: i32 = 10;
const TOP: i32 = 32;
const STEP: i32 = 20;
const CELL: i32 = 17;
const WIDTH: i32 = LEFT * 2 + COLUMNS * STEP - (STEP - CELL);
const MORE_TOP: i32 = TOP + ROWS * STEP + 4;
const HEIGHT: i32 = MORE_TOP + 28;
const MESSAGE_RESULT: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(0);

/// What the grid was closed with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GridPick {
    Table { rows: u16, columns: u16 },
    /// 표 만들기…: the window with every setting.
    Window,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Spot {
    None,
    /// Rows and columns, each from 1.
    Cells(i32, i32),
    More,
}

/// What is under a point given in 96-DPI pixels.
fn spot_at(x: i32, y: i32) -> Spot {
    if (MORE_TOP..HEIGHT).contains(&y) && (0..WIDTH).contains(&x) {
        return Spot::More;
    }
    let (column, row) = ((x - LEFT).div_euclid(STEP), (y - TOP).div_euclid(STEP));
    if (0..COLUMNS).contains(&column) && (0..ROWS).contains(&row) { Spot::Cells(row + 1, column + 1) } else { Spot::None }
}

struct State {
    anchor: POINT,
    spot: Cell<Spot>,
    picked: Cell<Option<GridPick>>,
}

/// Shows the grid with its top-left corner at `anchor` (screen pixels).
pub(crate) fn pick_size(owner: HWND, anchor: POINT) -> Option<GridPick> {
    let state = State { anchor, spot: Cell::new(Spot::None), picked: Cell::new(None) };
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let template = template();
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.picked.get()
}

fn template() -> Vec<u32> {
    // WS_POPUP | WS_BORDER | DS_SETFONT, no controls.
    let style: u32 = 0x8000_0000 | 0x0080_0000 | 0x40;
    let mut units: Vec<u16> = vec![style as u16, (style >> 16) as u16, 0, 0, 0, 0, 0, 100, 80, 0, 0];
    units.extend([0, 9]);
    units.extend("맑은 고딕".encode_utf16().chain([0]));
    if units.len() % 2 != 0 {
        units.push(0);
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() }
}

fn paint(window: HWND, state: &State) {
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    let area = |left: i32, top: i32, right: i32, bottom: i32| RECT { left: s(left), top: s(top), right: s(right), bottom: s(bottom) };
    let mut paint = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(window, &mut paint) };
    let mut logical = LOGFONTW { lfHeight: -s(12), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in logical.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    let fill = |rect: RECT, colour: u32| unsafe {
        let brush = CreateSolidBrush(COLORREF(colour));
        FillRect(hdc, &rect, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    };
    let text = |rect: RECT, shown: &str| unsafe {
        let mut wide: Vec<u16> = shown.encode_utf16().collect();
        let mut rect = rect;
        DrawTextW(hdc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    };
    unsafe {
        let font = CreateFontIndirectW(&logical);
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        SetBkMode(hdc, TRANSPARENT);
        fill(area(0, 0, WIDTH, HEIGHT), 0x00FF_FFFF);
        let (rows, columns) = match state.spot.get() {
            Spot::Cells(rows, columns) => (rows, columns),
            _ => (0, 0),
        };
        text(area(0, 4, WIDTH, TOP - 4), &if rows > 0 { format!("{rows} × {columns} 표") } else { "표 만들기".to_owned() });
        for row in 0..ROWS {
            for column in 0..COLUMNS {
                let marked = row < rows && column < columns;
                let (left, top) = (LEFT + column * STEP, TOP + row * STEP);
                let cell = area(left, top, left + CELL, top + CELL);
                fill(cell, if marked { 0x00F3_E5D9 } else { 0x00FF_FFFF });
                let edge = CreateSolidBrush(COLORREF(if marked { 0x00D7_9A4A } else { 0x00C0_C0C0 }));
                FrameRect(hdc, &cell, edge);
                let _ = DeleteObject(HGDIOBJ(edge.0));
            }
        }
        if state.spot.get() == Spot::More {
            fill(area(2, MORE_TOP, WIDTH - 2, HEIGHT - 2), 0x00F3_E5D9);
        }
        fill(area(6, MORE_TOP - 2, WIDTH - 6, MORE_TOP - 1), 0x00D0_D0D0);
        text(area(0, MORE_TOP, WIDTH, HEIGHT - 2), "표 만들기...");
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
        let _ = EndPaint(window, &paint);
    }
}

fn finish(window: HWND, state: &State) {
    state.picked.set(match state.spot.get() {
        Spot::Cells(rows, columns) => Some(GridPick::Table { rows: rows as u16, columns: columns as u16 }),
        Spot::More => Some(GridPick::Window),
        Spot::None => return,
    });
    let _ = unsafe { EndDialog(window, 1) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, parameter.0) };
        let Some(state) = state(window) else { return 1 };
        let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
        let _ = unsafe {
            SetWindowPos(window, None, state.anchor.x, state.anchor.y, WIDTH * dpi / 96 + 2, HEIGHT * dpi / 96 + 2, SWP_NOZORDER)
        };
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    let show = |spot: Spot| {
        if state.spot.replace(spot) != spot {
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
    };
    let under = || {
        let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
        let x = (parameter.0 & 0xFFFF) as i16 as i32;
        let y = ((parameter.0 >> 16) & 0xFFFF) as i16 as i32;
        spot_at(x * 96 / dpi, y * 96 / dpi)
    };
    match message {
        WM_PAINT => paint(window, state),
        WM_MOUSEMOVE => show(under()),
        WM_LBUTTONUP => {
            show(under());
            finish(window, state);
        }
        WM_GETDLGCODE => {
            unsafe { SetWindowLongPtrW(window, MESSAGE_RESULT, DLGC_WANTALLKEYS as isize) };
        }
        WM_KEYDOWN => {
            let (rows, columns) = if let Spot::Cells(rows, columns) = state.spot.get() { (rows, columns) } else { (1, 1) };
            match word.0 as u16 {
                key if key == VK_LEFT.0 => show(Spot::Cells(rows, (columns - 1).max(1))),
                key if key == VK_RIGHT.0 => show(Spot::Cells(rows, (columns + 1).min(COLUMNS))),
                key if key == VK_UP.0 => show(Spot::Cells((rows - 1).max(1), columns)),
                key if key == VK_DOWN.0 => show(Spot::Cells((rows + 1).min(ROWS), columns)),
                key if key == VK_RETURN.0 => finish(window, state),
                key if key == VK_ESCAPE.0 => {
                    let _ = unsafe { EndDialog(window, 0) };
                }
                _ => return 0,
            }
        }
        // Esc, or clicking anywhere else, closes it without a table.
        WM_COMMAND if word.0 & 0xFFFF == IDCANCEL.0 as usize => {
            let _ = unsafe { EndDialog(window, 0) };
        }
        WM_ACTIVATE if word.0 & 0xFFFF == 0 => {
            let _ = unsafe { EndDialog(window, 0) };
            return 0;
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_mark_rows_and_columns_from_the_corner() {
        assert_eq!(spot_at(LEFT + 1, TOP + 1), Spot::Cells(1, 1));
        assert_eq!(spot_at(LEFT + 3 * STEP + 1, TOP + STEP + 1), Spot::Cells(2, 4));
        assert_eq!(spot_at(LEFT + 1, MORE_TOP + 4), Spot::More);
        assert_eq!(spot_at(1, TOP + 1), Spot::None);
    }
}
