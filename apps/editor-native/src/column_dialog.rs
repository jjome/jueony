//! Hangul 2024's 단 설정 dialog: the common shapes, 단 종류, 단 개수, 단 방향, 구분선 and
//! 너비 및 간격, with a preview. Jueony keeps equal-width ordinary columns, so the choices it
//! cannot store (배분·평행 다단, 오른쪽부터·맞쪽, unequal widths, 구분선) are shown greyed.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckRadioButton, DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// 하나, 둘, 셋, 왼쪽, 오른쪽.
const SHAPE: u16 = 3300;
const KIND: u16 = 3310;
const COUNT: u16 = 3320;
const DIRECTION: u16 = 3330;
const SAME_WIDTH: u16 = 3340;
const DIVIDER: u16 = 3341;
const GAP: u16 = 3350;
const PREVIEW: u16 = 3360;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// HWPUNIT per millimetre.
const UNITS_PER_MM: f64 = 7200.0 / 25.4;

static LAYOUT: Layout = Layout {
    width: 470,
    height: 392,
    controls: &CONTROLS,
    decor: &[Decor::Frame([14, 14, 356, 334])],
};

static CONTROLS: [Control; 31] = [
    c(SET, Kind::DefaultButton, [380, 14, 77, 25], "설정(&D)"),
    c(CANCEL, Kind::Button, [380, 46, 77, 25], "취소"),
    c(0, Kind::Section, [24, 22, 336, 16], "자주 쓰이는 모양"),
    c(SHAPE, Kind::OwnerButton, [34, 44, 46, 38], ""),
    c(SHAPE + 1, Kind::OwnerButton, [98, 44, 46, 38], ""),
    c(SHAPE + 2, Kind::OwnerButton, [162, 44, 46, 38], ""),
    off(SHAPE + 3, Kind::OwnerButton, [226, 44, 46, 38], ""),
    off(SHAPE + 4, Kind::OwnerButton, [290, 44, 46, 38], ""),
    c(0, Kind::Caption, [34, 84, 46, 16], "하나"),
    c(0, Kind::Caption, [98, 84, 46, 16], "둘"),
    c(0, Kind::Caption, [162, 84, 46, 16], "셋"),
    off(0, Kind::Caption, [226, 84, 46, 16], "왼쪽"),
    off(0, Kind::Caption, [290, 84, 46, 16], "오른쪽"),
    c(0, Kind::Section, [24, 110, 336, 16], "단 종류"),
    c(KIND, Kind::Radio, [36, 132, 90, 20], "일반 다단"),
    off(KIND + 1, Kind::Radio, [140, 132, 90, 20], "배분 다단"),
    off(KIND + 2, Kind::Radio, [244, 132, 90, 20], "평행 다단"),
    c(0, Kind::Label, [36, 166, 56, 20], "단 개수"),
    field(COUNT, [96, 167, 40, 18], ""),
    c(COUNT + SPIN, Kind::Spin, [140, 163, 15, 25], ""),
    c(0, Kind::Label, [36, 196, 56, 20], "단 방향"),
    c(DIRECTION, Kind::Radio, [96, 196, 80, 20], "왼쪽부터"),
    off(DIRECTION + 1, Kind::Radio, [180, 196, 90, 20], "오른쪽부터"),
    off(DIRECTION + 2, Kind::Radio, [276, 196, 60, 20], "맞쪽"),
    off(SAME_WIDTH, Kind::Check, [36, 224, 120, 20], "너비 같게"),
    off(DIVIDER, Kind::Check, [180, 224, 120, 20], "구분선 넣기"),
    c(0, Kind::Section, [24, 254, 336, 16], "너비 및 간격"),
    c(0, Kind::Label, [36, 280, 56, 20], "간격"),
    field(GAP, [96, 281, 44, 18], "mm"),
    c(GAP + SPIN, Kind::Spin, [169, 277, 15, 25], ""),
    c(PREVIEW, Kind::OwnerStatic, [200, 274, 160, 66], ""),
];

