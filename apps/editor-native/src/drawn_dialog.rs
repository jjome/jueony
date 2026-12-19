//! What the 차트 and 글맵시 dialogs share: reading and setting their controls, colour buttons and
//! the live preview.
use std::sync::Arc;

use jueony_editor_native::DrawnContent;
use jueony_editor_native::chart_spec::{Paint, Rgb, Stroke};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, FrameRect, HGDIOBJ, InvalidateRect, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, DRAWITEMSTRUCT, IsDlgButtonChecked, ODS_DISABLED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItem, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, MB_ICONWARNING, MessageBoxW, SW_HIDE, SW_SHOWNA, SendMessageW,
    SetWindowTextW, ShowWindow,
};
use windows::core::PCWSTR;

const LB_ADDSTRING: u32 = 0x0180;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const LB_RESETCONTENT: u32 = 0x0184;
const CB_RESETCONTENT: u32 = 0x014B;
const CB_SETCURSEL: u32 = 0x014E;

pub(crate) fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(crate) fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let wide = wide(text);
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

pub(crate) fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let mut buffer = vec![0_u16; unsafe { GetWindowTextLengthW(control) }.max(0) as usize + 1];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

pub(crate) fn number(window: HWND, id: u16) -> Option<f64> {
    text(window, id).trim().replace(',', "").parse::<f64>().ok().filter(|value| value.is_finite())
}

/// A number as a field shows it.
pub(crate) fn shown(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    format!("{rounded}")
}

pub(crate) fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

pub(crate) fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

pub(crate) fn enable(window: HWND, ids: &[u16], on: bool) {
    for id in ids {
        if let Some(control) = item(window, *id) {
            let _ = unsafe { EnableWindow(control, on) };
        }
    }
}

pub(crate) fn show(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { ShowWindow(control, if on { SW_SHOWNA } else { SW_HIDE }) };
    }
}

pub(crate) fn repaint(window: HWND, ids: &[u16]) {
    for id in ids {
        if let Some(control) = item(window, *id) {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
}

pub(crate) fn fill_list(window: HWND, id: u16, names: &[&str], chosen: Option<usize>) {
    let Some(list) = item(window, id) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for name in names {
        let wide = wide(name);
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(chosen.unwrap_or(usize::MAX))), None) };
}

pub(crate) fn list_selection(window: HWND, id: u16) -> Option<usize> {
    usize::try_from(unsafe { SendMessageW(item(window, id)?, LB_GETCURSEL, None, None) }.0).ok()
}

/// Fills a dropdown afresh.
pub(crate) fn refill_combo(window: HWND, id: u16, names: &[&str], chosen: usize) {
    if let Some(combo) = item(window, id) {
        unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    crate::hangul_dialog::fill_combo(window, id, names, chosen);
}

pub(crate) fn choose_combo(window: HWND, id: u16, chosen: usize) {
    if let Some(combo) = item(window, id) {
        unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(chosen)), None) };
    }
}

pub(crate) fn warn(window: HWND, title: &str, message: &str) {
    let (title, message) = (wide(title), wide(message));
    unsafe { MessageBoxW(Some(window), PCWSTR(message.as_ptr()), PCWSTR(title.as_ptr()), MB_ICONWARNING) };
}

/// The palette under a colour button.
pub(crate) fn pick_under(window: HWND, id: u16) -> Option<Rgb> {
    let button = item(window, id)?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(button, &mut rect) }.ok()?;
    crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom })
}

pub(crate) fn colour_ref([r, g, b]: Rgb) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

