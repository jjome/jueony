//! 개체를 그림 파일로 저장: the object's SVG as a PNG, JPG or BMP, the SVG itself, or an EMF of its
//! outlines.

use jueony_editor_native::picture_edits::{OutlineSegment, OutlineStep, svg_outlines, svg_to_png};
use windows::Win32::Foundation::{COLORREF, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ALTERNATE, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BS_SOLID, BeginPath, CloseEnhMetaFile, CloseFigure, CreateEnhMetaFileW,
    CreateSolidBrush, DIB_RGB_COLORS, DeleteEnhMetaFile, DeleteObject, EndPath, ExtCreatePen, FillPath, GetEnhMetaFileBits, HDC, HGDIOBJ,
    LOGBRUSH, LineTo, MM_ANISOTROPIC, MoveToEx, PS_ENDCAP_FLAT, PS_GEOMETRIC, PS_JOIN_MITER, PS_SOLID, PolyBezierTo, SRCCOPY,
    SelectObject, SetMapMode, SetPolyFillMode, SetViewportExtEx, SetWindowExtEx, StretchDIBits, StrokePath, WINDING,
};
use windows::core::PCWSTR;

use crate::picture_files::Pixels;

/// The object in the format `extension` names: png, jpg, bmp, svg or emf.
pub(crate) fn encode(svg: &[u8], extension: &str) -> Option<Vec<u8>> {
    if extension == "svg" {
        return Some(svg.to_vec());
    }
    if extension == "emf" {
        return emf(svg);
    }
    let ((width, height), _) = svg_outlines(svg)?;
    // 288 dots an inch: three times the screen's, as a printed picture needs.
    let finer = (4000.0 / width.max(height)).clamp(0.1, 3.0);
    let side = |value: f32| ((value * finer).round() as u32).max(1);
    let png = svg_to_png(svg, side(width), side(height))?;
    match extension {
        "png" => Some(png),
        "jpg" | "jpeg" => Pixels::decode(&png)?.jpeg(0.92),
        "bmp" => Some(Pixels::decode(&png)?.bmp()),
        _ => None,
    }
}

/// Logical units in one SVG pixel, so curves keep their shape in whole numbers.
const FINE: f32 = 100.0;

fn unit(value: f32) -> i32 {
    (value * FINE).round().clamp(-1.0e8, 1.0e8) as i32
}

fn color([red, green, blue]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16))
}

/// The SVG's outlines played into an enhanced metafile.
fn emf(svg: &[u8]) -> Option<Vec<u8>> {
    let ((width, height), steps) = svg_outlines(svg)?;
    // The frame is in 0.01 mm: 96 pixels an inch.
    let frame = RECT { left: 0, top: 0, right: (width * 2540.0 / 96.0).round() as i32, bottom: (height * 2540.0 / 96.0).round() as i32 };
    let canvas = unsafe { CreateEnhMetaFileW(None, PCWSTR::null(), Some(&frame), PCWSTR::null()) };
    if canvas.is_invalid() {
        return None;
    }
    // The screen's own pixels a millimetre, so the drawing fills the frame on any screen.
    let (device_width, device_height) = frame_pixels(canvas, &frame);
    unsafe {
        SetMapMode(canvas, MM_ANISOTROPIC);
        let _ = SetWindowExtEx(canvas, unit(width).max(1), unit(height).max(1), None);
        let _ = SetViewportExtEx(canvas, device_width.max(1), device_height.max(1), None);
    }
    for step in &steps {
        match step {
            OutlineStep::Path { segments, fill, stroke } => {
                if let Some((paint, even_odd)) = fill {
                    let brush = unsafe { CreateSolidBrush(color(*paint)) };
                    let before = unsafe { SelectObject(canvas, HGDIOBJ(brush.0)) };
                    unsafe { SetPolyFillMode(canvas, if *even_odd { ALTERNATE } else { WINDING }) };
                    trace(canvas, segments);
                    let _ = unsafe { FillPath(canvas) };
                    unsafe { SelectObject(canvas, before) };
                    let _ = unsafe { DeleteObject(HGDIOBJ(brush.0)) };
                }
                if let Some((paint, thickness)) = stroke {
                    let brush = LOGBRUSH { lbStyle: BS_SOLID, lbColor: color(*paint), lbHatch: 0 };
                    let style = PS_GEOMETRIC | PS_SOLID | PS_ENDCAP_FLAT | PS_JOIN_MITER;
                    let pen = unsafe { ExtCreatePen(style, unit(*thickness).max(1) as u32, &brush, None) };
                    let before = unsafe { SelectObject(canvas, HGDIOBJ(pen.0)) };
                    trace(canvas, segments);
                    let _ = unsafe { StrokePath(canvas) };
                    unsafe { SelectObject(canvas, before) };
                    let _ = unsafe { DeleteObject(HGDIOBJ(pen.0)) };
                }
            }
            OutlineStep::Image { x, y, width, height, png } => {
                if let Some(picture) = Pixels::decode(png) {
                    draw_pixels(canvas, &picture, (unit(*x), unit(*y), unit(*width), unit(*height)));
                }
            }
        }
    }
    let metafile = unsafe { CloseEnhMetaFile(canvas) };
    if metafile.is_invalid() {
        return None;
    }
    let size = unsafe { GetEnhMetaFileBits(metafile, None) } as usize;
    let mut bytes = vec![0_u8; size];
    let copied = size > 0 && unsafe { GetEnhMetaFileBits(metafile, Some(&mut bytes)) } as usize == size;
    let _ = unsafe { DeleteEnhMetaFile(Some(metafile)) };
    copied.then_some(bytes)
}

