//! 프레젠테이션 실행 (Ctrl+K,P): the pages of the document's 프레젠테이션 구역, full screen, as Hangul
//! 2024 shows them.
//!
//! Each section stores its own settings (see `presentation_dialog`): the page content is drawn
//! without its paper over the section's 배경 화면 (색 or 그러데이션, with 그림 over them), black text
//! turns white when 검은색 글자를 흰색으로 is on, a page comes on with the section's 화면 전환 effect
//! (all drawn with GDI) and 효과음, and 자동 시연 moves on after the 전환 시간. Sections that are not
//! 프레젠테이션 구역 are left out. The keys are Hangul's: PageDown, →, ↓, Enter, Space and a left
//! click for the next page; PageUp, ←, ↑ and Backspace for the previous one; Home and End; B hides
//! the screen; Ctrl+Enter (현재 쪽 편집) returns to that page; Esc ends. A right click opens Hangul's
//! quick menu with 펜, 지우개, 현재 쪽 펜 지우기 and 펜 색, and the 숨은 메뉴 at the bottom right offers
//! the most used of them. The pointer at the screen's left edge opens the 슬라이드 미리 보기 strip,
//! whose thumbnails go to their page.
//!
//! Pages come from the same PDF the print preview uses, drawn by a worker thread a few at a time.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Instant;

use jueony_editor_native::{Presentation, PresentationGradation, PresentationImage};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontIndirectW,
    CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
    DrawTextW, Ellipse, EndPaint, FillRect, GetDC, GetMonitorInfoW, HALFTONE, HBITMAP, HDC, HGDIOBJ, IntersectClipRect,
    InvalidateRect, LOGFONTW, MERGEPAINT, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, NULL_PEN, PAINTSTRUCT,
    PS_SOLID, Polygon, Polyline, ROP_CODE, ReleaseDC, RestoreDC, SRCAND, SRCCOPY, SaveDC, SelectObject, SetBkMode,
    SetBrushOrgEx, SetStretchBltMode, SetTextColor, StretchDIBits, TRANSPARENT, GetStockObject, MonitorFromPoint,
    MONITOR_DEFAULTTONULL,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_BACK, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE,
    VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_HREDRAW, CS_VREDRAW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GWLP_USERDATA, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    HMENU, IDC_ARROW, IDC_CROSS, IDC_HAND, KillTimer, LoadCursorW, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MSG, MoveWindow, PostQuitMessage, RegisterClassW, SM_CMONITORS, SW_SHOW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, ShowWindow, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage, WM_CLOSE, WM_ERASEBKGND,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_QUIT, WM_RBUTTONUP, WM_SETCURSOR,
    WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP, MENUINFO, MF_OWNERDRAW, MIM_STYLE, MNS_NOCHECK, SetMenuInfo, WM_DRAWITEM,
    WM_MEASUREITEM,
};
use windows::core::{PCWSTR, w};

use crate::print_raster::{PrintRasterPage, render_page_sequence};

const CLASS: PCWSTR = w!("JueonyPresentation");
const POLL_TIMER: usize = 1;
const TRANSITION_TIMER: usize = 2;
const ADVANCE_TIMER: usize = 3;
const MENU_TIMER: usize = 4;
/// Pages kept drawn on each side of the shown one.
const KEEP: usize = 2;
/// A4's height in DIPs: the page size the raster resolution is chosen for.
const A4_HEIGHT_DIPS: f64 = 1122.5;
/// How long a 화면 전환 takes: Hangul 2024's, timed 12-13 by sampling its show on screen every
/// frame (each effect took about 0.52 s, moving at an even speed).
const TRANSITION_MS: f64 = 520.0;
/// Strips of a 블라인드: Hangul's shows six across the screen (12-13 capture half way through).
const BLINDS: i32 = 6;
/// 펜 색's first colour, as Hangul's: red (#FF0000, measured from a stroke in its show).
const PEN_RED: [u8; 3] = [255, 0, 0];
/// The 펜 line's width at 96 DPI: Hangul's strokes are one pixel with an anti-aliased pixel each side.
const PEN_WIDTH: u32 = 2;
/// The 슬라이드 미리 보기 strip Hangul 2024 opens at the screen's left edge, measured at 96 DPI from a
/// 2560 x 1440 capture of its show (12-13): its width, the thumbnails' left edge and width, the
/// first thumbnail's top, the gap between thumbnails and the scroll bar's width.
const STRIP_WIDTH: i32 = 260;
const STRIP_SCROLL: i32 = 21;

/// The 슬라이드 미리 보기's thumbnails at 96 DPI: their left edge and width, the first one's top and
/// the gap below each row (both in hundredths of a pixel: Hangul's rows do not stand a whole number
/// of pixels apart), the current page's band reaching `band_left` before the thumbnail, and the page
/// number ending `number_right` before it in a font `number_font` pixels high.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ThumbSize {
    left: i32,
    width: i32,
    top: i32,
    gap: i32,
    band_left: i32,
    number_right: i32,
    number_font: i32,
}

/// Hangul's (12-13 and 12-15 captures, 2560 x 1440): 159 x 224 from x 59, rows at y 51, 311, 571
/// and 832 (260⅓ apart), the band 28 pixels before the thumbnail and 18-pixel digits.
const FULL_THUMBS: ThumbSize = ThumbSize { left: 59, width: 159, top: 5055, gap: 3632, band_left: 28, number_right: 5, number_font: 25 };
/// Hangul's strip of a forty-page 구역, too long for the screen (12-15 capture): 143 x 201 from x 63,
/// rows at y 48, 281, 513 and 746 (232⅔ apart), the band 26 pixels before and 16-pixel digits.
const SMALL_THUMBS: ThumbSize = ThumbSize { left: 63, width: 143, top: 4800, gap: 3167, band_left: 26, number_right: 4, number_font: 22 };
/// 축소판 배치, the strip's first button (12-15 capture of Hangul's show on a 2560-pixel screen): the
/// 슬라이드 미리 보기 spreads over the whole screen with its thumbnails in rows. Eleven columns of the
/// same thumbnails stood with their left edges at 57 + round(k x 2547 / 11) and the rows 260 apart
/// from y 51. The columns share the screen's width less `GRID_MARGIN`; a column is taken to need a
/// thumbnail and the strip's margin before it (eleven fit 2560 pixels, twelve do not).
const GRID_LEFT: i32 = 57;
const GRID_MARGIN: i32 = 13;
const GRID_MIN_PITCH: i32 = FULL_THUMBS.left + FULL_THUMBS.width;

/// A step through the show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Step {
    Next,
    Previous,
    First,
    Last,
    /// B: hide the screen, or show it again.
    Blank,
    /// 현재 쪽 편집 (Ctrl+Enter).
    EditPage,
    /// 끝내기 (Esc).
    End,
}

/// The step a key takes; `control` is Ctrl held down.
pub(crate) fn key_step(key: u16, control: bool) -> Option<Step> {
    Some(match key {
        key if key == VK_RETURN.0 && control => Step::EditPage,
        key if [VK_NEXT.0, VK_RIGHT.0, VK_DOWN.0, VK_RETURN.0, VK_SPACE.0].contains(&key) => Step::Next,
        key if [VK_PRIOR.0, VK_LEFT.0, VK_UP.0, VK_BACK.0].contains(&key) => Step::Previous,
        key if key == VK_HOME.0 => Step::First,
        key if key == VK_END.0 => Step::Last,
        key if key == u16::from(b'B') => Step::Blank,
        key if key == VK_ESCAPE.0 => Step::End,
        _ => return None,
    })
}

/// Where a step leaves the show: the page shown and whether the screen is hidden. Hangul's help:
/// while hidden, B shows it again, and Enter or PageUp/PageDown show it and move on.
pub(crate) fn apply(step: Step, page: u32, count: u32, blank: bool) -> (u32, bool) {
    let last = count.saturating_sub(1);
    match step {
        Step::Next => (page.saturating_add(1).min(last), false),
        Step::Previous => (page.saturating_sub(1), false),
        Step::First => (0, false),
        Step::Last => (last, false),
        Step::Blank => (page, !blank),
        Step::EditPage | Step::End => (page, blank),
    }
}

/// The raster resolution that makes an A4 page about as tall as the screen's shorter side, so 쪽 맞춤
/// draws it close to one pixel per pixel (the content is ANDed onto the background, which a strong
/// downscale would thin).
pub(crate) fn render_dpi(screen_width: i32, screen_height: i32) -> u32 {
    let shortest = screen_width.min(screen_height).max(1) as f64;
    ((96.0 * shortest / A4_HEIGHT_DIPS).round() as u32).clamp(72, 300)
}

/// How the page content is fitted to the screen (빠른 메뉴: 쪽 맞춤, 폭 맞춤, 크게 보기).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Zoom {
    Page,
    Width,
    /// 크게 보기: twice 쪽 맞춤, centred.
    Double,
}

/// The page content rectangle on `area` for a page `width` × `height`.
pub(crate) fn fit(area: RECT, width: f64, height: f64, zoom: Zoom) -> Option<RECT> {
    if !(width > 0.0 && height > 0.0) {
        return None;
    }
    let (room_width, room_height) = ((area.right - area.left) as f64, (area.bottom - area.top) as f64);
    if room_width <= 0.0 || room_height <= 0.0 {
        return None;
    }
    let page = (room_width / width).min(room_height / height);
    let scale = match zoom {
        Zoom::Page => page,
        Zoom::Width => room_width / width,
        Zoom::Double => page * 2.0,
    };
    let (fitted_width, fitted_height) = ((width * scale).round() as i32, (height * scale).round() as i32);
    let left = area.left + (area.right - area.left - fitted_width) / 2;
    let top = match zoom {
        Zoom::Width => area.top,
        _ => area.top + (area.bottom - area.top - fitted_height) / 2,
    };
    Some(RECT { left, top, right: left + fitted_width, bottom: top + fitted_height })
}

/// One frame of a 화면 전환: the new page is drawn moved by `offset` and only inside `clips`; the
/// old page shows everywhere else.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TransitionFrame {
    pub(crate) clips: Vec<RECT>,
    pub(crate) offset: (i32, i32),
}

/// The 화면 전환 `effect` (Hangul's number, 1–18; 0 shows the page at once) at `progress` 0–1 over `area`.
pub(crate) fn transition_frame(effect: u8, progress: f64, area: RECT) -> TransitionFrame {
    let p = progress.clamp(0.0, 1.0);
    let (left, top, right, bottom) = (area.left, area.top, area.right, area.bottom);
    let (width, height) = (right - left, bottom - top);
    let part = |length: i32| (f64::from(length) * p).round() as i32;
    let rect = |left, top, right, bottom| RECT { left, top, right, bottom };
    let whole = vec![area];
    let mut offset = (0, 0);
    let clips = match effect {
        0 => whole,
        // 왼쪽으로 펼치기 opens from the right edge towards the left; 오른쪽, 위로, 아래로 likewise.
        1 => vec![rect(right - part(width), top, right, bottom)],
        2 => vec![rect(left, top, left + part(width), bottom)],
        3 => vec![rect(left, bottom - part(height), right, bottom)],
        4 => vec![rect(left, top, right, top + part(height))],
        // 상자형으로 펼치기 grows from the centre; 오므리기 closes in from the edges.
        5 => {
            let (dx, dy) = ((f64::from(width) * (1.0 - p) / 2.0).round() as i32, (f64::from(height) * (1.0 - p) / 2.0).round() as i32);
            vec![rect(left + dx, top + dy, right - dx, bottom - dy)]
        }
        6 => {
            let (dx, dy) = ((f64::from(width) * p / 2.0).round() as i32, (f64::from(height) * p / 2.0).round() as i32);
            vec![
                rect(left, top, right, top + dy), rect(left, bottom - dy, right, bottom),
                rect(left, top + dy, left + dx, bottom - dy), rect(right - dx, top + dy, right, bottom - dy),
            ]
        }
        // 블라인드: ten strips, each opening the way its name says.
        7..=10 => (0..BLINDS).map(|strip| {
            if effect <= 8 {
                let (start, end) = (left + width * strip / BLINDS, left + width * (strip + 1) / BLINDS);
                let open = part(end - start);
                if effect == 7 { rect(end - open, top, end, bottom) } else { rect(start, top, start + open, bottom) }
            } else {
                let (start, end) = (top + height * strip / BLINDS, top + height * (strip + 1) / BLINDS);
                let open = part(end - start);
                if effect == 9 { rect(left, end - open, right, end) } else { rect(left, start, right, start + open) }
            }
        }).collect(),
        // 수평 커튼 열기 parts from the middle to the sides; 닫기 closes from the sides to the middle.
        11 => {
            let half = part(width) / 2;
            let middle = left + width / 2;
            vec![rect(middle - half, top, middle + half, bottom)]
        }
        12 => {
            let half = part(width) / 2;
            vec![rect(left, top, left + half, bottom), rect(right - half, top, right, bottom)]
        }
        // 수직 커튼: the same from top and bottom.
        13 => {
            let half = part(height) / 2;
            let middle = top + height / 2;
            vec![rect(left, middle - half, right, middle + half)]
        }
        14 => {
            let half = part(height) / 2;
            vec![rect(left, top, right, top + half), rect(left, bottom - half, right, bottom)]
        }
        // 가리기: the new page slides in over the old one.
        15 => {
            offset = (width - part(width), 0);
            whole
        }
        16 => {
            offset = (part(width) - width, 0);
            whole
        }
        17 => {
            offset = (0, height - part(height));
            whole
        }
        18 => {
            offset = (0, part(height) - height);
            whole
        }
        _ => whole,
    };
    TransitionFrame { clips: clips.into_iter().filter(|clip| clip.right > clip.left && clip.bottom > clip.top).collect(), offset }
}

/// The effect a page comes on with: 임의로 선택 (19) picks one of the eighteen for each page.
pub(crate) fn chosen_effect(effect: u8, seed: u64) -> u8 {
    if effect == 19 { 1 + (seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 33) as u8 % 18 } else { effect.min(18) }
}

/// The colour a gradation shows at `t` (0 at its start, 1 at its end): the start colour runs to the
/// 번짐 중심 and the end colour from it, each in half of the 번짐 정도 steps.
pub(crate) fn gradation_colour(gradation: &PresentationGradation, t: f64) -> [u8; 3] {
    let first = gradation.colors.first().copied().unwrap_or([255, 255, 255]);
    let last = gradation.colors.last().copied().unwrap_or([0, 0, 0]);
    let steps = gradation.step.max(2) as f64;
    let t = ((t.clamp(0.0, 1.0) * steps).floor() / (steps - 1.0)).min(1.0);
    let centre = (f64::from(gradation.step_center) / 100.0).clamp(0.01, 0.99);
    let middle: [f64; 3] = std::array::from_fn(|i| (f64::from(first[i]) + f64::from(last[i])) / 2.0);
    std::array::from_fn(|i| {
        let value = if t < centre {
            f64::from(first[i]) + (middle[i] - f64::from(first[i])) * t / centre
        } else {
            middle[i] + (f64::from(last[i]) - middle[i]) * (t - centre) / (1.0 - centre)
        };
        value.round().clamp(0.0, 255.0) as u8
    })
}

