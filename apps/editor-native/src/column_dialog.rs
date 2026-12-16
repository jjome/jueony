//! Hangul 2024's 단 설정 dialog: the common shapes, 단 종류, 단 개수, 단 방향, 구분선 and
//! 너비 및 간격, with a preview. 단별 너비 can be typed for two or three columns; the
//! 적용 범위 row stays greyed; 대화 상자 설정 keeps named sets of the rest (`dialog_presets`).

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckRadioButton, DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::dialog_presets as presets;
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

static CONTROLS: [Control; 55] = [
    c(SET, Kind::DefaultButton, [524, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [524, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 467, 16], "단 종류"),
    c(KIND, Kind::Radio, [42, 45, 76, 20], "일반 단(&C)"),
    c(KIND + 1, Kind::Radio, [125, 45, 76, 20], "배분 단(&A)"),
    c(KIND + 2, Kind::Radio, [208, 45, 76, 20], "평행 단(&P)"),
    c(0, Kind::Section, [32, 73, 467, 16], "자주 쓰이는 모양"),
    c(SHAPE, Kind::OwnerButton, [61, 97, 46, 38], ""),
    c(SHAPE + 1, Kind::OwnerButton, [151, 97, 46, 38], ""),
    c(SHAPE + 2, Kind::OwnerButton, [241, 97, 46, 38], ""),
    c(SHAPE + 3, Kind::OwnerButton, [331, 97, 46, 38], ""),
    c(SHAPE + 4, Kind::OwnerButton, [421, 97, 46, 38], ""),
    c(0, Kind::Caption, [42, 139, 84, 16], "하나"),
    c(0, Kind::Caption, [132, 139, 84, 16], "둘"),
    c(0, Kind::Caption, [222, 139, 84, 16], "셋"),
    c(0, Kind::Caption, [312, 139, 84, 16], "왼쪽"),
    c(0, Kind::Caption, [402, 139, 84, 16], "오른쪽"),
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
    c(0, Kind::Label, [119, 390, 30, 20], "너비"),
    c(0, Kind::Label, [215, 390, 30, 20], "간격"),
    c(0, Kind::Label, [57, 420, 12, 20], "1"),
    Control { enabled: false, ..field(3351, [89, 421, 44, 18], "mm") },
    off(3351 + SPIN, Kind::Spin, [162, 417, 15, 25], ""),
    field(GAP, [186, 421, 44, 18], "mm"),
    c(GAP + SPIN, Kind::Spin, [259, 417, 15, 25], ""),
    c(0, Kind::Label, [57, 450, 12, 20], "2"),
    Control { enabled: false, ..field(3352, [89, 451, 44, 18], "mm") },
    Control { enabled: false, ..field(3353, [186, 451, 44, 18], "mm") },
    c(0, Kind::Label, [57, 480, 12, 20], "3"),
    Control { enabled: false, ..field(3354, [89, 481, 44, 18], "mm") },
    Control { enabled: false, ..field(3355, [186, 481, 44, 18], "mm") },
    c(SAME_WIDTH, Kind::Check, [42, 507, 160, 20], "단 너비 동일하게(&E)"),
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
    /// 단 종류 as the document has it (0 일반 단, 1 배분 단, 2 평행 단) and as 설정 left it.
    static KIND_OFFER: Cell<u8> = const { Cell::new(0) };
    static KIND_CHOICE: Cell<Option<u8>> = const { Cell::new(None) };
    /// Each column's width and following gap as the document has them, in HWPUNIT.
    static WIDTHS_OFFER: RefCell<Option<Vec<(u32, u32)>>> = const { RefCell::new(None) };
    /// 단별 너비 as 설정 left it: `Some(None)` for 단 너비 동일하게, `None` when not offered.
    static WIDTHS_CHOICE: RefCell<Option<Option<Vec<(u32, u32)>>>> = const { RefCell::new(None) };
    /// The body width the columns share in HWPUNIT; 0 keeps 단별 너비 greyed.
    static BODY: Cell<u32> = const { Cell::new(0) };
    /// Set while the dialog fills 너비 및 간격 itself, so its own changes are not taken as typing.
    static FILLING: Cell<bool> = const { Cell::new(false) };
}

/// 너비 및 간격 rows: the width and following gap fields of columns 1 to 3.
const ROWS: [(u16, u16); 3] = [(3351, GAP), (3352, 3353), (3354, 3355)];

/// 대화 상자 설정: the sets are saved under this dialog name.
const PRESETS: &str = "columns";
/// What a set keeps, in the order the dialog fills itself: 단 개수 and 간격 before 단 너비 동일하게,
/// which starts the widths again, and the widths last (적용 범위 belongs to this document).
pub(crate) const KEPT: [presets::Kept; 18] = [
    (KIND, "kind.normal"), (KIND + 1, "kind.distributed"), (KIND + 2, "kind.parallel"),
    (COUNT, "count"), (GAP, "gap"), (SAME_WIDTH, "same_width"),
    (3351, "width.1"), (3352, "width.2"), (3353, "gap.2"), (3354, "width.3"), (3355, "gap.3"),
    (DIVIDER, "divider"), (3342, "divider.kind"), (3343, "divider.width"), (3344, "divider.colour"),
    (DIRECTION, "direction.left"), (DIRECTION + 1, "direction.right"), (DIRECTION + 2, "direction.facing"),
];

/// Lets the next dialog offer 단별 너비 for the columns `current` measures.
pub(crate) fn offer_widths(current: Option<Vec<(u32, u32)>>) {
    BODY.set(current.as_ref().map_or(0, |columns| columns.iter().map(|(width, gap)| width + gap).sum()));
    WIDTHS_OFFER.set(current);
    WIDTHS_CHOICE.set(None);
}

/// 단별 너비 as the last dialog's 설정 left it.
pub(crate) fn take_widths() -> Option<Option<Vec<(u32, u32)>>> {
    WIDTHS_CHOICE.take()
}

/// Whether columns measured as `columns` are equal: same widths and same gaps between them.
pub(crate) fn equal_widths(columns: &[(u32, u32)]) -> bool {
    let Some((width, gap)) = columns.first() else { return true };
    let last = columns.len() - 1;
    columns.iter().enumerate().all(|(at, (have, after))| have.abs_diff(*width) <= 3 && (at == last || after.abs_diff(*gap) <= 3))
}

/// A width or gap in millimetres to 0.1 mm, or in 단위 표시's unit once one is chosen.
fn mm_text(units: u32) -> String {
    if crate::phrases::shown_unit().is_some() {
        return crate::phrases::format_length(f64::from(units), "mm");
    }
    format!("{:.1}", f64::from(units) / UNITS_PER_MM)
}

fn ticked(window: HWND, id: u16) -> bool {
    unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(id)) == 1 }
}

