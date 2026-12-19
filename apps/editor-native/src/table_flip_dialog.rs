//! Hangul 2024's 표 뒤집기 (T on a chosen table), laid out as Hangul measures it (551 x 467 with
//! its title bar): three mirrors under 대칭 and three turns under 회전. Each choice shows a small
//! table numbered 1 to 6 as that choice leaves it. 여백 뒤집기 turns the inner margins too.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, DrawTextW, FillRect, FrameRect, HGDIOBJ, InvalidateRect, SetBkMode, SetTextColor,
    DT_CENTER, DT_SINGLELINE, DT_VCENTER, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, IDCANCEL, IDOK, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const FLIP: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// The six choices in Hangul's order: 줄 기준, 칸 기준, 줄/칸 뒤집기, 반시계 방향 90도, 180도, 시계 방향 90도.
const CHOICE: u16 = 3300;
const MARGINS: u16 = 3310;
const LABELS: [&str; 6] = ["줄 기준 뒤집기", "칸 기준 뒤집기", "줄/칸 뒤집기", "반시계 방향 90도", "180도", "시계 방향 90도"];

static LAYOUT: Layout = Layout { width: 549, height: 436, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 12] = [
    c(FLIP, Kind::DefaultButton, [457, 11, 80, 28], "뒤집기(&D)"),
    c(CANCEL, Kind::Button, [457, 45, 80, 28], "취소"),
    c(0, Kind::Section, [26, 21, 408, 16], "대칭"),
    c(CHOICE, Kind::OwnerButton, [41, 46, 122, 142], "줄 기준 뒤집기"),
    c(CHOICE + 1, Kind::OwnerButton, [169, 46, 122, 142], "칸 기준 뒤집기"),
    c(CHOICE + 2, Kind::OwnerButton, [297, 46, 122, 142], "줄/칸 뒤집기"),
    c(0, Kind::Section, [26, 194, 408, 16], "회전"),
    c(CHOICE + 3, Kind::OwnerButton, [41, 219, 122, 142], "반시계 방향 90도"),
    c(CHOICE + 4, Kind::OwnerButton, [169, 219, 122, 142], "180도"),
    c(CHOICE + 5, Kind::OwnerButton, [297, 219, 122, 142], "시계 방향 90도"),
    c(0, Kind::Section, [26, 367, 408, 16], "선택 사항"),
    c(MARGINS, Kind::Check, [41, 392, 100, 18], "여백 뒤집기"),
];

thread_local! {
    static CHOSEN: Cell<u8> = const { Cell::new(0) };
    static RESULT: Cell<Option<(u8, bool)>> = const { Cell::new(None) };
}

/// The sample 2 × 3 table (cells 1 to 6, row by row) as `choice` leaves it: its rows and the
/// numbers row by row.
pub(crate) fn sample(choice: u8) -> (usize, usize, Vec<u8>) {
    let (rows, columns) = (2_usize, 3_usize);
    let turned = matches!(choice, 2 | 3 | 5);
    let (new_rows, new_columns) = if turned { (columns, rows) } else { (rows, columns) };
    let mut cells = vec![0_u8; rows * columns];
    for row in 0..rows {
        for column in 0..columns {
            let (to_row, to_column) = match choice {
                0 => (rows - 1 - row, column),
                1 => (row, columns - 1 - column),
                2 => (column, row),
                3 => (columns - 1 - column, row),
                4 => (rows - 1 - row, columns - 1 - column),
                _ => (column, rows - 1 - row),
            };
            cells[to_row * new_columns + to_column] = (row * columns + column + 1) as u8;
        }
    }
    (new_rows, new_columns, cells)
}

/// Shows 표 뒤집기; returns the choice (0 to 5 in Hangul's order) and 여백 뒤집기 for 뒤집기.
pub(crate) fn choose(owner: HWND) -> Option<(u8, bool)> {
    RESULT.set(None);
    let template = hd::template("표 뒤집기", &LAYOUT);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(1),
            )
        };
    }
    RESULT.take()
}

