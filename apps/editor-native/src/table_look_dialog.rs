//! 표마당: Jueony's own table designs with a preview, 적용할 서식 (테두리, 글자/문단 모양, 셀 배경,
//! 회색조) and 적용 대상 (제목 줄, 마지막 줄, 첫째 칸, 마지막 칸).

use std::cell::Cell;

use jueony_editor_native::cell_looks::{GalleryPart, TableBorder, TableGallery};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ,
    InvalidateRect, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

pub(crate) type TableLook = TableGallery;

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LOOKS: u16 = 3940;
const PREVIEW: u16 = 3941;
/// 적용할 서식: 테두리, 글자/문단 모양, 셀 배경, 회색조, then 처음 값으로.
const PARTS: u16 = 3950;
const PARTS_RESET: u16 = 3954;
/// 적용 대상: 제목 줄, 마지막 줄, 첫째 칸, 마지막 칸, then 처음 값으로.
const TARGETS: u16 = 3960;
const TARGETS_RESET: u16 = 3964;
const FIRST_PARTS: [bool; 4] = [true, true, true, false];
const FIRST_TARGETS: [bool; 4] = [true, false, false, false];
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// A colour family: its name, the strong, middle and pale shades.
const FAMILIES: [(&str, [[u8; 3]; 3]); 6] = [
    ("먹색", [[64, 64, 64], [166, 166, 166], [237, 237, 237]]),
    ("파랑", [[31, 78, 140], [126, 170, 214], [224, 236, 248]]),
    ("초록", [[46, 110, 62], [142, 192, 148], [228, 242, 229]]),
    ("주황", [[190, 90, 24], [240, 178, 122], [253, 236, 220]]),
    ("자주", [[118, 48, 110], [196, 146, 190], [244, 230, 242]]),
    ("청록", [[18, 110, 116], [124, 190, 194], [222, 241, 242]]),
];
/// The ways a family is laid on a table.
const STYLES: [&str; 8] = ["제목 강조", "가로 줄무늬", "세로 줄무늬", "가로선만", "옅은 제목", "줄 강조", "칸 강조", "굵은 테두리"];
const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [255; 3];
const NONE: TableBorder = TableBorder { kind: 0, width: 0, color: BLACK };

/// How many designs the list holds: 기본 모양, 선 없음 and every style in every family.
pub(crate) const LOOK_COUNT: usize = 2 + STYLES.len() * FAMILIES.len();

fn solid(width: u8, color: [u8; 3]) -> TableBorder {
    TableBorder { kind: 1, width, color }
}

/// The name and design of one list row; 적용할 서식 and 적용 대상 are left at their first values.
pub(crate) fn look(index: usize) -> (String, TableLook) {
    let plain = GalleryPart::default();
    let bold = GalleryPart { bold: true, ..plain };
    let head = GalleryPart { bold: true, centred: true, ..plain };
    let mut design = TableGallery {
        outer: solid(1, BLACK), horizontal: solid(1, BLACK), vertical: solid(1, BLACK), divider: solid(1, BLACK),
        header: plain, last_row: plain, first_column: plain, last_column: plain, body: plain, band_rows: None, band_columns: None,
        targets: FIRST_TARGETS, borders: FIRST_PARTS[0], shapes: FIRST_PARTS[1], fills: FIRST_PARTS[2], grey: FIRST_PARTS[3],
    };
    if index == 0 {
        return ("기본 모양".to_owned(), design);
    }
    if index == 1 {
        (design.outer, design.horizontal, design.vertical, design.divider) = (NONE, NONE, NONE, NONE);
        return ("선 없음 (투명 선)".to_owned(), design);
    }
    let (family, [strong, middle, pale]) = FAMILIES[((index - 2) % FAMILIES.len()).min(FAMILIES.len() - 1)];
    let style = ((index - 2) / FAMILIES.len()).min(STYLES.len() - 1);
    let filled = |part: GalleryPart, fill: [u8; 3], text: [u8; 3]| GalleryPart { fill: Some(fill), text, ..part };
    let edges = solid(1, middle);
    (design.outer, design.horizontal, design.vertical, design.divider) = (edges, edges, edges, solid(5, strong));
    design.last_row = filled(bold, pale, strong);
    design.first_column = filled(bold, pale, strong);
    design.last_column = filled(bold, pale, strong);
    match style {
        0 => design.header = filled(head, strong, WHITE),
        1 => {
            design.header = filled(head, strong, WHITE);
            design.band_rows = Some(pale);
            design.last_row = filled(bold, middle, BLACK);
            design.first_column = bold;
            design.last_column = bold;
        }
        2 => {
            design.header = filled(head, strong, WHITE);
            design.band_columns = Some(pale);
            design.horizontal = NONE;
            design.first_column = bold;
            design.last_column = bold;
        }
        3 => {
            design.header = GalleryPart { text: strong, ..head };
            (design.outer, design.vertical) = (solid(7, strong), NONE);
            design.last_row = GalleryPart { text: strong, ..bold };
            design.first_column = bold;
            design.last_column = bold;
        }
        4 => design.header = filled(head, pale, strong),
        5 => {
            design.header = filled(head, strong, WHITE);
            design.band_rows = Some(pale);
            (design.vertical, design.horizontal) = (NONE, NONE);
            design.last_row = filled(bold, strong, WHITE);
            design.first_column = bold;
            design.last_column = bold;
        }
        6 => {
            design.header = filled(head, middle, BLACK);
            design.first_column = filled(bold, strong, WHITE);
            design.last_column = filled(bold, middle, BLACK);
        }
        _ => {
            design.header = filled(head, pale, BLACK);
            design.outer = solid(10, strong);
            design.divider = TableBorder { kind: 8, width: 7, color: strong };
        }
    }
    (format!("{} - {family}", STYLES[style]), design)
}

