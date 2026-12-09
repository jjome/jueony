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

// Positions follow Hangul 2024's 단 설정 (617 x 650 with its title bar), read from its
// accessibility tree.
static LAYOUT: Layout = Layout {
    width: 615,
    height: 619,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 498, 553])],
};

static CONTROLS: [Control; 53] = [
    c(SET, Kind::DefaultButton, [524, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [524, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 467, 16], "단 종류"),
    c(KIND, Kind::Radio, [42, 45, 76, 20], "일반 단(&C)"),
    off(KIND + 1, Kind::Radio, [125, 45, 76, 20], "배분 단(&A)"),
    off(KIND + 2, Kind::Radio, [208, 45, 76, 20], "평행 단(&P)"),
    c(0, Kind::Section, [32, 73, 467, 16], "자주 쓰이는 모양"),
    c(SHAPE, Kind::OwnerButton, [61, 97, 46, 38], ""),
    c(SHAPE + 1, Kind::OwnerButton, [151, 97, 46, 38], ""),
    c(SHAPE + 2, Kind::OwnerButton, [241, 97, 46, 38], ""),
    off(SHAPE + 3, Kind::OwnerButton, [331, 97, 46, 38], ""),
    off(SHAPE + 4, Kind::OwnerButton, [421, 97, 46, 38], ""),
    c(0, Kind::Caption, [42, 139, 84, 16], "하나"),
    c(0, Kind::Caption, [132, 139, 84, 16], "둘"),
    c(0, Kind::Caption, [222, 139, 84, 16], "셋"),
    off(0, Kind::Caption, [312, 139, 84, 16], "왼쪽"),
    off(0, Kind::Caption, [402, 139, 84, 16], "오른쪽"),
    c(0, Kind::Label, [42, 167, 40, 20], "단 개수"),
    field(COUNT, [89, 168, 64, 18], ""),
    c(COUNT + SPIN, Kind::Spin, [160, 164, 15, 25], ""),
    c(0, Kind::Section, [32, 198, 201, 16], "구분선"),
    off(DIVIDER, Kind::Check, [42, 219, 120, 20], "구분선 넣기(&F)"),
    c(0, Kind::Label, [62, 243, 24, 20], "종류"),
    off(3342, Kind::Combo, [90, 241, 127, 23], ""),
    c(0, Kind::Label, [62, 273, 24, 20], "굵기"),
    off(3343, Kind::Combo, [90, 271, 127, 23], ""),
    c(0, Kind::Label, [62, 303, 24, 20], "색"),
    off(3344, Kind::Combo, [90, 301, 127, 23], ""),
    c(0, Kind::Label, [252, 200, 60, 20], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [252, 228, 246, 132], ""),
    c(0, Kind::Section, [32, 366, 269, 16], "너비 및 간격"),
    c(0, Kind::Label, [42, 390, 40, 20], "단 번호"),
    off(0, Kind::Label, [119, 390, 30, 20], "너비"),
    c(0, Kind::Label, [215, 390, 30, 20], "간격"),
    c(0, Kind::Label, [57, 420, 12, 20], "1"),
    Control { enabled: false, ..field(3351, [89, 421, 44, 18], "mm") },
    off(3351 + SPIN, Kind::Spin, [162, 417, 15, 25], ""),
    field(GAP, [186, 421, 44, 18], "mm"),
    c(GAP + SPIN, Kind::Spin, [259, 417, 15, 25], ""),
    Control { enabled: false, ..field(3352, [89, 451, 44, 18], "mm") },
    Control { enabled: false, ..field(3353, [186, 451, 44, 18], "mm") },
    Control { enabled: false, ..field(3354, [89, 481, 44, 18], "mm") },
    Control { enabled: false, ..field(3355, [186, 481, 44, 18], "mm") },
    off(SAME_WIDTH, Kind::Check, [42, 507, 160, 20], "단 너비 동일하게(&E)"),
    c(0, Kind::Section, [322, 366, 177, 16], "단 방향"),
    c(DIRECTION, Kind::Radio, [332, 387, 100, 20], "왼쪽부터(&N)"),
    c(DIRECTION + 1, Kind::Radio, [332, 411, 110, 20], "오른쪽부터(&G)"),
    c(DIRECTION + 2, Kind::Radio, [332, 435, 80, 20], "맞쪽(&I)"),
    c(0, Kind::Label, [30, 537, 56, 20], "적용 범위"),
    off(3345, Kind::Combo, [88, 535, 145, 23], ""),
    c(0, Kind::Label, [30, 572, 82, 23], "대화 상자 설정"),
    c(0x73F0, Kind::Combo, [114, 572, 332, 23], ""),
    off(0x73F1, Kind::Button, [452, 572, 46, 23], "구성..."),
];

thread_local! {
    /// Whether 구분선 넣기 can be chosen and the line it starts with; `None` keeps it greyed.
    static DIVIDER_OFFER: Cell<Option<Option<(u8, u8, u32)>>> = const { Cell::new(None) };
    /// 구분선 넣기 as 설정 left it.
    static DIVIDER_CHOICE: Cell<Option<Option<(u8, u8, u32)>>> = const { Cell::new(None) };
    /// 단 방향 as the document has it (0 왼쪽부터, 1 오른쪽부터, 2 맞쪽) and as 설정 left it.
    static DIRECTION_OFFER: Cell<u8> = const { Cell::new(0) };
    static DIRECTION_CHOICE: Cell<Option<u8>> = const { Cell::new(None) };
}

/// The line kinds 종류 lists, in the engine's order from 1.
const LINE_KINDS: [&str; 5] = ["실선", "파선", "점선", "일점쇄선", "이점쇄선"];
/// The widths 굵기 lists, in the engine's order from 0.
const LINE_WIDTHS: [&str; 16] = [
    "0.1 mm", "0.12 mm", "0.15 mm", "0.2 mm", "0.25 mm", "0.3 mm", "0.4 mm", "0.5 mm", "0.6 mm", "0.7 mm", "1.0 mm", "1.5 mm",
    "2.0 mm", "3.0 mm", "4.0 mm", "5.0 mm",
];
/// The colours 색 lists, as 0x00BBGGRR.
const LINE_COLOURS: [(&str, u32); 6] =
    [("검정", 0), ("회색", 0x0080_8080), ("빨강", 0x0000_00FF), ("파랑", 0x00FF_0000), ("초록", 0x0000_8000), ("주황", 0x0000_80FF)];

/// The line the 구분선 rows show now, when 구분선 넣기 is ticked.
fn chosen_line(window: HWND) -> Option<(u8, u8, u32)> {
    if unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(DIVIDER)) } != 1 {
        return None;
    }
    let kind = hd::combo_selection(window, 3342).unwrap_or(0) as u8 + 1;
    let width = hd::combo_selection(window, 3343).unwrap_or(1) as u8;
    let colour = hd::combo_selection(window, 3344).and_then(|index| LINE_COLOURS.get(index)).map_or(0, |(_, colour)| *colour);
    Some((kind, width, colour))
}