fn brush_fill(item: &DRAWITEMSTRUCT, rect: &RECT, colour: u32, frame: bool) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(colour));
        if frame { FrameRect(item.hDC, rect, brush); } else { FillRect(item.hDC, rect, brush); }
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

fn text(item: &DRAWITEMSTRUCT, label: &str, rect: RECT, colour: u32) {
    let mut wide: Vec<u16> = label.encode_utf16().collect();
    let mut rect = rect;
    unsafe {
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, COLORREF(colour));
        DrawTextW(item.hDC, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
}

/// A choice: its sample table above its name, tinted when chosen.
fn draw(item: &DRAWITEMSTRUCT) {
    let choice = (item.CtlID as u16).wrapping_sub(CHOICE) as u8;
    let chosen = CHOSEN.get() == choice;
    let area = item.rcItem;
    brush_fill(item, &area, 0x00FF_FFFF, false);
    if chosen {
        let inner = RECT { left: area.left + 1, top: area.top + 1, right: area.right - 1, bottom: area.bottom - 1 };
        brush_fill(item, &inner, 0x00FF_EFE0, false);
    }
    brush_fill(item, &area, if chosen { 0x00D7_7800 } else { 0x00AD_ADAD }, true);
    let (rows, columns, cells) = sample(choice);
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    let cell = (width / 6).min(height / 6).max(8);
    let left = area.left + (width - cell * columns as i32) / 2;
    let top = area.top + (height - 28 - cell * rows as i32) / 2;
    for row in 0..rows {
        for column in 0..columns {
            let rect = RECT {
                left: left + column as i32 * cell, top: top + row as i32 * cell,
                right: left + (column as i32 + 1) * cell, bottom: top + (row as i32 + 1) * cell,
            };
            brush_fill(item, &rect, 0x0080_8080, true);
            text(item, &cells[row * columns + column].to_string(), rect, 0x0040_4040);
        }
    }
    let label = RECT { left: area.left + 2, top: area.bottom - 30, right: area.right - 2, bottom: area.bottom - 6 };
    text(item, LABELS[usize::from(choice)], label, 0x0020_2020);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        return 1;
    }
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if (CHOICE..CHOICE + 6).contains(&(item.CtlID as u16)) {
            draw(item);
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
        WM_COMMAND if (word.0 >> 16) as u16 == 0 => match word.0 as u16 {
            FLIP => {
                use windows::Win32::UI::Controls::{BST_CHECKED, IsDlgButtonChecked};
                let margins = unsafe { IsDlgButtonChecked(window, i32::from(MARGINS)) } == BST_CHECKED.0;
                RESULT.set(Some((CHOSEN.get(), margins)));
                let _ = unsafe { EndDialog(window, FLIP as isize) };
                1
            }
            CANCEL => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
                1
            }
            id if (CHOICE..CHOICE + 6).contains(&id) => {
                CHOSEN.set((id - CHOICE) as u8);
                for other in CHOICE..CHOICE + 6 {
                    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(other)) } {
                        let _ = unsafe { InvalidateRect(Some(button), None, true) };
                    }
                }
                1
            }
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::sample;

    #[test]
    fn samples_show_hanguls_six_arrangements() {
        assert_eq!(sample(0), (2, 3, vec![4, 5, 6, 1, 2, 3]));
        assert_eq!(sample(1), (2, 3, vec![3, 2, 1, 6, 5, 4]));
        assert_eq!(sample(2), (3, 2, vec![1, 4, 2, 5, 3, 6]));
        assert_eq!(sample(3), (3, 2, vec![3, 6, 2, 5, 1, 4]));
        assert_eq!(sample(4), (2, 3, vec![6, 5, 4, 3, 2, 1]));
        assert_eq!(sample(5), (3, 2, vec![4, 1, 5, 2, 6, 3]));
    }
}
