//! The page behind a 바탕쪽 or 머리말/꼬리말 being edited: the document's own page, dimmed, and the
//! guide lines 여백 보기 shows around the story's area.

use std::cell::Cell;
use std::sync::Arc;

use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, ID2D1Bitmap, ID2D1HwndRenderTarget, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::Result;
use windows_numerics::{Matrix3x2, Vector2};

use crate::preview::StoryBackdrop;

/// How much of the document's page shows through.
const DIMMED: f32 = 0.35;

thread_local! {
    static MARGIN_GUIDES: Cell<bool> = const { Cell::new(true) };
}

/// Whether 여백 보기 is on.
pub(crate) fn margin_guides() -> bool {
    MARGIN_GUIDES.get()
}

pub(crate) fn set_margin_guides(on: bool) {
    MARGIN_GUIDES.set(on);
}

#[derive(Default)]
pub(super) struct StoryBackdropPaint {
    backdrop: Option<Arc<StoryBackdrop>>,
    bitmap: Option<ID2D1Bitmap>,
}

impl StoryBackdropPaint {
    pub(super) fn set(&mut self, backdrop: Option<Arc<StoryBackdrop>>) {
        let same = match (&self.backdrop, &backdrop) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.backdrop = backdrop;
            self.bitmap = None;
        }
    }

    /// The bitmap belongs to a target that is gone.
    pub(super) fn forget_bitmap(&mut self) {
        self.bitmap = None;
    }

    /// `view` with the text of a turned text box turned about the middle of its frame.
    pub(super) fn turned(&self, view: Matrix3x2, paper: &D2D_RECT_F, zoom: f32) -> Matrix3x2 {
        let Some(backdrop) = self.backdrop.as_ref().filter(|backdrop| backdrop.turn != 0.0) else { return view };
        let (x, y) = backdrop.pivot();
        Matrix3x2::rotation_around(backdrop.turn, Vector2::new(paper.left + x * zoom, paper.top + y * zoom)) * view
    }

    /// A caret of the text as it is seen, for the input method's window.
    pub(super) fn seen(&self, bounds: D2D_RECT_F, paper: &D2D_RECT_F, zoom: f32) -> D2D_RECT_F {
        let Some(backdrop) = self.backdrop.as_ref().filter(|backdrop| backdrop.turn != 0.0) else { return bounds };
        let (x, y) = backdrop.pivot();
        let (x, y) = (paper.left + x * zoom, paper.top + y * zoom);
        let (dx, dy) = ((bounds.left + bounds.right) / 2.0 - x, (bounds.top + bounds.bottom) / 2.0 - y);
        let (sin, cos) = backdrop.turn.to_radians().sin_cos();
        let (x, y) = (x + dx * cos - dy * sin, y + dx * sin + dy * cos);
        let (half_width, half_height) = ((bounds.right - bounds.left) / 2.0, (bounds.bottom - bounds.top) / 2.0);
        D2D_RECT_F { left: x - half_width, top: y - half_height, right: x + half_width, bottom: y + half_height }
    }

    /// Draws the dimmed page over `paper`, inside its clip.
    pub(super) fn draw(
        &mut self, target: &ID2D1HwndRenderTarget, paper: &D2D_RECT_F, zoom: f32, view: Matrix3x2, text_view: Matrix3x2,
    ) -> Result<()> {
        let Some(backdrop) = &self.backdrop else { return Ok(()) };
        if self.bitmap.is_none() && backdrop.width > 0 && backdrop.height > 0 {
            let properties = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let size = D2D_SIZE_U { width: backdrop.width, height: backdrop.height };
            if backdrop.bgrx.len() >= backdrop.stride as usize * backdrop.height as usize {
                self.bitmap = Some(unsafe { target.CreateBitmap(size, Some(backdrop.bgrx.as_ptr().cast()), backdrop.stride, &properties)? });
            }
        }
        if let Some(bitmap) = &self.bitmap {
            let shown = if backdrop.note.is_some() { 1.0 } else { DIMMED };
            unsafe { target.DrawBitmap(bitmap, Some(paper), shown, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        }
        if margin_guides() && backdrop.note.is_none() {
            let [left, top, right, bottom] = backdrop.area.map(|value| value * zoom);
            let guide = D2D_RECT_F { left: paper.left + left, top: paper.top + top, right: paper.left + right, bottom: paper.top + bottom };
            unsafe {
                let brush = target.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.87, g: 0.36, b: 0.36, a: 0.8 }, None)?;
                target.SetTransform(&text_view);
                target.DrawRectangle(&guide, &brush, 1.0, None::<&ID2D1StrokeStyle>);
                target.SetTransform(&view);
            }
        }
        Ok(())
    }
}