/// The thumbnail rectangles (with their one-pixel border) of the 슬라이드 미리 보기 strip at `dpi`,
/// one per page of the show, for pages whose height is `aspects[i]` times their width, with the
/// strip scrolled down by `scroll` pixels on a screen `height` pixels high. `wide` is the screen's
/// width in pixels while 축소판 배치 spreads the thumbnails over it in rows, and 0 for the strip.
pub(crate) fn strip_layout(aspects: &[f64], dpi: u32, scroll: i32, wide: i32, height: i32) -> Vec<RECT> {
    layout_thumbs(aspects, dpi, scroll, wide, thumb_size(aspects, dpi, wide, height))
}

/// The thumbnails' measures: Hangul's strip kept the full size for three to nine pages (12-13,
/// 12-18; six and more run past a 1440-pixel screen and scroll) and made them smaller from ten pages
/// on (12-18: 10 pages; 40 on 12-15), that is for two-digit page counts (`SMALL_FROM`). 축소판 배치
/// kept the full size for forty pages (12-15).
pub(crate) fn thumb_size(aspects: &[f64], _dpi: u32, wide: i32, _height: i32) -> ThumbSize {
    if wide > 0 || aspects.len() < SMALL_FROM { FULL_THUMBS } else { SMALL_THUMBS }
}

/// The page count from which the strip shows `SMALL_THUMBS`: Hangul 2024's nine-page strip was full
/// size, its ten-page one small (12-18).
const SMALL_FROM: usize = 10;

/// Room the strip leaves below its last thumbnail scrolled into view: Hangul's six-page strip,
/// opened on the last page, ended that thumbnail 6 pixels above the screen's bottom (12-18).
const STRIP_END: i32 = 6;

/// A length in hundredths of a pixel, rounded to a pixel.
fn hundredths(value: i32) -> i32 {
    (value + 50).div_euclid(100)
}

fn layout_thumbs(aspects: &[f64], dpi: u32, scroll: i32, wide: i32, size: ThumbSize) -> Vec<RECT> {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let width = s(size.width);
    let heights: Vec<i32> = aspects.iter().map(|aspect| (f64::from(width - 2) * aspect.clamp(0.1, 10.0)).round() as i32 + 2).collect();
    let columns = grid_columns(dpi, wide);
    let share = i64::from(wide - s(GRID_MARGIN));
    let left = |column: usize| if wide > 0 {
        // Each column's share of the width, rounded to a pixel.
        s(GRID_LEFT) + ((share * column as i64 * 2 + columns as i64) / (columns as i64 * 2)) as i32
    } else {
        s(size.left)
    };
    // Rows are placed in hundredths of a pixel and rounded, as Hangul's (260⅓ apart at full size).
    let mut top = s(size.top);
    let mut rects = Vec::with_capacity(heights.len());
    for row in heights.chunks(columns) {
        let row_top = hundredths(top) - scroll;
        for (column, height) in row.iter().enumerate() {
            let left = left(column);
            rects.push(RECT { left, top: row_top, right: left + width, bottom: row_top + height });
        }
        top += row.iter().copied().max().unwrap_or(0) * 100 + s(size.gap);
    }
    rects
}

/// Thumbnails across the 축소판 배치 of a `wide`-pixel screen; one in the strip (`wide` 0).
pub(crate) fn grid_columns(dpi: u32, wide: i32) -> usize {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    if wide <= 0 { 1 } else { ((wide - s(GRID_MARGIN)) / s(GRID_MIN_PITCH)).max(1) as usize }
}

/// The 슬라이드 미리 보기's width in pixels: the strip's, or the whole screen (`wide`) in 축소판 배치.
fn strip_width(dpi: u32, wide: i32) -> i32 {
    if wide > 0 { wide } else { STRIP_WIDTH * dpi.max(96) as i32 / 96 }
}

/// How far the strip can scroll: its thumbnails' height past a `height`-pixel screen.
pub(crate) fn strip_scroll_limit(aspects: &[f64], dpi: u32, height: i32, wide: i32) -> i32 {
    let size = thumb_size(aspects, dpi, wide, height);
    layout_thumbs(aspects, dpi, 0, wide, size).iter().map(|rect| rect.bottom).max()
        .map_or(0, |bottom| (bottom + end_room(size, dpi, wide) - height).max(0))
}

/// The room kept below the last thumbnail: `STRIP_END` in the strip, a row gap in 축소판 배치.
fn end_room(size: ThumbSize, dpi: u32, wide: i32) -> i32 {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    if wide > 0 { s(hundredths(size.gap)) } else { s(STRIP_END) }
}

/// The scroll that brings thumbnail `index` fully on screen, changing `scroll` as little as possible.
pub(crate) fn strip_scroll_to(aspects: &[f64], dpi: u32, height: i32, scroll: i32, index: usize, wide: i32) -> i32 {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let size = thumb_size(aspects, dpi, wide, height);
    let Some(rect) = layout_thumbs(aspects, dpi, 0, wide, size).get(index).copied() else { return scroll };
    let (top, end) = (s(hundredths(size.top)), end_room(size, dpi, wide));
    let wanted = if rect.top - top < scroll {
        rect.top - top
    } else if rect.bottom + end > scroll + height {
        rect.bottom + end - height
    } else {
        scroll
    };
    wanted.clamp(0, strip_scroll_limit(aspects, dpi, height, wide))
}

/// How far one wheel notch or scroll arrow moves the thumbnails: one row.
fn strip_pitch(aspects: &[f64], dpi: u32, wide: i32, height: i32) -> i32 {
    let rects = strip_layout(aspects, dpi, 0, wide, height);
    let row = |rect: &RECT| rects.iter().position(|other| other.top > rect.top).map(|next| rects[next].top - rect.top);
    rects.first().and_then(row).unwrap_or_else(|| {
        let size = thumb_size(aspects, dpi, wide, height);
        rects.first().map_or(260, |rect| rect.bottom - rect.top) + hundredths(size.gap) * dpi.max(96) as i32 / 96
    })
}

/// The band behind a thumbnail, edge and face: the shown page's pale blue one, and in the strip and
/// 축소판 배치 a paler one with a stronger edge under the pointer (Hangul's #E9EEFB edged #90A5DC,
/// 12-15 and 12-18 captures).
pub(crate) fn thumb_band(current: bool, hovered: bool) -> Option<([u8; 3], [u8; 3])> {
    if current {
        Some(([0xB5, 0xC2, 0xE3], [0xD9, 0xE2, 0xF6]))
    } else if hovered {
        Some(([0x90, 0xA5, 0xDC], [0xE9, 0xEE, 0xFB]))
    } else {
        None
    }
}

/// A page of the show: its page in the PDF and its section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowPage {
    pub(crate) pdf_index: u32,
    pub(crate) section: usize,
}

/// The pages a show goes through and where it starts: only pages of 프레젠테이션 구역, from the
/// current section when it is one, otherwise from the next one (Hangul's help); `None` when the
/// document has no 프레젠테이션 구역.
pub(crate) fn plan(page_sections: &[usize], is_presentation: impl Fn(usize) -> bool, current_section: usize) -> Option<(Vec<ShowPage>, usize)> {
    let pages: Vec<ShowPage> = page_sections.iter().enumerate()
        .filter(|(_, section)| is_presentation(**section))
        .map(|(index, section)| ShowPage { pdf_index: index as u32, section: *section })
        .collect();
    if pages.is_empty() {
        return None;
    }
    let start = pages.iter().position(|page| page.section >= current_section).unwrap_or(0);
    Some((pages, start))
}

/// A section's settings as the show draws them.
pub(crate) struct ShowSection {
    pub(crate) settings: Presentation,
    /// The decoded 그림 (premultiplied BGRA rows) after its 그림 효과, 밝기 and 대비.
    pub(crate) picture: Option<crate::custom_skin::Picture>,
    pub(crate) sound: Option<Vec<u8>>,
}

/// Applies 그림 효과 (회색조, 흑백), 밝기 and 대비 to a picture, as Hangul's picture fill does.
pub(crate) fn adjust_picture(picture: &mut crate::custom_skin::Picture, image: &PresentationImage) {
    let bright = f64::from(image.bright.clamp(-100, 100)) / 100.0 * 255.0;
    let contrast = (1.0 + f64::from(image.contrast.clamp(-100, 100)) / 100.0).max(0.0);
    if image.effect == 0 && image.bright == 0 && image.contrast == 0 {
        return;
    }
    for pixel in picture.bytes.chunks_exact_mut(4) {
        let mut rgb = [f64::from(pixel[2]), f64::from(pixel[1]), f64::from(pixel[0])];
        if image.effect >= 1 {
            let grey = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
            let grey = if image.effect == 2 { if grey >= 128.0 { 255.0 } else { 0.0 } } else { grey };
            rgb = [grey; 3];
        }
        for value in &mut rgb {
            *value = ((*value - 128.0) * contrast + 128.0 + bright).clamp(0.0, f64::from(pixel[3]));
        }
        pixel[2] = rgb[0] as u8;
        pixel[1] = rgb[1] as u8;
        pixel[0] = rgb[2] as u8;
    }
}

type Drawn = (u32, Option<PrintRasterPage>);

/// An off-screen GDI bitmap the size of the screen.
struct Frame {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}

impl Frame {
    fn new(window: HWND, width: i32, height: i32) -> Option<Self> {
        let screen = unsafe { GetDC(Some(window)) };
        let dc = unsafe { CreateCompatibleDC(Some(screen)) };
        let bitmap = unsafe { CreateCompatibleBitmap(screen, width.max(1), height.max(1)) };
        unsafe { ReleaseDC(Some(window), screen) };
        if dc.is_invalid() || bitmap.is_invalid() {
            return None;
        }
        let old = unsafe { SelectObject(dc, HGDIOBJ(bitmap.0)) };
        Some(Self { dc, bitmap, old })
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

struct Transition {
    from: Frame,
    effect: u8,
    started: Instant,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PenMode {
    Off,
    Pen,
    Eraser,
}

/// 프레젠테이션 숨은 메뉴: when the buttons at the bottom right show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HiddenMenu {
    Auto,
    Always,
    Never,
}

/// A 펜 line: its colour and points in client pixels.
#[derive(Clone, Debug)]
struct Stroke {
    colour: [u8; 3],
    points: Vec<POINT>,
}

/// The buttons of the 숨은 메뉴, right to left from the bottom-right corner. Hangul's (12-13 and 12-18
/// captures, 2560 x 1440): six faint outline pictures about 20 pixels square with no button face,
/// left to right 이전 쪽, 다음 쪽, 펜, 쪽 맞춤/폭 맞춤, 크게 보기 and 표시 모니터 변경 (the tooltips
/// that follow 빠른 메뉴's names in its strings), centred at x 2281, 2328, 2374, 2419, 2466 and 2511
/// and y 1421.
const HIDDEN_BUTTONS: [HiddenButton; 6] =
    [HiddenButton::Monitor, HiddenButton::Double, HiddenButton::Fit, HiddenButton::Pen, HiddenButton::Next, HiddenButton::Previous];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HiddenButton {
    Previous,
    Next,
    Pen,
    /// 쪽 맞춤/폭 맞춤: switches between the two.
    Fit,
    /// 크게 보기.
    Double,
    /// 표시 모니터 변경.
    Monitor,
}

/// The 숨은 메뉴 button's centre is 49 pixels before the right edge for the first and 46 further
/// left for each next one, 19 above the bottom; each takes 24 pixels square.
const HIDDEN_RIGHT: i32 = 49;
const HIDDEN_PITCH: i32 = 46;
const HIDDEN_BOTTOM: i32 = 19;
const HIDDEN_SIZE: i32 = 24;

/// Where the 숨은 메뉴 button `index` sits in `area`, at `dpi`.
fn hidden_button_rect(area: RECT, index: usize, dpi: u32) -> RECT {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let (x, y) = (area.right - s(HIDDEN_RIGHT + HIDDEN_PITCH * index as i32), area.bottom - s(HIDDEN_BOTTOM));
    let half = s(HIDDEN_SIZE) / 2;
    RECT { left: x - half, top: y - half, right: x + half, bottom: y + half }
}

/// Whether a 숨은 메뉴 button can be used: Hangul greys 이전 쪽 on the first page and 다음 쪽 on the
/// last; 표시 모니터 변경 wants a second monitor, as in 빠른 메뉴.
fn hidden_button_enabled(button: HiddenButton, position: usize, count: usize, monitors: i32) -> bool {
    match button {
        HiddenButton::Previous => position > 0,
        HiddenButton::Next => position + 1 < count,
        HiddenButton::Monitor => monitors > 1,
        _ => true,
    }
}

/// What a 숨은 메뉴 button does, as the 빠른 메뉴 entry of the same name; 쪽 맞춤/폭 맞춤 goes to
/// 폭 맞춤 from 쪽 맞춤 and to 쪽 맞춤 otherwise, and 크게 보기 goes back to 쪽 맞춤 when on.
fn hidden_button_item(button: HiddenButton, zoom: Zoom) -> MenuItem {
    match button {
        HiddenButton::Previous => MenuItem::Step(Step::Previous),
        HiddenButton::Next => MenuItem::Step(Step::Next),
        HiddenButton::Pen => MenuItem::Pen,
        HiddenButton::Fit => MenuItem::Zoom(if zoom == Zoom::Page { Zoom::Width } else { Zoom::Page }),
        HiddenButton::Double => MenuItem::Zoom(if zoom == Zoom::Double { Zoom::Page } else { Zoom::Double }),
        HiddenButton::Monitor => MenuItem::Monitor,
    }
}

/// `top` laid over `back` with `percent` opacity.
fn blend(top: [u8; 3], percent: u32, back: [u8; 3]) -> [u8; 3] {
    let percent = percent.min(100);
    std::array::from_fn(|i| ((u32::from(top[i]) * percent + u32::from(back[i]) * (100 - percent) + 50) / 100) as u8)
}

/// The 숨은 메뉴 pictures' outline and face over `back`: Hangul's were #2E2E2E at 41 % over white at
/// 60 %, and greyed #2E2E2E at 14 % over white at 20 % (#A9A9A9 / #E2E2E2 on a white page, #A98B6E
/// over #FFEBD6 / #E2B68A over #FFD6AD on #FFCC99).
fn hidden_button_colours(enabled: bool, back: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    let (ink, face) = if enabled { (41, 60) } else { (14, 20) };
    (blend([0x2E; 3], ink, back), blend([0xFF; 3], face, back))
}

struct Show {
    pages: Vec<ShowPage>,
    sections: Vec<Option<ShowSection>>,
    position: Cell<usize>,
    blank: Cell<bool>,
    done: Cell<Option<Option<u32>>>,
    rasters: RefCell<HashMap<u32, Option<PrintRasterPage>>>,
    asked: RefCell<Vec<u32>>,
    requests: Sender<u32>,
    drawn: Receiver<Drawn>,
    zoom: Cell<Zoom>,
    /// The shown page composed over its background, and whether its raster was in it.
    current: RefCell<Option<(Frame, bool)>>,
    backgrounds: RefCell<HashMap<usize, Frame>>,
    transition: RefCell<Option<Transition>>,
    pen: Cell<PenMode>,
    pen_colour: Cell<[u8; 3]>,
    /// Where the quick menu's 펜 색 palette was last drawn on screen, and its DPI.
    palette_origin: Cell<Option<(POINT, u32)>>,
    /// 색 골라내기: the next left click takes the colour under it as 펜 색.
    picking: Cell<bool>,
    strokes: RefCell<HashMap<usize, Vec<Stroke>>>,
    drawing: RefCell<Option<Stroke>>,
    hidden_menu: Cell<HiddenMenu>,
    /// When the mouse last moved, for 자동으로 표시/숨기기.
    moved: Cell<Option<Instant>>,
    seed: Cell<u64>,
    /// The sound playing, kept alive while Windows plays it from memory.
    playing: RefCell<Option<Vec<u8>>>,
    /// 슬라이드 미리 보기: shown, kept open (its pin), closed with its × until the pointer leaves the
    /// edge, and scrolled down by this many pixels. `strip_wide` is 축소판 배치: the thumbnails in
    /// rows over the whole screen.
    strip: Cell<bool>,
    strip_pinned: Cell<bool>,
    strip_closed: Cell<bool>,
    strip_wide: Cell<bool>,
    strip_scroll: Cell<i32>,
    /// Where the pointer last moved, in client pixels.
    pointer: Cell<Option<POINT>>,
    /// Thumbnails drawn so far, by PDF page, and those asked of the thumbnail worker.
    thumbs: RefCell<HashMap<u32, PrintRasterPage>>,
    thumbs_asked: RefCell<std::collections::HashSet<u32>>,
    thumb_requests: Sender<Vec<u32>>,
    thumb_drawn: Receiver<PrintRasterPage>,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u8, module: isize, flags: u32) -> i32;
}
const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

impl Show {
    fn page(&self) -> ShowPage {
        self.pages[self.position.get()]
    }

