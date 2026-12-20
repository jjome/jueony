//! Paints what a run draws besides its letters in their place: 그림자, 양각, 음각, 외곽선, 밑줄,
//! 취소선 and 강조점 (`RunEffects`). 첨자 is in the run's layout already (`TextSpan::with_formats`).

use std::cell::RefCell;
use std::ffi::c_void;

use jueony_editor_native::{PageTextRun, RunStroke};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN};
use windows::Win32::Graphics::Direct2D::{
    D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM, D2D1_QUADRATIC_BEZIER_SEGMENT,
    D2D1_STROKE_STYLE_PROPERTIES, ID2D1Factory, ID2D1Geometry, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
    ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_GLYPH_RUN, DWRITE_GLYPH_RUN_DESCRIPTION,
    DWRITE_LINE_METRICS, DWRITE_MATRIX, DWRITE_MEASURING_MODE, DWRITE_STRIKETHROUGH, DWRITE_TEXT_METRICS,
    DWRITE_UNDERLINE, IDWriteInlineObject, IDWritePixelSnapping_Impl, IDWriteTextLayout, IDWriteTextRenderer,
    IDWriteTextRenderer_Impl,
};
use windows::core::{BOOL, IUnknown, Interface, Ref, Result, implement};
use windows_numerics::{Matrix3x2, Vector2};

use super::{TextSpan, rgb, text_formats::TextFormats};
use crate::page::Page;

/// 강조점 of a run, each laid out with the place it is drawn at.
pub(super) fn marks(formats: &mut TextFormats, run: &PageTextRun, page: &Page) -> Result<Vec<(IDWriteTextLayout, Vector2)>> {
    run.effects.marks.iter().map(|mark| {
        let size = (mark.size as f32 * page.zoom).max(1.0);
        let layout = formats.body_layout(
            &mark.ch.to_string(), "맑은 고딕", size, (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL),
            (size * 4.0, size * 4.0, page.zoom), (false, 0.0, 0.0),
        )?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let mut line = [DWRITE_LINE_METRICS::default()];
        let mut lines = 0;
        unsafe {
            layout.GetMetrics(&mut metrics)?;
            layout.GetLineMetrics(Some(&mut line), &mut lines)?;
        }
        let origin = Vector2::new(
            page.left + (run.bounds.x + mark.x) as f32 * page.zoom - metrics.width / 2.0,
            page.top + (run.baseline_y + mark.y) as f32 * page.zoom - line[0].baseline,
        );
        Ok((layout, origin))
    }).collect()
}

/// Draws a run with everything it has. `text` is the pen of black text, `paint` any other's;
/// the caller gives `paint` its colour back.
pub(super) fn draw(
    target: &ID2D1HwndRenderTarget, factory: &ID2D1Factory, text: &ID2D1SolidColorBrush, paint: &ID2D1SolidColorBrush,
    span: &TextSpan, run: &PageTextRun, page: &Page,
) {
    let _turned = super::vertical_text::turn(target, span.vertical);
    let pen = |color: [u8; 3]| {
        let color = crate::hangul_chrome::view_ink(color);
        if color == [0, 0, 0] {
            return text;
        }
        unsafe { paint.SetColor(&rgb(color[0], color[1], color[2])) };
        paint
    };
    let effects = &run.effects;
    let moved = |x: f64, y: f64| Vector2::new(x as f32 * page.zoom, y as f32 * page.zoom);
    for &(dx, dy, color) in &effects.under {
        span.draw_moved(target, pen(color), moved(dx, dy));
    }
    let outlined = effects.outline.and_then(|width| Some((width, letter_outlines(factory, span).ok()?)));
    match outlined {
        Some((width, outlines)) => {
            let width = (width as f32 * page.zoom).max(0.5);
            unsafe {
                let mut base = Matrix3x2::identity();
                target.GetTransform(&mut base);
                target.SetTransform(&(Matrix3x2::scale_around(span.width_ratio, 1.0, span.origin) * base));
                paint.SetColor(&rgb(255, 255, 255));
                for outline in &outlines {
                    target.FillGeometry(outline, paint, None);
                }
                let pen = pen(run.color);
                for outline in &outlines {
                    target.DrawGeometry(outline, pen, width, None::<&ID2D1StrokeStyle>);
                }
                target.SetTransform(&base);
            }
        }
        None => span.draw_moved(target, pen(run.color), moved(effects.shift.0, effects.shift.1)),
    }
    for line in &effects.lines {
        draw_line(target, factory, pen(line.color), line, run, page);
    }
    for (layout, origin) in &span.marks {
        unsafe {
            target.DrawTextLayout(
                *origin, layout, pen(run.color),
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
    }
}

fn draw_line(
    target: &ID2D1HwndRenderTarget, factory: &ID2D1Factory, pen: &ID2D1SolidColorBrush, line: &RunStroke,
    run: &PageTextRun, page: &Page,
) {
    let x = |at: f64| page.left + (run.bounds.x + at) as f32 * page.zoom;
    let y = page.top + (run.baseline_y + line.y) as f32 * page.zoom;
    let (from, to) = (x(line.from), x(line.to));
    if !(to > from) || !y.is_finite() {
        return;
    }
    let width = (line.width as f32 * page.zoom).max(0.7);
    if line.shape == 11 {
        let _ = draw_wave(target, factory, pen, (from, to, y), width, page.zoom);
        return;
    }
    // Lengths of the drawn and skipped pieces in line widths, as the SVG writer dashes them.
    let (dashes, round): (&[f32], bool) = match line.shape {
        1 => (&[3.0, 3.0], false),
        2 => (&[1.0, 2.0], false),
        3 => (&[6.0, 2.0, 1.0, 2.0], false),
        4 => (&[6.0, 2.0, 1.0, 2.0, 1.0, 2.0], false),
        5 => (&[8.0, 4.0], false),
        6 => (&[0.1, 2.5], true),
        _ => (&[], false),
    };
    unsafe {
        let style = (!dashes.is_empty()).then(|| {
            let cap = if round { D2D1_CAP_STYLE_ROUND } else { D2D1_CAP_STYLE_FLAT };
            factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES {
                startCap: cap, endCap: cap, dashCap: cap, dashStyle: D2D1_DASH_STYLE_CUSTOM, miterLimit: 10.0,
                ..Default::default()
            }, Some(dashes)).ok()
        }).flatten();
        target.DrawLine(Vector2::new(from, y), Vector2::new(to, y), pen, width, style.as_ref());
    }
}

/// 물결선: half waves 6 DIPs long and 1.5 high, as the SVG writer draws them.
fn draw_wave(
    target: &ID2D1HwndRenderTarget, factory: &ID2D1Factory, pen: &ID2D1SolidColorBrush,
    (from, to, y): (f32, f32, f32), width: f32, zoom: f32,
) -> Result<()> {
    let (step, height) = ((6.0 * zoom).max(2.0), 1.5 * zoom);
    unsafe {
        let geometry = factory.CreatePathGeometry()?;
        let sink = geometry.Open()?;
        sink.BeginFigure(Vector2::new(from, y), D2D1_FIGURE_BEGIN_HOLLOW);
        let (mut at, mut up) = (from, true);
        while at < to {
            let next = (at + step).min(to);
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: Vector2::new((at + next) / 2.0, if up { y - height } else { y + height }),
                point2: Vector2::new(next, y),
            });
            at = next;
            up = !up;
        }
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        target.DrawGeometry(&geometry, pen, width, None::<&ID2D1StrokeStyle>);
    }
    Ok(())
}

