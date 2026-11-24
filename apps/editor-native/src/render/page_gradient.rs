use super::{Page, PageRect, document_rect, rgb};
use jueony_editor_native::PageGradientPaint;
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_GRADIENT_STOP, D2D_RECT_F},
    D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    ID2D1HwndRenderTarget, ID2D1LinearGradientBrush,
};
use windows_numerics::Vector2;

pub(super) fn prepare(
    target: &ID2D1HwndRenderTarget, page: &Page, gradient: &PageGradientPaint,
) -> windows::core::Result<(D2D_RECT_F, ID2D1LinearGradientBrush)> {
    let point = |(x, y): (f64, f64)| Vector2 {
        X: page.left + x as f32 * page.zoom,
        Y: page.top + y as f32 * page.zoom,
    };
    let stops: Vec<_> = gradient.stops.iter().map(|&(position, [r, g, b])| D2D1_GRADIENT_STOP {
        position: position as f32, color: rgb(r, g, b),
    }).collect();
    let axis = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: point(gradient.start), endPoint: point(gradient.end),
    };
    let rect = gradient.bounds;
    let bounds = document_rect(PageRect { x: rect.x, y: rect.y, width: rect.width, height: rect.height }, page);
    unsafe {
        let stops = target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        let brush = target.CreateLinearGradientBrush(&axis, None, &stops)?;
        Ok((bounds, brush))
    }
}