    fn section(&self, page: ShowPage) -> Option<&ShowSection> {
        self.sections.get(page.section).and_then(Option::as_ref)
    }

    /// Asks the worker for the shown page and its neighbours, and forgets pages far away.
    fn prepare(&self) {
        let position = self.position.get();
        let near: Vec<u32> = (position.saturating_sub(KEEP)..(position + KEEP + 1).min(self.pages.len()))
            .map(|index| self.pages[index].pdf_index).collect();
        self.rasters.borrow_mut().retain(|index, _| near.contains(index));
        self.asked.borrow_mut().retain(|index| near.contains(index));
        let wanted = [Some(position), Some(position + 1), position.checked_sub(1)];
        for index in wanted.into_iter().flatten().filter(|index| *index < self.pages.len()) {
            let pdf = self.pages[index].pdf_index;
            if !self.rasters.borrow().contains_key(&pdf) && !self.asked.borrow().contains(&pdf) {
                self.asked.borrow_mut().push(pdf);
                let _ = self.requests.send(pdf);
            }
        }
    }

    /// Takes finished rasters; `true` when the shown page's arrived.
    fn receive(&self) -> bool {
        let mut shown = false;
        let current = self.page().pdf_index;
        while let Ok((index, raster)) = self.drawn.try_recv() {
            self.asked.borrow_mut().retain(|asked| *asked != index);
            shown |= index == current;
            self.rasters.borrow_mut().insert(index, raster);
        }
        shown
    }

    fn take(&self, window: HWND, step: Step) {
        match step {
            Step::EditPage => self.done.set(Some(Some(self.page().pdf_index))),
            Step::End => self.done.set(Some(None)),
            _ => {
                let before = self.position.get();
                let (position, blank) = apply(step, before as u32, self.pages.len() as u32, self.blank.get());
                self.blank.set(blank);
                if position as usize != before {
                    self.go_to(window, position as usize);
                }
                let _ = unsafe { InvalidateRect(Some(window), None, false) };
            }
        }
    }

    /// Shows page `position` with its section's 화면 전환 and 효과음.
    fn go_to(&self, window: HWND, position: usize) {
        let old = self.current.borrow_mut().take().map(|(frame, _)| frame);
        // A transition still running ends where it is going.
        self.transition.borrow_mut().take();
        self.position.set(position);
        self.drawing.borrow_mut().take();
        if self.strip.get() {
            self.show_thumbnail(window);
        }
        self.prepare();
        self.compose(window);
        let page = self.page();
        let settings = self.section(page).map(|section| &section.settings);
        self.seed.set(self.seed.get().wrapping_add(0x9E37_79B9_7F4A_7C15));
        let effect = settings.map_or(0, |settings| chosen_effect(settings.effect, self.seed.get()));
        if let (Some(from), true) = (old, effect != 0) {
            *self.transition.borrow_mut() = Some(Transition { from, effect, started: Instant::now() });
            unsafe { SetTimer(Some(window), TRANSITION_TIMER, 15, None) };
        }
        if let Some(sound) = self.section(page).and_then(|section| section.sound.clone()) {
            unsafe { PlaySoundW(std::ptr::null(), 0, 0) };
            let playing = sound;
            unsafe { PlaySoundW(playing.as_ptr(), 0, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
            *self.playing.borrow_mut() = Some(playing);
        }
        self.schedule_advance(window);
    }

    /// 자동 시연: moves on after the section's 전환 시간.
    fn schedule_advance(&self, window: HWND) {
        let _ = unsafe { KillTimer(Some(window), ADVANCE_TIMER) };
        let settings = self.section(self.page()).map(|section| &section.settings);
        if let Some(settings) = settings.filter(|settings| settings.autoshow && (1..=600).contains(&settings.show_time)) {
            unsafe { SetTimer(Some(window), ADVANCE_TIMER, settings.show_time * 1000, None) };
        }
    }

    /// Composes the shown page over its section's background into `current`.
    fn compose(&self, window: HWND) {
        let mut area = RECT::default();
        let _ = unsafe { GetClientRect(window, &mut area) };
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let page = self.page();
        if !self.backgrounds.borrow().contains_key(&page.section) {
            if let Some(frame) = Frame::new(window, width, height) {
                paint_background(frame.dc, area, self.section(page));
                self.backgrounds.borrow_mut().insert(page.section, frame);
            }
        }
        let Some(frame) = Frame::new(window, width, height) else { return };
        if let Some(background) = self.backgrounds.borrow().get(&page.section) {
            let _ = unsafe { BitBlt(frame.dc, 0, 0, width, height, Some(background.dc), 0, 0, SRCCOPY) };
        }
        let invert = self.section(page).is_some_and(|section| section.settings.invert_text);
        let rasters = self.rasters.borrow();
        let ready = match rasters.get(&page.pdf_index) {
            Some(Some(raster)) => {
                if let Some(target) = fit(area, raster.width.into(), raster.height.into(), self.zoom.get()) {
                    draw_raster(frame.dc, target, raster, if invert { MERGEPAINT } else { SRCAND });
                }
                true
            }
            Some(None) => {
                text(window, frame.dc, area, "이 쪽을 그릴 수 없습니다.", 16.0);
                true
            }
            None => false,
        };
        *self.current.borrow_mut() = Some((frame, ready));
    }

    /// Each show page's height over its width, from whatever raster of it has arrived, else the
    /// shown page's, else A4's.
    fn aspects(&self) -> Vec<f64> {
        let rasters = self.rasters.borrow();
        let thumbs = self.thumbs.borrow();
        // The page size in DIPs, not the raster's rounded pixels (a small thumbnail rounds a lot).
        let ratio = |raster: &PrintRasterPage| if raster.source_width_dips > 0.0 && raster.source_height_dips > 0.0 {
            f64::from(raster.source_height_dips) / f64::from(raster.source_width_dips)
        } else {
            f64::from(raster.height) / f64::from(raster.width.max(1))
        };
        let fallback = match rasters.get(&self.page().pdf_index) {
            Some(Some(raster)) => ratio(raster),
            _ => A4_HEIGHT_DIPS / 793.7,
        };
        self.pages.iter().map(|page| {
            thumbs.get(&page.pdf_index).map(ratio)
                .or_else(|| rasters.get(&page.pdf_index).and_then(Option::as_ref).map(ratio))
                .unwrap_or(fallback)
        }).collect()
    }

    /// Opens or closes the 슬라이드 미리 보기; opening scrolls the shown page into view.
    fn set_strip(&self, window: HWND, open: bool) {
        if self.strip.get() == open {
            return;
        }
        self.strip.set(open);
        if open {
            self.show_thumbnail(window);
        } else {
            self.strip_pinned.set(false);
            // Hangul's opened as the strip again after its 축소판 배치 was left (12-15).
            self.strip_wide.set(false);
        }
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }

    /// The screen's width while 축소판 배치 spreads the thumbnails over it, else 0.
    fn wide(&self, area: RECT) -> i32 {
        if self.strip_wide.get() { area.right - area.left } else { 0 }
    }

    /// Scrolls the thumbnails so the shown page's is on screen.
    fn show_thumbnail(&self, window: HWND) {
        let (area, dpi) = client_and_dpi(window);
        let scroll = strip_scroll_to(&self.aspects(), dpi, area.bottom - area.top, self.strip_scroll.get(), self.position.get(), self.wide(area));
        self.strip_scroll.set(scroll);
    }

    /// Asks the thumbnail worker for the visible thumbnails not drawn or asked yet.
    fn ask_thumbs(&self, rects: &[RECT], height: i32) {
        let wanted: Vec<u32> = rects.iter().zip(&self.pages)
            .filter(|(rect, _)| rect.bottom >= 0 && rect.top <= height)
            .map(|(_, page)| page.pdf_index)
            .filter(|index| !self.thumbs.borrow().contains_key(index) && !self.thumbs_asked.borrow().contains(index))
            .collect();
        if !wanted.is_empty() {
            self.thumbs_asked.borrow_mut().extend(wanted.iter().copied());
            let _ = self.thumb_requests.send(wanted);
        }
    }

    fn hidden_menu_shown(&self) -> bool {
        match self.hidden_menu.get() {
            HiddenMenu::Always => true,
            HiddenMenu::Never => false,
            HiddenMenu::Auto => self.moved.get().is_some_and(|moved| moved.elapsed().as_millis() < 2500),
        }
    }
}

fn register() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

/// Runs the show over `owner`'s monitor through `pages` from `first` until Esc. Returns the PDF
/// page to edit when the show ended with 현재 쪽 편집.
pub(crate) fn run(
    owner: HWND, pdf: Vec<u8>, pages: Vec<ShowPage>, sections: Vec<Option<ShowSection>>, first: usize,
) -> Result<Option<u32>, String> {
    if pages.is_empty() {
        return Ok(None);
    }
    if !register() {
        return Err("프레젠테이션 창을 만들 수 없습니다.".into());
    }
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("화면 크기를 읽을 수 없어 프레젠테이션을 시작하지 못했습니다.".into());
    }
    let screen = info.rcMonitor;
    let dpi = render_dpi(screen.right - screen.left, screen.bottom - screen.top);
    let (requests, wanted) = channel::<u32>();
    let (finished, drawn) = channel::<Drawn>();
    let pdf = Arc::new(pdf);
    // A second worker draws the 슬라이드 미리 보기 thumbnails, a batch at a time, at about a quarter
    // of the screen's DPI (an A4 thumbnail is 157 pixels wide at 96 DPI).
    let (thumb_requests, thumb_wanted) = channel::<Vec<u32>>();
    let (thumb_finished, thumb_drawn) = channel::<PrintRasterPage>();
    let thumb_dpi = ((match unsafe { GetDpiForWindow(owner) } { 0 => 96, dpi => dpi }) / 4).clamp(18, 96);
    let thumb_pdf = Arc::clone(&pdf);
    let thumb_worker = thread::Builder::new().name("jueony-presentation-thumbnails".into()).spawn(move || {
        while let Ok(batch) = thumb_wanted.recv() {
            let _ = render_page_sequence(&thumb_pdf, batch.iter().copied(), thumb_dpi, |raster| {
                if thumb_finished.send(raster).is_err() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
            });
        }
    }).map_err(|_| "프레젠테이션 쪽을 그릴 작업을 시작할 수 없습니다.".to_owned())?;
    // The worker owns the PDF and its channels; it ends when the show drops its sender.
    let worker = thread::Builder::new().name("jueony-presentation".into()).spawn(move || {
        while let Ok(index) = wanted.recv() {
            let mut page = None;
            let _ = render_page_sequence(&pdf, std::iter::once(index), dpi, |raster| {
                page = Some(raster);
                ControlFlow::Break(())
            });
            if finished.send((index, page)).is_err() {
                break;
            }
        }
    }).map_err(|_| "프레젠테이션 쪽을 그릴 작업을 시작할 수 없습니다.".to_owned())?;
    let show = Show {
        position: Cell::new(first.min(pages.len() - 1)), pages, sections, blank: Cell::new(false), done: Cell::new(None),
        rasters: RefCell::new(HashMap::new()), asked: RefCell::new(Vec::new()), requests, drawn, zoom: Cell::new(Zoom::Page),
        current: RefCell::new(None), backgrounds: RefCell::new(HashMap::new()), transition: RefCell::new(None),
        pen: Cell::new(PenMode::Off), pen_colour: Cell::new(PEN_RED), palette_origin: Cell::new(None), picking: Cell::new(false),
        strokes: RefCell::new(HashMap::new()),
        drawing: RefCell::new(None), hidden_menu: Cell::new(HiddenMenu::Auto), moved: Cell::new(None),
        seed: Cell::new(Instant::now().elapsed().as_nanos() as u64 ^ 0x5DEE_CE66), playing: RefCell::new(None),
        strip: Cell::new(false), strip_pinned: Cell::new(false), strip_closed: Cell::new(false), strip_wide: Cell::new(false),
        strip_scroll: Cell::new(0), pointer: Cell::new(None),
        thumbs: RefCell::new(HashMap::new()), thumbs_asked: RefCell::new(std::collections::HashSet::new()),
        thumb_requests, thumb_drawn,
    };
    show.prepare();
    let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| windows::Win32::Foundation::HINSTANCE(module.0));
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW, CLASS, w!("프레젠테이션"), WS_POPUP, screen.left, screen.top,
            screen.right - screen.left, screen.bottom - screen.top, Some(owner), None, instance, None,
        )
    }.map_err(|_| "프레젠테이션 창을 만들 수 없습니다.".to_owned())?;
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, (&raw const show) as isize);
        SetTimer(Some(window), POLL_TIMER, 40, None);
        SetTimer(Some(window), MENU_TIMER, 500, None);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(window));
    }
    show.compose(window);
    show.schedule_advance(window);
    let mut quit = None;
    let mut message = MSG::default();
    while show.done.get().is_none() {
        let got = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if got.0 <= 0 {
            if message.message == WM_QUIT {
                quit = Some(message.wParam.0 as i32);
            }
            break;
        }
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    unsafe {
        PlaySoundW(std::ptr::null(), 0, 0);
        for timer in [POLL_TIMER, TRANSITION_TIMER, ADVANCE_TIMER, MENU_TIMER] {
            let _ = KillTimer(Some(window), timer);
        }
        let _ = EnableWindow(owner, true);
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let _ = DestroyWindow(window);
        let _ = SetForegroundWindow(owner);
    }
    let result = show.done.get().flatten();
    drop(show);
    let _ = worker.join();
    let _ = thumb_worker.join();
    if let Some(code) = quit {
        unsafe { PostQuitMessage(code) };
    }
    Ok(result)
}