static LAYOUT: Layout = Layout {
    width: 560,
    height: 404,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 10, 436, 382])],
};

static CONTROLS: [Control; 18] = [
    c(SET, Kind::DefaultButton, [464, 11, 82, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [464, 46, 82, 28], "취소"),
    c(0, Kind::Section, [30, 22, 180, 16], "표마당 목록"),
    c(LOOKS, Kind::List, [30, 44, 180, 334], ""),
    c(0, Kind::Section, [224, 22, 216, 16], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [224, 44, 216, 146], ""),
    c(0, Kind::Section, [224, 202, 104, 16], "적용할 서식"),
    c(PARTS, Kind::Check, [230, 224, 100, 20], "테두리(&B)"),
    c(PARTS + 1, Kind::Check, [230, 248, 106, 20], "글자/문단 모양"),
    c(PARTS + 2, Kind::Check, [230, 272, 100, 20], "셀 배경(&C)"),
    c(PARTS + 3, Kind::Check, [230, 296, 100, 20], "회색조(&G)"),
    c(PARTS_RESET, Kind::Button, [230, 326, 92, 24], "처음 값으로"),
    c(0, Kind::Section, [342, 202, 98, 16], "적용 대상"),
    c(TARGETS, Kind::Check, [348, 224, 90, 20], "제목 줄(&T)"),
    c(TARGETS + 1, Kind::Check, [348, 248, 90, 20], "마지막 줄(&L)"),
    c(TARGETS + 2, Kind::Check, [348, 272, 90, 20], "첫째 칸(&F)"),
    c(TARGETS + 3, Kind::Check, [348, 296, 90, 20], "마지막 칸(&N)"),
    c(TARGETS_RESET, Kind::Button, [348, 326, 92, 24], "처음 값으로"),
];

struct State {
    result: Cell<Option<TableLook>>,
}

/// Shows 표마당; returns the design to give the table for 설정.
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

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn ticked(window: HWND, first: u16) -> [bool; 4] {
    [0, 1, 2, 3].map(|index| unsafe { IsDlgButtonChecked(window, i32::from(first + index)) } == BST_CHECKED.0)
}

fn tick(window: HWND, first: u16, values: [bool; 4]) {
    for (index, on) in values.into_iter().enumerate() {
        let _ = unsafe { CheckDlgButton(window, i32::from(first) + index as i32, if on { BST_CHECKED } else { BST_UNCHECKED }) };
    }
}

fn chosen(window: HWND) -> TableLook {
    let row = unsafe { GetDlgItem(Some(window), i32::from(LOOKS)) }
        .map_or(0, |list| unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0);
    let design = look(usize::try_from(row).unwrap_or(0).min(LOOK_COUNT - 1)).1;
    let [borders, shapes, fills, grey] = ticked(window, PARTS);
    TableGallery { borders, shapes, fills, grey, targets: ticked(window, TARGETS), ..design }
}

fn repaint_preview(window: HWND) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let _ = unsafe { InvalidateRect(Some(control), None, true) };
    }
}

