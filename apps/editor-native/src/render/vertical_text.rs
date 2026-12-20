//! Vertical text in the editing view: each character stands in the middle of its place in the
//! column, upright or turned a quarter to the right, and the caret is a level bar.

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_CLIP, ID2D1HwndRenderTarget, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_METRICS, IDWriteTextLayout,
};
use windows::core::Result;
use windows_numerics::{Matrix3x2, Vector2};

use super::{CompositionLayout, DrawnCaret, text_formats::TextFormats};
use crate::page::Page;
use crate::text_store::LocatedPreedit;
use jueony_editor_native::{BodyCaretRect, PageTextRun};

/// A character's place and whether it lies on its side.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) bounds: D2D_RECT_F,
    on_side: bool,
}

/// The place of a run of vertical text and the origin its layout is drawn at (before turning).
pub(super) fn place(run: &PageTextRun, layout: &IDWriteTextLayout, baseline: f32, width_ratio: f32, page: &Page) -> Result<Option<(Place, Vector2)>> {
    if run.effects.vertical == 0 {
        return Ok(None);
    }
    let bounds = super::document_rect(run.bounds, page);
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { layout.GetMetrics(&mut metrics)? };
    let middle = Vector2::new((bounds.left + bounds.right) / 2.0, (bounds.top + bounds.bottom) / 2.0);
    let on_side = run.effects.vertical == 2;
    // 고리점 and 모점 are wider than their place and start at its left edge, the column's middle.
    let half = metrics.width * width_ratio / 2.0;
    let x = if on_side { middle.X - half } else { (middle.X - half).max(bounds.left) };
    // Letters on their side keep the middle of their em on the middle of the column.
    let y = if on_side {
        middle.Y + run.font_size as f32 * page.zoom * 0.35
    } else {
        page.top + run.baseline_y as f32 * page.zoom
    };
    Ok(Some((Place { bounds, on_side }, Vector2::new(x, y - baseline))))
}

/// Turns what is drawn until dropped, for a character on its side.
pub(super) struct Turned<'a> {
    target: &'a ID2D1HwndRenderTarget,
    base: Option<Matrix3x2>,
}

pub(super) fn turn<'a>(target: &'a ID2D1HwndRenderTarget, place: Option<Place>) -> Turned<'a> {
    let base = place.filter(|place| place.on_side).map(|place| {
        let middle = Vector2::new(
            (place.bounds.left + place.bounds.right) / 2.0, (place.bounds.top + place.bounds.bottom) / 2.0,
        );
        let mut base = Matrix3x2::identity();
        unsafe {
            target.GetTransform(&mut base);
            target.SetTransform(&(Matrix3x2::rotation_around(90.0, middle) * base));
        }
        base
    });
    Turned { target, base }
}

impl Drop for Turned<'_> {
    fn drop(&mut self) {
        if let Some(base) = &self.base {
            unsafe { self.target.SetTransform(base) };
        }
    }
}

/// The level bar of a caret in vertical text.
pub(super) fn caret_bounds(paper: &D2D_RECT_F, x: f32, y: f32, length: f32) -> Option<D2D_RECT_F> {
    let right = x + length;
    if !x.is_finite() || !y.is_finite() || !right.is_finite() || length <= 0.0
        || x < paper.left || right > paper.right || y < paper.top || y >= paper.bottom
    {
        return None;
    }
    Some(D2D_RECT_F { left: x, top: y, right, bottom: (y + 1.0).min(paper.bottom) })
}

pub(super) fn body_caret(page: &Page, source: &BodyCaretRect) -> Option<D2D_RECT_F> {
    caret_bounds(
        &super::page_rect(page), page.left + source.x as f32 * page.zoom, page.top + source.y as f32 * page.zoom,
        source.height as f32 * page.zoom,
    )
}

/// Before or after a character in its place.
pub(super) fn caret_at(paper: &D2D_RECT_F, place: Place, trailing: bool) -> Option<D2D_RECT_F> {
    let y = if trailing { place.bounds.bottom } else { place.bounds.top };
    caret_bounds(paper, place.bounds.left, y, place.bounds.right - place.bounds.left)
}

pub(super) fn is_level(caret: &D2D_RECT_F) -> bool {
    caret.right - caret.left > caret.bottom - caret.top
}

/// The part of one column between two level carets.
pub(super) fn selected_column(anchor: D2D_RECT_F, active: D2D_RECT_F) -> Option<D2D_RECT_F> {
    if (active.left - anchor.left).abs() > 0.1 || active.top == anchor.top {
        return None;
    }
    Some(D2D_RECT_F {
        left: anchor.left.min(active.left),
        top: anchor.top.min(active.top),
        right: anchor.right.max(active.right),
        bottom: anchor.top.max(active.top),
    })
}

/// An empty 누름틀's prompt down its column of `width` page DIPs, as far as the cell or the paper goes.
pub(super) fn guide(
    target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, formats: &mut TextFormats, paper: &D2D_RECT_F,
    guide: &crate::memo_boxes::FieldGuide, width: f32, zoom: f32,
) -> Result<()> {
    let size = (guide.size * zoom).max(1.0);
    let (width, top) = (width * zoom, paper.top + guide.baseline * zoom);
    // A letter wider than its column stands over its middle.
    let room = width.max(size);
    let left = paper.left + guide.x * zoom + (width - room) / 2.0;
    let bottom = guide.right.map_or(paper.bottom, |end| paper.top + end * zoom);
    let family = if guide.family.is_empty() { "Segoe UI" } else { &guide.family };
    for (letter, down) in crate::memo_boxes::letters_down(&guide.text, size) {
        if top + down + size > bottom + 0.5 {
            break;
        }
        let mut units = [0; 2];
        let layout = formats.layout(
            letter.encode_utf16(&mut units), family, size, (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL), (room, size * 2.0),
        )?;
        unsafe {
            layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, size, size * 0.85)?;
            target.DrawTextLayout(Vector2::new(left, top + down), &layout, brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }
    Ok(())
}

/// Text being composed at a level caret: one letter under another.
pub(super) fn composition(
    formats: &mut TextFormats, paper: &D2D_RECT_F, preedit: &LocatedPreedit, anchor: D2D_RECT_F,
) -> Result<Option<CompositionLayout>> {
    let length = anchor.right - anchor.left;
    let size = (length * 0.9).max(1.0);
    let count = preedit.text.chars().count();
    let height = size * count.max(1) as f32;
    if anchor.top + height > paper.bottom {
        return Ok(None);
    }
    let stacked: Vec<u16> = preedit.text.chars().map(String::from).collect::<Vec<_>>().join("\n").encode_utf16().collect();
    let layout = formats.layout(
        &stacked, "Segoe UI", size * 0.9, (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL), (length, height + size),
    )?;
    unsafe {
        layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, size, size * 0.85)?;
    }
    let mut carets = Vec::new();
    let mut offset = 0;
    let boundaries = preedit.text.chars().map(Some).chain([None]);
    for (index, character) in boundaries.enumerate() {
        if let Some(bounds) = caret_bounds(paper, anchor.left, anchor.top + size * index as f32, length) {
            carets.push(DrawnCaret { position: preedit.acp_start + offset, bounds });
        }
        offset += character.map_or(0, |character| character.len_utf16() as i32);
    }
    Ok(Some(CompositionLayout {
        layout,
        origin: Vector2::new(anchor.left, anchor.top),
        underline: D2D_RECT_F { left: anchor.left, top: anchor.top, right: anchor.left + 1.0, bottom: anchor.top + height },
        carets,
    }))
}