fn tick(window: HWND, id: u16, on: bool) {
    let state = windows::Win32::UI::Controls::DLG_BUTTON_CHECK_STATE(u32::from(on));
    let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(id), state) };
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
    }
}

/// Fills 너비 및 간격 for the typed 단 개수. With 단 너비 동일하게 ticked, or on `reset`, every
/// column gets an equal share of the body; otherwise the last column takes what the others
/// leave. Only the values that can be chosen are enabled.
fn fill_rows(window: HWND, reset: bool) {
    let body = BODY.get();
    if body == 0 || FILLING.replace(true) {
        return;
    }
    let count = usize::from(parse_count(&text(window, COUNT)).unwrap_or(1));
    let gap = if count > 1 { parse_gap(&text(window, GAP)).unwrap_or(0) } else { 0 };
    let choosable = (2..=ROWS.len()).contains(&count);
    if !choosable {
        tick(window, SAME_WIDTH, true);
    }
    enable(window, SAME_WIDTH, choosable);
    let same = ticked(window, SAME_WIDTH);
    let last = count - 1;
    if same || reset {
        let width = body.saturating_sub(gap.saturating_mul(last as u32)) / count as u32;
        for (at, (width_id, gap_id)) in ROWS.iter().enumerate() {
            set_text(window, *width_id, &if at < count { mm_text(width) } else { String::new() });
            if at > 0 {
                set_text(window, *gap_id, &if at < last { mm_text(gap) } else { String::new() });
            }
        }
    } else {
        // The last column fills the body after the columns and gaps before it.
        let before: Option<u32> = (0..last).map(|at| {
            let width = parse_gap(&text(window, ROWS[at].0))?;
            let after = if at == 0 { gap } else { parse_gap(&text(window, ROWS[at].1))? };
            Some(width + after)
        }).sum();
        let rest = before.and_then(|before| body.checked_sub(before)).filter(|rest| *rest > 0);
        set_text(window, ROWS[last].0, &rest.map(mm_text).unwrap_or_default());
    }
    for (at, (width_id, gap_id)) in ROWS.iter().enumerate() {
        let open = !same && at < last;
        enable(window, *width_id, open);
        if at == 0 {
            enable(window, *width_id + SPIN, open);
        }
        if at > 0 {
            enable(window, *gap_id, open);
        }
    }
    FILLING.set(false);
    refresh(window);
}