struct State {
    result: Cell<Option<(u8, u32)>>,
    initial: (u8, u32),
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Shows 단 설정 on the current `count` and `gap` (HWPUNIT); returns the chosen pair for 설정.
pub(crate) fn choose_columns(owner: HWND, count: u8, gap: u32) -> Option<(u8, u32)> {
    let state = State { result: Cell::new(None), initial: (count, gap) };
    let template = hd::template("단 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

/// The column count typed: 1 to 255.
pub(crate) fn parse_count(text: &str) -> Option<u8> {
    text.trim().parse::<u8>().ok().filter(|count| *count >= 1)
}

/// The gap typed in millimetres, in HWPUNIT, within what a section can store.
pub(crate) fn parse_gap(text: &str) -> Option<u32> {
    let mm = text.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|mm| mm.is_finite() && *mm >= 0.0)?;
    let units = (mm * UNITS_PER_MM).round();
    (units <= f64::from(i16::MAX)).then_some(units as u32)
}

/// The gap field's text: millimetres to 0.1 mm, or Hangul's 8.0 mm when there is no gap yet.
fn gap_text(gap: u32) -> String {
    let mm = if gap == 0 { 8.0 } else { f64::from(gap) / UNITS_PER_MM };
    format!("{mm:.1}")
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn repaint(window: HWND, id: u16) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { InvalidateRect(Some(control), None, true) };
    }
}

/// Marks the common shape matching the count and redraws the preview.
fn refresh(window: HWND) {
    for index in 0..3_u16 {
        repaint(window, SHAPE + index);
    }
    repaint(window, PREVIEW);
}

/// `count` equal columns with `gap` between them inside `area`, as thin lines of text.
fn draw_columns(hdc: windows::Win32::Graphics::Gdi::HDC, area: RECT, count: u8, gap_fraction: f32, enabled: bool) {
    let count = count.clamp(1, 12);
    let width = (area.right - area.left) as f32;
    let gap = if count > 1 { width * gap_fraction } else { 0.0 };
    let column = (width - gap * f32::from(count - 1)) / f32::from(count);
    let ink = unsafe { CreateSolidBrush(COLORREF(if enabled { 0x0080_8080 } else { 0x00C8_C8C8 })) };
    unsafe {
        for index in 0..count {
            let left = area.left as f32 + f32::from(index) * (column + gap);
            let mut y = area.top;
            while y + 2 <= area.bottom {
                let line = RECT { left: left as i32, top: y, right: (left + column) as i32, bottom: y + 1 };
                FillRect(hdc, &line, ink);
                y += 4;
            }
        }
        let _ = DeleteObject(HGDIOBJ(ink.0));
    }
}

fn draw_item(window: HWND, item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as u16;
    let area = item.rcItem;
    let hdc = item.hDC;
    if (SHAPE..SHAPE + 5).contains(&id) {
        let index = id - SHAPE;
        let enabled = index < 3;
        let pressed = enabled && parse_count(&text(window, COUNT)) == Some(index as u8 + 1)
            || (item.itemState.0 & ODS_SELECTED.0) != 0;
        unsafe {
            let face = CreateSolidBrush(COLORREF(if pressed { 0x00F3_E5D9 } else { 0x00FF_FFFF }));
            FillRect(hdc, &area, face);
            let _ = DeleteObject(HGDIOBJ(face.0));
            let edge = CreateSolidBrush(COLORREF(if pressed { 0x00D7_9A4A } else { 0x00D0_D0D0 }));
            FrameRect(hdc, &area, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
        }
        let page = RECT { left: area.left + 10, top: area.top + 6, right: area.right - 10, bottom: area.bottom - 6 };
        match index {
            3 | 4 => {
                // 왼쪽 and 오른쪽: two columns, the narrow one on that side.
                let split = if index == 3 { 0.35 } else { 0.65 };
                let middle = page.left + ((page.right - page.left) as f32 * split) as i32;
                draw_columns(hdc, RECT { right: middle - 2, ..page }, 1, 0.0, enabled);
                draw_columns(hdc, RECT { left: middle + 2, ..page }, 1, 0.0, enabled);
            }
            _ => draw_columns(hdc, page, index as u8 + 1, 0.12, enabled),
        }
        return true;
    }
    if id == PREVIEW {
        unsafe {
            FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
            FrameRect(hdc, &area, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
        }
        let count = parse_count(&text(window, COUNT)).unwrap_or(1);
        // The gap as a share of a 150 mm body, Hangul's default A4 text width.
        let gap = parse_gap(&text(window, GAP)).map_or(0.05, |units| (units as f32 / UNITS_PER_MM as f32 / 150.0).min(0.3));
        let page = RECT { left: area.left + 10, top: area.top + 8, right: area.right - 10, bottom: area.bottom - 8 };
        draw_columns(hdc, page, count, gap, true);
        return true;
    }
    false
}

fn accept(window: HWND, state: &State) {
    let Some(count) = parse_count(&text(window, COUNT)) else { return focus(window, COUNT) };
    let typed = text(window, GAP);
    // A gap left as shown keeps its exact stored value; the field rounds it to 0.1 mm.
    let gap = if count == 1 { Some(0) } else if typed == gap_text(state.initial.1) && state.initial.1 != 0 { Some(state.initial.1) } else { parse_gap(&typed) };
    let Some(gap) = gap else { return focus(window, GAP) };
    state.result.set(Some((count, gap)));
    let _ = unsafe { EndDialog(window, SET as isize) };
}

fn focus(window: HWND, id: u16) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(control)) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        let _ = unsafe { CheckRadioButton(window, i32::from(KIND), i32::from(KIND + 2), i32::from(KIND)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(DIRECTION), i32::from(DIRECTION + 2), i32::from(DIRECTION)) };
        let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(SAME_WIDTH), windows::Win32::UI::Controls::BST_CHECKED) };
        let (count, gap) = state.initial;
        set_text(window, COUNT, &count.max(1).to_string());
        set_text(window, GAP, &gap_text(gap));
        refresh(window);
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw_item(window, item) {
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
            (SET, 0) => {
                accept(window, state);
                1
            }
            (id, 0) if (SHAPE..SHAPE + 3).contains(&id) => {
                set_text(window, COUNT, &(id - SHAPE + 1).to_string());
                refresh(window);
                1
            }
            (COUNT | GAP, EN_CHANGE) => {
                refresh(window);
                1
            }
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_count, parse_gap};

    #[test]
    fn counts_and_gaps_are_what_a_section_can_store() {
        assert_eq!(parse_count(" 3 "), Some(3));
        assert_eq!(parse_count("0"), None);
        assert_eq!(parse_count("300"), None);
        assert_eq!(parse_gap("8.0"), Some(2268));
        assert_eq!(parse_gap("8 mm"), Some(2268));
        assert_eq!(parse_gap("0"), Some(0));
        assert_eq!(parse_gap("-1"), None);
        assert_eq!(parse_gap("200"), None);
    }
}
