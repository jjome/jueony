use std::collections::VecDeque;

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE, DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_HIT_TEST_METRICS, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory,
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1,
};
use windows::core::{Interface, PCWSTR, Result, w};

/// The engine's measurer for letters its width tables lack (`rhwp_wrap::set_glyph_measurer`):
/// `c`'s advance in `family` as the page draws it — the system font collection, ko-KR, natural
/// metrics — as a share of the font size. The engine then lays the letter out as wide as it is
/// drawn, so the next letters do not run into it.
pub(crate) fn measure_glyph_em(family: &str, bold: bool, italic: bool, c: char) -> Option<f64> {
    thread_local! {
        static FACTORY: Option<IDWriteFactory> = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok();
    }
    const SIZE: f32 = 100.0;
    FACTORY.with(|factory| {
        let factory = factory.as_ref()?;
        let wide_family: Vec<u16> = family.encode_utf16().chain([0]).collect();
        let weight = if bold { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let slant = if italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
        let format = unsafe {
            factory.CreateTextFormat(
                PCWSTR(wide_family.as_ptr()), None::<&IDWriteFontCollection>, weight, slant,
                DWRITE_FONT_STRETCH_NORMAL, SIZE, w!("ko-KR"),
            )
        }.ok()?;
        let mut units = [0_u16; 2];
        let text = c.encode_utf16(&mut units);
        let layout = unsafe { factory.CreateTextLayout(text, &format, 100_000.0, 1_000.0) }.ok()?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut metrics) }.ok()?;
        Some(f64::from(metrics.widthIncludingTrailingWhitespace) / f64::from(SIZE))
    })
}

/// An emoji's advance as a share of the font size: what Hangul 2024 gives it (12-22: 76 a line
/// where "가" fits 58) and what the engine lays it out with (`HANGUL_EMOJI_EM` in the engine's
/// text_measurement.rs). The emoji font is wider, so each emoji is drawn at the size that fits.
const EMOJI_EM: f32 = 0.763;

/// The engine's emoji range (`is_pictographic_emoji`): U+1F300 to U+1FAFF.
fn is_pictographic_emoji(c: char) -> bool {
    ('\u{1F300}'..='\u{1FAFF}').contains(&c)
}

/// Draws every emoji of `wide` at the size whose advance is the engine's, so the letters after it
/// stand where the engine put them and the caret and the selection meet them.
fn fit_emoji(layout: &IDWriteTextLayout, wide: &[u16], size: f32) -> Result<()> {
    let mut at = 0_u32;
    for decoded in char::decode_utf16(wide.iter().copied()) {
        let units = decoded.as_ref().map_or(1, |c| c.len_utf16() as u32);
        if decoded.is_ok_and(is_pictographic_emoji) {
            let mut metrics = [DWRITE_HIT_TEST_METRICS::default(); 2];
            let mut count = 0;
            let hit = unsafe { layout.HitTestTextRange(at, units, 0.0, 0.0, Some(&mut metrics), &mut count) };
            if hit.is_ok() && count == 1 && metrics[0].width > 0.0 {
                let fitted = size * (EMOJI_EM * size) / metrics[0].width;
                unsafe { layout.SetFontSize(fitted, DWRITE_TEXT_RANGE { startPosition: at, length: units })? };
            }
        }
        at += units;
    }
    Ok(())
}

const MAX_FORMATS: usize = 64;
const MAX_CACHED_FAMILY_BYTES: usize = 512;
const MAX_BODY_LAYOUTS: usize = 128;
const MAX_BODY_TEXT_BYTES: usize = 512;

#[derive(Clone, Copy, Eq, PartialEq)]
struct FontStyle {
    size_bits: u32,
    weight: DWRITE_FONT_WEIGHT,
    slant: DWRITE_FONT_STYLE,
}

struct CachedFormat {
    family: String,
    style: FontStyle,
    format: IDWriteTextFormat,
}

#[derive(Eq, PartialEq)]
struct BodyLayoutStyle {
    font: FontStyle,
    geometry: [u32; 3],
    underline: bool,
    spacing_bits: [u32; 2],
}

struct CachedBodyLayout {
    text: String,
    family: String,
    style: BodyLayoutStyle,
    layout: IDWriteTextLayout,
}