fn colour_ref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

fn fill_rect(dc: HDC, rect: RECT, colour: [u8; 3]) {
    unsafe {
        let brush = CreateSolidBrush(colour_ref(colour));
        FillRect(dc, &rect, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

fn fill_polygon(dc: HDC, points: &[POINT], colour: [u8; 3]) {
    unsafe {
        let brush = CreateSolidBrush(colour_ref(colour));
        let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
        let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
        let _ = Polygon(dc, points);
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

/// Paints a section's 배경 화면 with GDI: 색 or 그러데이션 bands, then 그림 by its 채우기 유형.
fn paint_background(dc: HDC, area: RECT, section: Option<&ShowSection>) {
    let Some(section) = section else { return fill_rect(dc, area, [0, 0, 0]) };
    let fill = &section.settings.fill;
    fill_rect(dc, area, fill.color.map_or([255, 255, 255], |colour| colour.face));
    if let Some(gradation) = &fill.gradation {
        paint_gradation(dc, area, gradation);
    }
    if let (Some(picture), Some(image)) = (&section.picture, &fill.image) {
        paint_picture(dc, area, picture, image.mode);
    }
}

fn paint_gradation(dc: HDC, area: RECT, gradation: &PresentationGradation) {
    let steps = gradation.step.clamp(2, 255);
    let (width, height) = (f64::from(area.right - area.left), f64::from(area.bottom - area.top));
    let centre = (
        f64::from(area.left) + width * f64::from(gradation.center_x.clamp(0, 100)) / 100.0,
        f64::from(area.top) + height * f64::from(gradation.center_y.clamp(0, 100)) / 100.0,
    );
    let point = |x: f64, y: f64| POINT { x: x.round() as i32, y: y.round() as i32 };
    let saved = unsafe { SaveDC(dc) };
    let _ = unsafe { IntersectClipRect(dc, area.left, area.top, area.right, area.bottom) };
    let reach = width.hypot(height);
    let angle = f64::from(gradation.angle).to_radians();
    match gradation.kind {
        // 원형: rings from the 중심 outwards.
        2 => {
            let radius = [(area.left, area.top), (area.right, area.top), (area.left, area.bottom), (area.right, area.bottom)]
                .iter().map(|&(x, y)| (f64::from(x) - centre.0).hypot(f64::from(y) - centre.1)).fold(1.0, f64::max);
            for band in (0..steps).rev() {
                let r = radius * f64::from(band + 1) / f64::from(steps);
                let colour = gradation_colour(gradation, f64::from(band) / f64::from(steps));
                unsafe {
                    let brush = CreateSolidBrush(colour_ref(colour));
                    let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
                    let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
                    let _ = Ellipse(dc, (centre.0 - r) as i32, (centre.1 - r) as i32, (centre.0 + r) as i32 + 1, (centre.1 + r) as i32 + 1);
                    SelectObject(dc, old_pen);
                    SelectObject(dc, old_brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }
            }
        }
        // 사각형: nested squares turned by 기울임.
        4 => {
            let (sin, cos) = angle.sin_cos();
            for band in (0..steps).rev() {
                let half = reach * f64::from(band + 1) / f64::from(steps);
                let corners: Vec<POINT> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter()
                    .map(|&(x, y)| point(centre.0 + half * (x * cos - y * sin), centre.1 + half * (x * sin + y * cos))).collect();
                fill_polygon(dc, &corners, gradation_colour(gradation, f64::from(band) / f64::from(steps)));
            }
        }
        // 원뿔형: wedges around the 중심 starting at 기울임.
        3 => {
            for band in 0..steps {
                let a = angle + std::f64::consts::TAU * f64::from(band) / f64::from(steps);
                let b = angle + std::f64::consts::TAU * f64::from(band + 1) / f64::from(steps);
                let wedge = [
                    point(centre.0, centre.1), point(centre.0 + reach * a.sin(), centre.1 - reach * a.cos()),
                    point(centre.0 + reach * b.sin(), centre.1 - reach * b.cos()),
                ];
                fill_polygon(dc, &wedge, gradation_colour(gradation, f64::from(band) / f64::from(steps)));
            }
        }
        // 줄무늬형: bands across the direction 기울임 gives (0 runs top to bottom, 90 left to right).
        _ => {
            let direction = (angle.sin(), angle.cos());
            let across = (direction.1, -direction.0);
            let corners = [(area.left, area.top), (area.right, area.top), (area.left, area.bottom), (area.right, area.bottom)];
            let projections: Vec<f64> = corners.iter().map(|&(x, y)| f64::from(x) * direction.0 + f64::from(y) * direction.1).collect();
            let (low, high) = (projections.iter().copied().fold(f64::MAX, f64::min), projections.iter().copied().fold(f64::MIN, f64::max));
            let origin = (centre.0 - direction.0 * (centre.0 * direction.0 + centre.1 * direction.1 - low),
                centre.1 - direction.1 * (centre.0 * direction.0 + centre.1 * direction.1 - low));
            let length = (high - low).max(1.0);
            for band in 0..steps {
                let (from, to) = (length * f64::from(band) / f64::from(steps), length * f64::from(band + 1) / f64::from(steps) + 1.0);
                let at = |distance: f64, side: f64| point(
                    origin.0 + direction.0 * distance + across.0 * side, origin.1 + direction.1 * distance + across.1 * side,
                );
                let strip = [at(from, -reach), at(from, reach), at(to, reach), at(to, -reach)];
                fill_polygon(dc, &strip, gradation_colour(gradation, f64::from(band) / f64::from(steps)));
            }
        }
    }
    let _ = unsafe { RestoreDC(dc, saved) };
}

fn picture_info(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
        },
        ..Default::default()
    }
}

/// 그림 by its 채우기 유형: 바둑판식으로 (0–4), 크기에 맞추어 (5), placed at its size (6–14), or 확대 (15).
fn paint_picture(dc: HDC, area: RECT, picture: &crate::custom_skin::Picture, mode: u8) {
    let (width, height) = (picture.width as i32, picture.height as i32);
    if width <= 0 || height <= 0 || picture.bytes.len() < (width * height * 4) as usize {
        return;
    }
    let info = picture_info(width, height);
    let blit = |x: i32, y: i32, w: i32, h: i32| unsafe {
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        StretchDIBits(dc, x, y, w, h, 0, 0, width, height, Some(picture.bytes.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
    };
    let (area_width, area_height) = (area.right - area.left, area.bottom - area.top);
    match mode {
        5 => blit(area.left, area.top, area_width, area_height),
        15 => {
            let scale = (f64::from(area_width) / f64::from(width)).max(f64::from(area_height) / f64::from(height));
            let (w, h) = ((f64::from(width) * scale) as i32, (f64::from(height) * scale) as i32);
            blit(area.left + (area_width - w) / 2, area.top + (area_height - h) / 2, w, h);
        }
        0..=4 => {
            let columns: Vec<i32> = match mode {
                3 => vec![area.left],
                4 => vec![area.right - width],
                _ => (0..(area_width + width - 1) / width).map(|column| area.left + column * width).collect(),
            };
            let rows: Vec<i32> = match mode {
                1 => vec![area.top],
                2 => vec![area.bottom - height],
                _ => (0..(area_height + height - 1) / height).map(|row| area.top + row * height).collect(),
            };
            for y in &rows {
                for x in &columns {
                    blit(*x, *y, width, height);
                }
            }
        }
        _ => {
            // 6 가운데로, 7 가운데 위로, 8 가운데 아래로, 9–11 왼쪽 가운데/위/아래로, 12–14 오른쪽.
            let x = match mode { 9..=11 => area.left, 12..=14 => area.right - width, _ => area.left + (area_width - width) / 2 };
            let y = match mode {
                7 | 10 | 13 => area.top,
                8 | 11 | 14 => area.bottom - height,
                _ => area.top + (area_height - height) / 2,
            };
            blit(x, y, width, height);
        }
    }
}

/// Puts the page content on the background: `SRCAND` keeps the background under white paper, and
/// `MERGEPAINT` (검은색 글자를 흰색으로) turns black text white.
fn draw_raster(dc: HDC, target: RECT, raster: &PrintRasterPage, operation: ROP_CODE) {
    let (width, height) = (raster.width as i32, raster.height as i32);
    if raster.bgrx.len() < raster.stride.saturating_mul(raster.height as usize) {
        return;
    }
    let info = picture_info(width, height);
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        StretchDIBits(
            dc, target.left, target.top, target.right - target.left, target.bottom - target.top, 0, 0, width, height,
            Some(raster.bgrx.as_ptr().cast()), &info, DIB_RGB_COLORS, operation,
        );
    }
}

fn text(window: HWND, dc: HDC, area: RECT, value: &str, points: f32) {
    let dpi = match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi };
    let mut face = LOGFONTW { lfHeight: -((points * dpi as f32 / 72.0).round() as i32), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    let font = unsafe { CreateFontIndirectW(&face) };
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    let mut rect = area;
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x0080_8080));
        DrawTextW(dc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}

fn draw_strokes(dc: HDC, strokes: &[Stroke], width: i32) {
    for stroke in strokes {
        if stroke.points.len() < 2 {
            continue;
        }
        unsafe {
            let pen = CreatePen(PS_SOLID, width, colour_ref(stroke.colour));
            let old = SelectObject(dc, HGDIOBJ(pen.0));
            let _ = Polyline(dc, &stroke.points);
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
}

/// A part of a 숨은 메뉴 picture, in pixels at 96 DPI from the button's centre.
#[derive(Clone, Debug, PartialEq)]
enum HiddenShape {
    /// A closed outline with a face.
    Face(Vec<(i32, i32)>),
    /// A circle with a face: centre and radius.
    Ring((i32, i32), i32),
    /// An open line.
    Stroke(Vec<(i32, i32)>),
}

/// Jueony's own simple pictures for the 숨은 메뉴 buttons (not Hancom's icons), about 20 pixels
/// square like Hangul's: block arrows, a pencil, a framed page, a magnifier and two screens.
fn hidden_button_shapes(button: HiddenButton) -> Vec<HiddenShape> {
    let arrow = |sign: i32| HiddenShape::Face(
        [(-11, 0), (-2, -8), (-2, -4), (11, -4), (11, 4), (-2, 4), (-2, 8)].iter().map(|&(x, y)| (x * sign, y)).collect(),
    );
    match button {
        HiddenButton::Previous => vec![arrow(1)],
        HiddenButton::Next => vec![arrow(-1)],
        HiddenButton::Pen => vec![HiddenShape::Face(vec![(-9, 9), (-8, 4), (5, -9), (9, -5), (-4, 8)]), HiddenShape::Stroke(vec![(-8, 4), (-4, 8)])],
        HiddenButton::Fit => vec![HiddenShape::Face(vec![(-9, -9), (9, -9), (9, 9), (-9, 9)]), HiddenShape::Face(vec![(-5, -5), (5, -5), (5, 5), (-5, 5)])],
        HiddenButton::Double => vec![HiddenShape::Ring((-2, -2), 7), HiddenShape::Stroke(vec![(3, 3), (9, 9)])],
        HiddenButton::Monitor => vec![
            HiddenShape::Face(vec![(-10, -9), (2, -9), (2, 1), (-10, 1)]),
            HiddenShape::Face(vec![(-2, -1), (10, -1), (10, 9), (-2, 9)]),
        ],
    }
}

/// The 숨은 메뉴: Hangul's faint pictures without button faces at the bottom right; 이전 쪽 and
/// 다음 쪽 grey out at the ends of the show.
fn draw_hidden_menu(dc: HDC, area: RECT, dpi: u32, show: &Show) {
    use windows::Win32::Graphics::Gdi::GetPixel;
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let monitors = unsafe { GetSystemMetrics(SM_CMONITORS) };
    for (index, button) in HIDDEN_BUTTONS.iter().enumerate() {
        let rect = hidden_button_rect(area, index, dpi);
        let enabled = hidden_button_enabled(*button, show.position.get(), show.pages.len(), monitors);
        // The page under the button, read at its corner (outside the picture).
        let back = unsafe { GetPixel(dc, rect.left, rect.top) }.0;
        let back = [(back & 0xFF) as u8, ((back >> 8) & 0xFF) as u8, ((back >> 16) & 0xFF) as u8];
        let (ink, mut face) = hidden_button_colours(enabled, back);
        // 펜 switched on shows in the strip's band colour (not measured in Hangul).
        if *button == HiddenButton::Pen && show.pen.get() == PenMode::Pen {
            face = [0xD9, 0xE2, 0xF6];
        }
        let (cx, cy) = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
        let at = |&(x, y): &(i32, i32)| POINT { x: cx + s(x), y: cy + s(y) };
        unsafe {
            let pen = CreatePen(PS_SOLID, s(1), colour_ref(ink));
            let brush = CreateSolidBrush(colour_ref(face));
            let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
            let old_brush = SelectObject(dc, HGDIOBJ(brush.0));
            for shape in hidden_button_shapes(*button) {
                match shape {
                    HiddenShape::Face(points) => {
                        let points: Vec<POINT> = points.iter().map(at).collect();
                        let _ = Polygon(dc, &points);
                    }
                    HiddenShape::Ring(centre, radius) => {
                        let centre = at(&centre);
                        let _ = Ellipse(dc, centre.x - s(radius), centre.y - s(radius), centre.x + s(radius) + 1, centre.y + s(radius) + 1);
                    }
                    HiddenShape::Stroke(points) => {
                        let points: Vec<POINT> = points.iter().map(at).collect();
                        let _ = Polyline(dc, &points);
                    }
                }
            }
            SelectObject(dc, old_brush);
            SelectObject(dc, old_pen);
            let _ = DeleteObject(HGDIOBJ(brush.0));
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
    }
}

fn client_and_dpi(window: HWND) -> (RECT, u32) {
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut area) };
    (area, match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi })
}

/// What a point of the 슬라이드 미리 보기 strip is over.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StripHit {
    /// 축소판 배치: the thumbnails over the whole screen, or back in the strip.
    Layout,
    Pin,
    Close,
    ScrollUp,
    ScrollDown,
    /// The thumbnail of show page `0`.
    Page(usize),
    /// Anywhere else in the strip.
    Inside,
}

/// The strip's top-right buttons (축소판 배치, pin, then ×) and scroll arrows at `dpi` over `area`.
/// They keep their distance from the strip's right edge: Hangul's stood 57, 36 and 13 pixels
/// before it in the strip (260 wide) and in 축소판 배치 (`wide`, the whole screen) alike (12-15).
fn strip_buttons(area: RECT, dpi: u32, wide: i32) -> [(StripHit, RECT); 5] {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let right = strip_width(dpi, wide);
    let bar = right - s(1 + STRIP_SCROLL);
    [
        (StripHit::Layout, RECT { left: right - s(65), top: s(2), right: right - s(49), bottom: s(18) }),
        (StripHit::Pin, RECT { left: right - s(44), top: s(2), right: right - s(28), bottom: s(18) }),
        (StripHit::Close, RECT { left: right - s(20), top: s(2), right: right - s(4), bottom: s(18) }),
        (StripHit::ScrollUp, RECT { left: bar, top: s(22), right: right - s(1), bottom: s(40) }),
        (StripHit::ScrollDown, RECT { left: bar, top: area.bottom - s(40), right: right - s(1), bottom: area.bottom - s(22) }),
    ]
}

fn strip_hit(show: &Show, area: RECT, dpi: u32, point: POINT) -> Option<StripHit> {
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let wide = show.wide(area);
    let width = strip_width(dpi, wide);
    if !show.strip.get() || point.x >= width {
        return None;
    }
    let inside = |rect: &RECT| (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y);
    if let Some((hit, _)) = strip_buttons(area, dpi, wide).iter().find(|(_, rect)| inside(rect)) {
        return Some(*hit);
    }
    let rects = strip_layout(&show.aspects(), dpi, show.strip_scroll.get(), wide, area.bottom - area.top);
    Some(rects.iter().position(|rect| point.x < width - s(1 + STRIP_SCROLL) && inside(rect)).map_or(StripHit::Inside, StripHit::Page))
}

/// 슬라이드 미리 보기 (Hangul's help): the pointer at the screen's left edge opens the strip, and
/// leaving it closes it unless pinned; × keeps it closed until the pointer leaves the edge.
fn track_strip(window: HWND, show: &Show, point: POINT) {
    let (area, dpi) = client_and_dpi(window);
    let width = strip_width(dpi, show.wide(area));
    if point.x > area.left {
        if show.strip_closed.get() && point.x >= width {
            show.strip_closed.set(false);
        }
    } else if show.drawing.borrow().is_none() && !show.strip_closed.get() && !show.blank.get() {
        show.set_strip(window, true);
    }
    if show.strip.get() && point.x >= width && !show.strip_pinned.get() {
        show.set_strip(window, false);
    }
}

/// Scrolls the strip by `delta` pixels within its limits.
fn scroll_strip(window: HWND, show: &Show, delta: i32) {
    let (area, dpi) = client_and_dpi(window);
    let limit = strip_scroll_limit(&show.aspects(), dpi, area.bottom - area.top, show.wide(area));
    let scroll = (show.strip_scroll.get() + delta).clamp(0, limit);
    if scroll != show.strip_scroll.get() {
        show.strip_scroll.set(scroll);
        let _ = unsafe { InvalidateRect(Some(window), None, false) };
    }
}

/// The 슬라이드 미리 보기 strip as Hangul 2024 draws it (12-13 capture): a light grey panel with a
/// black edge at the left of the screen, the pages as white thumbnails with their page numbers at
/// their left, the shown page on a pale blue band, a scroll bar at the right and the 축소판 배치,
/// pin and × buttons at the top right. In 축소판 배치 the same panel covers the screen and the
/// thumbnails stand in rows (12-15 capture).
fn paint_strip(dc: HDC, area: RECT, dpi: u32, show: &Show) {
    use windows::Win32::Graphics::Gdi::{DT_RIGHT, DT_TOP, LineTo, MoveToEx, NULL_BRUSH, Rectangle};
    let s = |value: i32| value * dpi.max(96) as i32 / 96;
    let wide = show.wide(area);
    let width = strip_width(dpi, wide);
    let panel = RECT { left: area.left, top: area.top, right: area.left + width, bottom: area.bottom };
    fill_rect(dc, panel, [0xF0, 0xF0, 0xF0]);
    let height = area.bottom - area.top;
    let aspects = show.aspects();
    let size = thumb_size(&aspects, dpi, wide, height);
    let rects = strip_layout(&aspects, dpi, show.strip_scroll.get(), wide, height);
    show.ask_thumbs(&rects, height);
    // The strip and 축소판 배치 both mark the thumbnail under the pointer (Hangul's, 12-15 and
    // 12-18 captures: the same band as the current page's, not between thumbnails).
    let hovered = match show.pointer.get() {
        Some(point) => match strip_hit(show, area, dpi, point) {
            Some(StripHit::Page(position)) => Some(position),
            _ => None,
        },
        _ => None,
    };
    let line = |dc: HDC, points: &[(i32, i32)], colour: [u8; 3]| unsafe {
        let pen = CreatePen(PS_SOLID, 1, colour_ref(colour));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        if let Some(&(x, y)) = points.first() {
            let _ = MoveToEx(dc, x, y, None);
        }
        for &(x, y) in &points[1..] {
            let _ = LineTo(dc, x, y);
        }
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    };
    let frame = |dc: HDC, rect: RECT, edge: [u8; 3], face: Option<[u8; 3]>| unsafe {
        if let Some(face) = face {
            fill_rect(dc, rect, face);
        }
        let pen = CreatePen(PS_SOLID, 1, colour_ref(edge));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let _ = Rectangle(dc, rect.left, rect.top, rect.right, rect.bottom);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    };
    let mut face = LOGFONTW { lfHeight: -s(size.number_font), lfWeight: 400, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    let font = unsafe { CreateFontIndirectW(&face) };
    let bar = width - s(1 + STRIP_SCROLL);
    let saved = unsafe { SaveDC(dc) };
    let _ = unsafe { IntersectClipRect(dc, panel.left + 1, panel.top + 1, bar, panel.bottom - 1) };
    let thumbs = show.thumbs.borrow();
    for (index, (rect, page)) in rects.iter().zip(&show.pages).enumerate() {
        if rect.bottom + s(8) < 0 || rect.top - s(8) > height {
            continue;
        }
        let current = index == show.position.get();
        let hover = hovered == Some(index);
        if let Some((edge, fill)) = thumb_band(current, hover) {
            let band = RECT { left: rect.left - s(size.band_left), top: rect.top - s(7), right: rect.right + s(7), bottom: rect.bottom + s(7) };
            frame(dc, band, edge, Some(fill));
        }
        frame(dc, *rect, [0xAB, 0xAB, 0xAB], Some([0xFF, 0xFF, 0xFF]));
        if let Some(raster) = thumbs.get(&page.pdf_index) {
            let inner = RECT { left: rect.left + 1, top: rect.top + 1, right: rect.right - 1, bottom: rect.bottom - 1 };
            draw_raster(dc, inner, raster, SRCCOPY);
        }
        // The document's page number, its digits 18 pixels tall from 13 below the thumbnail's top and
        // ending 7 pixels before it (12-13 capture).
        let mut text: Vec<u16> = (page.pdf_index + 1).to_string().encode_utf16().collect();
        let mut place = RECT { left: rect.left - s(size.left), top: rect.top + s(3), right: rect.left - s(size.number_right), bottom: rect.top + s(40) };
        unsafe {
            let old = SelectObject(dc, HGDIOBJ(font.0));
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, colour_ref(if current || hover { [0x57, 0x75, 0xC1] } else { [0x5A, 0x5A, 0x5A] }));
            DrawTextW(dc, &mut text, &mut place, DT_RIGHT | DT_TOP | DT_SINGLELINE);
            SelectObject(dc, old);
        }
    }
    drop(thumbs);
    let _ = unsafe { RestoreDC(dc, saved) };
    let _ = unsafe { DeleteObject(HGDIOBJ(font.0)) };
    // The scroll bar: a white rule, the up and down arrows, and a thumb when the pages overflow.
    line(dc, &[(bar, panel.top + 1), (bar, panel.bottom - 1)], [0xFF, 0xFF, 0xFF]);
    let limit = strip_scroll_limit(&show.aspects(), dpi, height, wide);
    let arrow = if limit > 0 { [0xA4, 0xA4, 0xA4] } else { [0xC8, 0xC8, 0xC8] };
    let middle = (bar + width - s(1)) / 2;
    for (y, up) in [(s(28), true), (area.bottom - s(34), false)] {
        let (tip, base) = if up { (y, y + s(5)) } else { (y + s(5), y) };
        let points = [POINT { x: middle, y: tip }, POINT { x: middle + s(4), y: base }, POINT { x: middle - s(4), y: base }];
        fill_polygon(dc, &points, arrow);
    }
    if limit > 0 {
        let track = (s(42), area.bottom - s(42));
        let span = track.1 - track.0;
        let length = (i64::from(span) * i64::from(height) / i64::from(height + limit)).max(i64::from(s(20))) as i32;
        let top = track.0 + ((span - length) as i64 * i64::from(show.strip_scroll.get()) / i64::from(limit)) as i32;
        fill_rect(dc, RECT { left: middle - s(3), top, right: middle + s(3), bottom: top + length }, [0xC2, 0xC2, 0xC2]);
    }
    // 축소판 배치, pin and × at the top right, plain marks: four squares for the rows of
    // thumbnails, and two, one above the other, for the way back to the strip.
    let [(_, layout), (_, pin), (_, close), _, _] = strip_buttons(area, dpi, wide);
    let (lx, ly) = ((layout.left + layout.right) / 2, (layout.top + layout.bottom) / 2);
    let columns: &[i32] = if wide > 0 { &[-3] } else { &[-6, 1] };
    for &dx in columns {
        for dy in [-6, 1] {
            frame(dc, RECT { left: lx + s(dx), top: ly + s(dy), right: lx + s(dx + 5), bottom: ly + s(dy + 5) }, [0x9A, 0x9A, 0x9A], None);
        }
    }
    let ink = if wide > 0 {
        [0xC8, 0xC8, 0xC8]
    } else if show.strip_pinned.get() {
        [0x57, 0x75, 0xC1]
    } else {
        [0x9A, 0x9A, 0x9A]
    };
    let (px, py) = ((pin.left + pin.right) / 2, (pin.top + pin.bottom) / 2);
    line(dc, &[(px - s(5), py), (px + s(1), py)], ink);
    frame(dc, RECT { left: px + s(1), top: py - s(3), right: px + s(6), bottom: py + s(4) }, ink, None);
    let (cx, cy) = ((close.left + close.right) / 2, (close.top + close.bottom) / 2);
    line(dc, &[(cx - s(3), cy - s(3)), (cx + s(4), cy + s(4))], [0x9A, 0x9A, 0x9A]);
    line(dc, &[(cx + s(3), cy - s(3)), (cx - s(4), cy + s(4))], [0x9A, 0x9A, 0x9A]);
    frame(dc, panel, [0, 0, 0], None);
}

fn paint(window: HWND, show: &Show) {
    let mut paint = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(window, &mut paint) };
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut area) };
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let dpi = match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi };
    if let Some(back) = Frame::new(window, width, height) {
        if show.blank.get() {
            fill_rect(back.dc, area, [0, 0, 0]);
        } else {
            let current = show.current.borrow();
            match (&*show.transition.borrow(), current.as_ref()) {
                (Some(transition), Some((to, _))) => {
                    let progress = transition.started.elapsed().as_secs_f64() * 1000.0 / TRANSITION_MS;
                    let frame = transition_frame(transition.effect, progress, area);
                    unsafe {
                        let _ = BitBlt(back.dc, 0, 0, width, height, Some(transition.from.dc), 0, 0, SRCCOPY);
                        for clip in &frame.clips {
                            let saved = SaveDC(back.dc);
                            let _ = IntersectClipRect(back.dc, clip.left, clip.top, clip.right, clip.bottom);
                            let _ = BitBlt(back.dc, frame.offset.0, frame.offset.1, width, height, Some(to.dc), 0, 0, SRCCOPY);
                            let _ = RestoreDC(back.dc, saved);
                        }
                    }
                }
                (_, Some((frame, ready))) => {
                    let _ = unsafe { BitBlt(back.dc, 0, 0, width, height, Some(frame.dc), 0, 0, SRCCOPY) };
                    if !ready {
                        text(window, back.dc, area, "쪽을 준비하는 중입니다…", 16.0);
                    }
                }
                _ => fill_rect(back.dc, area, [0, 0, 0]),
            }
            if show.transition.borrow().is_none() {
                let pen_width = (PEN_WIDTH * dpi / 96).max(1) as i32;
                if let Some(strokes) = show.strokes.borrow().get(&show.position.get()) {
                    draw_strokes(back.dc, strokes, pen_width);
                }
                if let Some(stroke) = show.drawing.borrow().as_ref() {
                    draw_strokes(back.dc, std::slice::from_ref(stroke), pen_width);
                }
            }
            if show.hidden_menu_shown() {
                draw_hidden_menu(back.dc, area, dpi, show);
            }
            if show.strip.get() {
                paint_strip(back.dc, area, dpi, show);
            }
        }
        let _ = unsafe { BitBlt(dc, 0, 0, width, height, Some(back.dc), 0, 0, SRCCOPY) };
    }
    let _ = unsafe { EndPaint(window, &paint) };
}

