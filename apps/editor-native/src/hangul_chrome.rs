//! Hangul 2024 style window chrome: the ribbon tab row, ribbon commands, format bar, rulers,
//! scroll bar, document tab row and status bar. Everything here only draws and reports where the
//! user clicked; the window module maps those places onto the existing menu commands.
//!
//! Sizes are in device-independent pixels measured from Hangul 2024 at 100% scale.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT, D2D1CreateFactory,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;
use windows::core::{Result, w};
use windows_numerics::Vector2;

pub(crate) mod context_commands;
pub(crate) mod icons;
pub(crate) mod items;
pub(crate) mod ribbon;

/// Height of the drawn title row that replaces the Windows caption.
pub(crate) const TITLE_ROW: f32 = 36.0;
/// Height of the row that lists 파일, 편집, 보기 and the other ribbon tabs.
pub(crate) const MENU_ROW: f32 = 30.0;
/// Height of the ribbon command area below the tab row.
pub(crate) const RIBBON: f32 = 84.0;
/// Height of the always visible format bar.
pub(crate) const FORMAT_BAR: f32 = 36.0;
/// The tab row, ribbon and format bar together (without the title row).
pub(crate) const BAND: f32 = MENU_ROW + RIBBON + FORMAT_BAR;
/// Height of the horizontal ruler.
pub(crate) const RULER: f32 = 22.0;
/// Width of the vertical ruler at the left of the document.
pub(crate) const V_RULER: f32 = 22.0;
/// Width of the vertical scroll bar at the right of the document.
pub(crate) const V_SCROLL: f32 = 16.0;
/// Height of the document tab row above the status bar.
pub(crate) const TAB_ROW: f32 = 29.0;
/// Height of the status bar.
pub(crate) const STATUS_ROW: f32 = 26.0;

/// The 보기 tab's check boxes and their Hangul defaults.
pub(crate) const VIEW_FLAGS: [(&str, bool); 16] = [
    ("문단 부호", false), ("조판 부호", false), ("교정 부호", true),
    ("그림", true), ("투명 선", true), ("메모", true),
    ("상황 선", true), ("문서 탭", true), ("눈금자", true),
    // 격자 and the 안내선 menu's two guides.
    ("격자", false), ("그리기 안내선", false), ("개체 이동 안내선", false),
    // 쪽 윤곽: the page edge, shadow and grey surround.
    ("쪽 윤곽", true),
    // 한자 발음 표시: the reading drawn above each Hanja.
    ("한자 발음 표시", false),
    // The guide lines between memos and their text, and the list of memos under the document.
    ("메모 안내선", true), ("메모 내용", false),
];

thread_local! {
    static VIEW_STATE: std::cell::Cell<[bool; 16]> = const {
        let mut state = [false; 16];
        let mut index = 0;
        while index < 16 {
            state[index] = VIEW_FLAGS[index].1;
            index += 1;
        }
        std::cell::Cell::new(state)
    };
}

/// Whether the 보기 check box `label` is on.
pub(crate) fn view_flag(label: &str) -> bool {
    VIEW_FLAGS.iter().position(|(name, _)| *name == label).is_none_or(|index| VIEW_STATE.get()[index])
}

/// Flips the 보기 check box `label`.
pub(crate) fn toggle_view_flag(label: &str) {
    if let Some(index) = VIEW_FLAGS.iter().position(|(name, _)| *name == label) {
        let mut state = VIEW_STATE.get();
        state[index] = !state[index];
        VIEW_STATE.set(state);
    }
}

/// 보기 > 문서 보기 색, in Hangul's menu order. These change only how the page is shown.
pub(crate) const VIEW_COLOURS: [&str; 7] = ["컬러", "회색조", "고대비", "어둡게", "밝게", "기본 테마", "사용자 색"];

thread_local! {
    /// The chosen 문서 보기 색 and the paper colour for 사용자 색.
    static VIEW_COLOUR: std::cell::Cell<(usize, [u8; 3])> = const { std::cell::Cell::new((0, [255, 255, 255])) };
}

pub(crate) fn view_colour() -> usize {
    VIEW_COLOUR.get().0
}

/// Chooses a 문서 보기 색; `paper` sets the 사용자 색 paper.
pub(crate) fn set_view_colour(mode: usize, paper: Option<[u8; 3]>) {
    let (_, user) = VIEW_COLOUR.get();
    VIEW_COLOUR.set((mode.min(VIEW_COLOURS.len() - 1), paper.unwrap_or(user)));
}