/// The outlines of a run's letters where its layout draws them.
fn letter_outlines(factory: &ID2D1Factory, span: &TextSpan) -> Result<Vec<ID2D1Geometry>> {
    let found = std::rc::Rc::new(RefCell::new(Vec::new()));
    let collector: IDWriteTextRenderer = OutlineCollector { factory: factory.clone(), found: found.clone() }.into();
    unsafe { span.layout.Draw(None, &collector, span.origin.X, span.origin.Y)? };
    drop(collector);
    Ok(found.take())
}

#[implement(IDWriteTextRenderer)]
struct OutlineCollector {
    factory: ID2D1Factory,
    found: std::rc::Rc<RefCell<Vec<ID2D1Geometry>>>,
}

impl IDWritePixelSnapping_Impl for OutlineCollector_Impl {
    fn IsPixelSnappingDisabled(&self, _context: *const c_void) -> Result<BOOL> {
        Ok(true.into())
    }

    fn GetCurrentTransform(&self, _context: *const c_void, transform: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *transform = DWRITE_MATRIX { m11: 1.0, m22: 1.0, ..Default::default() } };
        Ok(())
    }

    fn GetPixelsPerDip(&self, _context: *const c_void) -> Result<f32> {
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for OutlineCollector_Impl {
    fn DrawGlyphRun(
        &self, _context: *const c_void, x: f32, y: f32, _mode: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN,
        _description: *const DWRITE_GLYPH_RUN_DESCRIPTION, _effect: Ref<IUnknown>,
    ) -> Result<()> {
        unsafe {
            let run = &*run;
            let Some(face) = run.fontFace.as_ref() else { return Ok(()) };
            let geometry = self.factory.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            face.GetGlyphRunOutline(
                run.fontEmSize, run.glyphIndices,
                (!run.glyphAdvances.is_null()).then_some(run.glyphAdvances),
                (!run.glyphOffsets.is_null()).then_some(run.glyphOffsets),
                run.glyphCount, run.isSideways.as_bool(), run.bidiLevel % 2 == 1, &sink,
            )?;
            sink.Close()?;
            let placed = self.factory.CreateTransformedGeometry(&geometry, &Matrix3x2::translation(x, y))?;
            self.found.borrow_mut().push(placed.cast()?);
        }
        Ok(())
    }

    fn DrawUnderline(
        &self, _context: *const c_void, _x: f32, _y: f32, _underline: *const DWRITE_UNDERLINE, _effect: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }

    fn DrawStrikethrough(
        &self, _context: *const c_void, _x: f32, _y: f32, _line: *const DWRITE_STRIKETHROUGH, _effect: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }

    fn DrawInlineObject(
        &self, _context: *const c_void, _x: f32, _y: f32, _object: Ref<IDWriteInlineObject>, _sideways: BOOL,
        _right_to_left: BOOL, _effect: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
}