/// The widths and gaps 너비 및 간격 shows, in HWPUNIT; `None` while one cannot be read.
fn typed_widths(window: HWND) -> Option<Vec<(u32, u32)>> {
    let count = usize::from(parse_count(&text(window, COUNT))?);
    if count > ROWS.len() {
        return None;
    }
    (0..count).map(|at| {
        let width = parse_gap(&text(window, ROWS[at].0)).filter(|width| *width > 0)?;
        let gap = if at + 1 < count { parse_gap(&text(window, ROWS[at].1))? } else { 0 };
        Some((width, gap))
    }).collect()
}

/// The columns the preview draws: each one's start and width as shares of the body.
fn preview_parts(window: HWND) -> Vec<(f32, f32)> {
    let body = BODY.get();
    if body > 0 && !ticked(window, SAME_WIDTH) {
        if let Some(columns) = typed_widths(window) {
            let mut start = 0.0;
            return columns.iter().map(|(width, gap)| {
                let part = (start, *width as f32 / body as f32);
                start += (*width + *gap) as f32 / body as f32;
                part
            }).collect();
        }
    }
    let count = parse_count(&text(window, COUNT)).unwrap_or(1);
    let width = if body > 0 { body as f32 } else { 150.0 * UNITS_PER_MM as f32 };
    // The gap as a share of the body, Hangul's default A4 text width when it is not known.
    let gap = parse_gap(&text(window, GAP)).map_or(0.05, |units| (units as f32 / width).min(0.3));
    equal_parts(count, gap)
}