pub(crate) fn fill(item: &DRAWITEMSTRUCT, area: RECT, colour: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(colour_ref(colour));
        FillRect(item.hDC, &area, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

pub(crate) fn frame(item: &DRAWITEMSTRUCT, area: RECT, colour: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(colour_ref(colour));
        FrameRect(item.hDC, &area, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

/// A colour button: its colour in a light frame, grey when it cannot be used.
pub(crate) fn draw_colour(item: &DRAWITEMSTRUCT, colour: Rgb) {
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    let area = item.rcItem;
    fill(item, area, [255; 3]);
    frame(item, area, [201; 3]);
    let inner = RECT { left: area.left + 3, top: area.top + 3, right: area.right - 3, bottom: area.bottom - 3 };
    fill(item, inner, if disabled { [225; 3] } else { colour });
}

/// Paints what `content` looks like over the whole preview control.
pub(crate) fn draw_preview(window: HWND, item: &DRAWITEMSTRUCT, content: &DrawnContent, ratio: f64) {
    let dpi = f64::from(unsafe { GetDpiForWindow(window) }.max(96));
    let area = item.rcItem;
    fill(item, area, [255; 3]);
    frame(item, area, [217; 3]);
    // The object keeps its own shape inside the control.
    let (room_w, room_h) = (f64::from(area.right - area.left - 8), f64::from(area.bottom - area.top - 8));
    let (w, h) = if room_w / room_h > ratio { (room_h * ratio, room_h) } else { (room_w, room_w / ratio) };
    let (left, top) = (area.left + 4 + ((room_w - w) / 2.0) as i32, area.top + 4 + ((room_h - h) / 2.0) as i32);
    let scale = dpi / 96.0;
    let place = RECT { left, top, right: left + w as i32, bottom: top + h as i32 };
    let drawn = content.ink(w / scale, h / scale).map(Arc::new)
        .is_some_and(|ink| crate::render::paint_ink(item.hDC, place, &ink, scale as f32).is_ok());
    if !drawn {
        let mut message: Vec<u16> = "미리 볼 내용이 없습니다.".encode_utf16().collect();
        let mut area = area;
        unsafe {
            SetBkMode(item.hDC, TRANSPARENT);
            SetTextColor(item.hDC, COLORREF(0x0080_8080));
            DrawTextW(item.hDC, &mut message, &mut area, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
    }
}

/// 채우기 choices: 자동 (or 그대로), 없음, 단색, 그러데이션.
pub(crate) fn paint_index(paint: &Paint) -> usize {
    match paint {
        Paint::Auto => 0,
        Paint::None => 1,
        Paint::Solid(_) => 2,
        Paint::Gradient(..) => 3,
    }
}

/// 방향 of a 그러데이션 and its angle.
pub(crate) const DIRECTIONS: [(&str, f64); 4] = [("아래로", 90.0), ("오른쪽으로", 0.0), ("오른쪽 아래로", 45.0), ("왼쪽 아래로", 135.0)];

pub(crate) fn direction_index(angle: f64) -> usize {
    let away = |known: f64| ((angle - known + 540.0).rem_euclid(360.0) - 180.0).abs();
    (0..DIRECTIONS.len()).min_by(|a, b| away(DIRECTIONS[*a].1).total_cmp(&away(DIRECTIONS[*b].1))).unwrap_or(0)
}

/// 선 종류 in the order of the stroke's dashes.
pub(crate) const DASH_NAMES: [&str; 5] = ["실선", "점선", "파선", "일점 쇄선", "긴 파선"];

/// The colours a fill shows on its two buttons.
pub(crate) fn paint_colours(paint: &Paint) -> (Rgb, Rgb) {
    match paint {
        Paint::Solid(colour) => (*colour, [255; 3]),
        Paint::Gradient(from, to, _) => (*from, *to),
        _ => ([97, 131, 215], [255; 3]),
    }
}

pub(crate) fn paint_from(index: usize, (from, to): (Rgb, Rgb), direction: usize) -> Paint {
    match index {
        1 => Paint::None,
        2 => Paint::Solid(from),
        3 => Paint::Gradient(from, to, DIRECTIONS.get(direction).map_or(90.0, |(_, angle)| *angle)),
        _ => Paint::Auto,
    }
}

pub(crate) fn stroke_colour(stroke: &Stroke) -> Rgb {
    match stroke.paint {
        Paint::Solid(colour) | Paint::Gradient(colour, ..) => colour,
        _ => [0x59; 3],
    }
}