/// Holds immutable DirectWrite formats on the same UI thread and factory as their layouts.
pub(super) struct TextFormats {
    entries: VecDeque<CachedFormat>,
    body_layouts: VecDeque<CachedBodyLayout>,
    system_fonts: Option<IDWriteFontCollection>,
    factory: IDWriteFactory,
    #[cfg(test)]
    layouts: usize,
    #[cfg(test)]
    formats_created: usize,
}

impl TextFormats {
    pub(super) fn new(factory: IDWriteFactory) -> Self {
        Self {
            entries: VecDeque::new(),
            body_layouts: VecDeque::new(),
            system_fonts: None,
            factory,
            #[cfg(test)]
            layouts: 0,
            #[cfg(test)]
            formats_created: 0,
        }
    }

    pub(super) fn refresh_system_fonts(&mut self) {
        let mut current = None;
        if unsafe { self.factory.GetSystemFontCollection(&mut current, false) }.is_err() {
            // The normal CreateTextFormat path still has its system-collection fallback.
            current = None;
        }
        if current != self.system_fonts {
            self.entries.clear();
            self.clear_body_layouts();
            self.system_fonts = current;
        }
    }

    pub(super) fn clear_body_layouts(&mut self) {
        self.body_layouts.clear();
    }

    /// Returned body layouts are read-only after setup. Selection and paint position
    /// are computed by the caller with the current page origin.
    pub(super) fn body_layout(
        &mut self, text: &str, family: &str, size: f32,
        (weight, slant): (DWRITE_FONT_WEIGHT, DWRITE_FONT_STYLE),
        (width, height, zoom): (f32, f32, f32), (underline, spacing, blanks): (bool, f32, f32),
    ) -> Result<IDWriteTextLayout> {
        let style = BodyLayoutStyle {
            font: FontStyle { size_bits: size.to_bits(), weight, slant },
            geometry: [width.to_bits(), height.to_bits(), zoom.to_bits()],
            underline,
            spacing_bits: [spacing.to_bits(), blanks.to_bits()],
        };
        let cacheable = self.system_fonts.is_some()
            && text.len() <= MAX_BODY_TEXT_BYTES && family.len() <= MAX_CACHED_FAMILY_BYTES;
        if cacheable && let Some(index) = self.body_layouts.iter().position(|entry| {
            entry.style == style && entry.family == family && entry.text == text
        }) {
            if index != 0 {
                let entry = self.body_layouts.remove(index).expect("matched body layout");
                self.body_layouts.push_front(entry);
            }
            return Ok(self.body_layouts[0].layout.clone());
        }
        let wide: Vec<_> = text.encode_utf16().collect();
        let layout = self.layout(&wide, family, size, (weight, slant), (width, height))?;
        fit_emoji(&layout, &wide, size)?;
        if underline && !wide.is_empty() {
            unsafe { layout.SetUnderline(true, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 })? };
        }
        // 자간: Hangul adds the spacing after every character.
        if spacing != 0.0 && !wide.is_empty() {
            let spaced: IDWriteTextLayout1 = layout.cast()?;
            unsafe { spaced.SetCharacterSpacing(0.0, spacing, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 })? };
        }
        // 양쪽 정렬: the blanks of the line take what is left of it.
        if blanks != 0.0 {
            let spaced: IDWriteTextLayout1 = layout.cast()?;
            for (at, _) in wide.iter().enumerate().filter(|(_, unit)| **unit == 0x20) {
                unsafe { spaced.SetCharacterSpacing(0.0, spacing + blanks, 0.0, DWRITE_TEXT_RANGE { startPosition: at as u32, length: 1 })? };
            }
        }
        if cacheable {
            if self.body_layouts.len() == MAX_BODY_LAYOUTS {
                self.body_layouts.pop_back();
            }
            self.body_layouts.push_front(CachedBodyLayout {
                text: text.to_owned(), family: family.to_owned(), style, layout: layout.clone(),
            });
        }
        Ok(layout)
    }

    pub(super) fn layout(
        &mut self, text: &[u16], family: &str, size: f32,
        (weight, slant): (DWRITE_FONT_WEIGHT, DWRITE_FONT_STYLE), (width, height): (f32, f32),
    ) -> Result<IDWriteTextLayout> {
        let style = FontStyle { size_bits: size.to_bits(), weight, slant };
        let format = self.format(family, style)?;
        let layout = unsafe { self.factory.CreateTextLayout(text, &format, width, height)? };
        #[cfg(test)]
        { self.layouts += 1; }
        Ok(layout)
    }

    /// The plain format of labels that belong to the page (양식 개체, 조판 부호), at its zoom.
    pub(super) fn label(&self, size: f32) -> Result<IDWriteTextFormat> {
        unsafe {
            let format = self.factory.CreateTextFormat(
                w!("Segoe UI"), None::<&IDWriteFontCollection>, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, size.max(1.0), w!("ko-KR"),
            )?;
            format.SetParagraphAlignment(windows::Win32::Graphics::DirectWrite::DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(format)
        }
    }

    fn format(&mut self, family: &str, style: FontStyle) -> Result<IDWriteTextFormat> {
        let cacheable = family.len() <= MAX_CACHED_FAMILY_BYTES;
        if cacheable && let Some(index) = self.entries.iter().position(|entry| {
            entry.style == style && entry.family == family
        }) {
            if index != 0 {
                let entry = self.entries.remove(index).expect("matched entry");
                self.entries.push_front(entry);
            }
            return Ok(self.entries[0].format.clone());
        }

        let wide_family: Vec<_> = family.encode_utf16().chain([0]).collect();
        let format = unsafe {
            let format = self.factory.CreateTextFormat(
                PCWSTR(wide_family.as_ptr()), self.system_fonts.as_ref(), style.weight, style.slant,
                DWRITE_FONT_STRETCH_NORMAL, f32::from_bits(style.size_bits), w!("ko-KR"),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format
        };
        #[cfg(test)]
        { self.formats_created += 1; }
        if cacheable {
            if self.entries.len() == MAX_FORMATS {
                self.entries.pop_back();
            }
            self.entries.push_front(CachedFormat { family: family.to_owned(), style, format: format.clone() });
        }
        Ok(format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{Sheet, View};
    use crate::render::{Frame, Renderer, TextCaret};
    use jueony_editor_native::{
        BodyCaretRect, BodyUnderline, DocumentPage, FontSlant, FontWeight, PageRect, PageTextRun,
    };
    use windows::Win32::Foundation::{HINSTANCE, HWND};
    use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
    use windows::Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE,
        DWriteCreateFactory,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::BOOL;

    const NORMAL: (DWRITE_FONT_WEIGHT, DWRITE_FONT_STYLE) =
        (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL);

    fn text_formats() -> Result<TextFormats> {
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.map(TextFormats::new)
    }

    #[test]
    fn directwrite_formats_distinguish_family_weight_slant_and_exact_size() -> Result<()> {
        let mut formats = text_formats()?;
        let close_size = f32::from_bits(14.0_f32.to_bits() + 1);
        let variants = [
            ("Segoe UI", 14.0, NORMAL),
            ("Tahoma", 14.0, NORMAL),
            ("Segoe UI", close_size, NORMAL),
            ("Segoe UI", 14.0, (DWRITE_FONT_WEIGHT_BOLD, NORMAL.1)),
            ("Segoe UI", 14.0, (NORMAL.0, DWRITE_FONT_STYLE_ITALIC)),
        ];
        let ordinary: Vec<_> = "첫 줄의 바뀌기 전 문서".encode_utf16().collect();
        let changed: Vec<_> = "한🙂".encode_utf16().collect();
        let first = formats.layout(&ordinary, "Segoe UI", 14.0, NORMAL, (210.0, 120.0))?;
        unsafe { first.SetUnderline(true, DWRITE_TEXT_RANGE { startPosition: 0, length: ordinary.len() as u32 })? };
        let fresh = formats.layout(&changed, "Segoe UI", 14.0, NORMAL, (83.0, 45.0))?;
        let mut first_metrics = DWRITE_TEXT_METRICS::default();
        let mut fresh_metrics = DWRITE_TEXT_METRICS::default();
        let mut fresh_underline = BOOL::default();
        unsafe {
            first.GetMetrics(&mut first_metrics)?;
            fresh.GetMetrics(&mut fresh_metrics)?;
            fresh.GetUnderline(0, &mut fresh_underline, None)?;
            assert_eq!((fresh.GetMaxWidth(), fresh.GetMaxHeight()), (83.0, 45.0));
        }
        assert!(!fresh_underline.as_bool());
        assert!(fresh_metrics.width < first_metrics.width, "the new text has its own measures");
        assert_eq!(formats.formats_created, 1);

        for _ in 0..2 {
            for (family, size, (weight, slant)) in variants {
                let layout = formats.layout(&changed, family, size, (weight, slant), (200.0, 80.0))?;
                let mut actual_size = 0.0_f32;
                let mut actual_weight = DWRITE_FONT_WEIGHT::default();
                let mut actual_slant = DWRITE_FONT_STYLE::default();
                let mut length = 0;
                unsafe { layout.GetFontFamilyNameLength(0, &mut length, None)? };
                let mut actual_family = vec![0; length as usize + 1];
                unsafe {
                    layout.GetFontFamilyName(0, &mut actual_family, None)?;
                    layout.GetFontSize(0, &mut actual_size, None)?;
                    layout.GetFontWeight(0, &mut actual_weight, None)?;
                    layout.GetFontStyle(0, &mut actual_slant, None)?;
                    assert_eq!(layout.GetWordWrapping(), DWRITE_WORD_WRAPPING_NO_WRAP);
                }
                assert_eq!(actual_family, family.encode_utf16().chain([0]).collect::<Vec<_>>());
                assert_eq!(actual_size.to_bits(), size.to_bits());
                assert_eq!((actual_weight, actual_slant), (weight, slant));
            }
        }
        assert_eq!((formats.layouts, formats.formats_created), (12, 5));
        Ok(())
    }

    #[test]
    fn directwrite_cache_evicts_old_formats_and_keeps_long_input_on_native_path() -> Result<()> {
        let mut formats = text_formats()?;
        let family = "Segoe UI";
        let text = [b'a' as u16];
        let layout = |formats: &mut TextFormats, family: &str, size| formats.layout(&text, family, size, NORMAL, (120.0, 100.0));
        for offset in 0..MAX_FORMATS {
            layout(&mut formats, family, (offset + 1) as f32)?;
        }
        layout(&mut formats, family, 1.0)?;
        layout(&mut formats, family, (MAX_FORMATS + 1) as f32)?;
        layout(&mut formats, family, 1.0)?;
        assert_eq!(formats.formats_created, MAX_FORMATS + 1);
        layout(&mut formats, family, 2.0)?;
        assert_eq!(formats.formats_created, MAX_FORMATS + 2);
        assert_eq!(formats.entries.len(), MAX_FORMATS);

        // The NUL matches what the existing PCWSTR path used to pass to DirectWrite.
        let oversized = format!("{family}\0{}", "x".repeat(MAX_CACHED_FAMILY_BYTES));
        layout(&mut formats, &oversized, 14.0)?;
        layout(&mut formats, &oversized, 14.0)?;
        assert_eq!(formats.formats_created, MAX_FORMATS + 4);
        assert_eq!(formats.entries.len(), MAX_FORMATS);
        Ok(())
    }

    #[test]
    fn native_window_scrolling_reuses_formats_across_frames_and_refreshes_zoom_and_carets() -> Result<()> {
        let size = D2D_SIZE_U { width: 820, height: 620 };
        let window = TestWindow::create(size)?;
        let mut renderer = Renderer::new()?;
        let sheet = Sheet::A4;
        let mut view = View::fit();
        view.actual_size();
        let page = example_page(sheet);
        let caret = BodyCaretRect { page_index: 0, x: 91.0, y: 190.0, height: 15.0, turned: false };
        let frame = |view| Frame {
            view, sheet, document_page: Some(&page), notice: None, focused: true,
            caret: Some(TextCaret { position: 5, source: caret }), anchor: None, preedit: None, search: &[], cell_block: &[],
            selected_picture_pair: None,
            selected_direct_objects: None,
            selected_equation: None,
            selected_rectangle: None, selected_rectangle_pair: [None; 2], selected_rectangle_triple: [None; 3], selected_rectangle_set: &[], selected_object_bounds: &[],
            selected_text_box: None,
            text_box_caret: None,
            text_box_caret_painted: None,
            painted_object_owners: None,
        };
        for index in 0..8 {
            let dpi = if index < 4 { 96 } else { 144 };
            let (width, height) = dip_size(size, dpi);
            view.scroll(0.0, 0.25, width, height, sheet);
            let drawn = renderer.draw(window.0, size, dpi, &frame(view))?;
            assert_eq!(drawn.len(), 1);
            let logical = view.page(width, height, sheet);
            assert_eq!(drawn[0].bounds.top, logical.top + caret.y as f32);
        }
        let formats = &renderer.text_formats;
        assert!(formats.system_fonts.is_some());
        assert!(formats.layouts <= 16);
        assert_eq!(formats.formats_created, 4);
        let before_zoom = formats.layouts;
        let mut dpi = (0.0, 0.0);
        unsafe { renderer.surface.as_ref().unwrap().target.GetDpi(&mut dpi.0, &mut dpi.1) };
        assert_eq!(dpi, (144.0, 144.0));

        let (width, height) = dip_size(size, 144);
        view.change_zoom(1.0, width, height, sheet);
        let logical = view.page(width, height, sheet);
        let zoomed = renderer.draw(window.0, size, 144, &frame(view))?;
        assert_eq!(zoomed[0].bounds.top, logical.top + caret.y as f32 * logical.zoom);
        assert_eq!((renderer.text_formats.layouts, renderer.text_formats.formats_created), (before_zoom + 8, 8));

        renderer.surface = None;
        let new_target = renderer.draw(window.0, size, 144, &frame(view))?;
        assert_eq!(new_target[0].bounds, zoomed[0].bounds);
        assert_eq!((renderer.text_formats.layouts, renderer.text_formats.formats_created), (before_zoom + 16, 8));
        Ok(())
    }

    fn dip_size(size: D2D_SIZE_U, dpi: u32) -> (f32, f32) {
        let scale = dpi as f32 / 96.0;
        (size.width as f32 / scale, size.height as f32 / scale)
    }

    fn example_page(sheet: Sheet) -> DocumentPage {
        let text = [
            ("Segoe UI", FontWeight::Regular, FontSlant::Upright),
            ("Segoe UI", FontWeight::Bold, FontSlant::Upright),
            ("Segoe UI", FontWeight::Regular, FontSlant::Italic),
            ("Tahoma", FontWeight::Regular, FontSlant::Upright),
        ].into_iter().cycle().take(8).enumerate().map(|(index, (family, weight, slant))| {
            let y = 64.0 + index as f64 * 23.0;
            PageTextRun {
                text: format!("스크롤 DirectWrite {index}"),
                bounds: PageRect { x: 82.0, y, width: 300.0, height: 20.0 },
                baseline_y: y + 16.0,
                font_family: family.into(),
                font_size: 14.0,
                font_weight: weight,
                font_slant: slant,
                underline: BodyUnderline::Off,
                color: [0, 0, 0], highlight: None, letter_spacing: 0.0, width_ratio: 1.0, effects: Default::default(),
            }
        }).collect();
        DocumentPage {
            index: 0, solid_background: None, gradient_background: None, png_background: None, basic_rectangle: None, basic_rectangle_pair: None, basic_rectangle_triple: None, basic_rectangle_set: Vec::new(), rotated_text_boxes: Vec::new(), cell_text_boxes: Vec::new(), simple_shapes: Vec::new(), simple_shape_owners: Vec::new(), rules: Vec::new(), paragraph_patterns: Vec::new(), ole_objects: Vec::new(), drawings: Default::default(),
            cell_backgrounds: Vec::new(), paragraph_backgrounds: Vec::new(),
            paragraph_borders: Vec::new(),
            size: PageRect { x: 0.0, y: 0.0, width: f64::from(sheet.width), height: f64::from(sheet.height) },
            text, note_marks: Vec::new(), tables: Vec::new(), table_cells: Vec::new(), merged_cells: Vec::new(), pictures: Vec::new(), equations: Vec::new(), text_boxes: Vec::new(),
        }
    }

    struct TestWindow(HWND);

    impl TestWindow {
        fn create(size: D2D_SIZE_U) -> Result<Self> {
            unsafe {
                let instance = HINSTANCE(GetModuleHandleW(None)?.0);
                let hwnd = CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("DirectWrite scroll fixture"),
                    WS_POPUP, 0, 0, size.width as i32, size.height as i32, None, None, Some(instance), None,
                )?;
                Ok(Self(hwnd))
            }
        }
    }

    impl Drop for TestWindow {
        fn drop(&mut self) {
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }
}

#[cfg(test)]
mod glyph_measure_tests {
    use super::measure_glyph_em;

    /// The engine lays out what this measures: a Cyrillic capital is wider than the half-width
    /// guess the engine falls back to, and its bold no narrower.
    #[test]
    fn letters_outside_the_engine_tables_are_measured_as_drawn() {
        // Malgun Gothic comes with Windows.
        let zhe = measure_glyph_em("Malgun Gothic", false, false, 'Ж').expect("measured");
        assert!(zhe > 0.6 && zhe < 1.2, "{zhe}");
        let bold = measure_glyph_em("Malgun Gothic", true, false, 'Ж').expect("measured");
        assert!(bold >= zhe, "{bold} {zhe}");
    }
}
