//! 표마당: a list of table looks with a preview. A look is thin cell lines plus fills for the first
//! row, the first column and every other row; 적용 대상 leaves parts of it out.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

/// Lines, first-row fill, first-column fill and banded-row fill.
pub(crate) type TableLook = [Option<[u8; 3]>; 4];

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LOOKS: u16 = 3940;
const PREVIEW: u16 = 3941;
/// 테두리, 제목 줄, 첫째 칸, 줄 무늬 — in the order of a look's parts.
const PART: u16 = 3950;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const BLACK: Option<[u8; 3]> = Some([0, 0, 0]);

/// The looks offered, in list order. The first is a plain table.
pub(crate) const TABLE_LOOKS: [(&str, TableLook); 10] = [
    ("기본 모양", [BLACK, None, None, None]),
    ("밝은 제목 줄", [BLACK, Some([217, 217, 217]), None, None]),
    ("파란 제목 줄", [BLACK, Some([189, 215, 238]), None, None]),
    ("파란 줄 무늬", [BLACK, Some([91, 155, 213]), None, Some([221, 235, 247])]),
    ("회색 줄 무늬", [BLACK, Some([166, 166, 166]), None, Some([237, 237, 237])]),
    ("초록 줄 무늬", [BLACK, Some([112, 173, 71]), None, Some([226, 239, 218])]),
    ("주황 줄 무늬", [BLACK, Some([237, 125, 49]), None, Some([251, 229, 214])]),
    ("제목 줄과 첫째 칸", [BLACK, Some([189, 215, 238]), Some([221, 235, 247]), None]),
    ("노란 제목 줄과 첫째 칸", [BLACK, Some([255, 217, 102]), Some([255, 242, 204]), None]),
    ("선 없는 줄 무늬", [None, Some([217, 217, 217]), None, Some([242, 242, 242])]),
];

static LAYOUT: Layout = Layout {
    width: 468,
    height: 318,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 10, 345, 296])],
};

static CONTROLS: [Control; 11] = [
    c(SET, Kind::DefaultButton, [372, 11, 82, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 82, 28], "취소"),
    c(0, Kind::Section, [30, 22, 160, 16], "표마당 목록"),
    c(LOOKS, Kind::List, [30, 44, 160, 250], ""),
    c(0, Kind::Section, [204, 22, 146, 16], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [204, 44, 146, 120], ""),
    c(0, Kind::Section, [204, 178, 146, 16], "적용 대상"),
    c(PART, Kind::Check, [212, 200, 130, 20], "테두리(&B)"),
    c(PART + 1, Kind::Check, [212, 224, 130, 20], "제목 줄(&T)"),
    c(PART + 2, Kind::Check, [212, 248, 130, 20], "첫째 칸(&F)"),
    c(PART + 3, Kind::Check, [212, 272, 130, 20], "줄 무늬(&R)"),
];

struct State {
    result: Cell<Option<TableLook>>,
}

