//! 인쇄's 확장 and 워터마크 choices, applied to each page picture before it reaches the printer:
//! 절약 인쇄, 인쇄용 머리말/꼬리말, 편집 용지 표시, 바인더 구멍 and a 글자 or 그림 워터마크.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW, CreatePen,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_LEFT, DT_NOCLIP, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DeleteDC, DeleteObject, DrawTextW, Ellipse, GetStockObject, HGDIOBJ, LOGFONTW, NULL_BRUSH, PS_SOLID, Rectangle,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};

use crate::print_raster::PrintRasterPage;

/// Where 바인더 구멍 are punched, as the list shows them.
pub(crate) const BINDER_CHOICES: [&str; 5] = ["없음", "왼쪽 2개", "왼쪽 3개", "위쪽 2개", "위쪽 3개"];

/// 그림 워터마크's 채우기 유형.
pub(crate) const PICTURE_FILLS: [&str; 11] = [
    "가운데로", "크기에 맞추어", "바둑판식으로", "가운데 위로", "가운데 아래로", "왼쪽 가운데로", "왼쪽 위로", "왼쪽 아래로",
    "오른쪽 가운데로", "오른쪽 위로", "오른쪽 아래로",
];

/// Where a fill puts its one picture: the share of the free width on its left and of the free
/// height above it.
pub(crate) fn picture_anchor(fill: usize) -> (f64, f64) {
    match fill {
        3 => (0.5, 0.0),
        4 => (0.5, 1.0),
        5 => (0.0, 0.5),
        6 => (0.0, 0.0),
        7 => (0.0, 1.0),
        8 => (1.0, 0.5),
        9 => (1.0, 0.0),
        10 => (1.0, 1.0),
        _ => (0.5, 0.5),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PrintExtras {
    /// 절약 인쇄: everything printed at half strength.
    pub(crate) toner_saving: bool,
    /// 인쇄용 머리말 and 꼬리말: 왼쪽, 가운데 and 오른쪽 text. `&p` is the page number, `&P` the
    /// page count, `&f` the document name and `&d` today's date.
    pub(crate) header: Option<[String; 3]>,
    pub(crate) footer: Option<[String; 3]>,
    /// 편집 용지 표시: a thin frame around the page.
    pub(crate) paper_frame: bool,
    /// 바인더 구멍: an index into [`BINDER_CHOICES`].
    pub(crate) binder: usize,
    pub(crate) watermark: Option<Watermark>,
    /// 그림 워터마크's 크기 in percent of the picture's own size; 0 stands for 100.
    pub(crate) mark_scale: u16,
    /// 위치 › 쪽 기준: the watermark is placed in the body area, not on the whole paper.
    pub(crate) mark_in_body: bool,
    /// The preview's 컬러 (0), 회색조 (1) or 연한 회색조 (2).
    pub(crate) colours: u8,
    pub(crate) document_name: String,
    pub(crate) date: String,
    /// The document's page count, for `&P`.
    pub(crate) page_total: u32,
    /// 소책자 모양으로 찍기: two pages a side in folding order.
    pub(crate) booklet: bool,
    /// 나눠 찍기: each page enlarged onto four sheets.
    pub(crate) split: bool,
    /// 빈 쪽 없이 이어서 인쇄: the document pages left out because nothing is on them.
    pub(crate) skip_blank: bool,
    pub(crate) blank_pages: Vec<u32>,
    /// 끊어 찍기: pages per print job; 0 sends one job.
    pub(crate) chunk: usize,
    /// 일부분 with separate pages, as offsets into the approved span in printing order.
    pub(crate) page_list: Option<Vec<u32>>,
    /// 선택 사항 turned off: 1 그리기 개체, 2 그림 개체, 4 양식 개체, 8 형광펜, left out of the print PDF.
    pub(crate) omit: u8,
    /// 선택 사항 the screen draws over the page: 누름틀 안내문, 메모 and 메모 내용.
    pub(crate) field_guides: bool,
    pub(crate) memos: bool,
    pub(crate) memo_text: bool,
    /// 교정 부호, in red round the text they mark.
    pub(crate) proofs: bool,
    /// What those choices add, gathered from the document for the printed pages.
    pub(crate) marks: Vec<PrintMark>,
    /// 연결된 문서 포함: the documents 문서 연결 chains after this one print after it.
    pub(crate) linked: bool,
}

/// One screen-only mark 인쇄 adds to a page, at a caret (x, y, height in page DIPs).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PrintMark {
    /// An empty 누름틀's prompt, in red where the field is.
    /// With `down` it runs down its column, whose width is the third of `at`.
    FieldGuide { page: u32, at: [f32; 3], down: bool, text: String },
    /// A memo's anchor, with its text for 메모 내용's box in the right margin.
    Memo { page: u32, at: [f32; 3], text: String, paint: crate::memo_boxes::MemoPaint },
    /// A 교정 부호 of `kind` round text in `bounds` (x, y, width, height), with its wording.
    Proof { page: u32, bounds: [f32; 4], kind: u8, text: String },
}

impl PrintMark {
    fn page(&self) -> u32 {
        match self {
            Self::FieldGuide { page, .. } | Self::Memo { page, .. } | Self::Proof { page, .. } => *page,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Watermark {
    Text {
        text: String,
        font: String,
        size_pt: f32,
        colour: [u8; 3],
        /// Degrees, counter-clockwise.
        angle: i32,
        /// 투명도, 0 to 100.
        transparency: u8,
        /// 워터마크 효과: a paler mark.
        washed: bool,
        /// 글 뒤로: only on the page's white.
        behind: bool,
    },
    Picture {
        /// The picture file; its pixels below are read on the print worker.
        source: std::path::PathBuf,
        width: u32,
        height: u32,
        /// Top-down blue, green, red, alpha.
        bgra: Vec<u8>,
        /// An index into [`PICTURE_FILLS`].
        fill: usize,
        /// 0 효과 없음, 1 회색조, 2 흑백.
        effect: u8,
        /// 밝기 and 대비, -100 to 100.
        brightness: i32,
        contrast: i32,
        transparency: u8,
        washed: bool,
        behind: bool,
    },
}

impl PrintExtras {
    /// Reads a 그림 워터마크's file into pixels. A picture that cannot be read is left out
    /// rather than stopping the print.
    pub(crate) fn load_picture(&mut self) -> bool {
        let Some(Watermark::Picture { source, width, height, bgra, .. }) = &mut self.watermark else { return true };
        if !bgra.is_empty() {
            return true;
        }
        let decoded = std::fs::read(&*source).ok().and_then(|bytes| crate::print_raster::decode_picture(&bytes).ok());
        match decoded {
            Some((w, h, pixels)) => {
                (*width, *height, *bgra) = (w, h, pixels);
                true
            }
            None => {
                self.watermark = None;
                false
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        !self.toner_saving && self.header.is_none() && self.footer.is_none() && !self.paper_frame && self.binder == 0
            && self.watermark.is_none() && self.marks.is_empty() && self.colours == 0
    }

    /// Applies the choices to one page picture: `number` counts from 1 among `count` pages.
    pub(crate) fn apply(&self, page: &mut PrintRasterPage, number: u32, count: u32) {
        if self.is_empty() || page.width == 0 || page.height == 0 {
            return;
        }
        let dpi = f64::from(page.width) * 96.0 / f64::from(page.source_width_dips).max(1.0);
        let mm = |value: f64| (value / 25.4 * dpi).round() as i32;
        if let Some(watermark) = &self.watermark {
            match watermark {
                Watermark::Text { text, font, size_pt, colour, angle, transparency, washed, behind } => {
                    let mask = text_mask(page, text, font, *size_pt, *angle, dpi);
                    if let Some(mask) = mask {
                        let opacity = opacity(*transparency, *washed);
                        let across = page.width;
                        blend(page, |x, y| (mask[(y * across + x) as usize], *colour), opacity, *behind);
                    }
                }
                Watermark::Picture { width, height, bgra, fill, effect, brightness, contrast, transparency, washed, behind, .. } if !bgra.is_empty() && *width > 0 && *height > 0 => {
                    let source = adjusted_picture(bgra, *effect, *brightness, *contrast);
                    let placed = place_picture((page.width, page.height), *width, *height, *fill, dpi * f64::from(if self.mark_scale == 0 { 100 } else { self.mark_scale }) / 100.0);
                    let opacity = opacity(*transparency, *washed);
                    blend(page, |x, y| {
                        placed(x, y).map_or((0, [0, 0, 0]), |(sx, sy)| {
                            let at = ((sy * width + sx) * 4) as usize;
                            (source[at + 3], [source[at + 2], source[at + 1], source[at]])
                        })
                    }, opacity, *behind);
                }
                Watermark::Picture { .. } => {}
            }
        }
        if self.paper_frame || self.binder != 0 || self.header.is_some() || self.footer.is_some() {
            draw_marks(page, self, number, count, mm);
        }
        let shown: Vec<&PrintMark> = self.marks.iter().filter(|mark| mark.page() + 1 == number).collect();
        if !shown.is_empty() {
            draw_screen_marks(page, &shown, self.memo_text, mm);
        }
        if self.colours != 0 {
            for row in page.bgrx.chunks_exact_mut(page.stride) {
                for pixel in row.chunks_exact_mut(4) {
                    let value = crate::wic_encode::luma(pixel);
                    let value = if self.colours == 2 { 255 - (255 - value) / 2 } else { value };
                    pixel[..3].fill(value);
                }
            }
        }
        if self.toner_saving {
            for row in page.bgrx.chunks_exact_mut(page.stride) {
                for value in row.iter_mut() {
                    *value = 255 - (255 - *value) / 2;
                }
            }
        }
    }

    /// The header or footer text with its codes filled in.
    pub(crate) fn expand(&self, text: &str, number: u32, count: u32) -> String {
        text.replace("&p", &number.to_string()).replace("&P", &count.to_string())
            .replace("&f", &self.document_name).replace("&d", &self.date)
    }
}

/// How strongly a watermark shows, from its 투명도 and 워터마크 효과.
pub(crate) fn opacity(transparency: u8, washed: bool) -> f32 {
    let base = f32::from(100 - transparency.min(100)) / 100.0;
    if washed { base * 0.35 } else { base }
}

/// Mixes `mark(x, y) = (coverage, colour)` into the page; behind text it only lands on white.
fn blend(page: &mut PrintRasterPage, mark: impl Fn(u32, u32) -> (u8, [u8; 3]), opacity: f32, behind: bool) {
    for y in 0..page.height {
        let row = (y as usize) * page.stride;
        for x in 0..page.width {
            let (coverage, [r, g, b]) = mark(x, y);
            if coverage == 0 {
                continue;
            }
            let at = row + (x as usize) * 4;
            let pixel = &mut page.bgrx[at..at + 3];
            if behind && pixel.iter().any(|value| *value < 245) {
                continue;
            }
            let alpha = f32::from(coverage) / 255.0 * opacity;
            for (value, ink) in pixel.iter_mut().zip([b, g, r]) {
                *value = (f32::from(*value) * (1.0 - alpha) + f32::from(ink) * alpha).round() as u8;
            }
        }
    }
}

/// A GDI surface over a copy of the page, drawn on and then copied back.
struct Surface {
    dc: windows::Win32::Graphics::Gdi::HDC,
    bitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    bits: *mut u8,
    old: HGDIOBJ,
    bytes: usize,
}

impl Surface {
    fn new(width: u32, height: u32) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = unsafe { CreateCompatibleDC(None) };
        if dc.is_invalid() {
            return None;
        }
        let mut bits = std::ptr::null_mut();
        let Ok(bitmap) = (unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) }) else {
            let _ = unsafe { DeleteDC(dc) };
            return None;
        };
        let old = unsafe { SelectObject(dc, HGDIOBJ(bitmap.0)) };
        Some(Self { dc, bitmap, bits: bits.cast(), old, bytes: width as usize * height as usize * 4 })
    }

    fn pixels(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.bytes) }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

fn font(face: &str, height: i32, angle: i32) -> windows::Win32::Graphics::Gdi::HFONT {
    let mut font = LOGFONTW {
        lfHeight: -height.max(1),
        lfEscapement: angle * 10,
        lfOrientation: angle * 10,
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    let face = if face.trim().is_empty() { "맑은 고딕" } else { face };
    for (out, unit) in font.lfFaceName.iter_mut().zip(face.encode_utf16().take(31)) {
        *out = unit;
    }
    unsafe { CreateFontIndirectW(&font) }
}

/// The watermark text drawn black on white over the page, centred and turned by `angle`, as
/// coverage from 0 to 255 per pixel.
fn text_mask(page: &PrintRasterPage, text: &str, face: &str, size_pt: f32, angle: i32, dpi: f64) -> Option<Vec<u8>> {
    if text.trim().is_empty() {
        return None;
    }
    let mut surface = Surface::new(page.width, page.height)?;
    surface.pixels().fill(255);
    let height = (f64::from(size_pt) * dpi / 72.0).round() as i32;
    let handle = font(face, height, angle);
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let old = SelectObject(surface.dc, HGDIOBJ(handle.0));
        SetBkMode(surface.dc, TRANSPARENT);
        SetTextColor(surface.dc, COLORREF(0));
        // The text's own extent, to centre its turned middle on the page.
        let mut extent = RECT::default();
        DrawTextW(surface.dc, &mut wide, &mut extent, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        let (w, h) = (f64::from(extent.right - extent.left), f64::from(extent.bottom - extent.top));
        let radians = f64::from(angle).to_radians();
        // GDI turns text about its top-left corner; start there so the middle lands centred.
        let (cx, cy) = (f64::from(page.width) / 2.0, f64::from(page.height) / 2.0);
        let x = cx - (w / 2.0) * radians.cos() - (h / 2.0) * radians.sin();
        let y = cy + (w / 2.0) * radians.sin() - (h / 2.0) * radians.cos();
        windows::Win32::Graphics::Gdi::TextOutW(surface.dc, x.round() as i32, y.round() as i32, &wide);
        SelectObject(surface.dc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
    let pixels = surface.pixels();
    Some(pixels.chunks_exact(4).map(|pixel| 255 - pixel[0].min(pixel[1]).min(pixel[2])).collect())
}

/// The picture with its 효과, 밝기 and 대비 applied.
pub(crate) fn adjusted_picture(bgra: &[u8], effect: u8, brightness: i32, contrast: i32) -> Vec<u8> {
    let factor = (100.0 + contrast.clamp(-100, 100) as f32) / 100.0;
    let lift = brightness.clamp(-100, 100) as f32 * 2.55;
    bgra.chunks_exact(4).flat_map(|pixel| {
        let [b, g, r, a] = [pixel[0], pixel[1], pixel[2], pixel[3]];
        let tone = |value: u8| (((f32::from(value) - 128.0) * factor + 128.0 + lift).clamp(0.0, 255.0)) as u8;
        let (b, g, r) = match effect {
            1 | 2 => {
                let luma = (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)) as u8;
                let luma = if effect == 2 { if luma < 128 { 0 } else { 255 } } else { luma };
                (luma, luma, luma)
            }
            _ => (b, g, r),
        };
        [tone(b), tone(g), tone(r), a]
    }).collect()
}

/// Where each page pixel takes the picture from, by 채우기 유형.
fn place_picture((pw, ph): (u32, u32), width: u32, height: u32, fill: usize, dpi: f64) -> impl Fn(u32, u32) -> Option<(u32, u32)> {
    // The picture's own size, read at 96 pixels an inch.
    let scale = dpi / 96.0;
    let (w, h) = (((f64::from(width) * scale).round() as u32).max(1), ((f64::from(height) * scale).round() as u32).max(1));
    let (x, y) = picture_anchor(fill);
    let (left, top) = (((i64::from(pw) - i64::from(w)) as f64 * x) as i64, ((i64::from(ph) - i64::from(h)) as f64 * y) as i64);
    move |x, y| match fill {
        1 => Some(((u64::from(x) * u64::from(width) / u64::from(pw.max(1))) as u32, (u64::from(y) * u64::from(height) / u64::from(ph.max(1))) as u32)),
        2 => Some(((u64::from(x % w) * u64::from(width) / u64::from(w)) as u32, (u64::from(y % h) * u64::from(height) / u64::from(h)) as u32)),
        _ => {
            let (dx, dy) = (i64::from(x) - left, i64::from(y) - top);
            (dx >= 0 && dy >= 0 && dx < i64::from(w) && dy < i64::from(h))
                .then(|| ((dx as u64 * u64::from(width) / u64::from(w)) as u32, (dy as u64 * u64::from(height) / u64::from(h)) as u32))
        }
    }
}

/// 편집 용지 표시, 바인더 구멍 and the 인쇄용 머리말/꼬리말, drawn with GDI.
fn draw_marks(page: &mut PrintRasterPage, extras: &PrintExtras, number: u32, count: u32, mm: impl Fn(f64) -> i32) {
    let Some(mut surface) = Surface::new(page.width, page.height) else { return };
    let stride = page.width as usize * 4;
    for (row, target) in page.bgrx.chunks_exact(page.stride).zip(surface.pixels().chunks_exact_mut(stride)) {
        target.copy_from_slice(&row[..stride]);
    }
    let (width, height) = (page.width as i32, page.height as i32);
    unsafe {
        let pen = CreatePen(PS_SOLID, mm(0.2).max(1), COLORREF(0x0080_8080));
        let old_pen = SelectObject(surface.dc, HGDIOBJ(pen.0));
        let old_brush = SelectObject(surface.dc, GetStockObject(NULL_BRUSH));
        if extras.paper_frame {
            let inset = mm(1.0);
            let _ = Rectangle(surface.dc, inset, inset, width - inset, height - inset);
        }
        if extras.binder != 0 {
            // Holes 6 mm across, 12 mm in from the edge, 80 mm apart.
            let radius = mm(3.0);
            let left = extras.binder <= 2;
            let holes: &[f64] = if extras.binder % 2 == 1 { &[-40.0, 40.0] } else { &[-80.0, 0.0, 80.0] };
            for offset in holes {
                let (x, y) = if left { (mm(12.0), height / 2 + mm(*offset)) } else { (width / 2 + mm(*offset), mm(12.0)) };
                let _ = Ellipse(surface.dc, x - radius, y - radius, x + radius, y + radius);
            }
        }
        SelectObject(surface.dc, old_brush);
        SelectObject(surface.dc, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let handle = font("맑은 고딕", mm(3.2), 0);
        let old_font = SelectObject(surface.dc, HGDIOBJ(handle.0));
        SetBkMode(surface.dc, TRANSPARENT);
        SetTextColor(surface.dc, COLORREF(0));
        for (texts, top) in [(&extras.header, mm(6.0)), (&extras.footer, height - mm(10.0))] {
            let Some(texts) = texts else { continue };
            for (text, align) in texts.iter().zip([DT_LEFT, DT_CENTER, DT_RIGHT]) {
                let mut wide: Vec<u16> = extras.expand(text, number, count).encode_utf16().collect();
                if wide.is_empty() {
                    continue;
                }
                let mut area = RECT { left: mm(15.0), top, right: width - mm(15.0), bottom: top + mm(5.0) };
                DrawTextW(surface.dc, &mut wide, &mut area, align | DT_SINGLELINE | DT_NOPREFIX);
            }
        }
        SelectObject(surface.dc, old_font);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
    let source = surface.pixels().to_vec();
    for (row, target) in source.chunks_exact(stride).zip(page.bgrx.chunks_exact_mut(page.stride)) {
        target[..stride].copy_from_slice(row);
    }
}

/// Draws 누름틀 안내문 and 메모 as the screen shows them: a prompt in red at its field, a small
/// memo-coloured mark at each memo, and with `memo_text` the memo in a box in the right margin.
fn draw_screen_marks(page: &mut PrintRasterPage, marks: &[&PrintMark], memo_text: bool, mm: impl Fn(f64) -> i32) {
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DT_WORDBREAK, FillRect, FrameRect};
    let Some(mut surface) = Surface::new(page.width, page.height) else { return };
    let stride = page.width as usize * 4;
    for (row, target) in page.bgrx.chunks_exact(page.stride).zip(surface.pixels().chunks_exact_mut(stride)) {
        target.copy_from_slice(&row[..stride]);
    }
    let scale = f64::from(page.width) / f64::from(page.source_width_dips).max(1.0);
    let px = |dips: f32| (f64::from(dips) * scale).round() as i32;
    let mut next_top = 0;
    unsafe {
        SetBkMode(surface.dc, TRANSPARENT);
        for mark in marks {
            match mark {
                PrintMark::FieldGuide { at: [x, y, width], down: true, text, .. } => {
                    let size = (width * 0.75).max(1.0);
                    let handle = font("맑은 고딕", px(size).max(1), 0);
                    let old_font = SelectObject(surface.dc, HGDIOBJ(handle.0));
                    SetTextColor(surface.dc, COLORREF(0x0028_28DC));
                    for (letter, down) in crate::memo_boxes::letters_down(text, size) {
                        let mut units = [0; 2];
                        let mut area = RECT { left: px(*x), top: px(*y + down), right: px(*x + *width), bottom: px(*y + down + size) };
                        DrawTextW(surface.dc, letter.encode_utf16(&mut units), &mut area, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX | DT_NOCLIP);
                    }
                    SelectObject(surface.dc, old_font);
                    let _ = DeleteObject(HGDIOBJ(handle.0));
                }
                PrintMark::FieldGuide { at: [x, y, height], text, .. } => {
                    let handle = font("맑은 고딕", (px(*height) * 3 / 4).max(1), 0);
                    let old_font = SelectObject(surface.dc, HGDIOBJ(handle.0));
                    SetTextColor(surface.dc, COLORREF(0x0028_28DC));
                    let mut wide: Vec<u16> = text.encode_utf16().collect();
                    let mut area = RECT { left: px(*x), top: px(*y), right: page.width as i32, bottom: px(*y + *height) };
                    DrawTextW(surface.dc, &mut wide, &mut area, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(surface.dc, old_font);
                    let _ = DeleteObject(HGDIOBJ(handle.0));
                }
                PrintMark::Memo { at: [x, y, height], text, paint, .. } => {
                    let (edge, fill) = (COLORREF(paint.edge), COLORREF(paint.fill));
                    let side = mm(1.5).max(2);
                    let anchor = RECT { left: px(*x) - side / 2, top: px(*y) - side / 2, right: px(*x) + side / 2, bottom: px(*y) + side / 2 };
                    let brush = CreateSolidBrush(edge);
                    FillRect(surface.dc, &anchor, brush);
                    if memo_text {
                        let width = mm(f64::from(paint.width) * 25.4 / 96.0).max(mm(20.0));
                        let right = page.width as i32 - mm(4.0);
                        let handle = font("맑은 고딕", mm(2.8).max(1), 0);
                        let old_font = SelectObject(surface.dc, HGDIOBJ(handle.0));
                        let mut wide: Vec<u16> = text.encode_utf16().collect();
                        let inset = mm(1.5);
                        let top = px(*y).max(next_top);
                        let mut measure = RECT { left: right - width + inset, top: top + inset, right: right - inset, bottom: top + inset };
                        DrawTextW(surface.dc, &mut wide, &mut measure, DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT);
                        let box_area = RECT { left: right - width, top, right, bottom: measure.bottom.max(top + px(*height)) + inset };
                        let paper = CreateSolidBrush(fill);
                        FillRect(surface.dc, &box_area, paper);
                        let _ = DeleteObject(HGDIOBJ(paper.0));
                        FrameRect(surface.dc, &box_area, brush);
                        SetTextColor(surface.dc, COLORREF(0));
                        let mut text_area = RECT { left: right - width + inset, top: top + inset, right: right - inset, bottom: box_area.bottom };
                        DrawTextW(surface.dc, &mut wide, &mut text_area, DT_WORDBREAK | DT_NOPREFIX);
                        SelectObject(surface.dc, old_font);
                        let _ = DeleteObject(HGDIOBJ(handle.0));
                        next_top = box_area.bottom + mm(1.0);
                    }
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                }
                PrintMark::Proof { bounds: [x, y, width, height], kind, text, .. } => {
                    use crate::proof_marks::ProofShape;
                    use windows::Win32::Graphics::Gdi::{LineTo, MoveToEx, RoundRect};
                    let red = COLORREF(0x0028_28E6);
                    let unit = scale as f32;
                    let pen = CreatePen(PS_SOLID, unit.round().max(1.0) as i32, red);
                    let old_pen = SelectObject(surface.dc, HGDIOBJ(pen.0));
                    let old_brush = SelectObject(surface.dc, GetStockObject(NULL_BRUSH));
                    let handle = font("맑은 고딕", (12.0 * unit).round().max(1.0) as i32, 0);
                    let old_font = SelectObject(surface.dc, HGDIOBJ(handle.0));
                    SetTextColor(surface.dc, red);
                    let at = |value: f32| value.round() as i32;
                    let box_px = [*x * unit, *y * unit, (*x + *width) * unit, (*y + *height) * unit];
                    let text = &crate::proof_marks::scaled_label(*kind, text, unit);
                    for shape in crate::proof_marks::proof_shapes(*kind, box_px, text, unit) {
                        match shape {
                            ProofShape::Line(from, to) => {
                                let _ = MoveToEx(surface.dc, at(from[0]), at(from[1]), None);
                                let _ = LineTo(surface.dc, at(to[0]), at(to[1]));
                            }
                            ProofShape::Rounded([left, top, right, bottom]) => {
                                let corner = at(6.0 * unit);
                                let _ = RoundRect(surface.dc, at(left), at(top), at(right), at(bottom), corner, corner);
                            }
                            ProofShape::Ring([cx, cy], radius) => {
                                let _ = Ellipse(surface.dc, at(cx - radius), at(cy - radius), at(cx + radius), at(cy + radius));
                            }
                            ProofShape::Text([left, top, right, bottom], wording) => {
                                let mut wide: Vec<u16> = wording.encode_utf16().collect();
                                let mut area = RECT { left: at(left), top: at(top), right: at(right), bottom: at(bottom) };
                                DrawTextW(surface.dc, &mut wide, &mut area, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
                            }
                        }
                    }
                    SelectObject(surface.dc, old_font);
                    let _ = DeleteObject(HGDIOBJ(handle.0));
                    SelectObject(surface.dc, old_brush);
                    SelectObject(surface.dc, old_pen);
                    let _ = DeleteObject(HGDIOBJ(pen.0));
                }
            }
        }
    }
    let source = surface.pixels().to_vec();
    for (row, target) in source.chunks_exact(stride).zip(page.bgrx.chunks_exact_mut(page.stride)) {
        target[..stride].copy_from_slice(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(width: u32, height: u32) -> PrintRasterPage {
        PrintRasterPage {
            index: 0, width, height, source_width_dips: width as f32, source_height_dips: height as f32,
            stride: width as usize * 4, bgrx: vec![255; width as usize * height as usize * 4],
        }
    }

    fn inked(page: &PrintRasterPage) -> usize {
        page.bgrx.chunks_exact(4).filter(|pixel| pixel[..3].iter().any(|value| *value < 200)).count()
    }

    #[test]
    fn codes_fill_in_and_empty_choices_leave_the_page_alone() {
        let extras = PrintExtras { document_name: "보고서".into(), date: "2026-12-09".into(), ..PrintExtras::default() };
        assert_eq!(extras.expand("&f - &p / &P (&d)", 3, 9), "보고서 - 3 / 9 (2026-12-09)");
        let mut page = blank(40, 40);
        extras.apply(&mut page, 1, 1);
        assert_eq!(inked(&page), 0);
    }

    #[test]
    fn proof_marks_print_in_red_round_their_text() {
        let red = |page: &PrintRasterPage| page.bgrx.chunks_exact(4).filter(|pixel| pixel[2] > 150 && pixel[1] < 120 && pixel[0] < 120).count();
        for kind in 0..=13 {
            let mark = PrintMark::Proof { page: 0, bounds: [40.0, 60.0, 80.0, 16.0], kind, text: "고침".into() };
            let mut page = blank(300, 300);
            PrintExtras { marks: vec![mark], ..PrintExtras::default() }.apply(&mut page, 1, 1);
            assert!(red(&page) > 3, "kind {kind} prints");
        }
    }

    #[test]
    fn field_guides_and_memos_print_only_on_their_page() {
        let red = |page: &PrintRasterPage| page.bgrx.chunks_exact(4).filter(|pixel| pixel[2] > 150 && pixel[1] < 120 && pixel[0] < 120).count();
        let guide = PrintMark::FieldGuide { page: 1, at: [20.0, 40.0, 30.0], down: false, text: "여기에 입력".into() };
        let extras = PrintExtras { marks: vec![guide], ..PrintExtras::default() };
        let mut other = blank(400, 400);
        extras.apply(&mut other, 1, 2);
        assert_eq!(inked(&other), 0, "page 1 has no marks");
        let mut shown = blank(400, 400);
        extras.apply(&mut shown, 2, 2);
        assert!(red(&shown) > 20, "the prompt prints in red");
        let guide = PrintMark::FieldGuide { page: 1, at: [20.0, 40.0, 30.0], down: true, text: "여기에 입력".into() };
        let mut column = blank(400, 400);
        PrintExtras { marks: vec![guide], ..PrintExtras::default() }.apply(&mut column, 2, 2);
        assert!(red(&column) > 20, "a prompt in vertical text prints in red");
        let beyond = column.bgrx.chunks_exact(column.stride).any(|row| row.chunks_exact(4).skip(70).any(|pixel| pixel[..3] != [255, 255, 255]));
        assert!(!beyond, "it stays in its column");

        let memo = PrintMark::Memo { page: 0, at: [50.0, 60.0, 20.0], text: "메모 내용입니다".into(), paint: crate::memo_boxes::MemoPaint::chosen() };
        let mut anchor_only = blank(800, 800);
        PrintExtras { marks: vec![memo.clone()], ..PrintExtras::default() }.apply(&mut anchor_only, 1, 1);
        let mut with_text = blank(800, 800);
        PrintExtras { marks: vec![memo], memo_text: true, ..PrintExtras::default() }.apply(&mut with_text, 1, 1);
        assert!(inked(&anchor_only) > 0, "the memo's anchor mark prints");
        let changed = |page: &PrintRasterPage| page.bgrx.chunks_exact(4).filter(|pixel| pixel[..3] != [255, 255, 255]).count();
        assert!(changed(&with_text) > changed(&anchor_only) + 1000, "메모 내용 adds the margin box");
    }

    #[test]
    fn toner_saving_halves_ink_and_marks_draw_on_the_page() {
        let mut page = blank(20, 20);
        page.bgrx[..4].copy_from_slice(&[0, 0, 0, 0]);
        PrintExtras { toner_saving: true, ..PrintExtras::default() }.apply(&mut page, 1, 1);
        assert_eq!(&page.bgrx[..3], &[128, 128, 128]);
        let mut page = blank(400, 560);
        let extras = PrintExtras {
            paper_frame: true, binder: 1, header: Some(["&p".into(), String::new(), "머리말".into()]), ..PrintExtras::default()
        };
        extras.apply(&mut page, 1, 1);
        assert!(inked(&page) > 100);
    }

    #[test]
    fn a_text_watermark_lands_in_the_middle_and_behind_text_skips_ink() {
        let mut page = blank(300, 300);
        let mark = Watermark::Text {
            text: "대외비".into(), font: "맑은 고딕".into(), size_pt: 40.0, colour: [255, 0, 0], angle: 45,
            transparency: 0, washed: false, behind: true,
        };
        // A black square in the middle stays black behind the mark.
        for y in 145..155 {
            for x in 145..155 {
                let at = (y * 300 + x) * 4;
                page.bgrx[at..at + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        PrintExtras { watermark: Some(mark), ..PrintExtras::default() }.apply(&mut page, 1, 1);
        let red = page.bgrx.chunks_exact(4).filter(|pixel| pixel[2] > 200 && pixel[1] < 100).count();
        assert!(red > 200, "{red}");
        let at = (150 * 300 + 150) * 4;
        assert_eq!(&page.bgrx[at..at + 3], &[0, 0, 0]);
    }

    #[test]
    fn a_picture_watermark_is_greyed_and_centred() {
        let mut page = blank(100, 100);
        let mark = Watermark::Picture {
            source: std::path::PathBuf::new(), width: 10, height: 10, bgra: [0, 0, 255, 255].repeat(100), fill: 0, effect: 1, brightness: 0, contrast: 0,
            transparency: 0, washed: false, behind: false,
        };
        PrintExtras { watermark: Some(mark), ..PrintExtras::default() }.apply(&mut page, 1, 1);
        let centre = (50 * 100 + 50) * 4;
        let grey = &page.bgrx[centre..centre + 3];
        assert!(grey[0] == grey[1] && grey[1] == grey[2] && grey[0] < 100, "{grey:?}");
        assert_eq!(&page.bgrx[..3], &[255, 255, 255]);
    }
}