/// `count` equal columns with `gap` (a share of the width) between them.
fn equal_parts(count: u8, gap: f32) -> Vec<(f32, f32)> {
    let count = count.clamp(1, 12);
    let gap = if count > 1 { gap } else { 0.0 };
    let column = (1.0 - gap * f32::from(count - 1)) / f32::from(count);
    (0..count).map(|index| (f32::from(index) * (column + gap), column)).collect()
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

/// Lets the next dialog start with this 단 종류.
pub(crate) fn offer_kind(current: u8) {
    KIND_OFFER.set(current.min(2));
    KIND_CHOICE.set(None);
}

/// 단 종류 as the last dialog's 설정 left it; `None` when cancelled.
pub(crate) fn take_kind() -> Option<u8> {
    KIND_CHOICE.take()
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
    // 단위 표시: widths and gaps take the chosen unit.
    let _units = hd::LengthUnits::enter();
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
    let (suffix, _) = crate::phrases::length_unit("mm");
    let value = text.trim().trim_end_matches(suffix).trim().parse::<f64>().ok().filter(|value| value.is_finite() && *value >= 0.0)?;
    let units = (value * crate::phrases::length_unit("mm").1).round();
    (units <= f64::from(i16::MAX)).then_some(units as u32)
}

/// The gap field's text: millimetres to 0.1 mm, or Hangul's 8.0 mm when there is no gap yet.
fn gap_text(gap: u32) -> String {
    let gap = if gap == 0 { 8.0 * UNITS_PER_MM } else { f64::from(gap) };
    if crate::phrases::shown_unit().is_some() {
        return crate::phrases::format_length(gap, "mm");
    }
    format!("{:.1}", gap / UNITS_PER_MM)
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

/// `count` equal columns with `gap_fraction` of the width between them inside `area`.
fn draw_columns(hdc: windows::Win32::Graphics::Gdi::HDC, area: RECT, count: u8, gap_fraction: f32, enabled: bool) {
    draw_parts(hdc, area, &equal_parts(count, gap_fraction), enabled);
}

/// Columns starting and as wide as `parts` say (shares of the width), as thin lines of text.
fn draw_parts(hdc: windows::Win32::Graphics::Gdi::HDC, area: RECT, parts: &[(f32, f32)], enabled: bool) {
    let width = (area.right - area.left) as f32;
    let ink = unsafe { CreateSolidBrush(COLORREF(if enabled { 0x0080_8080 } else { 0x00C8_C8C8 })) };
    unsafe {
        for (start, share) in parts {
            let left = area.left as f32 + start * width;
            let column = share * width;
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
        let enabled = index < 3 || BODY.get() > 0;
        let count = parse_count(&text(window, COUNT));
        let same = ticked(window, SAME_WIDTH);
        let shaped = match index {
            0..=2 => count == Some(index as u8 + 1) && (same || count == Some(1)),
            // 왼쪽 and 오른쪽: two columns of their own widths, the narrow one on that side.
            _ => count == Some(2) && !same
                && typed_widths(window).is_some_and(|columns| columns.len() == 2 && if index == 3 { columns[0].0 < columns[1].0 } else { columns[0].0 > columns[1].0 }),
        };
        let pressed = enabled && shaped || (item.itemState.0 & ODS_SELECTED.0) != 0;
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
        let page = RECT { left: area.left + 10, top: area.top + 8, right: area.right - 10, bottom: area.bottom - 8 };
        let parts = preview_parts(window);
        draw_parts(hdc, page, &parts, true);
        // 구분선 in the middle of each gap, in the chosen kind and colour.
        if let Some((kind, _, colour)) = chosen_line(window).filter(|_| parts.len() >= 2) {
            let width = (page.right - page.left) as f32;
            let ink = unsafe { CreateSolidBrush(COLORREF(colour)) };
            // Drawn and skipped lengths in pixels for 실선, 파선, 점선, 일점쇄선, 이점쇄선.
            let pattern: &[i32] = match kind { 2 => &[6, 3], 3 => &[1, 2], 4 => &[6, 2, 1, 2], 5 => &[6, 2, 1, 2, 1, 2], _ => &[] };
            for pair in parts.windows(2) {
                let x = page.left + ((pair[0].0 + pair[0].1 + pair[1].0) / 2.0 * width) as i32;
                let mut y = page.top;
                let mut piece = 0;
                while y < page.bottom {
                    let length = pattern.get(piece % pattern.len().max(1)).copied().unwrap_or(page.bottom - page.top);
                    if piece % 2 == 0 {
                        let line = RECT { left: x, top: y, right: x + 1, bottom: (y + length).min(page.bottom) };
                        unsafe { FillRect(hdc, &line, ink) };
                    }
                    y += length.max(1);
                    piece += 1;
                }
            }
            let _ = unsafe { DeleteObject(HGDIOBJ(ink.0)) };
        }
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
    // 단별 너비 for two or three columns with 단 너비 동일하게 off.
    let widths = if BODY.get() == 0 {
        None
    } else if count >= 2 && !ticked(window, SAME_WIDTH) {
        let Some(columns) = typed_widths(window) else { return focus(window, ROWS[0].0) };
        Some(Some(columns))
    } else {
        Some(None)
    };
    WIDTHS_CHOICE.set(widths);
    state.result.set(Some((count, gap)));
    DIRECTION_CHOICE.set((0..3_u8).find(|side| unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(DIRECTION + u16::from(*side))) } == 1));
    KIND_CHOICE.set((0..3_u8).find(|kind| unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(KIND + u16::from(*kind))) } == 1));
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
        let _ = unsafe { CheckRadioButton(window, i32::from(KIND), i32::from(KIND + 2), i32::from(KIND + u16::from(KIND_OFFER.get()))) };
        let _ = unsafe { CheckRadioButton(window, i32::from(DIRECTION), i32::from(DIRECTION + 2), i32::from(DIRECTION + u16::from(DIRECTION_OFFER.get()))) };
        // Columns of their own widths start with 단 너비 동일하게 off and their widths shown.
        let offered = WIDTHS_OFFER.with_borrow(|offer| offer.clone());
        let own = offered.filter(|columns| (2..=ROWS.len()).contains(&columns.len()) && !equal_widths(columns));
        tick(window, SAME_WIDTH, own.is_none());
        let (count, gap) = state.initial;
        FILLING.set(true);
        set_text(window, COUNT, &count.max(1).to_string());
        set_text(window, GAP, &gap_text(gap));
        if let Some(columns) = &own {
            set_text(window, GAP, &mm_text(columns[0].1));
            for (at, (width, after)) in columns.iter().enumerate() {
                set_text(window, ROWS[at].0, &mm_text(*width));
                if at > 0 && at + 1 < columns.len() {
                    set_text(window, ROWS[at].1, &mm_text(*after));
                }
            }
        }
        FILLING.set(false);
        if BODY.get() == 0 {
            for id in [SAME_WIDTH, SHAPE + 3, SHAPE + 4] {
                enable(window, id, false);
            }
        }
        fill_rows(window, own.is_none());
        presets::attach(window, PRESETS);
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
            (presets::COMBO, 1) => {
                if let Some(values) = presets::chosen(window, PRESETS) {
                    presets::restore(window, &values, &KEPT, &|_| false);
                    refresh(window);
                }
                1
            }
            (presets::CONFIGURE, 0) => {
                presets::configure(window, PRESETS, &presets::capture(window, &KEPT, &|_| false));
                1
            }
            (DIVIDER, 0) => {
                enable_line_rows(window);
                repaint(window, PREVIEW);
                0
            }
            // CBN_SELCHANGE on 종류, 굵기 or 색.
            (3342..=3344, 1) => {
                repaint(window, PREVIEW);
                0
            }
            (id, 0) if (SHAPE..SHAPE + 3).contains(&id) => {
                tick(window, SAME_WIDTH, true);
                set_text(window, COUNT, &(id - SHAPE + 1).to_string());
                fill_rows(window, true);
                refresh(window);
                1
            }
            (id, 0) if id == SHAPE + 3 || id == SHAPE + 4 => {
                // 왼쪽 and 오른쪽: two columns, a third of the room on the narrow side.
                if BODY.get() > 0 {
                    set_text(window, COUNT, "2");
                    tick(window, SAME_WIDTH, false);
                    let gap = parse_gap(&text(window, GAP)).unwrap_or(0);
                    let room = BODY.get().saturating_sub(gap);
                    let first = if id == SHAPE + 3 { room / 3 } else { room - room / 3 };
                    FILLING.set(true);
                    set_text(window, ROWS[0].0, &mm_text(first));
                    FILLING.set(false);
                    fill_rows(window, false);
                }
                1
            }
            (SAME_WIDTH, 0) => {
                // Either way the columns start again from equal shares.
                fill_rows(window, true);
                0
            }
            (COUNT, EN_CHANGE) => {
                fill_rows(window, true);
                refresh(window);
                1
            }
            (GAP, EN_CHANGE) => {
                fill_rows(window, false);
                refresh(window);
                1
            }
            (3351..=3355, EN_CHANGE) => {
                if !FILLING.get() {
                    fill_rows(window, false);
                }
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

    /// Hangul 2024 offers 대화 상자 설정 구성 in 단 설정 (its help, 12-16).
    #[test]
    fn settings_set_the_count_before_the_widths() {
        use super::{COUNT, CONTROLS, KEPT, SAME_WIDTH};
        crate::dialog_presets::tests::assert_kept(&KEPT, &CONTROLS);
        let at = |id: u16| KEPT.iter().position(|(kept, _)| *kept == id).unwrap();
        assert!(at(COUNT) < at(SAME_WIDTH) && at(SAME_WIDTH) < at(3351), "단 개수, then 단 너비 동일하게 (which starts the widths again), then the widths");
        assert!(at(super::DIVIDER) < at(3342), "구분선 넣기 opens its rows");
    }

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
