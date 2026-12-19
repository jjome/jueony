//! Paints the engine's drawing objects (equations, charts, groups, text art, shapes and placed
//! pictures) from their outlines, at any zoom.
use std::sync::Arc;

use jueony_editor_native::{InkCommand, InkPaint, InkSegment, InkStroke, PageDrawing};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_ALTERNATE, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BRUSH_PROPERTIES,
    D2D1_CAP_STYLE, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_SQUARE, D2D1_DASH_STYLE_CUSTOM,
    D2D1_DASH_STYLE_SOLID, D2D1_EXTEND_MODE_CLAMP, D2D1_EXTEND_MODE_MIRROR, D2D1_EXTEND_MODE_WRAP, D2D1_GAMMA_2_2,
    D2D1_LAYER_PARAMETERS, D2D1_LINE_JOIN_BEVEL, D2D1_LINE_JOIN_MITER, D2D1_LINE_JOIN_ROUND,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_STROKE_STYLE_PROPERTIES,
    ID2D1Bitmap, ID2D1Brush, ID2D1Factory, ID2D1Geometry, ID2D1Layer, ID2D1PathGeometry, ID2D1RenderTarget,
    ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::core::{Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

use super::picture::screen_bitmap;
use super::{Page, document_rect, rgb};

/// What is kept between frames for the drawings of the shown pages.
const KEPT_DRAWINGS: usize = 512;
const KEPT_BITMAPS: usize = 64;

#[derive(Default)]
pub(super) struct ObjectInks {
    drawings: Vec<(Arc<Vec<InkCommand>>, Vec<Option<Shape>>)>,
    bitmaps: Vec<(Arc<Vec<u8>>, Option<ID2D1Bitmap>)>,
}

/// A command's outline in page units, and its stroke's style.
#[derive(Clone)]
struct Shape {
    geometry: ID2D1PathGeometry,
    stroke: Option<ID2D1StrokeStyle>,
}

impl ObjectInks {
    /// Draws one drawing object; the target is left with the transform `view`.
    pub(super) fn draw(
        &mut self, target: &ID2D1RenderTarget, factory: &ID2D1Factory, brush: &ID2D1SolidColorBrush,
        page: &Page, view: Matrix3x2, item: &PageDrawing,
    ) -> Result<()> {
        if item.ink.is_empty() {
            return Ok(());
        }
        let index = match self.drawings.iter().position(|(ink, _)| Arc::ptr_eq(ink, &item.ink)) {
            Some(index) => index,
            None => {
                if self.drawings.len() >= KEPT_DRAWINGS {
                    self.drawings.drain(..KEPT_DRAWINGS / 2);
                }
                let shapes = item.ink.iter().map(|command| shape(factory, command).ok().flatten()).collect();
                self.drawings.push((item.ink.clone(), shapes));
                self.drawings.len() - 1
            }
        };
        let to_page = Matrix3x2 { M11: page.zoom, M12: 0.0, M21: 0.0, M22: page.zoom, M31: page.left, M32: page.top } * view;
        // Clips opened so far: an axis-aligned one, or a layer.
        let mut clips: Vec<bool> = Vec::new();
        unsafe {
            if let Some(clip) = item.clip {
                target.PushAxisAlignedClip(&document_rect(clip, page), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            }
            target.SetTransform(&to_page);
            for (at, command) in item.ink.iter().enumerate() {
                let shape = self.drawings[index].1.get(at).cloned().flatten();
                match command {
                    InkCommand::Path { fill, stroke, .. } => {
                        let Some(shape) = shape else { continue };
                        if let Some(brush) = fill.as_ref().and_then(|paint| paint_brush(target, brush, paint).ok()) {
                            target.FillGeometry(&shape.geometry, &brush, None::<&ID2D1Brush>);
                        }
                        if let Some(stroke) = stroke
                            && let Ok(brush) = paint_brush(target, brush, &stroke.paint)
                        {
                            // Hangul never draws a line thinner than one pixel; the line that only
                            // thickens a letter stays as it is.
                            let thickens = fill.as_ref() == Some(&stroke.paint);
                            let width = if thickens { stroke.width } else { stroke.width.max(1.0 / page.zoom.max(0.01)) };
                            target.DrawGeometry(&shape.geometry, &brush, width, shape.stroke.as_ref());
                        }
                    }
                    InkCommand::Image { png, width, height, transform, opacity } => {
                        let Some(bitmap) = self.bitmap(target, png) else { continue };
                        target.SetTransform(&(matrix(transform) * to_page));
                        let place = D2D_RECT_F { left: 0.0, top: 0.0, right: *width, bottom: *height };
                        target.DrawBitmap(&bitmap, Some(&place), *opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                        target.SetTransform(&to_page);
                    }
                    InkCommand::PushClip { segments, .. } => {
                        if let Some(rect) = rectangle(segments) {
                            target.PushAxisAlignedClip(&rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                            clips.push(true);
                        } else {
                            let mut layer = D2D1_LAYER_PARAMETERS {
                                contentBounds: D2D_RECT_F { left: -1e6, top: -1e6, right: 1e6, bottom: 1e6 },
                                geometricMask: std::mem::ManuallyDrop::new(shape.and_then(|shape| shape.geometry.cast::<ID2D1Geometry>().ok())),
                                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                                maskTransform: Matrix3x2::identity(),
                                opacity: 1.0,
                                ..Default::default()
                            };
                            target.PushLayer(&layer, None::<&ID2D1Layer>);
                            std::mem::ManuallyDrop::drop(&mut layer.geometricMask);
                            clips.push(false);
                        }
                    }
                    InkCommand::PopClip => match clips.pop() {
                        Some(true) => target.PopAxisAlignedClip(),
                        Some(false) => target.PopLayer(),
                        None => {}
                    },
                }
            }
            while let Some(aligned) = clips.pop() {
                if aligned { target.PopAxisAlignedClip() } else { target.PopLayer() }
            }
            target.SetTransform(&view);
            if item.clip.is_some() {
                target.PopAxisAlignedClip();
            }
            brush.SetColor(&rgb(255, 255, 255));
        }
        Ok(())
    }

    fn bitmap(&mut self, target: &ID2D1RenderTarget, png: &Arc<Vec<u8>>) -> Option<ID2D1Bitmap> {
        if let Some((_, bitmap)) = self.bitmaps.iter().find(|(known, _)| Arc::ptr_eq(known, png)) {
            return bitmap.clone();
        }
        if self.bitmaps.len() >= KEPT_BITMAPS {
            self.bitmaps.remove(0);
        }
        let bitmap = screen_bitmap(target, png);
        self.bitmaps.push((png.clone(), bitmap.clone()));
        bitmap
    }
}

fn matrix(&[a, b, c, d, e, f]: &[f32; 6]) -> Matrix3x2 {
    Matrix3x2 { M11: a, M12: b, M21: c, M22: d, M31: e, M32: f }
}

fn shape(factory: &ID2D1Factory, command: &InkCommand) -> Result<Option<Shape>> {
    let (segments, even_odd, stroke) = match command {
        InkCommand::Path { segments, even_odd, stroke, .. } => (segments, *even_odd, stroke.as_ref()),
        InkCommand::PushClip { segments, even_odd } if rectangle(segments).is_none() => (segments, *even_odd, None),
        _ => return Ok(None),
    };
    let point = |&[x, y]: &[f32; 2]| Vector2 { X: x, Y: y };
    unsafe {
        let geometry = factory.CreatePathGeometry()?;
        let sink = geometry.Open()?;
        sink.SetFillMode(if even_odd { D2D1_FILL_MODE_ALTERNATE } else { D2D1_FILL_MODE_WINDING });
        let mut open = false;
        let mut start = [0.0, 0.0];
        for segment in segments {
            if let InkSegment::Move(to) = segment {
                if open {
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                sink.BeginFigure(Vector2 { X: to[0], Y: to[1] }, D2D1_FIGURE_BEGIN_FILLED);
                (open, start) = (true, *to);
                continue;
            }
            if !open {
                // After a closed figure the next piece goes on from where it began.
                sink.BeginFigure(Vector2 { X: start[0], Y: start[1] }, D2D1_FIGURE_BEGIN_FILLED);
                open = true;
            }
            match segment {
                InkSegment::Line(to) => sink.AddLine(Vector2 { X: to[0], Y: to[1] }),
                InkSegment::Cubic([x1, y1, x2, y2, x, y]) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: point(&[*x1, *y1]), point2: point(&[*x2, *y2]), point3: point(&[*x, *y]),
                }),
                InkSegment::Close => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
                InkSegment::Move(_) => {}
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(Some(Shape { geometry, stroke: stroke.map(|stroke| stroke_style(factory, stroke)).transpose()? }))
    }
}

fn stroke_style(factory: &ID2D1Factory, stroke: &InkStroke) -> Result<ID2D1StrokeStyle> {
    let cap: D2D1_CAP_STYLE = match stroke.cap {
        1 => D2D1_CAP_STYLE_ROUND,
        2 => D2D1_CAP_STYLE_SQUARE,
        _ => D2D1_CAP_STYLE_FLAT,
    };
    // Direct2D counts dashes in line widths.
    let width = stroke.width.max(0.01);
    let dashes: Vec<f32> = stroke.dashes.iter().map(|dash| dash / width).collect();
    let properties = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: cap, endCap: cap, dashCap: cap,
        lineJoin: match stroke.join {
            1 => D2D1_LINE_JOIN_ROUND,
            2 => D2D1_LINE_JOIN_BEVEL,
            _ => D2D1_LINE_JOIN_MITER,
        },
        miterLimit: stroke.miter.max(1.0),
        dashStyle: if dashes.is_empty() { D2D1_DASH_STYLE_SOLID } else { D2D1_DASH_STYLE_CUSTOM },
        dashOffset: stroke.dash_offset / width,
    };
    unsafe { factory.CreateStrokeStyle(&properties, (!dashes.is_empty()).then_some(dashes.as_slice())) }
}

/// The colour as 문서 보기 색 shows it. On dark paper only dark ink turns light, so that filled
/// shapes keep their colour.
fn shown([r, g, b]: [u8; 3], opacity: f32) -> D2D1_COLOR_F {
    let dark = matches!(crate::hangul_chrome::view_colour(), 2 | 3);
    let light = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b) > 96.0;
    let [r, g, b] = if dark && light { [r, g, b] } else { crate::hangul_chrome::view_ink([r, g, b]) };
    D2D1_COLOR_F { a: opacity, ..rgb(r, g, b) }
}

fn paint_brush(target: &ID2D1RenderTarget, solid: &ID2D1SolidColorBrush, paint: &InkPaint) -> Result<ID2D1Brush> {
    let collection = |stops: &[(f32, [u8; 3], f32)], spread: u8| {
        let stops: Vec<_> = stops.iter().map(|&(position, color, opacity)| D2D1_GRADIENT_STOP {
            position, color: shown(color, opacity),
        }).collect();
        let extend = match spread {
            1 => D2D1_EXTEND_MODE_MIRROR,
            2 => D2D1_EXTEND_MODE_WRAP,
            _ => D2D1_EXTEND_MODE_CLAMP,
        };
        unsafe { target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, extend) }
    };
    unsafe {
        match paint {
            InkPaint::Solid { color, opacity } => {
                solid.SetColor(&shown(*color, *opacity));
                solid.cast()
            }
            InkPaint::Linear { from, to, transform, spread, stops } => {
                let axis = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 { X: from[0], Y: from[1] }, endPoint: Vector2 { X: to[0], Y: to[1] },
                };
                let space = D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: matrix(transform) };
                target.CreateLinearGradientBrush(&axis, Some(&space), &collection(stops, *spread)?)?.cast()
            }
            InkPaint::Radial { center, focus, radius, transform, spread, stops } => {
                let circle = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: Vector2 { X: center[0], Y: center[1] },
                    gradientOriginOffset: Vector2 { X: focus[0] - center[0], Y: focus[1] - center[1] },
                    radiusX: *radius, radiusY: *radius,
                };
                let space = D2D1_BRUSH_PROPERTIES { opacity: 1.0, transform: matrix(transform) };
                target.CreateRadialGradientBrush(&circle, Some(&space), &collection(stops, *spread)?)?.cast()
            }
        }
    }
}