/// The distance from `point` to the segment `a`–`b`.
fn segment_distance(point: POINT, a: POINT, b: POINT) -> f64 {
    let (px, py, ax, ay, bx, by) = (f64::from(point.x), f64::from(point.y), f64::from(a.x), f64::from(a.y), f64::from(b.x), f64::from(b.y));
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let t = if length == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / length).clamp(0.0, 1.0) };
    (px - ax - t * dx).hypot(py - ay - t * dy)
}

/// 지우개: removes the strokes passing within `reach` pixels of `point`; `true` when one went.
fn erase_at(strokes: &mut Vec<Stroke>, point: POINT, reach: f64) -> bool {
    let before = strokes.len();
    strokes.retain(|stroke| {
        !stroke.points.windows(2).any(|pair| segment_distance(point, pair[0], pair[1]) <= reach)
            && !(stroke.points.len() == 1 && segment_distance(point, stroke.points[0], stroke.points[0]) <= reach)
    });
    strokes.len() != before
}

/// Quick menu entries (and the 숨은 메뉴's 빠른 메뉴 button).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MenuItem {
    Step(Step),
    Zoom(Zoom),
    Pen,
    Eraser,
    ClearPen,
    /// 펜 색: the colour palette in the quick menu's submenu, with what was clicked in it.
    PenColour(Option<crate::color_palette::Pick>),
    HiddenMenu(HiddenMenu),
    Monitor,
}