fn frame_pixels(canvas: HDC, frame: &RECT) -> (i32, i32) {
    use windows::Win32::Graphics::Gdi::{GetDeviceCaps, HORZRES, HORZSIZE, VERTRES, VERTSIZE};
    let caps = |resolution, size| unsafe { (GetDeviceCaps(Some(canvas), resolution), GetDeviceCaps(Some(canvas), size).max(1)) };
    let (pixels_x, millimetres_x) = caps(HORZRES, HORZSIZE);
    let (pixels_y, millimetres_y) = caps(VERTRES, VERTSIZE);
    let scale = |length: i32, pixels: i32, millimetres: i32| (i64::from(length) * i64::from(pixels) / (100 * i64::from(millimetres))) as i32;
    (scale(frame.right, pixels_x, millimetres_x), scale(frame.bottom, pixels_y, millimetres_y))
}

fn trace(canvas: HDC, segments: &[OutlineSegment]) {
    unsafe {
        let _ = BeginPath(canvas);
        for segment in segments {
            match segment {
                OutlineSegment::Move(x, y) => {
                    let _ = MoveToEx(canvas, unit(*x), unit(*y), None);
                }
                OutlineSegment::Line(x, y) => {
                    let _ = LineTo(canvas, unit(*x), unit(*y));
                }
                OutlineSegment::Curve(points) => {
                    let points = points.map(|(x, y)| POINT { x: unit(x), y: unit(y) });
                    let _ = PolyBezierTo(canvas, &points);
                }
                OutlineSegment::Close => {
                    let _ = CloseFigure(canvas);
                }
            }
        }
        let _ = EndPath(canvas);
    }
}

/// A picture over white, at (x, y, width, height) in logical units.
fn draw_pixels(canvas: HDC, picture: &Pixels, (x, y, width, height): (i32, i32, i32, i32)) {
    let opaque: Vec<u8> = picture.bgra.chunks_exact(4).flat_map(|pixel| {
        let alpha = u32::from(pixel[3]);
        let over = |part: u8| ((u32::from(part) * alpha + 255 * (255 - alpha)) / 255) as u8;
        [over(pixel[0]), over(pixel[1]), over(pixel[2]), 0]
    }).collect();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: picture.width as i32,
            biHeight: -(picture.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        StretchDIBits(
            canvas, x, y, width, height, 0, 0, picture.width as i32, picture.height as i32,
            Some(opaque.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY,
        );
    }
}