/// The 구분선 rows can be chosen while 구분선 넣기 is ticked.
fn enable_line_rows(window: HWND) {
    let on = unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(DIVIDER)) } == 1;
    for id in [3342_u16, 3343, 3344] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
        }
    }
}

/// Lets the next dialog start with this 단 방향.
pub(crate) fn offer_direction(current: u8) {
    DIRECTION_OFFER.set(current.min(2));
    DIRECTION_CHOICE.set(None);
}

/// 단 방향 as the last dialog's 설정 left it; `None` when cancelled.
pub(crate) fn take_direction() -> Option<u8> {
    DIRECTION_CHOICE.take()
}

/// Lets the next dialog offer 구분선 넣기, showing the line `current` holds.
pub(crate) fn offer_divider(current: Option<Option<(u8, u8, u32)>>) {
    DIVIDER_OFFER.set(current);
    DIVIDER_CHOICE.set(None);
}

/// 구분선 넣기 as the last dialog's 설정 left it; `None` when it was not offered or cancelled.
pub(crate) fn take_divider() -> Option<Option<(u8, u8, u32)>> {
    DIVIDER_CHOICE.take()
}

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
    DIRECTION_CHOICE.set((0..3_u8).find(|side| unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(DIRECTION + u16::from(*side))) } == 1));
    if DIVIDER_OFFER.get().is_some() {
        DIVIDER_CHOICE.set(Some(chosen_line(window)));
    }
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
        let _ = unsafe { CheckRadioButton(window, i32::from(DIRECTION), i32::from(DIRECTION + 2), i32::from(DIRECTION + u16::from(DIRECTION_OFFER.get()))) };
        let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(SAME_WIDTH), windows::Win32::UI::Controls::BST_CHECKED) };
        let (count, gap) = state.initial;
        set_text(window, COUNT, &count.max(1).to_string());
        set_text(window, GAP, &gap_text(gap));
        hd::fill_settings_row(window);
        let line = DIVIDER_OFFER.get().flatten();
        if let Some(on) = DIVIDER_OFFER.get().map(|line| line.is_some()) {
            if let Ok(check) = unsafe { GetDlgItem(Some(window), i32::from(DIVIDER)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(check, true) };
            }
            let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(DIVIDER), windows::Win32::UI::Controls::DLG_BUTTON_CHECK_STATE(u32::from(on))) };
        }
        let (kind, width, colour) = line.unwrap_or((1, 1, 0));
        hd::fill_combo(window, 3342, &LINE_KINDS, usize::from(kind.clamp(1, 5) - 1));
        hd::fill_combo(window, 3343, &LINE_WIDTHS, usize::from(width.min(15)));
        let names: Vec<&str> = LINE_COLOURS.iter().map(|(name, _)| *name).collect();
        hd::fill_combo(window, 3344, &names, LINE_COLOURS.iter().position(|(_, have)| *have == colour).unwrap_or(0));
        enable_line_rows(window);
        hd::fill_combo(window, 3345, &["현재 구역"], 0);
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
            (DIVIDER, 0) => {
                enable_line_rows(window);
                0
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