/// The paper colour the page is drawn with under the current 문서 보기 색.
pub(crate) fn view_paper() -> [u8; 3] {
    match VIEW_COLOUR.get() {
        (2, _) => [0, 0, 0],
        (3, _) => [51, 51, 51],
        (6, user) => user,
        _ => [255, 255, 255],
    }
}

/// A text or shade colour as shown under the current 문서 보기 색, as Hangul maps it: grey
/// levels for 회색조, white on black for 고대비, light grey on dark for 어둡게 and softer ink
/// for 밝게.
pub(crate) fn view_ink([red, green, blue]: [u8; 3]) -> [u8; 3] {
    let grey = || {
        let level = (0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue)).round() as u8;
        [level; 3]
    };
    match VIEW_COLOUR.get().0 {
        1 => grey(),
        2 => [255, 255, 255],
        3 => [204, 204, 204],
        4 => [red, green, blue].map(|channel| (f32::from(channel) * 0.7 + 255.0 * 0.3).round() as u8),
        _ => [red, green, blue],
    }
}

/// Ruler sizes as shown: zero while 눈금자 is off.
pub(crate) fn ruler_height() -> f32 {
    use crate::view_layout::{Bar, shown};
    if view_flag("눈금자") && shown(Bar::HorizontalRuler) { RULER } else { 0.0 }
}

pub(crate) fn ruler_width() -> f32 {
    use crate::view_layout::{Bar, shown};
    if view_flag("눈금자") && shown(Bar::VerticalRuler) { V_RULER } else { 0.0 }
}

/// The vertical scroll bar's width: zero while 세로 이동 막대 is off.
pub(crate) fn scroll_width() -> f32 {
    use crate::view_layout::{Bar, shown};
    if shown(Bar::VerticalScroll) { V_SCROLL } else { 0.0 }
}

/// The bottom bar as shown: the 문서 탭 row and the 상황 선 row each go when switched off.
pub(crate) fn bottom_height() -> f32 {
    (if view_flag("문서 탭") { TAB_ROW } else { 0.0 }) + (if view_flag("상황 선") { STATUS_ROW } else { 0.0 })
}

pub(crate) const fn rgb(red: u8, green: u8, blue: u8) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: red as f32 / 255.0, g: green as f32 / 255.0, b: blue as f32 / 255.0, a: 1.0 }
}