/// Shows 표마당; returns the look to give the table for 설정.
pub(crate) fn choose_table_look(owner: HWND) -> Option<TableLook> {
    let state = State { result: Cell::new(None) };
    let template = hd::template("표마당", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

/// `look` without the parts whose 적용 대상 box is clear. Without 테두리 the table keeps plain black
/// lines unless the look itself has none.
pub(crate) fn masked(look: TableLook, parts: [bool; 4]) -> TableLook {
    [
        if parts[0] { look[0] } else { BLACK },
        look[1].filter(|_| parts[1]),
        look[2].filter(|_| parts[2]),
        look[3].filter(|_| parts[3]),
    ]
}

/// The fill of the cell at (`row`, `column`) under `look`, as the engine applies it.
pub(crate) fn cell_fill(look: TableLook, row: u16, column: u16) -> Option<[u8; 3]> {
    if row == 0 && look[1].is_some() {
        look[1]
    } else if column == 0 && look[2].is_some() {
        look[2]
    } else if row % 2 == 0 {
        look[3]
    } else {
        None
    }
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn chosen(window: HWND) -> TableLook {
    let row = unsafe { GetDlgItem(Some(window), i32::from(LOOKS)) }
        .map_or(0, |list| unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0);
    let look = TABLE_LOOKS[usize::try_from(row).unwrap_or(0).min(TABLE_LOOKS.len() - 1)].1;
    let part = |index: u16| unsafe { IsDlgButtonChecked(window, i32::from(PART + index)) } == BST_CHECKED.0;
    masked(look, [part(0), part(1), part(2), part(3)])
}

fn repaint_preview(window: HWND) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let _ = unsafe { InvalidateRect(Some(control), None, true) };
    }
}

fn brush(color: [u8; 3]) -> HBRUSH {
    unsafe { CreateSolidBrush(COLORREF(u32::from_le_bytes([color[0], color[1], color[2], 0]))) }
}

/// A five-row, four-column table in the chosen look.
fn draw_preview(item: &DRAWITEMSTRUCT, look: TableLook) {
    const ROWS: i32 = 5;
    const COLUMNS: i32 = 4;
    let (hdc, area) = (item.hDC, item.rcItem);
    unsafe {
        FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = brush([208, 208, 208]);
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let (left, top) = (area.left + 12, area.top + 12);
    let (width, height) = ((area.right - area.left - 24) / COLUMNS, (area.bottom - area.top - 24) / ROWS);
    let line = look[0].map(brush);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let cell = RECT {
                left: left + column * width, top: top + row * height,
                right: left + (column + 1) * width + 1, bottom: top + (row + 1) * height + 1,
            };
            unsafe {
                if let Some(color) = cell_fill(look, row as u16, column as u16) {
                    let fill = brush(color);
                    FillRect(hdc, &cell, fill);
                    let _ = DeleteObject(HGDIOBJ(fill.0));
                }
                if let Some(line) = line {
                    FrameRect(hdc, &cell, line);
                }
            }
        }
    }
    if let Some(line) = line {
        let _ = unsafe { DeleteObject(HGDIOBJ(line.0)) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LOOKS)) } {
            for (name, _) in TABLE_LOOKS {
                let row: Vec<u16> = name.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
            }
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
        for index in 0..4 {
            let _ = unsafe { CheckDlgButton(window, i32::from(PART + index), BST_CHECKED) };
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            draw_preview(item, chosen(window));
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        // LBN_DBLCLK applies the look, as a double click does in Hangul's lists.
        (SET, 0) | (LOOKS, 2) => {
            state.result.set(Some(chosen(window)));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        // LBN_SELCHANGE, or a 적용 대상 box.
        (LOOKS, 1) => repaint_preview(window),
        (id, 0) if (PART..PART + 4).contains(&id) => repaint_preview(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_parts_drop_their_fill_and_keep_plain_lines() {
        let look = TABLE_LOOKS[7].1;
        assert_eq!(masked(look, [true; 4]), look);
        assert_eq!(masked(look, [false, false, true, true]), [BLACK, None, look[2], None]);
        assert_eq!(masked(TABLE_LOOKS[9].1, [false, true, true, false]), [BLACK, Some([217, 217, 217]), None, None]);
    }

    #[test]
    fn fills_follow_the_first_row_then_the_first_column_then_the_bands() {
        let look = [BLACK, Some([1, 1, 1]), Some([2, 2, 2]), Some([3, 3, 3])];
        assert_eq!(cell_fill(look, 0, 0), Some([1, 1, 1]));
        assert_eq!(cell_fill(look, 3, 0), Some([2, 2, 2]));
        assert_eq!(cell_fill(look, 2, 1), Some([3, 3, 3]));
        assert_eq!(cell_fill(look, 1, 1), None);
        assert_eq!(cell_fill(TABLE_LOOKS[0].1, 0, 0), None);
    }
}