fn quick_menu(window: HWND, show: &Show) -> Option<MenuItem> {
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    let position = show.position.get();
    let last = show.pages.len() - 1;
    let mut items: Vec<MenuItem> = Vec::new();
    let add = |menu: HMENU, items: &mut Vec<MenuItem>, item: MenuItem, label: &str, enabled: bool, checked: bool| {
        items.push(item);
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let mut flags = MF_STRING;
        if !enabled {
            flags |= MF_GRAYED;
        }
        if checked {
            flags |= MF_CHECKED;
        }
        let _ = unsafe { AppendMenuW(menu, flags, items.len(), PCWSTR(wide.as_ptr())) };
    };
    let separator = |menu: HMENU| {
        let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
    };
    let submenu = |menu: HMENU, child: HMENU, label: &str| {
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let _ = unsafe { AppendMenuW(menu, MF_POPUP, child.0 as usize, PCWSTR(wide.as_ptr())) };
    };
    // Hangul 2024's quick menu (12-13 UI Automation dump of its show): no key texts, an access key
    // on every entry, 폭 맞춤 and 쪽 맞춤 as entries of their own, and 지우개 offered even with
    // nothing drawn.
    add(menu, &mut items, MenuItem::Step(Step::Previous), "이전 쪽(&P)", position > 0, false);
    add(menu, &mut items, MenuItem::Step(Step::Next), "다음 쪽(&N)", position < last, false);
    add(menu, &mut items, MenuItem::Step(Step::First), "처음 쪽(&B)", position > 0, false);
    add(menu, &mut items, MenuItem::Step(Step::Last), "끝 쪽(&E)", position < last, false);
    separator(menu);
    add(menu, &mut items, MenuItem::Zoom(Zoom::Width), "폭 맞춤(&S)", true, show.zoom.get() == Zoom::Width);
    add(menu, &mut items, MenuItem::Zoom(Zoom::Page), "쪽 맞춤(&O)", true, show.zoom.get() == Zoom::Page);
    let double = show.zoom.get() == Zoom::Double;
    add(menu, &mut items, MenuItem::Zoom(if double { Zoom::Page } else { Zoom::Double }), "크게 보기(&Z)", true, double);
    separator(menu);
    let has_strokes = show.strokes.borrow().get(&position).is_some_and(|strokes| !strokes.is_empty());
    add(menu, &mut items, MenuItem::Pen, "펜(&D)", true, show.pen.get() == PenMode::Pen);
    add(menu, &mut items, MenuItem::Eraser, "지우개(&A)", true, show.pen.get() == PenMode::Eraser);
    add(menu, &mut items, MenuItem::ClearPen, "현재 쪽 펜 지우기(&C)", has_strokes, false);
    // 펜 색 is a submenu holding the colour palette itself (Hangul 2024's 12-13 capture: 테마 색,
    // 팔레트 and 스펙트럼 tabs and 색 골라내기), one owner-drawn entry whose click is read by position.
    let colours = unsafe { CreatePopupMenu() }.ok()?;
    items.push(MenuItem::PenColour(None));
    let _ = unsafe { AppendMenuW(colours, MF_OWNERDRAW, items.len(), PCWSTR(PALETTE_MARK as *const u16)) };
    let info = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE, dwStyle: MNS_NOCHECK, ..Default::default() };
    let _ = unsafe { SetMenuInfo(colours, &info) };
    submenu(menu, colours, "펜 색(&L)");
    separator(menu);
    let hidden = unsafe { CreatePopupMenu() }.ok()?;
    for (mode, label) in [(HiddenMenu::Auto, "자동으로 표시/숨기기"), (HiddenMenu::Always, "항상 표시"), (HiddenMenu::Never, "항상 숨기기")] {
        add(hidden, &mut items, MenuItem::HiddenMenu(mode), label, true, show.hidden_menu.get() == mode);
    }
    submenu(menu, hidden, "프레젠테이션 숨은 메뉴(&H)");
    let monitors = unsafe { GetSystemMetrics(SM_CMONITORS) };
    add(menu, &mut items, MenuItem::Monitor, "표시 모니터 변경(&M)", monitors > 1, false);
    separator(menu);
    add(menu, &mut items, MenuItem::Step(Step::EditPage), "현재 쪽 편집(&T)", true, false);
    add(menu, &mut items, MenuItem::Step(Step::End), "끝내기(&X)", true, false);
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };
    show.palette_origin.set(None);
    let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, window, None) };
    // Destroying the menu destroys its submenus.
    let _ = unsafe { DestroyMenu(menu) };
    let item = usize::try_from(chosen.0).ok().and_then(|chosen| items.get(chosen.checked_sub(1)?)).copied()?;
    if item != MenuItem::PenColour(None) {
        return Some(item);
    }
    let _ = unsafe { GetCursorPos(&mut point) };
    Some(MenuItem::PenColour(palette_pick(show.palette_origin.take(), point)))
}

/// The owner-drawn 펜 색 entry's item data.
const PALETTE_MARK: usize = 0x4A50_454E;

/// What a click at `cursor` (screen pixels) picked in the 펜 색 palette drawn at `origin` with its DPI.
fn palette_pick(origin: Option<(POINT, u32)>, cursor: POINT) -> Option<crate::color_palette::Pick> {
    let (origin, dpi) = origin?;
    let (x, y) = (cursor.x - origin.x, cursor.y - origin.y);
    if x < 0 || y < 0 {
        return None;
    }
    crate::color_palette::menu_pick(x, y, dpi)
}

/// Sizes the 펜 색 palette entry of the quick menu; `false` for any other owner-drawn item.
fn measure_palette(window: HWND, parameter: LPARAM) -> bool {
    use windows::Win32::UI::Controls::{MEASUREITEMSTRUCT, ODT_MENU};
    let item = unsafe { &mut *(parameter.0 as *mut MEASUREITEMSTRUCT) };
    if item.CtlType != ODT_MENU || item.itemData != PALETTE_MARK {
        return false;
    }
    let dpi = match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi } as i32;
    item.itemWidth = (crate::color_palette::MENU_WIDTH * dpi / 96) as u32;
    item.itemHeight = (crate::color_palette::MENU_HEIGHT * dpi / 96) as u32;
    true
}

/// Draws the 펜 색 palette entry and notes where it sits on screen for reading the click.
fn draw_palette(window: HWND, show: &Show, parameter: LPARAM) -> bool {
    use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODT_MENU};
    use windows::Win32::UI::WindowsAndMessaging::GetMenuItemRect;
    let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
    if item.CtlType != ODT_MENU || item.itemData != PALETTE_MARK {
        return false;
    }
    let dpi = match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi };
    crate::color_palette::draw_at(item.hDC, POINT { x: item.rcItem.left, y: item.rcItem.top }, dpi, None);
    // For a menu item, hwndItem is the menu holding it; the palette is its only entry.
    let mut rect = RECT::default();
    if unsafe { GetMenuItemRect(None, HMENU(item.hwndItem.0), 0, &mut rect) }.is_ok() {
        show.palette_origin.set(Some((POINT { x: rect.left, y: rect.top }, dpi)));
    }
    true
}

/// The monitor after the one the show is on, wrapping round.
fn next_monitor(window: HWND) -> Option<RECT> {
    let current = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(current, &mut info) }.as_bool() {
        return None;
    }
    // Look right of the current monitor first, then from the far left.
    let probe = |x: i32, y: i32| {
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) };
        (!monitor.is_invalid() && monitor != current).then_some(monitor)
    };
    let middle = (info.rcMonitor.top + info.rcMonitor.bottom) / 2;
    let found = probe(info.rcMonitor.right + 1, middle).or_else(|| probe(info.rcMonitor.left - 1, middle))
        .or_else(|| probe((info.rcMonitor.left + info.rcMonitor.right) / 2, info.rcMonitor.bottom + 1))
        .or_else(|| probe((info.rcMonitor.left + info.rcMonitor.right) / 2, info.rcMonitor.top - 1))?;
    let mut next = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(found, &mut next) }.as_bool().then_some(next.rcMonitor)
}

fn choose(window: HWND, show: &Show, item: MenuItem) {
    match item {
        MenuItem::Step(step) => return show.take(window, step),
        MenuItem::Zoom(zoom) => {
            show.zoom.set(zoom);
            show.compose(window);
        }
        MenuItem::Pen => show.pen.set(if show.pen.get() == PenMode::Pen { PenMode::Off } else { PenMode::Pen }),
        MenuItem::Eraser => show.pen.set(if show.pen.get() == PenMode::Eraser { PenMode::Off } else { PenMode::Eraser }),
        MenuItem::ClearPen => {
            show.strokes.borrow_mut().remove(&show.position.get());
            if show.pen.get() == PenMode::Eraser {
                show.pen.set(PenMode::Off);
            }
        }
        MenuItem::PenColour(pick) => {
            use crate::color_palette::Pick;
            let colour = match pick {
                Some(Pick::Colour(colour)) => Some(colour),
                Some(Pick::More) => crate::color_palette::more_colours(window),
                // 색 골라내기: the next click on the screen takes its colour.
                Some(Pick::Picker) => {
                    show.picking.set(true);
                    None
                }
                None => None,
            };
            if let Some(colour) = colour {
                show.pen_colour.set(colour);
                show.pen.set(PenMode::Pen);
            }
        }
        MenuItem::HiddenMenu(mode) => show.hidden_menu.set(mode),
        MenuItem::Monitor => {
            if let Some(screen) = next_monitor(window) {
                let _ = unsafe { MoveWindow(window, screen.left, screen.top, screen.right - screen.left, screen.bottom - screen.top, true) };
                show.backgrounds.borrow_mut().clear();
                show.strokes.borrow_mut().clear();
                show.compose(window);
            }
        }
    }
    let _ = unsafe { InvalidateRect(Some(window), None, false) };
}

fn hidden_button_at(window: HWND, show: &Show, point: POINT) -> Option<HiddenButton> {
    if !show.hidden_menu_shown() {
        return None;
    }
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut area) };
    let dpi = match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi };
    HIDDEN_BUTTONS.iter().enumerate().find(|(index, _)| {
        let rect = hidden_button_rect(area, *index, dpi);
        (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
    }).map(|(_, button)| *button)
}