thread_local! {
    static SKIN_SCOPE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While this lives, the main window's chrome is being painted and takes the chosen skin.
/// Dialogs and menu icons use the same painter outside it and stay light.
pub(crate) struct SkinScope;

impl SkinScope {
    pub(crate) fn enter() -> Self {
        SKIN_SCOPE.set(true);
        Self
    }
}

impl Drop for SkinScope {
    fn drop(&mut self) {
        SKIN_SCOPE.set(false);
    }
}

/// A chrome colour under a skin: greys shift, while icon and accent colours keep their hue.
pub(crate) fn skin_colour(skin: u8, colour: D2D1_COLOR_F) -> D2D1_COLOR_F {
    let (high, low) = (colour.r.max(colour.g).max(colour.b), colour.r.min(colour.g).min(colour.b));
    if skin == 0 || skin >= 4 || high - low > 0.06 {
        return colour;
    }
    let shift = |value: f32| if skin == 1 { value - 0.09 * value * value } else { 0.13 + (1.0 - value) * 0.80 };
    D2D1_COLOR_F { r: shift(colour.r), g: shift(colour.g), b: shift(colour.b), a: colour.a }
}

/// One colour of the user skin the main window's chrome draws, or None outside that skin.
pub(crate) fn custom_part(part: usize) -> Option<D2D1_COLOR_F> {
    if !SKIN_SCOPE.get() {
        return None;
    }
    crate::custom_skin::active().map(|skin| {
        let [r, g, b] = skin.colours[part];
        rgb(r, g, b)
    })
}

/// 스킨 그림 for the main window's 도구 상자, or None outside the main window's chrome.
pub(crate) fn toolbox_picture() -> Option<std::rc::Rc<crate::custom_skin::Picture>> {
    if !SKIN_SCOPE.get() {
        return None;
    }
    crate::custom_skin::toolbox_picture()
}

fn skinned(colour: D2D1_COLOR_F) -> D2D1_COLOR_F {
    if SKIN_SCOPE.get() { skin_colour(crate::phrases::skin(), colour) } else { colour }
}

/// Colours sampled from Hangul 2024 on a neutral background.
pub(crate) mod palette {
    use super::rgb;
    use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

    pub(crate) const FRAME: D2D1_COLOR_F = rgb(243, 243, 243);
    pub(crate) const RIBBON: D2D1_COLOR_F = rgb(255, 255, 255);
    pub(crate) const WORKSPACE: D2D1_COLOR_F = rgb(245, 245, 245);
    pub(crate) const TEXT: D2D1_COLOR_F = rgb(34, 34, 34);
    pub(crate) const MUTED: D2D1_COLOR_F = rgb(102, 102, 102);
    pub(crate) const DISABLED: D2D1_COLOR_F = rgb(170, 170, 170);
    pub(crate) const ACCENT: D2D1_COLOR_F = rgb(20, 147, 234);
    pub(crate) const SEPARATOR: D2D1_COLOR_F = rgb(229, 227, 226);
    pub(crate) const PRESSED: D2D1_COLOR_F = rgb(224, 223, 223);
    pub(crate) const PRESSED_EDGE: D2D1_COLOR_F = rgb(199, 198, 198);
    pub(crate) const HOT: D2D1_COLOR_F = rgb(235, 235, 235);
    pub(crate) const FIELD_EDGE: D2D1_COLOR_F = rgb(204, 204, 204);
    pub(crate) const RULER_BAND: D2D1_COLOR_F = rgb(235, 235, 235);
    pub(crate) const RULER_BODY: D2D1_COLOR_F = rgb(255, 255, 255);
    pub(crate) const RULER_EDGE: D2D1_COLOR_F = rgb(210, 210, 210);
    pub(crate) const RULER_TICK: D2D1_COLOR_F = rgb(120, 120, 120);
    pub(crate) const BAR: D2D1_COLOR_F = rgb(245, 245, 245);
    pub(crate) const BAR_EDGE: D2D1_COLOR_F = rgb(212, 212, 212);
    pub(crate) const TITLE_GLYPH: D2D1_COLOR_F = rgb(181, 181, 181);
    pub(crate) const SCROLL_TRACK: D2D1_COLOR_F = rgb(220, 220, 220);
    pub(crate) const SCROLL_THUMB: D2D1_COLOR_F = rgb(198, 198, 198);
    pub(crate) const LINK: D2D1_COLOR_F = rgb(20, 110, 220);
    // Icon colours.
    pub(crate) const INK: D2D1_COLOR_F = rgb(90, 90, 90);
    pub(crate) const BLUE: D2D1_COLOR_F = rgb(40, 130, 220);
    pub(crate) const SKY: D2D1_COLOR_F = rgb(120, 190, 240);
    pub(crate) const ORANGE: D2D1_COLOR_F = rgb(240, 160, 40);
    pub(crate) const YELLOW: D2D1_COLOR_F = rgb(250, 205, 60);
    pub(crate) const RED: D2D1_COLOR_F = rgb(225, 60, 60);
    pub(crate) const GREEN: D2D1_COLOR_F = rgb(70, 170, 80);
    pub(crate) const PAPER: D2D1_COLOR_F = rgb(255, 255, 255);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rect {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl Rect {
    pub(crate) const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    pub(crate) const fn sized(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self { left, top, right: left + width, bottom: top + height }
    }

    pub(crate) fn width(self) -> f32 {
        self.right - self.left
    }

    pub(crate) fn height(self) -> f32 {
        self.bottom - self.top
    }

    pub(crate) fn contains(self, x: f32, y: f32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub(crate) fn inset(self, dx: f32, dy: f32) -> Self {
        Self { left: self.left + dx, top: self.top + dy, right: self.right - dx, bottom: self.bottom - dy }
    }

    fn d2d(self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.left, top: self.top, right: self.right, bottom: self.bottom }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Font {
    /// 12px UI text used by ribbon labels, the format bar and the status bar.
    Label,
    /// 13px tab names in the ribbon tab row.
    Menu,
    /// 13px bold sample letters such as the 가 of the bold button.
    Glyph,
    /// 13px italic sample letter.
    GlyphItalic,
    /// 9px ruler numbers.
    Ruler,
    /// 17px large glyph such as the help mark.
    Title,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

struct Formats {
    write: IDWriteFactory,
    // Indexed by Font, then by Align.
    formats: Vec<[IDWriteTextFormat; 3]>,
}

impl Formats {
    fn new() -> Result<Self> {
        let write: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let specs: [(f32, DWRITE_FONT_WEIGHT, bool); 6] = [
            (12.0, DWRITE_FONT_WEIGHT_NORMAL, false),
            (13.0, DWRITE_FONT_WEIGHT_NORMAL, false),
            (13.0, DWRITE_FONT_WEIGHT_BOLD, false),
            (13.0, DWRITE_FONT_WEIGHT_NORMAL, true),
            (9.0, DWRITE_FONT_WEIGHT_NORMAL, false),
            (20.0, DWRITE_FONT_WEIGHT_NORMAL, false),
        ];
        let mut formats = Vec::with_capacity(specs.len());
        for (size, weight, italic) in specs {
            let make = |alignment: DWRITE_TEXT_ALIGNMENT| -> Result<IDWriteTextFormat> {
                let format = unsafe {
                    write.CreateTextFormat(
                        w!("맑은 고딕"), None::<&IDWriteFontCollection>, weight,
                        if italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL },
                        DWRITE_FONT_STRETCH_NORMAL, size, w!("ko-KR"),
                    )?
                };
                unsafe {
                    format.SetTextAlignment(alignment)?;
                    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                }
                Ok(format)
            };
            formats.push([
                make(DWRITE_TEXT_ALIGNMENT_LEADING)?,
                make(DWRITE_TEXT_ALIGNMENT_CENTER)?,
                make(DWRITE_TEXT_ALIGNMENT_TRAILING)?,
            ]);
        }
        Ok(Self { write, formats })
    }

    fn get(&self, font: Font, align: Align) -> &IDWriteTextFormat {
        let row = match font {
            Font::Label => 0,
            Font::Menu => 1,
            Font::Glyph => 2,
            Font::GlyphItalic => 3,
            Font::Ruler => 4,
            Font::Title => 5,
        };
        &self.formats[row][match align { Align::Left => 0, Align::Center => 1, Align::Right => 2 }]
    }
}

/// Owns the Direct2D objects shared by every chrome child window of one editor window.
pub(crate) struct ChromePainter {
    factory: ID2D1Factory,
    formats: Formats,
    target: Option<ID2D1DCRenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
}

impl ChromePainter {
    pub(crate) fn new() -> Result<Self> {
        let factory: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        Ok(Self { factory, formats: Formats::new()?, target: None, brush: None })
    }

    /// Draws into a window device context. `size` is the client size in pixels.
    pub(crate) fn paint<T>(
        &mut self, hdc: HDC, width: i32, height: i32, dpi: u32, draw: impl FnOnce(&mut Canvas<'_>) -> T,
    ) -> Result<T> {
        if self.target.is_none() {
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let target = unsafe { self.factory.CreateDCRenderTarget(&properties)? };
            let brush = unsafe { target.CreateSolidColorBrush(&palette::TEXT, None)? };
            self.target = Some(target);
            self.brush = Some(brush);
        }
        let target = self.target.as_ref().expect("target created");
        let brush = self.brush.as_ref().expect("brush created");
        let dpi = if dpi == 0 { 96 } else { dpi };
        let outcome = unsafe {
            target.BindDC(hdc, &RECT { left: 0, top: 0, right: width, bottom: height }).map(|()| {
                target.SetDpi(dpi as f32, dpi as f32);
                target.BeginDraw();
                let scale = dpi as f32 / 96.0;
                let mut canvas = Canvas {
                    factory: &self.factory,
                    target,
                    brush,
                    formats: &self.formats,
                    width: width as f32 / scale,
                    height: height as f32 / scale,
                };
                let value = draw(&mut canvas);
                target.EndDraw(None, None).map(|()| value)
            })
        }.and_then(|drawn| drawn);
        if outcome.is_err() {
            self.target = None;
            self.brush = None;
        }
        outcome
    }
}

impl ChromePainter {
    /// Renders an icon into a premultiplied 32-bit bitmap for a Win32 menu item. The caller owns
    /// the bitmap and deletes it with DeleteObject.
    pub(crate) fn icon_bitmap(&self, icon: icons::Icon, size_px: i32, dpi: u32) -> Option<windows::Win32::Graphics::Gdi::HBITMAP> {
        use windows::Win32::Graphics::Direct2D::Common::D2D1_ALPHA_MODE_PREMULTIPLIED;
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
            DeleteObject, HGDIOBJ, SelectObject,
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size_px,
                biHeight: -size_px,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let previous = SelectObject(dc, HGDIOBJ(bitmap.0));
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: windows::Win32::Graphics::Direct2D::D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let drawn = self.factory.CreateDCRenderTarget(&properties).and_then(|target| {
                target.BindDC(dc, &RECT { left: 0, top: 0, right: size_px, bottom: size_px })?;
                target.SetDpi(dpi.max(1) as f32, dpi.max(1) as f32);
                let brush = target.CreateSolidColorBrush(&palette::TEXT, None)?;
                target.BeginDraw();
                target.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
                let scale = dpi.max(1) as f32 / 96.0;
                let canvas = Canvas {
                    factory: &self.factory,
                    target: &target,
                    brush: &brush,
                    formats: &self.formats,
                    width: size_px as f32 / scale,
                    height: size_px as f32 / scale,
                };
                icons::draw(&canvas, icon, 0.0, 0.0, size_px as f32 / scale, true);
                target.EndDraw(None, None)
            });
            SelectObject(dc, previous);
            let _ = DeleteDC(dc);
            if drawn.is_err() {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                return None;
            }
            Some(bitmap)
        }
    }
}

/// A drawing surface in device-independent pixels.
pub(crate) struct Canvas<'a> {
    factory: &'a ID2D1Factory,
    target: &'a ID2D1DCRenderTarget,
    brush: &'a ID2D1SolidColorBrush,
    formats: &'a Formats,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl Canvas<'_> {
    fn colour(&self, colour: D2D1_COLOR_F) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&skinned(colour)) };
        self.brush
    }

    pub(crate) fn clear(&self, colour: D2D1_COLOR_F) {
        unsafe { self.target.Clear(Some(&skinned(colour))) };
    }

    pub(crate) fn fill(&self, rect: Rect, colour: D2D1_COLOR_F) {
        unsafe { self.target.FillRectangle(&rect.d2d(), self.colour(colour)) };
    }

    /// Draws premultiplied BGRA `pixels` (`width` x `height`) stretched over `rect`.
    pub(crate) fn picture(&self, rect: Rect, width: u32, height: u32, pixels: &[u8]) {
        use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
        use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES};
        if pixels.len() != width as usize * height as usize * 4 {
            return;
        }
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let size = D2D_SIZE_U { width, height };
        let Ok(bitmap) = (unsafe { self.target.CreateBitmap(size, Some(pixels.as_ptr().cast()), width * 4, &properties) }) else { return };
        unsafe { self.target.DrawBitmap(&bitmap, Some(&rect.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
    }

    /// Fills a vertical gradient by blending a few bands; chrome gradients are subtle.
    pub(crate) fn fill_vertical(&self, rect: Rect, top: D2D1_COLOR_F, bottom: D2D1_COLOR_F) {
        let steps = rect.height().max(1.0).ceil() as usize;
        for step in 0..steps {
            let t = step as f32 / steps.max(2).saturating_sub(1) as f32;
            let colour = D2D1_COLOR_F {
                r: top.r + (bottom.r - top.r) * t,
                g: top.g + (bottom.g - top.g) * t,
                b: top.b + (bottom.b - top.b) * t,
                a: 1.0,
            };
            let y = rect.top + step as f32;
            self.fill(Rect::new(rect.left, y, rect.right, (y + 1.0).min(rect.bottom)), colour);
        }
    }

    pub(crate) fn outline(&self, rect: Rect, colour: D2D1_COLOR_F, width: f32) {
        let half = width / 2.0;
        unsafe {
            self.target.DrawRectangle(&rect.inset(half, half).d2d(), self.colour(colour), width, None::<&ID2D1StrokeStyle>)
        };
    }

    pub(crate) fn round_fill(&self, rect: Rect, radius: f32, colour: D2D1_COLOR_F) {
        let rounded = D2D1_ROUNDED_RECT { rect: rect.d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.target.FillRoundedRectangle(&rounded, self.colour(colour)) };
    }

    pub(crate) fn round_outline(&self, rect: Rect, radius: f32, colour: D2D1_COLOR_F, width: f32) {
        let half = width / 2.0;
        let rounded = D2D1_ROUNDED_RECT { rect: rect.inset(half, half).d2d(), radiusX: radius, radiusY: radius };
        unsafe { self.target.DrawRoundedRectangle(&rounded, self.colour(colour), width, None::<&ID2D1StrokeStyle>) };
    }

    pub(crate) fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, colour: D2D1_COLOR_F, width: f32) {
        unsafe {
            self.target.DrawLine(
                Vector2 { X: x1, Y: y1 }, Vector2 { X: x2, Y: y2 }, self.colour(colour), width, None::<&ID2D1StrokeStyle>,
            )
        };
    }

    /// A crisp one-pixel horizontal line covering the pixel row starting at `y`.
    pub(crate) fn hline(&self, left: f32, right: f32, y: f32, colour: D2D1_COLOR_F) {
        self.fill(Rect::new(left, y, right, y + 1.0), colour);
    }

    /// A crisp one-pixel vertical line covering the pixel column starting at `x`.
    pub(crate) fn vline(&self, x: f32, top: f32, bottom: f32, colour: D2D1_COLOR_F) {
        self.fill(Rect::new(x, top, x + 1.0, bottom), colour);
    }

    pub(crate) fn ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32, colour: D2D1_COLOR_F, fill: bool, width: f32) {
        let ellipse = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: rx, radiusY: ry };
        unsafe {
            if fill {
                self.target.FillEllipse(&ellipse, self.colour(colour));
            } else {
                self.target.DrawEllipse(&ellipse, self.colour(colour), width, None::<&ID2D1StrokeStyle>);
            }
        }
    }

    /// Strokes or fills a polyline. Filled shapes are closed.
    pub(crate) fn path(&self, points: &[(f32, f32)], colour: D2D1_COLOR_F, fill: bool, closed: bool, width: f32) {
        let Some((&(x, y), rest)) = points.split_first() else { return };
        let geometry = match unsafe { self.factory.CreatePathGeometry() } {
            Ok(geometry) => geometry,
            Err(_) => return,
        };
        let Ok(sink) = (unsafe { geometry.Open() }) else { return };
        unsafe {
            sink.BeginFigure(Vector2 { X: x, Y: y }, if fill { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            for &(x, y) in rest {
                sink.AddLine(Vector2 { X: x, Y: y });
            }
            sink.EndFigure(if fill || closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            if sink.Close().is_err() {
                return;
            }
            if fill {
                self.target.FillGeometry(&geometry, self.colour(colour), None);
            } else {
                self.target.DrawGeometry(&geometry, self.colour(colour), width, None::<&ID2D1StrokeStyle>);
            }
        }
    }

    pub(crate) fn text(&self, text: &str, rect: Rect, font: Font, align: Align, colour: D2D1_COLOR_F) {
        let units: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.target.DrawText(
                &units, self.formats.get(font, align), &rect.d2d(), self.colour(colour),
                D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub(crate) fn text_width(&self, text: &str, font: Font) -> f32 {
        let units: Vec<u16> = text.encode_utf16().collect();
        let format = self.formats.get(font, Align::Left);
        let Ok(layout) = (unsafe { self.formats.write.CreateTextLayout(&units, format, 4096.0, 64.0) }) else {
            return units.len() as f32 * 12.0;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_err() {
            return units.len() as f32 * 12.0;
        }
        metrics.widthIncludingTrailingWhitespace
    }

    pub(crate) fn clip(&self, rect: Rect, draw: impl FnOnce()) {
        unsafe { self.target.PushAxisAlignedClip(&rect.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        draw();
        unsafe { self.target.PopAxisAlignedClip() };
    }

    /// A small downward chevron used after dropdown commands.
    pub(crate) fn chevron(&self, cx: f32, cy: f32, colour: D2D1_COLOR_F) {
        self.path(&[(cx - 3.5, cy - 1.5), (cx, cy + 2.0), (cx + 3.5, cy - 1.5)], colour, false, false, 1.0);
    }
}

thread_local! {
    /// 검토 탭에서 고른 변경 내용 보기: 원본, 원본 및 변경 내용, 최종본 및 변경 내용 or 최종본.
    static REVIEW_VIEW: std::cell::Cell<crate::document_menu::MenuCommand> =
        const { std::cell::Cell::new(crate::document_menu::MenuCommand::ShowFinalWithChanges) };
}

/// The 변경 내용 보기 button shown pressed.
pub(crate) fn review_view() -> crate::document_menu::MenuCommand {
    REVIEW_VIEW.get()
}

pub(crate) fn set_review_view(view: crate::document_menu::MenuCommand) {
    REVIEW_VIEW.set(view);
}
