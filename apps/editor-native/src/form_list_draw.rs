//! 목록 상자 and 스크롤 막대 on the editing screen, as Hangul 2024 shows them.

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_CLIP, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle};
use windows::Win32::Graphics::DirectWrite::{DWRITE_MEASURING_MODE_NATURAL, IDWriteTextFormat};
use windows_numerics::Vector2;

fn grey(level: u8) -> D2D1_COLOR_F {
    let level = f32::from(level) / 255.0;
    D2D1_COLOR_F { r: level, g: level, b: level, a: 1.0 }
}

/// Where the parts of a 스크롤 막대 are along it: the arrow's length, the thumb's start and length.
pub(crate) fn scroll_parts(length: f32, across: f32, [min, max, page, value]: [i32; 4]) -> (f32, f32, f32) {
    let arrow = across.min(length / 2.0);
    let track = (length - arrow * 2.0).max(0.0);
    let span = (max - min).max(1) as f32;
    let thumb = if page > 0 { (track * page as f32 / (span + page as f32)).max(8.0) } else { across }.min(track);
    (arrow, arrow + ((value - min) as f32 / span).clamp(0.0, 1.0) * (track - thumb), thumb)
}

/// The numbers a 스크롤 막대's label carries: whether it lies across, and min, max, page and value.
pub(crate) fn scroll_numbers(label: &str) -> Option<(bool, [i32; 4])> {
    let numbers: Vec<i32> = label.split(' ').filter_map(|part| part.parse().ok()).collect();
    let [across, min, max, page, value] = numbers[..] else { return None };
    Some((across != 0, [min, max, page, value]))
}

pub(crate) const LIST_ROW: f32 = 16.0;

/// Kind 5 is a 목록 상자 (its items, one a line, and the chosen one), 6 a 스크롤 막대.
pub(crate) fn draw(
    target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, format: &IDWriteTextFormat, bounds: &D2D_RECT_F, zoom: f32,
    kind: u8, label: &str,
) {
    unsafe {
        let edge = |area: &D2D_RECT_F| {
            brush.SetColor(&grey(130));
            target.DrawRectangle(area, brush, 1.0, None::<&ID2D1StrokeStyle>);
        };
        if kind == 5 {
            brush.SetColor(&grey(255));
            target.FillRectangle(bounds, brush);
            edge(bounds);
            let (items, chosen) = label.rsplit_once("\n\n").unwrap_or((label, ""));
            let row = LIST_ROW * zoom;
            for (index, item) in items.split('\n').enumerate() {
                let top = bounds.top + 1.0 + row * index as f32;
                if item.is_empty() || top + row > bounds.bottom {
                    break;
                }
                let area = D2D_RECT_F { left: bounds.left + 1.0, top, right: bounds.right - 1.0, bottom: top + row };
                let marked = !chosen.is_empty() && chosen == item;
                if marked {
                    brush.SetColor(&D2D1_COLOR_F { r: 0.0, g: 0.47, b: 0.84, a: 1.0 });
                    target.FillRectangle(&area, brush);
                }
                brush.SetColor(&grey(if marked { 255 } else { 0 }));
                let wide: Vec<u16> = item.encode_utf16().collect();
                target.DrawText(&wide, format, &D2D_RECT_F { left: area.left + 3.0, ..area }, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
            }
            return;
        }
        brush.SetColor(&grey(246));
        target.FillRectangle(bounds, brush);
        edge(bounds);
        let Some((sideways, numbers)) = scroll_numbers(label) else { return };
        let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
        let (length, across) = if sideways { (width, height) } else { (height, width) };
        let (arrow, thumb_at, thumb) = scroll_parts(length, across, numbers);
        let part = |from: f32, size: f32| if sideways {
            D2D_RECT_F { left: bounds.left + from, right: bounds.left + from + size, ..*bounds }
        } else {
            D2D_RECT_F { top: bounds.top + from, bottom: bounds.top + from + size, ..*bounds }
        };
        for (from, size) in [(0.0, arrow), (length - arrow, arrow), (thumb_at, thumb)] {
            let button = part(from, size);
            brush.SetColor(&grey(225));
            target.FillRectangle(&button, brush);
            edge(&button);
        }
        brush.SetColor(&grey(60));
        for (from, way) in [(0.0, -1.0_f32), (length - arrow, 1.0)] {
            let button = part(from, arrow);
            let (cx, cy, d) = ((button.left + button.right) / 2.0, (button.top + button.bottom) / 2.0, arrow * 0.18);
            let point = |along: f32, aside: f32| if sideways { Vector2 { X: cx + along, Y: cy + aside } } else { Vector2 { X: cx + aside, Y: cy + along } };
            target.DrawLine(point(-d * way, -2.0 * d), point(d * way, 0.0), brush, 1.5, None::<&ID2D1StrokeStyle>);
            target.DrawLine(point(d * way, 0.0), point(-d * way, 2.0 * d), brush, 1.5, None::<&ID2D1StrokeStyle>);
        }
    }
}