fn point_of(parameter: LPARAM) -> POINT {
    POINT { x: (parameter.0 & 0xFFFF) as i16 as i32, y: ((parameter.0 >> 16) & 0xFFFF) as i16 as i32 }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> LRESULT {
    let show = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Show).as_ref() };
    let Some(show) = show else { return unsafe { DefWindowProcW(window, message, word, parameter) } };
    match message {
        WM_PAINT => paint(window, show),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => match word.0 {
            POLL_TIMER => {
                let mut thumbs = false;
                while let Ok(raster) = show.thumb_drawn.try_recv() {
                    show.thumbs.borrow_mut().insert(raster.index, raster);
                    thumbs = true;
                }
                if thumbs && show.strip.get() {
                    let _ = unsafe { InvalidateRect(Some(window), None, false) };
                }
                let ready = show.current.borrow().as_ref().is_some_and(|(_, ready)| *ready);
                if show.receive() || !ready {
                    if show.rasters.borrow().contains_key(&show.page().pdf_index) && !ready {
                        show.compose(window);
                        let _ = unsafe { InvalidateRect(Some(window), None, false) };
                    }
                }
            }
            TRANSITION_TIMER => {
                let finished = show.transition.borrow().as_ref()
                    .is_none_or(|transition| transition.started.elapsed().as_secs_f64() * 1000.0 >= TRANSITION_MS);
                if finished {
                    show.transition.borrow_mut().take();
                    let _ = unsafe { KillTimer(Some(window), TRANSITION_TIMER) };
                }
                let _ = unsafe { InvalidateRect(Some(window), None, false) };
            }
            ADVANCE_TIMER => {
                if show.position.get() + 1 < show.pages.len() {
                    show.take(window, Step::Next);
                } else {
                    let _ = unsafe { KillTimer(Some(window), ADVANCE_TIMER) };
                }
            }
            MENU_TIMER => {
                if show.hidden_menu.get() == HiddenMenu::Auto {
                    let _ = unsafe { InvalidateRect(Some(window), None, false) };
                }
                // The pointer resting at the edge sends no more moves; look where it is.
                let mut point = POINT::default();
                if unsafe { GetCursorPos(&mut point) }.is_ok() && unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(window, &mut point) }.as_bool() {
                    let (area, _) = client_and_dpi(window);
                    if (area.top..area.bottom).contains(&point.y) && point.x <= area.left {
                        track_strip(window, show, point);
                    }
                }
            }
            _ => {}
        },
        WM_KEYDOWN => {
            let control = unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0;
            match key_step(word.0 as u16, control) {
                Some(step) => show.take(window, step),
                None => return unsafe { DefWindowProcW(window, message, word, parameter) },
            }
        }
        WM_MEASUREITEM if measure_palette(window, parameter) => return LRESULT(1),
        WM_DRAWITEM if draw_palette(window, show, parameter) => return LRESULT(1),
        WM_SETCURSOR => {
            let cursor = match show.pen.get() {
                _ if show.picking.get() => IDC_CROSS,
                PenMode::Pen => IDC_CROSS,
                PenMode::Eraser => IDC_HAND,
                PenMode::Off => IDC_ARROW,
            };
            if let Ok(cursor) = unsafe { LoadCursorW(None, cursor) } {
                unsafe { SetCursor(Some(cursor)) };
            }
            return LRESULT(1);
        }
        WM_LBUTTONDOWN if show.picking.get() => {
            // 색 골라내기: the colour on screen under the click becomes 펜 색 and 펜 goes on.
            show.picking.set(false);
            let mut point = point_of(parameter);
            let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(window, &mut point) };
            let screen = unsafe { GetDC(None) };
            let value = unsafe { windows::Win32::Graphics::Gdi::GetPixel(screen, point.x, point.y) }.0;
            unsafe { ReleaseDC(None, screen) };
            if value != u32::MAX {
                show.pen_colour.set([(value & 0xFF) as u8, ((value >> 8) & 0xFF) as u8, ((value >> 16) & 0xFF) as u8]);
                show.pen.set(PenMode::Pen);
            }
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
        WM_LBUTTONDOWN => {
            let point = point_of(parameter);
            let (area, dpi) = client_and_dpi(window);
            if hidden_button_at(window, show, point).is_some() || strip_hit(show, area, dpi, point).is_some() {
                return LRESULT(0);
            }
            match show.pen.get() {
                PenMode::Pen => {
                    *show.drawing.borrow_mut() = Some(Stroke { colour: show.pen_colour.get(), points: vec![point] });
                    unsafe { SetCapture(window) };
                }
                PenMode::Eraser => {
                    let removed = show.strokes.borrow_mut().get_mut(&show.position.get())
                        .is_some_and(|strokes| erase_at(strokes, point, 6.0));
                    if removed {
                        let _ = unsafe { InvalidateRect(Some(window), None, false) };
                    }
                }
                PenMode::Off => {}
            }
        }
        WM_MOUSEMOVE => {
            show.moved.set(Some(Instant::now()));
            let point = point_of(parameter);
            show.pointer.set(Some(point));
            if let Some(stroke) = show.drawing.borrow_mut().as_mut() {
                stroke.points.push(point);
            }
            track_strip(window, show, point);
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
        WM_LBUTTONUP => {
            let point = point_of(parameter);
            let (area, dpi) = client_and_dpi(window);
            let strip = if show.drawing.borrow().is_none() { strip_hit(show, area, dpi, point) } else { None };
            if let Some(hit) = strip {
                let pitch = strip_pitch(&show.aspects(), dpi, show.wide(area), area.bottom - area.top);
                match hit {
                    // Hangul 2024 (12-15): the button spreads the thumbnails over the screen, and
                    // pressed again brings the strip back, which then closes under a pointer
                    // that is outside it.
                    StripHit::Layout => {
                        show.strip_wide.set(!show.strip_wide.get());
                        show.show_thumbnail(window);
                        track_strip(window, show, point);
                        let _ = unsafe { InvalidateRect(Some(window), None, false) };
                    }
                    // Hangul's pin is dim in 축소판 배치 and pressing it changes nothing (12-15).
                    StripHit::Pin if show.strip_wide.get() => {}
                    StripHit::Pin => {
                        show.strip_pinned.set(!show.strip_pinned.get());
                        let _ = unsafe { InvalidateRect(Some(window), None, false) };
                    }
                    StripHit::Close => {
                        show.strip_closed.set(true);
                        show.set_strip(window, false);
                    }
                    StripHit::ScrollUp => scroll_strip(window, show, -pitch),
                    StripHit::ScrollDown => scroll_strip(window, show, pitch),
                    StripHit::Page(position) => {
                        if position != show.position.get() {
                            show.blank.set(false);
                            show.go_to(window, position);
                            let _ = unsafe { InvalidateRect(Some(window), None, false) };
                        }
                        // Hangul 2024 (12-15): a thumbnail of 축소판 배치 goes to its page and the
                        // thumbnails close; the next time they open as the strip.
                        if show.strip_wide.get() {
                            show.set_strip(window, false);
                        }
                    }
                    StripHit::Inside => {}
                }
            } else if let Some(stroke) = show.drawing.borrow_mut().take() {
                let _ = unsafe { ReleaseCapture() };
                show.strokes.borrow_mut().entry(show.position.get()).or_default().push(stroke);
                let _ = unsafe { InvalidateRect(Some(window), None, false) };
            } else if let Some(button) = hidden_button_at(window, show, point) {
                let monitors = unsafe { GetSystemMetrics(SM_CMONITORS) };
                if hidden_button_enabled(button, show.position.get(), show.pages.len(), monitors) {
                    choose(window, show, hidden_button_item(button, show.zoom.get()));
                }
            } else if show.pen.get() == PenMode::Off {
                // A left click moves on, except while 펜 or 지우개 is on (Hangul's help).
                show.take(window, Step::Next);
            }
        }
        WM_MOUSEWHEEL => {
            let delta = ((word.0 >> 16) & 0xffff) as u16 as i16;
            // Over the 슬라이드 미리 보기 the wheel scrolls its thumbnails.
            let mut point = point_of(parameter);
            let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(window, &mut point) };
            let (area, dpi) = client_and_dpi(window);
            if strip_hit(show, area, dpi, point).is_some() {
                let pitch = strip_pitch(&show.aspects(), dpi, show.wide(area), area.bottom - area.top);
                scroll_strip(window, show, if delta < 0 { pitch } else { -pitch });
            } else {
                show.take(window, if delta < 0 { Step::Next } else { Step::Previous });
            }
        }
        WM_RBUTTONUP => {
            if let Some(item) = quick_menu(window, show) {
                choose(window, show, item);
            }
        }
        WM_CLOSE => show.done.set(Some(None)),
        _ => return unsafe { DefWindowProcW(window, message, word, parameter) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: RECT = RECT { left: 0, top: 0, right: 1000, bottom: 600 };

    #[test]
    fn presentation_keys_follow_hangul_help() {
        assert_eq!(key_step(VK_NEXT.0, false), Some(Step::Next));
        assert_eq!(key_step(VK_SPACE.0, false), Some(Step::Next));
        assert_eq!(key_step(VK_RETURN.0, false), Some(Step::Next));
        assert_eq!(key_step(VK_RETURN.0, true), Some(Step::EditPage));
        assert_eq!(key_step(VK_BACK.0, false), Some(Step::Previous));
        assert_eq!(key_step(VK_LEFT.0, false), Some(Step::Previous));
        assert_eq!(key_step(VK_HOME.0, false), Some(Step::First));
        assert_eq!(key_step(VK_END.0, false), Some(Step::Last));
        assert_eq!(key_step(u16::from(b'B'), false), Some(Step::Blank));
        assert_eq!(key_step(VK_ESCAPE.0, false), Some(Step::End));
        assert_eq!(key_step(u16::from(b'A'), false), None);
    }

    #[test]
    fn steps_stay_inside_the_pages_and_unhide_the_screen() {
        assert_eq!(apply(Step::Next, 0, 3, false), (1, false));
        assert_eq!(apply(Step::Next, 2, 3, false), (2, false), "the last page stays");
        assert_eq!(apply(Step::Previous, 0, 3, false), (0, false));
        assert_eq!(apply(Step::Last, 0, 3, false), (2, false));
        assert_eq!(apply(Step::Blank, 1, 3, false), (1, true));
        assert_eq!(apply(Step::Blank, 1, 3, true), (1, false));
        assert_eq!(apply(Step::Next, 1, 3, true), (2, false), "Enter or PageDown shows the screen and moves on");
        assert_eq!(apply(Step::End, 1, 3, true), (1, true));
    }

    #[test]
    fn pages_fit_the_screen_by_the_chosen_zoom() {
        assert_eq!(render_dpi(1920, 1080), 92);
        assert_eq!(render_dpi(2560, 1440), 123);
        assert_eq!(render_dpi(100, 100), 72);
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let page = fit(area, 794.0, 1123.0, Zoom::Page).unwrap();
        assert_eq!(page.bottom - page.top, 1080, "쪽 맞춤 fills the height");
        assert_eq!((page.left + page.right) / 2, 960);
        let width = fit(area, 794.0, 1123.0, Zoom::Width).unwrap();
        assert_eq!((width.left, width.right, width.top), (0, 1920, 0), "폭 맞춤 fills the width from the top");
        let double = fit(area, 794.0, 1123.0, Zoom::Double).unwrap();
        assert_eq!(double.bottom - double.top, 2160);
        assert!(fit(area, 0.0, 10.0, Zoom::Page).is_none());
    }

    #[test]
    fn transitions_start_empty_and_end_covering_the_screen() {
        for effect in 1..=18 {
            let start = transition_frame(effect, 0.0, AREA);
            let end = transition_frame(effect, 1.0, AREA);
            let covered = |frame: &TransitionFrame| -> i64 {
                frame.clips.iter().map(|clip| {
                    let left = (AREA.left + frame.offset.0).max(clip.left);
                    let right = (AREA.right + frame.offset.0).min(clip.right);
                    let top = (AREA.top + frame.offset.1).max(clip.top);
                    let bottom = (AREA.bottom + frame.offset.1).min(clip.bottom);
                    i64::from((right - left).max(0)) * i64::from((bottom - top).max(0))
                }).sum()
            };
            assert_eq!(covered(&start), 0, "effect {effect} shows nothing new at the start");
            assert_eq!(covered(&end), 600_000, "effect {effect} shows the whole new page at the end");
            let middle = covered(&transition_frame(effect, 0.5, AREA));
            if effect == 5 || effect == 6 {
                // 상자형 grows or closes by sides, a quarter or three quarters of the area at half time.
                assert_eq!(middle, if effect == 5 { 150_000 } else { 450_000 });
            } else {
                assert!((250_000..=350_000).contains(&middle), "effect {effect} is about half way: {middle}");
            }
        }
        assert_eq!(transition_frame(0, 0.0, AREA).clips, vec![AREA], "(없음) shows the page at once");
    }

    #[test]
    fn transitions_move_the_way_hangul_names_them() {
        // 왼쪽으로 펼치기 opens from the right; 오른쪽으로 펼치기 from the left.
        assert_eq!(transition_frame(1, 0.25, AREA).clips, vec![RECT { left: 750, top: 0, right: 1000, bottom: 600 }]);
        assert_eq!(transition_frame(2, 0.25, AREA).clips, vec![RECT { left: 0, top: 0, right: 250, bottom: 600 }]);
        // 상자형으로 펼치기 grows from the centre.
        assert_eq!(transition_frame(5, 0.5, AREA).clips, vec![RECT { left: 250, top: 150, right: 750, bottom: 450 }]);
        // 왼쪽 블라인드: six strips (Hangul's, 12-13), each opening leftwards from its right edge.
        let blinds = transition_frame(7, 0.5, AREA);
        assert_eq!(blinds.clips.len(), 6);
        assert_eq!(blinds.clips[0], RECT { left: 83, top: 0, right: 166, bottom: 600 });
        // 수평 커튼 열기 parts from the middle; 닫기 closes from both sides.
        assert_eq!(transition_frame(11, 0.5, AREA).clips, vec![RECT { left: 250, top: 0, right: 750, bottom: 600 }]);
        assert_eq!(transition_frame(12, 0.5, AREA).clips.len(), 2);
        // 왼쪽으로 가리기 slides the page in from the right.
        assert_eq!(transition_frame(15, 0.25, AREA).offset, (750, 0));
        assert_eq!(transition_frame(18, 0.25, AREA).offset, (0, -450));
    }

    #[test]
    fn transitions_take_hangul_s_time() {
        // 12-13: Hangul's show, sampled every frame, took about 0.52 s for each effect, and its
        // 오른쪽으로 펼치기 had covered half the screen after half of that.
        assert_eq!(TRANSITION_MS, 520.0);
        let half = transition_frame(2, 260.0 / TRANSITION_MS, RECT { left: 0, top: 0, right: 2560, bottom: 1440 });
        assert_eq!(half.clips, vec![RECT { left: 0, top: 0, right: 1280, bottom: 1440 }]);
        assert_eq!(PEN_WIDTH, 2);
    }

    #[test]
    fn the_preview_strip_is_laid_out_as_hangul_s() {
        // 12-13 capture at 96 DPI: A4 thumbnails 159 x 224 from x 59 and y 51, 260 pixels apart.
        let a4 = A4_HEIGHT_DIPS / 793.7;
        let rects = strip_layout(&[a4, a4, a4], 96, 0, 0, 1440);
        assert_eq!(rects[0], RECT { left: 59, top: 51, right: 218, bottom: 275 });
        assert_eq!(rects[1].top - rects[0].top, 260);
        assert_eq!(rects[2].top, 571);
        // At 144 DPI everything is half as large again.
        assert_eq!(strip_layout(&[a4], 144, 0, 0, 2160)[0].left, 88);
        // Three pages fit a 1440-pixel screen; twenty do not, and the strip scrolls to the shown one.
        assert_eq!(strip_scroll_limit(&[a4; 3], 96, 1440, 0), 0);
        let many = [a4; 20];
        let limit = strip_scroll_limit(&many, 96, 1440, 0);
        assert!(limit > 0);
        assert_eq!(strip_scroll_to(&many, 96, 1440, 0, 2, 0), 0, "already on screen");
        let last = strip_scroll_to(&many, 96, 1440, 0, 19, 0);
        assert_eq!(last, limit);
        let rect = strip_layout(&many, 96, last, 0, 1440)[19];
        assert!(rect.bottom <= 1440 && rect.top >= 0);
        assert_eq!(strip_scroll_to(&many, 96, 1440, last, 0, 0), 0);
    }

    /// 축소판 배치 (12-15 capture of Hangul's show of a forty-page 구역 on a 2560 x 1440 screen): the
    /// thumbnails in eleven columns over the whole screen, the buttons at its right edge.
    #[test]
    fn the_thumbnail_rows_are_laid_out_as_hangul_s() {
        let a4 = A4_HEIGHT_DIPS / 793.7;
        let pages = [a4; 40];
        assert_eq!((grid_columns(96, 0), grid_columns(96, 2560), grid_columns(96, 300)), (1, 11, 1));
        let rects = strip_layout(&pages, 96, 0, 2560, 1440);
        // Hangul's thumbnails began at these pixels (their white insides one pixel further in).
        let lefts: Vec<i32> = rects[..11].iter().map(|rect| rect.left).collect();
        assert_eq!(lefts, [57, 289, 520, 752, 983, 1215, 1446, 1678, 1909, 2141, 2372]);
        assert_eq!(rects[0], RECT { left: 57, top: 51, right: 216, bottom: 275 });
        // The twelfth page starts the second row; Hangul's rows began at 51, 311, 571 and 832.
        assert_eq!((rects[11].left, rects[11].top, rects[22].top, rects[33].top), (57, 311, 571, 832));
        assert_eq!(rects[39].left, lefts[6], "forty pages end in the seventh column of the fourth row");
        // Four rows fit the screen; on a short one the rows scroll and the shown page comes into view.
        assert_eq!(strip_scroll_limit(&pages, 96, 1440, 2560), 0);
        let limit = strip_scroll_limit(&pages, 96, 600, 2560);
        assert_eq!(limit, rects[39].bottom + 36 - 600);
        assert_eq!(strip_scroll_to(&pages, 96, 600, 0, 39, 2560), limit);
        assert_eq!(strip_scroll_to(&pages, 96, 600, limit, 0, 2560), 0);
        // The buttons keep their place before the right edge: Hangul's at 203, 224 and 247 in the
        // strip and at 2503, 2524 and 2547 over the screen.
        let area = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
        let centres = |wide: i32| strip_buttons(area, 96, wide).map(|(_, rect)| (rect.left + rect.right) / 2);
        assert_eq!(centres(0)[..3], [203, 224, 248]);
        assert_eq!(centres(2560)[..3], [2503, 2524, 2548]);
        assert_eq!(strip_buttons(area, 96, 0)[0].0, StripHit::Layout);
        assert_eq!((strip_width(96, 0), strip_width(144, 0), strip_width(96, 2560)), (260, 390, 2560));
    }

    /// 12-15 capture of Hangul's strip for a forty-page 구역 on a 1440-pixel screen: thumbnails
    /// 143 x 201 from x 63, tops at 48, 281, 513 and 746, the band from x 37 and 16-pixel digits.
    #[test]
    fn long_strips_shrink_their_thumbnails_as_hangul_s() {
        let a4 = A4_HEIGHT_DIPS / 793.7;
        let pages = [a4; 40];
        assert_eq!(thumb_size(&pages, 96, 0, 1440), SMALL_THUMBS);
        let rects = strip_layout(&pages, 96, 0, 0, 1440);
        assert_eq!(rects[0], RECT { left: 63, top: 48, right: 206, bottom: 249 });
        let tops: Vec<i32> = rects[..4].iter().map(|rect| rect.top).collect();
        assert_eq!(tops, [48, 281, 513, 746]);
        assert_eq!(rects[0].left - SMALL_THUMBS.band_left, 37);
        assert_eq!(strip_pitch(&pages, 96, 0, 1440), 233);
        // Six and nine pages kept the full size though they ran past the screen, ten were small
        // (12-18 captures: 224 and 201 pixels tall with the border).
        assert_eq!(thumb_size(&[a4; 6], 96, 0, 1440), FULL_THUMBS);
        assert_eq!(thumb_size(&[a4; 9], 96, 0, 1440), FULL_THUMBS);
        assert_eq!(thumb_size(&[a4; 10], 96, 0, 1440), SMALL_THUMBS);
        // Hangul's ten-page strip opened on the last page: the ninth and tenth thumbnails' tops at
        // 1000 and 1233, the tenth ending 6 pixels above the bottom.
        let ten = [a4; 10];
        let rects = strip_layout(&ten, 96, strip_scroll_to(&ten, 96, 1440, 0, 9, 0), 0, 1440);
        assert_eq!((rects[8].top, rects[9].top, rects[9].bottom - rects[9].top, rects[9].bottom), (1000, 1233, 201, 1434));
        assert_eq!(strip_pitch(&[a4; 3], 96, 0, 1440), 260);
        // The scroll still reaches the last thumbnail with the smaller ones.
        let last = strip_scroll_to(&pages, 96, 1440, 0, 39, 0);
        let rect = strip_layout(&pages, 96, last, 0, 1440)[39];
        assert_eq!(rect.bottom + 6, 1440);
        // 축소판 배치 kept the full size, also where its rows scroll.
        assert_eq!(thumb_size(&pages, 96, 2560, 600), FULL_THUMBS);
    }

    /// 12-15 capture of Hangul's 축소판 배치 and 12-18 capture of its strip with the pointer over a
    /// thumbnail: a band like the shown page's, paler (#E9EEFB) with a stronger edge (#90A5DC); the
    /// shown page keeps its own.
    #[test]
    fn the_thumbnail_under_the_pointer_gets_hangul_s_band() {
        assert_eq!(thumb_band(false, false), None);
        assert_eq!(thumb_band(false, true), Some(([0x90, 0xA5, 0xDC], [0xE9, 0xEE, 0xFB])));
        assert_eq!(thumb_band(true, true), thumb_band(true, false));
        assert_eq!(thumb_band(true, false), Some(([0xB5, 0xC2, 0xE3], [0xD9, 0xE2, 0xF6])));
    }

    /// 펜 색 is a palette inside the quick menu (Hangul's 12-13 capture): a click is read by where
    /// it fell in the drawn entry, nothing when the entry was not drawn or the click is outside it.
    #[test]
    fn the_pen_colour_palette_in_the_quick_menu_is_read_by_position() {
        use crate::color_palette::Pick;
        let origin = Some((POINT { x: 1000, y: 500 }, 96));
        // The first theme swatch (white) is 14..27 across and 42..55 down.
        assert_eq!(palette_pick(origin, POINT { x: 1017, y: 545 }), Some(Pick::Colour([255, 255, 255])));
        assert_eq!(palette_pick(origin, POINT { x: 1214, y: 517 }), Some(Pick::Picker));
        assert_eq!(palette_pick(origin, POINT { x: 1100, y: 515 }), Some(Pick::More));
        assert_eq!(palette_pick(origin, POINT { x: 990, y: 545 }), None);
        assert_eq!(palette_pick(None, POINT { x: 1017, y: 545 }), None);
        // At 192 DPI the entry is twice as big.
        assert_eq!(palette_pick(Some((POINT { x: 1000, y: 500 }, 192)), POINT { x: 1034, y: 590 }), Some(Pick::Colour([255, 255, 255])));
    }

    #[test]
    fn random_picks_one_of_the_eighteen() {
        for seed in 0..200_u64 {
            assert!((1..=18).contains(&chosen_effect(19, seed)));
        }
        assert_eq!(chosen_effect(7, 3), 7);
    }

    #[test]
    fn gradation_runs_from_start_to_end_through_its_centre() {
        let gradation = PresentationGradation {
            kind: 1, angle: 90, center_x: 0, center_y: 0, step: 255, step_center: 50, colors: vec![[255, 0, 0], [0, 0, 255]], alpha: 0,
        };
        assert_eq!(gradation_colour(&gradation, 0.0), [255, 0, 0]);
        assert_eq!(gradation_colour(&gradation, 1.0), [0, 0, 255]);
        let middle = gradation_colour(&gradation, 0.5);
        assert!((120..=135).contains(&middle[0]) && (120..=135).contains(&middle[2]), "{middle:?}");
        // Two steps show only the two colours (Hangul's help).
        let two = PresentationGradation { step: 2, ..gradation.clone() };
        assert_eq!(gradation_colour(&two, 0.2), [255, 0, 0]);
        assert_eq!(gradation_colour(&two, 0.8), [0, 0, 255]);
        // A centre at 20 reaches the middle colour a fifth of the way.
        let early = PresentationGradation { step_center: 20, ..gradation };
        let fifth = gradation_colour(&early, 0.2);
        assert!((120..=135).contains(&fifth[0]), "{fifth:?}");
    }

    #[test]
    fn the_show_keeps_only_presentation_sections_and_starts_at_the_current_one() {
        // Six pages over sections 0, 0, 1, 2, 2, 3 where 0 and 2 are 프레젠테이션 구역.
        let sections = [0, 0, 1, 2, 2, 3];
        let presentation = |section: usize| section == 0 || section == 2;
        let (pages, start) = plan(&sections, presentation, 0).unwrap();
        assert_eq!(pages.iter().map(|page| page.pdf_index).collect::<Vec<_>>(), [0, 1, 3, 4]);
        assert_eq!(start, 0);
        // From section 1 (not a 프레젠테이션 구역) the show starts at the next one.
        assert_eq!(plan(&sections, presentation, 1).unwrap().1, 2);
        assert_eq!(plan(&sections, presentation, 2).unwrap().1, 2);
        // Past the last one it starts from the beginning.
        assert_eq!(plan(&sections, presentation, 3).unwrap().1, 0);
        assert!(plan(&sections, |_| false, 0).is_none());
    }

    #[test]
    fn the_eraser_takes_strokes_under_it() {
        let mut strokes = vec![
            Stroke { colour: PEN_RED, points: vec![POINT { x: 0, y: 0 }, POINT { x: 100, y: 0 }] },
            Stroke { colour: PEN_RED, points: vec![POINT { x: 0, y: 50 }, POINT { x: 100, y: 50 }] },
        ];
        assert!(!erase_at(&mut strokes, POINT { x: 50, y: 25 }, 6.0));
        assert!(erase_at(&mut strokes, POINT { x: 50, y: 4 }, 6.0));
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].points[0].y, 50);
    }

    /// 12-18 capture of Hangul's six-page strip opened on the last page: full-size thumbnails, the
    /// second's top at 169 and the sixth's at 1210, ending 6 pixels above the bottom.
    #[test]
    fn a_six_page_strip_scrolls_its_full_size_thumbnails_as_hangul_s() {
        let a4 = A4_HEIGHT_DIPS / 793.7;
        let pages = [a4; 6];
        let scroll = strip_scroll_to(&pages, 96, 1440, 0, 5, 0);
        assert_eq!(scroll, 142);
        assert_eq!(strip_scroll_limit(&pages, 96, 1440, 0), 142);
        let rects = strip_layout(&pages, 96, scroll, 0, 1440);
        let tops: Vec<i32> = rects[1..].iter().map(|rect| rect.top).collect();
        assert_eq!(tops, [169, 429, 690, 950, 1210]);
        assert_eq!((rects[5].left, rects[5].right, rects[5].bottom), (59, 218, 1434));
    }

    /// 12-13 and 12-18 captures of Hangul's 숨은 메뉴 on a 2560 x 1440 screen: six faint pictures
    /// centred at x 2281 … 2511 and y 1421, 이전 쪽 greyed on the first page and 다음 쪽 on the last.
    #[test]
    fn hidden_menu_buttons_sit_at_the_bottom_right() {
        let area = RECT { left: 0, top: 0, right: 2560, bottom: 1440 };
        let centres: Vec<(i32, i32)> = (0..HIDDEN_BUTTONS.len())
            .map(|index| hidden_button_rect(area, index, 96))
            .map(|rect| ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2))
            .collect();
        assert_eq!(centres, [(2511, 1421), (2465, 1421), (2419, 1421), (2373, 1421), (2327, 1421), (2281, 1421)]);
        assert_eq!(HIDDEN_BUTTONS[5], HiddenButton::Previous);
        assert_eq!(HIDDEN_BUTTONS[0], HiddenButton::Monitor);
        let rect = hidden_button_rect(area, 0, 96);
        assert_eq!(rect.right - rect.left, 24);
        assert!(!hidden_button_enabled(HiddenButton::Previous, 0, 6, 2));
        assert!(hidden_button_enabled(HiddenButton::Next, 0, 6, 2));
        assert!(!hidden_button_enabled(HiddenButton::Next, 5, 6, 2));
        assert!(!hidden_button_enabled(HiddenButton::Monitor, 0, 6, 1));
        assert!(hidden_button_enabled(HiddenButton::Monitor, 0, 6, 2));
        // The pictures' colours over a white page and over Hangul's #FFCC99 배경 화면.
        assert_eq!(hidden_button_colours(true, [0xFF; 3]), ([0xA9; 3], [0xFF; 3]));
        assert_eq!(hidden_button_colours(true, [0xFF, 0xCC, 0x99]), ([0xA9, 0x8B, 0x6D], [0xFF, 0xEB, 0xD6]));
        assert_eq!(hidden_button_colours(false, [0xFF; 3]).0, [0xE2; 3]);
        assert_eq!(hidden_button_colours(false, [0xFF, 0xCC, 0x99]), ([0xE2, 0xB6, 0x8A], [0xFF, 0xD6, 0xAD]));
        // Each picture stays within its 24-pixel button.
        for button in HIDDEN_BUTTONS {
            for shape in hidden_button_shapes(button) {
                let points = match shape {
                    HiddenShape::Face(points) | HiddenShape::Stroke(points) => points,
                    HiddenShape::Ring((x, y), r) => vec![(x - r, y - r), (x + r, y + r)],
                };
                assert!(points.iter().all(|&(x, y)| x.abs() <= 12 && y.abs() <= 12), "{button:?}");
            }
        }
        // What they do: the 빠른 메뉴 entries of the same names.
        assert_eq!(hidden_button_item(HiddenButton::Fit, Zoom::Page), MenuItem::Zoom(Zoom::Width));
        assert_eq!(hidden_button_item(HiddenButton::Fit, Zoom::Width), MenuItem::Zoom(Zoom::Page));
        assert_eq!(hidden_button_item(HiddenButton::Double, Zoom::Page), MenuItem::Zoom(Zoom::Double));
        assert_eq!(hidden_button_item(HiddenButton::Double, Zoom::Double), MenuItem::Zoom(Zoom::Page));
        assert_eq!(hidden_button_item(HiddenButton::Monitor, Zoom::Page), MenuItem::Monitor);
        assert_eq!(hidden_button_item(HiddenButton::Previous, Zoom::Page), MenuItem::Step(Step::Previous));
    }

    #[test]
    fn picture_effects_follow_hangul() {
        let mut picture = crate::custom_skin::Picture::new(2, 1, vec![0, 0, 255, 255, 255, 255, 255, 255]);
        adjust_picture(&mut picture, &PresentationImage { asset: 1, mode: 5, bright: 0, contrast: 0, effect: 1, alpha: 0 });
        assert_eq!(&picture.bytes[0..3], &[76, 76, 76], "회색조 of red");
        let mut picture = crate::custom_skin::Picture::new(1, 1, vec![100, 100, 100, 255]);
        adjust_picture(&mut picture, &PresentationImage { asset: 1, mode: 5, bright: 0, contrast: 0, effect: 2, alpha: 0 });
        assert_eq!(&picture.bytes[0..3], &[0, 0, 0], "흑백 of dark grey");
    }
}
