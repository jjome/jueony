//! 인쇄 워터마크 shared by 인쇄, 미리 보기 and PDF로 저장하기: the one last set is kept for this
//! session and drawn into the page PDF itself, text as outlines and a picture as an image, so all
//! three show the same mark.

use std::cell::RefCell;

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPath, CreateCompatibleDC, CreateFontIndirectW, DEFAULT_CHARSET, DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE, DeleteDC, DeleteObject,
    DrawTextW, EndPath, GetPath, HDC, HGDIOBJ, LOGFONTW, OUT_TT_ONLY_PRECIS, PT_BEZIERTO, PT_CLOSEFIGURE, PT_LINETO, PT_MOVETO, SelectObject,
    SetBkMode, TRANSPARENT, TextOutW,
};

use crate::pdf_finish::{PdfFile, StampMark};
use crate::print_extras::{PrintExtras, Watermark, adjusted_picture, opacity};

/// A watermark with where and how large it goes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MarkSetting {
    pub(crate) mark: Watermark,
    /// Percent, for a picture.
    pub(crate) scale: u16,
    /// 쪽 기준 rather than 종이 기준.
    pub(crate) in_body: bool,
}

thread_local! {
    static CURRENT: RefCell<Option<MarkSetting>> = const { RefCell::new(None) };
    /// What 인쇄's 미리 보기 button asks the preview to show beside the watermark.
    static PREVIEW: RefCell<Option<PrintExtras>> = const { RefCell::new(None) };
}

/// The watermark last set, if any.
pub(crate) fn current() -> Option<MarkSetting> {
    CURRENT.with_borrow(Clone::clone)
}

/// Keeps what 인쇄 or 워터마크 was closed with; 워터마크 없음 clears it.
pub(crate) fn keep(extras: &PrintExtras) {
    CURRENT.set(setting(extras));
}

/// The watermark in `extras`.
pub(crate) fn setting(extras: &PrintExtras) -> Option<MarkSetting> {
    extras.watermark.clone().map(|mark| MarkSetting {
        mark, scale: if extras.mark_scale == 0 { 100 } else { extras.mark_scale }, in_body: extras.mark_in_body,
    })
}

pub(crate) fn offer_preview(extras: PrintExtras) {
    PREVIEW.set(Some(extras));
}

/// The marks the next preview draws on its pages, without the watermark that is in the PDF.
pub(crate) fn take_preview() -> PrintExtras {
    PrintExtras { watermark: None, ..PREVIEW.take().unwrap_or_default() }
}

/// Units a point is cut into while text becomes outlines.
const FINE: f64 = 20.0;

struct Canvas(HDC);