fn tint([r, g, b]: [u8; 3], grey: bool) -> [u8; 3] {
    if grey { [((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000) as u8; 3] } else { [r, g, b] }
}

fn colour([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from_le_bytes([r, g, b, 0]))
}

/// The part a cell of the preview's table takes; `None` keeps it plain.
fn part(look: &TableLook, rows: usize, columns: usize, row: usize, column: usize) -> Option<GalleryPart> {
    let choose = |target: usize, part: GalleryPart| look.targets[target].then_some(part);
    if row == 0 {
        choose(0, look.header)
    } else if row + 1 == rows {
        choose(1, look.last_row)
    } else if column == 0 {
        choose(2, look.first_column)
    } else if column + 1 == columns {
        choose(3, look.last_column)
    } else {
        let mut body = look.body;
        if (row - 1) % 2 == 0 {
            body.fill = look.band_rows.or(body.fill);
        }
        if column % 2 == 0 {
            body.fill = look.band_columns.or(body.fill);
        }
        Some(body)
    }
}

/// A five-row, five-column table in the chosen design over a plain one.
fn draw_preview(item: &DRAWITEMSTRUCT, look: &TableLook) {
    const ROWS: usize = 5;
    const COLUMNS: usize = 5;
    let (hdc, area) = (item.hDC, item.rcItem);
    unsafe {
        FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreateSolidBrush(colour([208; 3]));
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        SetBkMode(hdc, TRANSPARENT);
    }
    let (left, top) = (area.left + 12, area.top + 12);
    let (width, height) = ((area.right - area.left - 24) / COLUMNS as i32, (area.bottom - area.top - 24) / ROWS as i32);
    let at = |row: usize, column: usize| (left + column as i32 * width, top + row as i32 * height);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let shown = part(look, ROWS, COLUMNS, row, column);
            let (x, y) = at(row, column);
            let mut cell = RECT { left: x, top: y, right: x + width, bottom: y + height };
            if let Some(fill) = shown.and_then(|part| part.fill).filter(|_| look.fills) {
                unsafe {
                    let brush = CreateSolidBrush(colour(tint(fill, look.grey)));
                    FillRect(hdc, &cell, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }
            }
            let text = shown.filter(|_| look.shapes).map_or(BLACK, |part| part.text);
            let mut sample: Vec<u16> = "가나".encode_utf16().collect();
            unsafe {
                SetTextColor(hdc, colour(tint(text, look.grey)));
                DrawTextW(hdc, &mut sample, &mut cell, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }
        }
    }
    let plain = solid(1, BLACK);
    let draw = |from: (i32, i32), to: (i32, i32), line: TableBorder| {
        crate::paragraph_shape_dialog::draw_side(hdc, from, to, (line.kind, line.width, tint(line.color, look.grey && look.borders)), 1.0);
    };
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let dressed = look.borders && part(look, ROWS, COLUMNS, row, column).is_some();
            let (x, y) = at(row, column);
            let level = |edge: usize| match edge {
                0 | ROWS => look.outer,
                edge if edge == 1 || edge + 1 == ROWS => look.divider,
                _ => look.horizontal,
            };
            let upright = |edge: usize| if edge == 0 || edge == COLUMNS { look.outer } else { look.vertical };
            let pen = |line: TableBorder| if dressed { line } else { plain };
            if dressed || row == 0 {
                draw((x, y), (x + width, y), pen(level(row)));
            }
            if dressed || column == 0 {
                draw((x, y), (x, y + height), pen(upright(column)));
            }
            draw((x, y + height), (x + width, y + height), pen(level(row + 1)));
            draw((x + width, y), (x + width, y + height), pen(upright(column + 1)));
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LOOKS)) } {
            for index in 0..LOOK_COUNT {
                let row: Vec<u16> = look(index).0.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
            }
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
        tick(window, PARTS, FIRST_PARTS);
        tick(window, TARGETS, FIRST_TARGETS);
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            draw_preview(item, &chosen(window));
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
        // LBN_DBLCLK applies the design, as a double click does in Hangul's lists.
        (SET, 0) | (LOOKS, 2) => {
            state.result.set(Some(chosen(window)));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (PARTS_RESET, 0) => {
            tick(window, PARTS, FIRST_PARTS);
            repaint_preview(window);
        }
        (TARGETS_RESET, 0) => {
            tick(window, TARGETS, FIRST_TARGETS);
            repaint_preview(window);
        }
        // LBN_SELCHANGE, or one of the boxes.
        (LOOKS, 1) => repaint_preview(window),
        (id, 0) if (PARTS..PARTS + 4).contains(&id) || (TARGETS..TARGETS + 4).contains(&id) => repaint_preview(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_has_its_own_name() {
        let mut names: Vec<String> = (0..LOOK_COUNT).map(|index| look(index).0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LOOK_COUNT);
    }
}