/// The box `segments` draw, when they draw one with level and upright sides.
fn rectangle(segments: &[InkSegment]) -> Option<D2D_RECT_F> {
    let mut points = Vec::new();
    for segment in segments {
        match segment {
            InkSegment::Move(at) if points.is_empty() => points.push(*at),
            InkSegment::Line(at) => points.push(*at),
            InkSegment::Close => {}
            _ => return None,
        }
    }
    if points.len() == 5 && points[0] == points[4] {
        points.pop();
    }
    let [a, b, c, d] = points[..] else { return None };
    let near = |p: f32, q: f32| (p - q).abs() < 0.001;
    let level = near(a[1], b[1]) && near(b[0], c[0]) && near(c[1], d[1]) && near(d[0], a[0]);
    let upright = near(a[0], b[0]) && near(b[1], c[1]) && near(c[0], d[0]) && near(d[1], a[1]);
    (level || upright).then(|| D2D_RECT_F {
        left: a[0].min(c[0]), top: a[1].min(c[1]), right: a[0].max(c[0]), bottom: a[1].max(c[1]),
    })
}

/// Paints `ink`, in 96-DPI pixels from the top left of `area`, on a device context: the live
/// previews of the 차트 and 글맵시 dialogs. `scale` is device pixels to a pixel of the ink.
pub(crate) fn paint_ink(
    dc: windows::Win32::Graphics::Gdi::HDC, area: windows::Win32::Foundation::RECT, ink: &Arc<Vec<InkCommand>>, scale: f32,
) -> Result<()> {
    use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT};
    use windows::Win32::Graphics::Direct2D::{
        D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1CreateFactory,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    let bounds = jueony_editor_native::PageRect { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };
    let item = PageDrawing { owner: None, plane: 1, clip: None, bounds, picture: false, native: false, ink: ink.clone() };
    let page = Page { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0, zoom: scale, fit: false };
    unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let target = factory.CreateDCRenderTarget(&properties)?;
        target.BindDC(dc, &area)?;
        let brush = target.CreateSolidColorBrush(&rgb(255, 255, 255), None)?;
        target.BeginDraw();
        target.Clear(Some(&rgb(255, 255, 255)));
        let drawn = ObjectInks::default().draw(&target, &factory, &brush, &page, Matrix3x2::identity(), &item);
        target.EndDraw(None, None)?;
        drawn
    }
}