impl Drop for Canvas {
    fn drop(&mut self) {
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// `text` as path operators round its middle, in points with y upwards, and its size.
fn outlines(text: &str, face: &str, size_pt: f32) -> Option<(String, (f64, f64))> {
    let canvas = Canvas(unsafe { CreateCompatibleDC(None) });
    if canvas.0.is_invalid() {
        return None;
    }
    let mut font = LOGFONTW {
        lfHeight: -((f64::from(size_pt) * FINE).round() as i32).max(1), lfCharSet: DEFAULT_CHARSET, lfOutPrecision: OUT_TT_ONLY_PRECIS,
        ..Default::default()
    };
    for (out, unit) in font.lfFaceName.iter_mut().zip(face.encode_utf16().take(31)) {
        *out = unit;
    }
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let handle = unsafe { CreateFontIndirectW(&font) };
    let old = unsafe { SelectObject(canvas.0, HGDIOBJ(handle.0)) };
    let mut extent = RECT::default();
    let mut points: Vec<POINT> = Vec::new();
    let mut kinds: Vec<u8> = Vec::new();
    unsafe {
        SetBkMode(canvas.0, TRANSPARENT);
        DrawTextW(canvas.0, &mut wide, &mut extent, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        if BeginPath(canvas.0).as_bool() && TextOutW(canvas.0, 0, 0, &wide).as_bool() && EndPath(canvas.0).as_bool() {
            let count = GetPath(canvas.0, None, None, 0);
            if count > 0 {
                points.resize(count as usize, POINT::default());
                kinds.resize(count as usize, 0);
                let read = GetPath(canvas.0, Some(points.as_mut_ptr()), Some(kinds.as_mut_ptr()), count);
                points.truncate(read.max(0) as usize);
                kinds.truncate(read.max(0) as usize);
            }
        }
        SelectObject(canvas.0, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
    if points.is_empty() {
        return None;
    }
    let (width, height) = (f64::from(extent.right), f64::from(extent.bottom));
    let place = |point: &POINT| format!("{:.2} {:.2}", (f64::from(point.x) - width / 2.0) / FINE, (height / 2.0 - f64::from(point.y)) / FINE);
    let mut path = String::new();
    let mut at = 0;
    while at < points.len() {
        let close = PT_CLOSEFIGURE as u8;
        let last = match u32::from(kinds[at] & !close) {
            PT_MOVETO => {
                path.push_str(&format!("{} m\n", place(&points[at])));
                at
            }
            PT_LINETO => {
                path.push_str(&format!("{} l\n", place(&points[at])));
                at
            }
            PT_BEZIERTO if at + 2 < points.len() => {
                path.push_str(&format!("{} {} {} c\n", place(&points[at]), place(&points[at + 1]), place(&points[at + 2])));
                at + 2
            }
            _ => return None,
        };
        if kinds[last] & close != 0 {
            path.push_str("h\n");
        }
        at = last + 1;
    }
    path.push_str("f\n");
    Some((path, (width / FINE, height / FINE)))
}

/// Reads the picture or draws the text of `setting`.
fn prepare(setting: &MarkSetting) -> Result<StampMark, String> {
    match &setting.mark {
        Watermark::Text { text, font, size_pt, colour, angle, transparency, washed, behind } => {
            let face = if font.trim().is_empty() { "맑은 고딕" } else { font };
            let (path, size) = outlines(text, face, *size_pt).or_else(|| outlines(text, "맑은 고딕", *size_pt))
                .ok_or("워터마크 글자를 그릴 수 없습니다.")?;
            Ok(StampMark::Text { path, size, colour: *colour, angle: *angle, alpha: f64::from(opacity(*transparency, *washed)), behind: *behind })
        }
        Watermark::Picture { source, fill, effect, brightness, contrast, transparency, washed, behind, .. } => {
            let unreadable = || "워터마크 그림 파일을 읽을 수 없습니다.".to_owned();
            let bytes = std::fs::read(source).map_err(|_| unreadable())?;
            let (width, height, pixels) = crate::wic_encode::decode(&bytes).ok_or_else(unreadable)?;
            let pixels = adjusted_picture(&pixels, *effect, *brightness, *contrast);
            Ok(StampMark::Picture {
                width, height,
                rgb: pixels.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect(),
                mask: pixels.chunks_exact(4).map(|pixel| pixel[3]).collect(),
                fill: *fill, scale: f64::from(setting.scale) / 100.0, alpha: f64::from(opacity(*transparency, *washed)), behind: *behind,
            })
        }
    }
}

/// Draws the watermark into `file`. Call from a worker: reading a picture needs its own COM apartment.
pub(crate) fn stamp(file: &mut PdfFile, setting: &MarkSetting, body: &[[f32; 4]]) -> Result<(), String> {
    let mark = prepare(setting)?;
    file.stamp(&mark, if setting.in_body { body } else { &[] })
}

/// `pdf` with the watermark on every page; `body` holds each page's body area for 쪽 기준.
pub(crate) fn bake(pdf: Vec<u8>, setting: &MarkSetting, body: &[[f32; 4]]) -> Result<Vec<u8>, String> {
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut file = PdfFile::parse(&pdf)?;
            stamp(&mut file, setting, body)?;
            file.finish(None)
        }).join().unwrap_or_else(|_| Err("워터마크를 넣을 수 없습니다.".to_owned()))
    })
}
