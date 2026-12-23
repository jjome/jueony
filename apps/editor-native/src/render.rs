use jueony_editor_native::{BodyCaretRect, BodyUnderline, DocumentPage, FontSlant, FontWeight, PageRect, PageTextRun};

use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES, D2D1CreateFactory,
    D2D1_RENDER_TARGET_TYPE, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_METRICS,
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteTextFormat, IDWriteTextLayout,
};
#[cfg(test)]
use windows::Win32::Graphics::DirectWrite::{DWRITE_FONT_STYLE, DWRITE_FONT_WEIGHT};
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
use windows::core::PCWSTR;
use windows::core::{Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::page::{Page, Sheet, View};
use crate::text_store::LocatedPreedit;

mod picture;
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) use self::picture::tests::sample_page_background;
use self::picture::PictureCache;
mod amd_display;
mod equation;
pub(crate) mod object_overlay;
mod object_ink;
pub(crate) use object_ink::paint_ink;
mod page_gradient;
pub(crate) mod page_tiles;
mod run_effects;
pub(crate) mod story_backdrop;
mod vertical_text;

mod text_formats;
use self::text_formats::TextFormats;
pub(crate) use self::text_formats::measure_glyph_em;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod target_loss_test;

pub struct TextCaret {
    pub position: i32,
    pub source: BodyCaretRect,
}

#[derive(Clone, Copy)]
pub struct DrawnCaret {
    pub position: i32,
    pub bounds: D2D_RECT_F,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct SelectedTextBoxFrame {
    pub(crate) owner: jueony_editor_native::BodyObjectAddress,
    pub(crate) version: jueony_editor_native::DocumentVersion,
    pub(crate) tab: Option<crate::document_tabs::DocumentTabId>,
}

#[derive(Default)]
pub(crate) struct PaintedObjectOwners {
    pub(crate) equations: Vec<PaintedEquation>,
    pub(crate) pictures: Vec<PaintedPicture>,
    pub(crate) floating_pictures: Vec<jueony_editor_native::BodyObjectAddress>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PaintedEquation {
    pub(crate) owner: jueony_editor_native::BodyObjectAddress,
    pub(crate) payload: jueony_editor_native::view_preferences::DocumentContentFingerprint,
}

impl PaintedEquation {
    pub(crate) fn from_equation(equation: &jueony_editor_native::PageEquation) -> Option<Self> {
        let svg = equation.svg_content.as_deref()?;
        Some(Self {
            owner: equation.owner,
            payload: jueony_editor_native::view_preferences::equation_payload_fingerprint(&equation.script, svg),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PaintedPicture {
    pub(crate) owner: jueony_editor_native::BodyObjectAddress,
    pub(crate) payload: jueony_editor_native::view_preferences::DocumentContentFingerprint,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum DirectObjectPaint {
    TwoPictures { equation: PaintedEquation, pictures: [jueony_editor_native::BodyObjectAddress; 2] },
    TwoEquations { equations: [PaintedEquation; 2], picture: PaintedPicture },
    Ordered { equations: Vec<PaintedEquation>, pictures: Vec<PaintedPicture> },
}

impl DirectObjectPaint {
    pub(crate) fn matches(&self, equations: &[PaintedEquation], pictures: &[PaintedPicture]) -> bool {
        match self {
            Self::TwoPictures { equation, pictures: owners } => equations == [*equation]
                && pictures.len() == 2 && owners.iter().all(|owner| pictures.iter().any(|entry| entry.owner == *owner)),
            Self::TwoEquations { equations: [first, second], picture } =>
                (equations == [*first, *second] || equations == [*second, *first]) && pictures == [*picture],
            Self::Ordered { equations: expected_equations, pictures: expected_pictures } =>
                equations.len() == expected_equations.len() && pictures.len() == expected_pictures.len()
                    && expected_equations.iter().all(|item| equations.contains(item))
                    && expected_pictures.iter().all(|item| pictures.contains(item)),
        }
    }

    pub(crate) fn is_two_equations(&self) -> bool { matches!(self, Self::TwoEquations { .. }) }
}

pub(crate) struct DirectObjectHighlight {
    pub(crate) paint: DirectObjectPaint,
    pub(crate) bounds: Vec<jueony_editor_native::PageRect>,
}

pub struct Frame<'a> {
    pub view: View,
    pub sheet: Sheet,
    pub document_page: Option<&'a DocumentPage>,
    pub notice: Option<&'a str>,
    pub focused: bool,
    pub caret: Option<TextCaret>,
    pub anchor: Option<TextCaret>,
    pub preedit: Option<&'a LocatedPreedit>,
    pub search: &'a [jueony_editor_native::CellSearchFragment],
    pub cell_block: &'a [jueony_editor_native::PageRect],
    pub selected_picture_pair: Option<[jueony_editor_native::PageRect; 2]>,
    pub(crate) selected_direct_objects: Option<DirectObjectHighlight>,
    pub selected_equation: Option<jueony_editor_native::BodyObjectAddress>,
    pub selected_rectangle_pair: [Option<jueony_editor_native::BodyObjectAddress>; 2],
    pub selected_rectangle_triple: [Option<jueony_editor_native::BodyObjectAddress>; 3],
    /// Click order on a page that exposes four to thirty-two rectangles; the last one is active.
    pub selected_rectangle_set: &'a [jueony_editor_native::BodyObjectAddress],
    /// N015 mixed rectangle, picture and equation bounds in click order; the last one is active.
    pub selected_object_bounds: &'a [jueony_editor_native::PageRect],
    pub selected_rectangle: Option<jueony_editor_native::BodyObjectAddress>,
    pub(crate) selected_text_box: Option<SelectedTextBoxFrame>,
    pub(crate) text_box_caret: Option<(SelectedTextBoxFrame, u32)>,
    pub(crate) text_box_caret_painted: Option<&'a std::cell::Cell<bool>>,
    pub(crate) painted_object_owners: Option<&'a std::cell::RefCell<PaintedObjectOwners>>,
}

pub struct Renderer {
    factory: ID2D1Factory,
    text_formats: TextFormats,
    status_format: IDWriteTextFormat,
    surface: Option<Surface>,
    hwnd_target_type: D2D1_RENDER_TARGET_TYPE,
    /// The pages shown beside the edited one (쪽 배열 and 편집 화면 나누기).
    tiles: page_tiles::TileSet,
    /// Body margins (left, top, right, bottom) in page DIPs for Hangul's corner marks.
    body_margins: Option<[f32; 4]>,
    /// 제본: its width in page DIPs and 0 한쪽, 1 맞쪽 or 2 위로, which moves it per page.
    body_gutter: (f32, u8),
    /// Paragraph ends (x, y, height in page DIPs) shown by 보기 > 문단 부호.
    paragraph_marks: Vec<[f32; 3]>,
    /// 쉬운 책갈피: where each marked paragraph starts (x, y, height in page DIPs) and its key.
    quick_marks: Vec<([f32; 3], char)>,
    /// Empty 누름틀 prompts (x, y, height in page DIPs, text), drawn in red as Hangul does.
    field_guides: Vec<crate::memo_boxes::FieldGuide>,
    /// Memos (anchor x, y, height in page DIPs, text) drawn in the right margin.
    memos: crate::memo_boxes::AnnotationMarks,
    form_marks: Vec<([f32; 4], u8, String, bool)>,
    /// 조판 부호 markers (caret x, y, height in page DIPs, label).
    control_marks: Vec<([f32; 3], String)>,
    /// 변경 내용 추적: inserted text underlines and deletion points.
    change_marks: crate::preview::ChangeMarks,
    /// Border edges per table cell (left, right, top, bottom drawn); empty draws every edge.
    cell_edges: Vec<(jueony_editor_native::TableAddress, u16, u16, [bool; 4])>,
    /// The page behind a 바탕쪽 or 머리말/꼬리말 being edited.
    story_backdrop: story_backdrop::StoryBackdropPaint,
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    target_probe: Option<target_loss_test::TargetProbe>,
}

impl Renderer {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn sample_window_pixels(&mut self, points: Vec<(i32, i32)>) {
        self.surface = None;
        self.target_probe = Some(target_loss_test::TargetProbe::for_points(points));
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn sampled_window_pixels(&self) -> &[u32] {
        self.target_probe.as_ref().map_or(&[], target_loss_test::TargetProbe::pixels)
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn recreate_sample_target_after_draw(&mut self) {
        self.target_probe.as_mut().unwrap().inject_after_draw = Some(D2DERR_RECREATE_TARGET);
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(crate) fn search_highlight_count(&self) -> usize {
        self.surface.as_ref().map_or(0, |surface| surface.search_highlights)
    }

    pub fn new() -> Result<Self> {
        // These factories are created and used on the window thread.
        unsafe {
            let factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let status_format = write.CreateTextFormat(
                w!("Segoe UI"),
                None::<&IDWriteFontCollection>,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.0,
                w!("ko-KR"),
            )?;
            status_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Self {
                factory,
                text_formats: TextFormats::new(write),
                status_format,
                surface: None,
                tiles: page_tiles::TileSet::default(),
                body_margins: None,
                body_gutter: (0.0, 0),
                quick_marks: Vec::new(),
                paragraph_marks: Vec::new(),
                field_guides: Vec::new(),
                memos: Default::default(),
                form_marks: Vec::new(),
                control_marks: Vec::new(),
                change_marks: crate::preview::ChangeMarks::default(),
                cell_edges: Vec::new(),
                story_backdrop: story_backdrop::StoryBackdropPaint::default(),
                hwnd_target_type: if amd_display::present() {
                    D2D1_RENDER_TARGET_TYPE_SOFTWARE
                } else {
                    D2D1_RENDER_TARGET_TYPE_DEFAULT
                },
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                target_probe: None,
            })
        }
    }

    #[cfg(test)]
    pub fn draw(&mut self, hwnd: HWND, size: D2D_SIZE_U, dpi: u32, frame: &Frame<'_>) -> Result<Vec<DrawnCaret>> {
        self.draw_in_viewport(hwnd, size, dpi, frame, 0, 0, size.width)
    }

    /// Sets the pages painted beside the edited one.
    pub(crate) fn set_tiles(&mut self, tiles: page_tiles::TileSet) {
        self.tiles = tiles;
    }

    /// Sets the body margins used for the page corner marks, in page DIPs.
    pub fn set_body_margins(&mut self, margins: Option<[f32; 4]>) {
        self.body_margins = margins;
    }

    /// Sets the 제본 width (page DIPs) and kind the corner marks leave out on each page.
    pub fn set_body_gutter(&mut self, gutter: (f32, u8)) {
        self.body_gutter = gutter;
    }

    /// Sets the paragraph-end marks to draw; empty hides them.
    pub fn set_paragraph_marks(&mut self, marks: Vec<[f32; 3]>) {
        self.paragraph_marks = marks;
    }

    /// Sets the 쉬운 책갈피 marks to draw on the shown page; empty draws none.
    pub fn set_quick_marks(&mut self, marks: Vec<([f32; 3], char)>) {
        self.quick_marks = marks;
    }

    /// Sets the empty 누름틀 prompts to draw on the shown page.
    pub fn set_field_guides(&mut self, guides: Vec<crate::memo_boxes::FieldGuide>) {
        self.field_guides = guides;
    }

    /// Sets the memos (anchor, text) drawn as boxes in the right margin.
    pub fn set_cell_edges(&mut self, edges: Vec<(jueony_editor_native::TableAddress, u16, u16, [bool; 4])>) {
        self.cell_edges = edges;
    }

    /// Sets the 조판 부호 markers (caret, "[name]") drawn while that view is on.
    /// Sets the 변경 내용 추적 marks for the shown page.
    pub fn set_change_marks(&mut self, marks: crate::preview::ChangeMarks) {
        self.change_marks = marks;
    }

    pub fn set_control_marks(&mut self, marks: Vec<([f32; 3], String)>) {
        self.control_marks = marks;
    }

    /// Sets the 양식 개체 drawn on the shown page.
    pub fn set_form_marks(&mut self, marks: Vec<([f32; 4], u8, String, bool)>) {
        self.form_marks = marks;
    }

    /// Sets the page shown behind a 바탕쪽 or 머리말/꼬리말 being edited.
    pub fn set_story_backdrop(&mut self, backdrop: Option<std::sync::Arc<crate::preview::StoryBackdrop>>) {
        self.story_backdrop.set(backdrop);
    }

    pub(crate) fn set_memos(&mut self, memos: crate::memo_boxes::AnnotationMarks) {
        self.memos = memos;
    }

    pub fn draw_in_viewport(
        &mut self, hwnd: HWND, size: D2D_SIZE_U, dpi: u32, frame: &Frame<'_>, top_pixels: u32,
        content_left: i32, content_width: u32,
    ) -> Result<Vec<DrawnCaret>> {
        match self.draw_once(hwnd, size, dpi, frame, top_pixels, content_left, content_width, frame.selected_direct_objects.as_ref()) {
            Err(error) if error.code() == D2DERR_RECREATE_TARGET => {
                self.surface = None;
                let result = self.draw_once(hwnd, size, dpi, frame, top_pixels, content_left, content_width, None);
                if frame.selected_direct_objects.is_some() && let Some(receipt) = frame.painted_object_owners {
                    receipt.replace(PaintedObjectOwners::default());
                }
                result
            }
            result => result,
        }
    }

    fn draw_once(
        &mut self, hwnd: HWND, size: D2D_SIZE_U, dpi: u32, frame: &Frame<'_>, top_pixels: u32,
        content_left: i32, content_width: u32, direct_objects: Option<&DirectObjectHighlight>,
    ) -> Result<Vec<DrawnCaret>> {
        if let Some(receipt) = frame.painted_object_owners {
            receipt.replace(PaintedObjectOwners::default());
        }
        if self.surface.is_none() {
            self.text_formats.clear_body_layouts();
            self.story_backdrop.forget_bitmap();
            self.surface = Some(Surface::new(
                &self.factory, hwnd, size, dpi, self.hwnd_target_type,
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                self.target_probe.is_some(),
            )?);
        }
        let surface = self.surface.as_mut().expect("surface initialized");
        surface.resize(size, dpi)?;
        // 쪽 배열 and 편집 화면 나누기: the other pages first, the edited one last.
        let passes = self.tiles.tiles.len() + 1;
        if let Some(page) = frame.document_page {
            crate::page_arrangement::set_current_page(page.index);
        }
        if passes > 1 {
            let painted = surface.paint_tiles(&mut self.text_formats, &self.status_format, &self.tiles, passes);
            if let Some(page) = frame.document_page {
                crate::page_arrangement::set_current_page(page.index);
            }
            if let Err(error) = painted {
                let _ = unsafe { surface.target.EndDraw(None, None) };
                return Err(error);
            }
        }
        surface.pass = page_tiles::Pass { height: self.tiles.pane_height, own_sheet: None, dividers: self.tiles.dividers.clone() };
        surface.body_margins = self.body_margins;
        surface.body_gutter = self.body_gutter;
        surface.paragraph_marks.clone_from(&self.paragraph_marks);
        surface.quick_marks.clone_from(&self.quick_marks);
        surface.field_guides.clone_from(&self.field_guides);
        surface.memos.clone_from(&self.memos);
        surface.form_marks.clone_from(&self.form_marks);
        surface.control_marks.clone_from(&self.control_marks);
        surface.change_marks.clone_from(&self.change_marks);
        surface.cell_edges.clone_from(&self.cell_edges);
        let carets = match surface.paint(
            &mut self.text_formats, &self.status_format, frame, &mut self.story_backdrop, top_pixels, content_left, content_width,
            direct_objects, (passes - 1, passes),
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            self.target_probe.as_mut(),
        ) {
            Ok(carets) => carets,
            Err(error) => {
                if passes > 1 {
                    let _ = unsafe { surface.target.EndDraw(None, None) };
                }
                return Err(error);
            }
        };
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if let Some(error) = self.target_probe.as_mut().and_then(|probe| probe.inject_after_draw.take()) {
            if let Some(receipt) = frame.painted_object_owners {
                receipt.replace(PaintedObjectOwners::default());
            }
            return Err(windows::core::Error::from_hresult(error));
        }
        Ok(carets)
    }
}

struct Surface {
    pass: page_tiles::Pass,
    /// Decoded pictures of the pages painted beside the edited one.
    tile_pictures: Vec<(u32, PictureCache, PictureCache)>,
    body_margins: Option<[f32; 4]>,
    body_gutter: (f32, u8),
    paragraph_marks: Vec<[f32; 3]>,
    quick_marks: Vec<([f32; 3], char)>,
    field_guides: Vec<crate::memo_boxes::FieldGuide>,
    memos: crate::memo_boxes::AnnotationMarks,
    form_marks: Vec<([f32; 4], u8, String, bool)>,
    control_marks: Vec<([f32; 3], String)>,
    change_marks: crate::preview::ChangeMarks,
    cell_edges: Vec<(jueony_editor_native::TableAddress, u16, u16, [bool; 4])>,
    /// Makes the path geometries of 글자 겹치기 shapes.
    factory: ID2D1Factory,
    paper: ID2D1SolidColorBrush,
    outline: ID2D1SolidColorBrush,
    selection: ID2D1SolidColorBrush,
    focus: ID2D1SolidColorBrush,
    shadow: ID2D1SolidColorBrush,
    status: ID2D1SolidColorBrush,
    text: ID2D1SolidColorBrush,
    equation_ink: ID2D1SolidColorBrush,
    pictures: PictureCache,
    inks: object_ink::ObjectInks,
    page_background: PictureCache,
    target: ID2D1HwndRenderTarget,
    size: D2D_SIZE_U,
    dpi: u32,
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    search_highlights: usize,
}

impl Surface {
    fn new(
        factory: &ID2D1Factory, hwnd: HWND, size: D2D_SIZE_U, dpi: u32,
        target_type: D2D1_RENDER_TARGET_TYPE,
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))] sample_pixels: bool,
    ) -> Result<Self> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: target_type,
            dpiX: dpi as f32,
            dpiY: dpi as f32,
            ..Default::default()
        };
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        let properties = if sample_pixels { target_loss_test::sampling_properties(properties) } else { properties };
        let hwnd_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: size,
            ..Default::default()
        };
        unsafe {
            let target = factory.CreateHwndRenderTarget(&properties, &hwnd_properties)?;
            Ok(Self {
                pass: page_tiles::Pass::default(),
                tile_pictures: Vec::new(),
                body_margins: None,
                body_gutter: (0.0, 0),
                paragraph_marks: Vec::new(),
                quick_marks: Vec::new(),
                field_guides: Vec::new(),
                memos: Default::default(),
                form_marks: Vec::new(),
                control_marks: Vec::new(),
                change_marks: crate::preview::ChangeMarks::default(),
                cell_edges: Vec::new(),
                factory: factory.clone(),
                paper: target.CreateSolidColorBrush(&rgb(255, 255, 255), None)?,
                outline: target.CreateSolidColorBrush(&rgb(171, 171, 171), None)?,
                selection: target.CreateSolidColorBrush(&rgb(201, 222, 248), None)?,
                focus: target.CreateSolidColorBrush(&rgb(70, 109, 157), None)?,
                shadow: target.CreateSolidColorBrush(&rgb(245, 245, 245), None)?,
                status: target.CreateSolidColorBrush(&rgb(247, 249, 251), None)?,
                text: target.CreateSolidColorBrush(&rgb(29, 49, 69), None)?,
                equation_ink: target.CreateSolidColorBrush(&rgb(0, 0, 0), None)?,
                pictures: PictureCache::default(),
                inks: object_ink::ObjectInks::default(),
                page_background: PictureCache::default(),
                target,
                size,
                dpi,
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                search_highlights: 0,
            })
        }
    }

    fn resize(&mut self, size: D2D_SIZE_U, dpi: u32) -> Result<()> {
        unsafe {
            if self.size != size {
                self.target.Resize(&size)?;
                self.size = size;
            }
            if self.dpi != dpi {
                self.target.SetDpi(dpi as f32, dpi as f32);
                self.dpi = dpi;
            }
        }
        Ok(())
    }

    fn paint(
        &mut self,
        formats: &mut TextFormats,
        status_format: &IDWriteTextFormat,
        frame: &Frame<'_>,
        story_backdrop: &mut story_backdrop::StoryBackdropPaint,
        top_pixels: u32,
        content_left: i32, content_width: u32,
        direct_objects: Option<&DirectObjectHighlight>,
        (pane, panes): (usize, usize),
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        target_probe: Option<&mut target_loss_test::TargetProbe>,
    ) -> Result<Vec<DrawnCaret>> {
        unsafe {
            let size = self.target.GetSize();
            let reserved = top_pixels.min(self.size.height);
            let dip_per_pixel = if self.dpi == 0 {
                size.height / self.size.height.max(1) as f32
            } else {
                96.0 / self.dpi as f32
            };
            let top = (reserved as f32 * dip_per_pixel).min(size.height);
            let view_height = if let Some(height) = self.pass.height {
                height.saturating_sub(reserved) as f32 * dip_per_pixel
            } else if top_pixels == 0 {
                size.height
            } else {
                (self.size.height - reserved) as f32 * dip_per_pixel
            };
            let view_width = if content_width == self.size.width {
                size.width
            } else {
                (content_width as f32 * dip_per_pixel).min(size.width)
            };
            let mut page = frame.view.page(view_width, view_height, frame.sheet);
            if let Some(own) = self.pass.own_sheet {
                page_tiles::centre_in_cell(&mut page, own);
            }
            page.top += top;
            page.bottom += top;
            let status = D2D_RECT_F {
                left: 0.0,
                top: (size.height - crate::hangul_chrome::bottom_height()).max(0.0),
                right: view_width,
                bottom: size.height,
            };
            // 편집 화면 나누기 ends this pane above the bars under the document.
            let pane_bottom = self.pass.height.map_or(status.top, |height| {
                (height as f32 * dip_per_pixel - crate::hangul_chrome::bottom_height()).min(status.top).max(top)
            });
            let viewport = D2D_RECT_F { top, bottom: pane_bottom, ..status };
            let paper = page_rect(&page);
            let clipped_viewport = (top_pixels != 0 || content_width != self.size.width || panes > 1).then_some(viewport);
            let draw_body = clipped_viewport.is_none_or(|clip| clip.bottom > clip.top && clip.right > clip.left);
            let document_page = frame.document_page.filter(|_| draw_body);
            let selected_text_box = document_page.and_then(|document| {
                let [item] = document.text_boxes.as_slice() else { return None };
                let selection = frame.selected_text_box?;
                (frame.focused && selection.owner == item.owner && item.restorable_selection)
                    .then_some(item)
            });
            // N014: without a selected plain box, a selected rotated one-line box supplies the
            // story proof; its page runs are painted unrotated like every page run.
            let selected_proof = match selected_text_box {
                Some(item) => item.story_runs,
                None => document_page.and_then(|document| {
                    let selection = frame.selected_text_box.filter(|_| frame.focused)?;
                    let mut rotated = document.rotated_text_boxes.iter().filter(|item| item.owner == selection.owner);
                    match (rotated.next(), rotated.next()) {
                        (Some(item), None) => item.story_runs,
                        _ => None,
                    }
                }),
            };
            // An empty plain box has no runs: its proof is an empty range beside the caret the
            // page gives for it, where Hangul's caret stands.
            let selected_empty_caret = selected_text_box.and_then(|item| item.empty_caret)
                .filter(|_| selected_proof.is_some_and(|proof| proof.count == 0 && proof.utf16_len == 0));
            let selected_story = document_page.zip(selected_proof).and_then(|(document, proof)| {
                if selected_empty_caret.is_some() {
                    return (proof.first <= document.text.len()).then_some(proof);
                }
                let end = proof.first.checked_add(proof.count)?;
                let runs = document.text.get(proof.first..end)?;
                (!runs.is_empty()
                    && document.text[..end].iter().all(|run| !run.text.is_empty())
                    && runs.iter().map(|run| run.text.encode_utf16().count()).sum::<usize>() == proof.utf16_len as usize)
                    .then_some(proof)
            });
            let preedit = frame.preedit.filter(|_| draw_body);
            if preedit.is_some() || document_page.is_some_and(|page| !page.text.is_empty() || !page.note_marks.is_empty()) {
                formats.refresh_system_fonts();
            }
            let body_caret = frame.caret.as_ref().and_then(|caret| {
                let shown_page = document_page?.index;
                page_body_caret(&page, shown_page, caret)
            });
            let selected = if let (Some(active), Some(anchor), Some(document)) =
                (body_caret, frame.anchor.as_ref(), document_page)
            {
                page_body_caret(&page, document.index, anchor).and_then(|anchor| {
                    selected_line(anchor.bounds, active.bounds).map(|rect| (rect, anchor))
                })
            } else {
                None
            };
            let composition = if let (Some(preedit), Some(anchor)) = (preedit, body_caret) {
                CompositionLayout::new(formats, &paper, preedit, anchor.bounds)?
            } else {
                None
            };
            let carets = composition.as_ref().map_or_else(
                || body_caret.into_iter().chain(selected.map(|(_, anchor)| anchor)).collect::<Vec<_>>(),
                |overlay| overlay.carets.clone(),
            );
            let spans = document_page.map_or_else(
                || Ok(Vec::new()),
                |document| document.text.iter().filter(|run| !run.text.is_empty())
                    .map(|run| TextSpan::with_formats(formats, run, &page)).collect::<Result<Vec<_>>>(),
            )?;
            // 각주·미주 번호 in the text.
            let note_marks = document_page.into_iter().flat_map(|document| &document.note_marks)
                .map(|run| TextSpan::with_formats(formats, run, &page).map(|span| (span, run))).collect::<Result<Vec<_>>>()?;
            let mut canvas_caret = None;
            let shadow = D2D_RECT_F {
                left: paper.left + 3.0,
                top: paper.top + 4.0,
                right: paper.right + 3.0,
                bottom: paper.bottom + 4.0,
            };
            let pictures = self.pictures.prepare(
                &self.target,
                &page,
                viewport,
                document_page.map_or(&[], |document| document.pictures.as_slice()),
            )?;
            let background = self.page_background.prepare_background(&self.target, &page, viewport,
                document_page.and_then(|document| document.png_background.as_ref()))?;
            use jueony_editor_native::view_preferences::ViewPreferences;
            let mode = match frame.view.preference() {
                ViewPreferences::FitPage => "쪽 맞춤 ",
                ViewPreferences::FitWidth => "폭 맞춤 ",
                _ => "",
            };
            let label: Vec<_> = match frame.notice {
                Some(notice) => notice.encode_utf16().collect(),
                None => format!("A4  ·  {mode}{:.0}%", page.zoom * 100.0).encode_utf16().collect(),
            };
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            { self.search_highlights = 0; }
            let equations: Vec<_> = document_page.into_iter()
                .flat_map(|document| &document.equations)
                .filter_map(|equation| equation::prepare(formats, &page, equation).map(|ink| (equation, ink)))
                .collect();
            let painted_equations: Vec<PaintedEquation> = equations.iter().filter_map(|(equation, _)| {
                let bounds = document_rect(equation.bounds, &page);
                if draw_body && bounds.left >= viewport.left.max(paper.left)
                    && bounds.top >= viewport.top.max(paper.top) && bounds.right <= viewport.right.min(paper.right)
                    && bounds.bottom <= viewport.bottom.min(paper.bottom)
                {
                    PaintedEquation::from_equation(equation)
                } else {
                    None
                }
            }).collect();
            let mut painted_pictures = Vec::new();
            let mut painted_floating_pictures = Vec::new();
            let gradient = document_page.and_then(|document| document.gradient_background.as_ref())
                .map(|gradient| page_gradient::prepare(&self.target, &page, gradient)).transpose()?;
            if pane == 0 {
                self.target.BeginDraw();
                // 환경 설정 › 화면 글꼴을 뚜렷하게 보이기: ClearType edges instead of the system's choice.
                self.target.SetTextAntialiasMode(if crate::phrases::preference(crate::phrases::CRISP_TEXT) {
                    windows::Win32::Graphics::Direct2D::D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE
                } else {
                    windows::Win32::Graphics::Direct2D::D2D1_TEXT_ANTIALIAS_MODE_DEFAULT
                });
                // With 쪽 윤곽 off Hangul shows the page without its grey surround.
                self.target.Clear(Some(&if crate::hangul_chrome::view_flag("쪽 윤곽") {
                    // The space around the page follows 스킨 설정; the page itself stays as it is.
                    crate::custom_skin::active().map_or_else(|| crate::hangul_chrome::skin_colour(crate::phrases::skin(), rgb(245, 245, 245)), |skin| { let [r, g, b] = skin.colours[crate::custom_skin::EDIT]; rgb(r, g, b) })
                } else {
                    rgb(255, 255, 255)
                }));
            }
            let view = Matrix3x2::translation(content_left as f32 * dip_per_pixel, 0.0);
            self.target.SetTransform(&view);
            // The text of a turned text box being edited is drawn turned over the page behind it.
            let text_view = story_backdrop.turned(view, &paper, page.zoom);
            let drawings = document_page.map(|document| &document.drawings);
            // The drawing objects of one plane: 0 behind the text, 1 with it, 2 in front of it.
            let show_pictures = crate::hangul_chrome::view_flag("그림");
            let inks = &mut self.inks;
            let (ink_target, ink_factory, ink_brush, ink_frame) = (&self.target, &self.factory, &self.paper, &self.outline);
            let mut draw_plane = |plane: u8| -> Result<()> {
                for item in drawings.into_iter().flat_map(|drawings| &drawings.items).filter(|item| item.plane == plane) {
                    if item.picture && !show_pictures {
                        // Hangul keeps the layout and shows only the picture's frame.
                        ink_target.DrawRectangle(&document_rect(item.bounds, &page), ink_frame, 1.0, None::<&ID2D1StrokeStyle>);
                    } else if item.native {
                        for picture in pictures.iter().filter(|picture| picture.owner() == item.owner) {
                            picture.draw(ink_target);
                        }
                    } else {
                        inks.draw(ink_target, ink_factory, ink_brush, &page, text_view, item)?;
                    }
                }
                Ok(())
            };
            let inked = |owner: jueony_editor_native::BodyObjectAddress| drawings.is_some_and(|drawings| drawings.paints(owner));
            if draw_body {
                if let Some(clip) = &clipped_viewport {
                    self.target.PushAxisAlignedClip(clip, D2D1_ANTIALIAS_MODE_ALIASED);
                }
                if crate::hangul_chrome::view_flag("쪽 윤곽") {
                    self.target.FillRectangle(&shadow, &self.shadow);
                }
                {
                    // Fill whole device pixels so the paper edge meets the border without a blended column.
                    let snap = |value: f32| (value / dip_per_pixel).round() * dip_per_pixel;
                    let filled = D2D_RECT_F { left: snap(paper.left), top: snap(paper.top), right: snap(paper.right), bottom: snap(paper.bottom) };
                    // 문서 보기 색 can show the paper dark or in a chosen colour.
                    let [pr, pg, pb] = crate::hangul_chrome::view_paper();
                    self.paper.SetColor(&rgb(pr, pg, pb));
                    self.target.FillRectangle(&filled, &self.paper);
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                if let Some((bounds, colour)) = document_page.and_then(|document| document.solid_background) {
                    // A page background follows 문서 보기 색 too: dark modes and 사용자 색 replace
                    // a white one, and 회색조 shows it grey.
                    let [r, g, b] = match crate::hangul_chrome::view_colour() {
                        2 | 3 => crate::hangul_chrome::view_paper(),
                        6 if colour == [255, 255, 255] => crate::hangul_chrome::view_paper(),
                        1 => crate::hangul_chrome::view_ink(colour),
                        _ => colour,
                    };
                    self.paper.SetColor(&rgb(r, g, b));
                    self.target.FillRectangle(&document_rect(bounds, &page), &self.paper);
                    self.paper.SetColor(&rgb(255, 255, 255));
                }

                if let Some((bounds, brush)) = gradient {
                    self.target.FillRectangle(&bounds, &brush);
                }
                // A 쪽 테두리/배경 picture lies over its colour or gradation and under everything else.
                if let Some(background) = &background {
                    background.draw(&self.target);
                }
                // A crisp one-pixel border just outside the paper, as Hangul draws it.
                let pixel = dip_per_pixel;
                let snap = |value: f32| (value / pixel).round() * pixel;
                let edge = D2D_RECT_F {
                    left: snap(paper.left) - pixel * 0.5,
                    top: snap(paper.top) - pixel * 0.5,
                    right: snap(paper.right) + pixel * 0.5,
                    bottom: snap(paper.bottom) + pixel * 0.5,
                };
                if crate::hangul_chrome::view_flag("쪽 윤곽") {
                    self.target.DrawRectangle(&edge, &self.outline, pixel, None::<&ID2D1StrokeStyle>);
                }
                self.target.PushAxisAlignedClip(&paper, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                story_backdrop.draw(&self.target, &paper, page.zoom, view, text_view)?;
                self.target.SetTransform(&text_view);
                // 제본 belongs to the body.s outside: the left (맞쪽: right on even pages) or the top.
                let even = frame.document_page.is_some_and(|shown| shown.index % 2 == 1);
                let body_margins = self.body_margins.map(|[left, top, right, bottom]| match self.body_gutter {
                    (gutter, 1) if even => [left, top, right + gutter, bottom],
                    (gutter, 2) => [left, top + gutter, right, bottom],
                    (gutter, _) => [left + gutter, top, right, bottom],
                });
                if let Some([left, top, right, bottom]) = body_margins.filter(|_| crate::hangul_chrome::view_flag("쪽 윤곽")) {
                    // Hangul marks the body corners with short grey angles outside the body.
                    let arm = 18.4 * page.zoom;
                    let (l, t) = (paper.left + left * page.zoom, paper.top + top * page.zoom);
                    let (r, b) = (paper.right - right * page.zoom, paper.bottom - bottom * page.zoom);
                    self.paper.SetColor(&rgb(204, 204, 204));
                    for (x, y, dx, dy) in [(l, t, -1.0, -1.0), (r, t, 1.0, -1.0), (l, b, -1.0, 1.0), (r, b, 1.0, 1.0)] {
                        let x = x.round() - if dx < 0.0 { 1.0 } else { 0.0 };
                        let y = y.round() - if dy < 0.0 { 1.0 } else { 0.0 };
                        let horizontal = if dx < 0.0 { D2D_RECT_F { left: x - arm, top: y, right: x + 1.0, bottom: y + 1.0 } }
                            else { D2D_RECT_F { left: x, top: y, right: x + arm + 1.0, bottom: y + 1.0 } };
                        let vertical = if dy < 0.0 { D2D_RECT_F { left: x, top: y - arm, right: x + 1.0, bottom: y + 1.0 } }
                            else { D2D_RECT_F { left: x, top: y, right: x + 1.0, bottom: y + arm + 1.0 } };
                        self.target.FillRectangle(&horizontal, &self.paper);
                        self.target.FillRectangle(&vertical, &self.paper);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                object_overlay::draw_grid(&self.target, &self.paper, &page, body_margins, false);
                crate::review_notes::draw_changes(&self.target, &self.paper, &paper, page.zoom, &self.change_marks);
                if !self.control_marks.is_empty() {
                    // 조판 부호: the control code's name in small blue brackets just above its line.
                    self.paper.SetColor(&rgb(40, 90, 200));
                    for ([x, y, _], label) in &self.control_marks {
                        let left = paper.left + x * page.zoom;
                        let bottom = paper.top + y * page.zoom;
                        let bounds = D2D_RECT_F { left, top: bottom - 14.0, right: left + 160.0, bottom };
                        let wide: Vec<u16> = label.encode_utf16().collect();
                        self.target.DrawText(&wide, status_format, &bounds, &self.paper,
                            windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                if !self.quick_marks.is_empty() {
                    // 쉬운 책갈피: Jueony's own marker, a small green tag pointing at the start of the
                    // marked paragraph with the slot's digit in it. Several slots on one paragraph line up
                    // leftwards.
                    const HEIGHT: f32 = 14.0;
                    const BODY: f32 = 11.0;
                    const TIP: f32 = 5.0;
                    for (index, ([x, y, height], digit)) in self.quick_marks.iter().enumerate() {
                        let before = self.quick_marks[..index].iter().filter(|(at, _)| at == &[*x, *y, *height]).count() as f32;
                        let tip = paper.left + x * page.zoom - 1.0 - before * (BODY + TIP + 2.0);
                        let middle = paper.top + (y + height / 2.0) * page.zoom;
                        let (top, bottom) = ((middle - HEIGHT / 2.0).round(), (middle + HEIGHT / 2.0).round());
                        let body_right = (tip - TIP).round();
                        let body = D2D_RECT_F { left: body_right - BODY, top, right: body_right, bottom };
                        self.paper.SetColor(&rgb(28, 132, 100));
                        self.target.FillRectangle(&body, &self.paper);
                        for column in 0..TIP as i32 {
                            let inset = (column as f32 + 1.0) * HEIGHT / 2.0 / (TIP + 1.0);
                            self.target.FillRectangle(&D2D_RECT_F {
                                left: body_right + column as f32, top: top + inset,
                                right: body_right + column as f32 + 1.0, bottom: bottom - inset,
                            }, &self.paper);
                        }
                        self.paper.SetColor(&rgb(255, 255, 255));
                        let wide: Vec<u16> = digit.to_string().encode_utf16().collect();
                        let text = D2D_RECT_F { left: body.left + 2.0, top: top - 1.0, right: body.right + TIP, bottom: bottom + 1.0 };
                        self.target.DrawText(&wide, status_format, &text, &self.paper,
                            windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                crate::memo_boxes::shade(&self.target, &self.paper, &self.memos, (paper.left, paper.top), page.zoom);
                self.paper.SetColor(&rgb(255, 255, 255));
                if !self.field_guides.is_empty() {
                    // An empty 누름틀 shows its prompt in red until something is typed in it.
                    self.paper.SetColor(&rgb(220, 40, 40));
                    for guide in &self.field_guides {
                        if let Some(width) = guide.column {
                            vertical_text::guide(&self.target, &self.paper, formats, &paper, guide, width, page.zoom)?;
                            continue;
                        }
                        let text: Vec<u16> = guide.text.replace(['\r', '\n'], " ").encode_utf16().collect();
                        let left = paper.left + guide.x * page.zoom;
                        let family = if guide.family.is_empty() { "Segoe UI" } else { &guide.family };
                        let layout = formats.layout(&text, family, (guide.size * page.zoom).max(1.0),
                            (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL), ((guide.right.map_or(paper.right, |right| paper.left + right * page.zoom) - left).max(1.0), (paper.bottom - paper.top).max(1.0)))?;
                        let mut line = [DWRITE_LINE_METRICS::default()];
                        let mut count = 0;
                        layout.GetLineMetrics(Some(&mut line), &mut count)?;
                        let top = paper.top + guide.baseline * page.zoom - line[0].baseline;
                        self.target.DrawTextLayout(Vector2::new(left, top), &layout, &self.paper, windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                if !self.form_marks.is_empty() {
                    // 양식 개체, drawn as plain Windows controls as Hangul shows them, their text at the page's zoom.
                    let label_format = &formats.label(12.0 * page.zoom)?;
                    let line = |target: &windows::Win32::Graphics::Direct2D::ID2D1RenderTarget, brush: &ID2D1SolidColorBrush, from: (f32, f32), to: (f32, f32), width: f32| unsafe {
                        target.DrawLine(
                            windows_numerics::Vector2 { X: from.0, Y: from.1 },
                            windows_numerics::Vector2 { X: to.0, Y: to.1 },
                            brush, width, None::<&ID2D1StrokeStyle>,
                        );
                    };
                    for ([x, y, width, height], kind, label, checked) in &self.form_marks {
                        let bounds = D2D_RECT_F {
                            left: paper.left + x * page.zoom, top: paper.top + y * page.zoom,
                            right: paper.left + (x + width) * page.zoom, bottom: paper.top + (y + height) * page.zoom,
                        };
                        let middle = (bounds.top + bounds.bottom) / 2.0;
                        let mark = ((bounds.bottom - bounds.top) * 0.62).min(13.0 * page.zoom);
                        let mut text_left = bounds.left + 4.0 * page.zoom;
                        let mut text_right = bounds.right - 4.0 * page.zoom;
                        if matches!(kind, 5 | 6) {
                            crate::form_list_draw::draw(&self.target, &self.paper, label_format, &bounds, page.zoom, *kind, label);
                            continue;
                        }
                        match kind {
                            0 => {
                                self.paper.SetColor(&rgb(240, 240, 240));
                                self.target.FillRectangle(&bounds, &self.paper);
                                // A raised button: light top and left edges, dark bottom and right.
                                let D2D_RECT_F { left, top, right, bottom } = bounds;
                                self.paper.SetColor(&rgb(255, 255, 255));
                                line(&self.target, &self.paper, (left, top + 0.5), (right, top + 0.5), 1.0);
                                line(&self.target, &self.paper, (left + 0.5, top), (left + 0.5, bottom), 1.0);
                                self.paper.SetColor(&rgb(105, 105, 105));
                                line(&self.target, &self.paper, (left, bottom - 0.5), (right, bottom - 0.5), 1.0);
                                line(&self.target, &self.paper, (right - 0.5, top), (right - 0.5, bottom), 1.0);
                                self.paper.SetColor(&rgb(160, 160, 160));
                                line(&self.target, &self.paper, (left + 1.0, bottom - 1.5), (right - 1.0, bottom - 1.5), 1.0);
                                line(&self.target, &self.paper, (right - 1.5, top + 1.0), (right - 1.5, bottom - 1.0), 1.0);
                                // Centre the caption by its rough width.
                                let estimate = label.chars().map(|c| if c.is_ascii() { 6.5 } else { 12.0 }).sum::<f32>() * page.zoom;
                                text_left = ((bounds.left + bounds.right) / 2.0 - estimate / 2.0).max(bounds.left + 2.0);
                            }
                            1 | 3 => {
                                let left = bounds.left + 2.0;
                                let square = D2D_RECT_F { left, top: middle - mark / 2.0, right: left + mark, bottom: middle + mark / 2.0 };
                                self.paper.SetColor(&rgb(255, 255, 255));
                                if *kind == 1 {
                                    self.target.FillRectangle(&square, &self.paper);
                                    self.paper.SetColor(&rgb(90, 90, 90));
                                    self.target.DrawRectangle(&square, &self.paper, 1.0, None::<&ID2D1StrokeStyle>);
                                    if *checked {
                                        line(&self.target, &self.paper, (left + mark * 0.2, middle), (left + mark * 0.42, middle + mark * 0.25), 1.6);
                                        line(&self.target, &self.paper, (left + mark * 0.42, middle + mark * 0.25), (left + mark * 0.8, middle - mark * 0.28), 1.6);
                                    }
                                } else {
                                    let circle = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                                        point: windows_numerics::Vector2 { X: left + mark / 2.0, Y: middle }, radiusX: mark / 2.0, radiusY: mark / 2.0,
                                    };
                                    self.target.FillEllipse(&circle, &self.paper);
                                    self.paper.SetColor(&rgb(90, 90, 90));
                                    self.target.DrawEllipse(&circle, &self.paper, 1.0, None::<&ID2D1StrokeStyle>);
                                    if *checked {
                                        let dot = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE { radiusX: mark / 4.5, radiusY: mark / 4.5, ..circle };
                                        self.target.FillEllipse(&dot, &self.paper);
                                    }
                                }
                                text_left = left + mark + 4.0 * page.zoom;
                            }
                            100..=120 => {
                                // 교정 부호, in red as Hangul draws them round or beside the text.
                                self.paper.SetColor(&rgb(230, 40, 40));
                                let D2D_RECT_F { left, top, right, bottom } = bounds;
                                let label = crate::proof_marks::scaled_label(kind - 100, label, page.zoom);
                                for shape in crate::proof_marks::proof_shapes(kind - 100, [left, top, right, bottom], &label, 1.0) {
                                    match shape {
                                        crate::proof_marks::ProofShape::Line(from, to) => line(&self.target, &self.paper, (from[0], from[1]), (to[0], to[1]), 1.0),
                                        crate::proof_marks::ProofShape::Rounded([left, top, right, bottom]) => {
                                            let rounded = windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT {
                                                rect: D2D_RECT_F { left, top, right, bottom }, radiusX: 3.0, radiusY: 3.0,
                                            };
                                            self.target.DrawRoundedRectangle(&rounded, &self.paper, 1.0, None::<&ID2D1StrokeStyle>);
                                        }
                                        crate::proof_marks::ProofShape::Ring([x, y], radius) => {
                                            let ring = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                                                point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius,
                                            };
                                            self.target.DrawEllipse(&ring, &self.paper, 1.0, None::<&ID2D1StrokeStyle>);
                                        }
                                        crate::proof_marks::ProofShape::Text([left, top, right, bottom], text) => {
                                            let wide: Vec<u16> = text.encode_utf16().collect();
                                            let area = D2D_RECT_F { left, top, right, bottom };
                                            self.target.DrawText(&wide, label_format, &area, &self.paper,
                                                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE,
                                                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
                                        }
                                    }
                                }
                                self.paper.SetColor(&rgb(255, 255, 255));
                            }
                            _ => {
                                // A sunken grey box, as Hangul shows combo and edit boxes while designing.
                                self.paper.SetColor(&rgb(240, 240, 240));
                                self.target.FillRectangle(&bounds, &self.paper);
                                let D2D_RECT_F { left, top, right, bottom } = bounds;
                                self.paper.SetColor(&rgb(105, 105, 105));
                                line(&self.target, &self.paper, (left, top + 0.5), (right, top + 0.5), 1.0);
                                line(&self.target, &self.paper, (left + 0.5, top), (left + 0.5, bottom), 1.0);
                                self.paper.SetColor(&rgb(255, 255, 255));
                                line(&self.target, &self.paper, (left, bottom - 0.5), (right, bottom - 0.5), 1.0);
                                line(&self.target, &self.paper, (right - 0.5, top), (right - 0.5, bottom), 1.0);
                                if *kind == 2 {
                                    // The drop-down button at the right end, with a filled triangle.
                                    let side = (bottom - top - 2.0).max(4.0);
                                    let arrow = D2D_RECT_F { left: right - 1.0 - side, top: top + 1.0, right: right - 1.0, bottom: bottom - 1.0 };
                                    self.paper.SetColor(&rgb(240, 240, 240));
                                    self.target.FillRectangle(&arrow, &self.paper);
                                    self.paper.SetColor(&rgb(160, 160, 160));
                                    self.target.DrawRectangle(&arrow, &self.paper, 1.0, None::<&ID2D1StrokeStyle>);
                                    self.paper.SetColor(&rgb(0, 0, 0));
                                    let cx = (arrow.left + arrow.right) / 2.0;
                                    let half = side * 0.2;
                                    let mut row = 0.0;
                                    while row <= half {
                                        let y = middle - half / 2.0 + row;
                                        line(&self.target, &self.paper, (cx - half + row, y), (cx + half - row, y), 1.0);
                                        row += 1.0;
                                    }
                                    text_right = arrow.left - 2.0;
                                }
                            }
                        }
                        if !label.is_empty() && *kind < 100 {
                            // An empty combo or edit box shows its name in red.
                            let placeholder = matches!(kind, 2 | 4) && *checked;
                            self.paper.SetColor(&if placeholder { rgb(230, 30, 30) } else { rgb(0, 0, 0) });
                            let wide: Vec<u16> = label.encode_utf16().collect();
                            let area = D2D_RECT_F { left: text_left, top: middle - 8.0 * page.zoom, right: text_right.max(text_left + 1.0), bottom: middle + 9.0 * page.zoom };
                            self.target.DrawText(&wide, label_format, &area, &self.paper,
                                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL);
                        }
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                if !self.paragraph_marks.is_empty() {
                    // Hangul's paragraph mark: a small blue return arrow just after the text.
                    self.paper.SetColor(&rgb(90, 140, 220));
                    let stroke = (page.zoom * 0.9).max(1.0);
                    for &[x, y, height] in &self.paragraph_marks {
                        let left = paper.left + (x + 1.5) * page.zoom;
                        let mid = paper.top + (y + height * 0.62) * page.zoom;
                        let top = paper.top + (y + height * 0.28) * page.zoom;
                        let width = (height * 0.38) * page.zoom;
                        let right = left + width;
                        let arm = width * 0.35;
                        for (from, to) in [
                            ((right, top), (right, mid)),
                            ((right, mid), (left, mid)),
                            ((left, mid), (left + arm, mid - arm)),
                            ((left, mid), (left + arm, mid + arm)),
                        ] {
                            self.target.DrawLine(
                                windows_numerics::Vector2 { X: from.0, Y: from.1 },
                                windows_numerics::Vector2 { X: to.0, Y: to.1 },
                                &self.paper, stroke, None::<&ID2D1StrokeStyle>,
                            );
                        }
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                draw_plane(0)?;
                if let Some(document) = document_page {
                    for &(bounds, [r, g, b]) in document.cell_backgrounds.iter().chain(&document.paragraph_backgrounds) {
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.FillRectangle(&document_rect(bounds, &page), &self.paper);
                    }
                    // 문단 무늬: thin lines across the box, clipped to it.
                    for &(bounds, kind, [r, g, b]) in &document.paragraph_patterns {
                        let area = document_rect(bounds, &page);
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.PushAxisAlignedClip(&area, windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                        let step = (6.0 * page.zoom).max(3.0);
                        let (width, height) = (area.right - area.left, area.bottom - area.top);
                        let line = |x1: f32, y1: f32, x2: f32, y2: f32| self.target.DrawLine(
                            windows_numerics::Vector2 { X: area.left + x1, Y: area.top + y1 },
                            windows_numerics::Vector2 { X: area.left + x2, Y: area.top + y2 },
                            &self.paper, 1.0, None::<&ID2D1StrokeStyle>,
                        );
                        // 가로줄 and 세로줄 (both for 십자, +); 역대각선 and 대각선 (both for 격자, ×).
                        let level = matches!(kind, 1 | 5);
                        let upright = matches!(kind, 2 | 5);
                        let falling = matches!(kind, 3 | 6);
                        let rising = matches!(kind, 4 | 6);
                        let mut at = step / 2.0;
                        while at < height && level {
                            line(0.0, at, width, at);
                            at += step;
                        }
                        let mut at = step / 2.0;
                        while at < width && upright {
                            line(at, 0.0, at, height);
                            at += step;
                        }
                        let mut at = -height;
                        while at < width && (falling || rising) {
                            if falling {
                                line(at, 0.0, at + height, height);
                            }
                            if rising {
                                line(at, height, at + height, 0.0);
                            }
                            at += step;
                        }
                        self.target.PopAxisAlignedClip();
                    }
                    for &(bounds, [r, g, b], width) in &document.paragraph_borders {
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.DrawRectangle(&document_rect(bounds, &page), &self.paper,
                            width as f32 * page.zoom, None::<&ID2D1StrokeStyle>);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                draw_plane(1)?;
                for rectangle in document_page.into_iter().flat_map(|document| {
                    document.basic_rectangle.into_iter().chain(document.basic_rectangle_pair.into_iter().flatten())
                        .chain(document.basic_rectangle_triple.into_iter().flatten())
                        .chain(document.basic_rectangle_set.iter().copied())
                }) {
                    let bounds = document_rect(rectangle.bounds, &page);
                    let drawn = inked(rectangle.owner);
                    if let Some([r, g, b]) = rectangle.fill.filter(|_| !drawn) {
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.FillRectangle(&bounds, &self.paper);
                    }
                    if let Some(([r, g, b], width)) = rectangle.stroke.filter(|_| !drawn) {
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.DrawRectangle(&bounds, &self.paper, width as f32 * page.zoom, None::<&ID2D1StrokeStyle>);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                    if frame.selected_rectangle == Some(rectangle.owner)
                        || frame.selected_rectangle_pair.contains(&Some(rectangle.owner))
                        || frame.selected_rectangle_triple.contains(&Some(rectangle.owner))
                        || frame.selected_rectangle_set.contains(&rectangle.owner)
                    {
                        let triple_active = frame.selected_rectangle_triple.iter().rev().flatten().next() == Some(&rectangle.owner)
                            || frame.selected_rectangle_set.last() == Some(&rectangle.owner);
                        let width = if frame.selected_rectangle_pair[1] == Some(rectangle.owner) || triple_active { 2.0 } else { 1.0 };
                        self.target.DrawRectangle(&bounds, &self.focus, width, None::<&ID2D1StrokeStyle>);
                    }
                }
                for picture in &pictures {
                    if picture.owner().is_some_and(inked) {
                        // Painted in its place among the drawing objects.
                    } else if show_pictures {
                        picture.draw(&self.target);
                    } else {
                        // Hangul keeps the layout and shows only the picture's frame.
                        self.target.DrawRectangle(&picture.destination(), &self.outline, 1.0, None::<&ID2D1StrokeStyle>);
                    }
                    if frame.painted_object_owners.is_some() {
                        match picture.fully_visible_owner(paper, viewport) {
                            Some(picture::PaintedPictureOwner::Inline(owner)) => painted_pictures.push(owner),
                            Some(picture::PaintedPictureOwner::Floating(owner)) => painted_floating_pictures.push(owner),
                            None => {}
                        }
                    }
                }
                if let Some([first, active]) = frame.selected_picture_pair {
                    for (bounds, width) in [(first, 1.0), (active, 2.0)] {
                        self.target.DrawRectangle(&document_rect(bounds, &page), &self.focus, width, None::<&ID2D1StrokeStyle>);
                    }
                }
                if let Some(selected) = direct_objects {
                    if selected.paint.matches(&painted_equations, &painted_pictures) {
                        for (index, &bounds) in selected.bounds.iter().enumerate() {
                            let width = if index + 1 == selected.bounds.len() { 2.0 } else { 1.0 };
                            self.target.DrawRectangle(&document_rect(bounds, &page), &self.focus, width, None::<&ID2D1StrokeStyle>);
                        }
                    }
                }
                // 글자 겹치기 shapes go under their letters: outlines in the text's colour, and
                // the reversed ones filled so the white letters show on them.
                for shape in document_page.into_iter().flat_map(|document| &document.simple_shapes) {
                    let jueony_editor_native::PageSimpleShape::Mark { points, fill, stroke } = shape else { continue };
                    let at = |&(x, y): &(f64, f64)| {
                        let corner = document_rect(jueony_editor_native::PageRect { x, y, width: 0.0, height: 0.0 }, &page);
                        Vector2 { X: corner.left, Y: corner.top }
                    };
                    let Some((first, rest)) = points.split_first() else { continue };
                    let Ok(geometry) = self.factory.CreatePathGeometry() else { continue };
                    let Ok(sink) = geometry.Open() else { continue };
                    sink.BeginFigure(at(first), if fill.is_some() { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                    for point in rest {
                        sink.AddLine(at(point));
                    }
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    if sink.Close().is_err() {
                        continue;
                    }
                    if let Some(ink) = *fill {
                        let [r, g, b] = crate::hangul_chrome::view_ink(ink);
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.FillGeometry(&geometry, &self.paper, None);
                    }
                    if let Some((ink, width)) = *stroke {
                        let [r, g, b] = crate::hangul_chrome::view_ink(ink);
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.DrawGeometry(&geometry, &self.paper, (width as f32 * page.zoom).max(1.0), None::<&ID2D1StrokeStyle>);
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                // 형광펜 shades go under the selection and the text.
                for run in document_page.into_iter().flat_map(|document| &document.text) {
                    if let Some([red, green, blue]) = run.highlight.filter(|_| !matches!(crate::hangul_chrome::view_colour(), 2 | 3)).map(|shade| if crate::hangul_chrome::view_colour() == 1 { crate::hangul_chrome::view_ink(shade) } else { shade }) {
                        self.paper.SetColor(&rgb(red, green, blue));
                        self.target.FillRectangle(&document_rect(run.bounds, &page), &self.paper);
                    }
                }
                self.paper.SetColor(&rgb(255, 255, 255));
                if let Some((selected, _)) = selected {
                    self.target.FillRectangle(&selected, &self.selection);
                }
                for &bounds in frame.cell_block {
                    self.target.FillRectangle(&document_rect(bounds, &page), &self.selection);
                }
                if let Some(document) = document_page {
                    for fragment in frame.search.iter().filter(|fragment| fragment.page_index == document.index) {
                        if let Some(span) = spans.get(fragment.run) {
                            for bounds in span.highlight(fragment.utf16.clone()) {
                                self.target.FillRectangle(&bounds, &self.selection);
                                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                                { self.search_highlights += 1; }
                            }
                        }
                    }
                }
                // Each run in its own colour (links, 글자 색); black runs keep the text brush.
                // Text in a turned shape is painted turned, with its shape.
                let runs = document_page.into_iter().flat_map(|document| {
                    document.text.iter().enumerate().filter(|(_, run)| !run.text.is_empty())
                        .map(|(index, run)| (run, document.drawings.paints_run(index)))
                });
                for (span, (run, own)) in spans.iter().zip(runs).chain(note_marks.iter().map(|(span, run)| (span, (*run, false)))) {
                    if own {
                        continue;
                    }
                    run_effects::draw(&self.target, &self.factory, &self.text, &self.paper, span, run, &page);
                }
                self.paper.SetColor(&rgb(255, 255, 255));
                if crate::hangul_chrome::view_flag("한자 발음 표시") {
                    // 한자 발음 표시: each Hanja's Korean reading in small blue type just above it.
                    let texts = document_page.into_iter().flat_map(|document| document.text.iter().filter(|run| !run.text.is_empty()));
                    // 한자 발음 표시 설정 gives the place, size and colour.
                    let look = crate::hanja_reading::look();
                    let [red, green, blue] = crate::hanja_reading::COLOURS[usize::from(look.colour)].1;
                    self.paper.SetColor(&rgb(red, green, blue));
                    let reading_size = f32::from(look.size) * 96.0 / 72.0 * page.zoom;
                    for (span, run) in spans.iter().zip(texts) {
                        let mut utf16 = 0_u32;
                        for ch in run.text.chars() {
                            if let Some(reading) = crate::hanja::reading(ch) {
                                let (mut x, mut y) = (0.0_f32, 0.0_f32);
                                let mut hit = windows::Win32::Graphics::DirectWrite::DWRITE_HIT_TEST_METRICS::default();
                                if span.layout.HitTestTextPosition(utf16, false.into(), &mut x, &mut y, &mut hit).is_ok() {
                                    // A Hangul syllable is as wide as its size: centred over the Hanja.
                                    let left = span.origin.X + x + (hit.width - reading_size) / 2.0;
                                    let line = reading_size * 1.35;
                                    let top = span.origin.Y + y + if look.below { hit.height - reading_size * 0.15 } else { reading_size * 0.15 - line };
                                    let wide: Vec<u16> = reading.to_string().encode_utf16().collect();
                                    if let Ok(layout) = formats.layout(&wide, "맑은 고딕", reading_size.max(1.0),
                                        (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL), (reading_size * 2.0, line * 2.0))
                                    {
                                        self.target.DrawTextLayout(Vector2::new(left, top), &layout, &self.paper, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                                    }
                                }
                            }
                            utf16 += ch.len_utf16() as u32;
                        }
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                // 단 구분선 and paragraph border sides, in their line kind.
                for rule in document_page.into_iter().flat_map(|document| &document.rules) {
                    let start = document_rect(jueony_editor_native::PageRect { x: rule.from.0, y: rule.from.1, width: 0.0, height: 0.0 }, &page);
                    let end = document_rect(jueony_editor_native::PageRect { x: rule.to.0, y: rule.to.1, width: 0.0, height: 0.0 }, &page);
                    let [r, g, b] = rule.color;
                    self.paper.SetColor(&rgb(r, g, b));
                    let weight = (rule.width as f32).max(1.0);
                    // Lengths of the drawn and skipped pieces, in line widths.
                    let pattern: &[f32] = match rule.dash {
                        1 => &[6.0, 3.0],
                        2 => &[1.0, 2.0],
                        3 => &[6.0, 2.0, 1.0, 2.0],
                        4 => &[6.0, 2.0, 1.0, 2.0, 1.0, 2.0],
                        _ => &[],
                    };
                    // Rules run across or down the page; pieces are measured along them.
                    let (dx, dy) = (end.left - start.left, end.top - start.top);
                    let total = (dx * dx + dy * dy).sqrt();
                    let line = |from: f32, to: f32| self.target.DrawLine(
                        windows_numerics::Vector2 { X: start.left + dx * from / total, Y: start.top + dy * from / total },
                        windows_numerics::Vector2 { X: start.left + dx * to / total, Y: start.top + dy * to / total },
                        &self.paper, weight, None::<&ID2D1StrokeStyle>,
                    );
                    if total <= 0.0 {
                        continue;
                    }
                    if pattern.is_empty() {
                        line(0.0, total);
                    } else {
                        let (mut at, mut piece) = (0.0_f32, 0);
                        while at < total {
                            let length = pattern[piece % pattern.len()] * weight * 1.5;
                            if piece % 2 == 0 {
                                line(at, (at + length).min(total));
                            }
                            at += length;
                            piece += 1;
                        }
                    }
                }
                // Ellipses and straight lines in their own paint.
                for (index, shape) in document_page.into_iter().flat_map(|document| document.simple_shapes.iter().enumerate()) {
                    // `simple_shape_owners` goes with the shapes that are objects, in order.
                    if document_page.and_then(|document| document.simple_shape_owners.get(index).copied().flatten()).is_some_and(inked) {
                        continue;
                    }
                    match shape {
                        &jueony_editor_native::PageSimpleShape::Ellipse { bounds, fill, stroke } => {
                            let rect = document_rect(bounds, &page);
                            let ellipse = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                                point: windows_numerics::Vector2 { X: (rect.left + rect.right) / 2.0, Y: (rect.top + rect.bottom) / 2.0 },
                                radiusX: (rect.right - rect.left) / 2.0,
                                radiusY: (rect.bottom - rect.top) / 2.0,
                            };
                            if let Some([r, g, b]) = fill {
                                self.paper.SetColor(&rgb(r, g, b));
                                self.target.FillEllipse(&ellipse, &self.paper);
                            }
                            if let Some(([r, g, b], width)) = stroke {
                                self.paper.SetColor(&rgb(r, g, b));
                                self.target.DrawEllipse(&ellipse, &self.paper, (width as f32).max(1.0), None::<&ID2D1StrokeStyle>);
                            }
                        }
                        &jueony_editor_native::PageSimpleShape::Line { from, to, color: [r, g, b], width } => {
                            let start = document_rect(jueony_editor_native::PageRect { x: from.0, y: from.1, width: 0.0, height: 0.0 }, &page);
                            let end = document_rect(jueony_editor_native::PageRect { x: to.0, y: to.1, width: 0.0, height: 0.0 }, &page);
                            self.paper.SetColor(&rgb(r, g, b));
                            self.target.DrawLine(
                                windows_numerics::Vector2 { X: start.left, Y: start.top },
                                windows_numerics::Vector2 { X: end.left, Y: end.top },
                                &self.paper, (width as f32).max(1.0), None::<&ID2D1StrokeStyle>,
                            );
                        }
                        jueony_editor_native::PageSimpleShape::Path { points, closed, fill, stroke } => {
                            if let Some(fill) = *fill {
                                let _ = object_overlay::fill_figure(&self.factory, &self.target, &self.paper, &page, points, fill);
                            }
                            // Stroked as joined segments; a closed figure also joins its ends.
                            if let Some(([r, g, b], width)) = *stroke {
                                self.paper.SetColor(&rgb(r, g, b));
                                let at = |(x, y): (f64, f64)| {
                                    let corner = document_rect(jueony_editor_native::PageRect { x, y, width: 0.0, height: 0.0 }, &page);
                                    windows_numerics::Vector2 { X: corner.left, Y: corner.top }
                                };
                                let ends = if *closed { points.first().copied() } else { None };
                                for pair in points.windows(2).map(|pair| (pair[0], pair[1])).chain(points.last().copied().zip(ends)) {
                                    self.target.DrawLine(at(pair.0), at(pair.1), &self.paper, (width as f32).max(1.0), None::<&ID2D1StrokeStyle>);
                                }
                            }
                        }
                        // Drawn under the text, above.
                        jueony_editor_native::PageSimpleShape::Mark { .. } => {}
                    }
                    self.paper.SetColor(&rgb(255, 255, 255));
                }
                // Text box frames, in each box's own line colour and width.
                for item in document_page.into_iter().flat_map(|document| &document.text_boxes) {
                    if let Some(([r, g, b], width)) = item.stroke.filter(|_| !inked(item.owner)) {
                        self.paper.SetColor(&rgb(r, g, b));
                        self.target.DrawRectangle(
                            &document_rect(item.bounds, &page), &self.paper, (width as f32).max(1.0), None::<&ID2D1StrokeStyle>,
                        );
                        self.paper.SetColor(&rgb(255, 255, 255));
                    }
                }
                if let Some(item) = selected_text_box {
                    self.target.DrawRectangle(
                        &document_rect(item.bounds, &page), &self.focus, 1.0, None::<&ID2D1StrokeStyle>,
                    );
                }
                if let Some(document) = document_page {
                    // Each cell's edges, as Hangul shows a table's grid while editing.
                    // With border data, only edges that have a line are drawn; the rest appear as
                    // dotted red 투명 선 when that view is on, as in Hangul.
                    let show_hidden = crate::hangul_chrome::view_flag("투명 선");
                    for cell in document.table_cells.iter().chain(&document.merged_cells) {
                        let rect = document_rect(cell.bounds, &page);
                        let known = self.cell_edges.iter()
                            .find(|(table, row, column, _)| *table == cell.table && *row == cell.row && *column == cell.column)
                            .map(|(_, _, _, edges)| *edges);
                        let Some(edges) = known else {
                            self.target.DrawRectangle(&rect, &self.text, 1.0, None::<&ID2D1StrokeStyle>);
                            continue;
                        };
                        let sides = [
                            ((rect.left, rect.top), (rect.left, rect.bottom)),
                            ((rect.right, rect.top), (rect.right, rect.bottom)),
                            ((rect.left, rect.top), (rect.right, rect.top)),
                            ((rect.left, rect.bottom), (rect.right, rect.bottom)),
                        ];
                        let ruled = table_line_color(cell.table);
                        if let Some([r, g, b]) = ruled {
                            self.paper.SetColor(&rgb(r, g, b));
                        }
                        let styled = table_cell_line(cell.table, cell.row, cell.column);
                        for (side, (drawn, (from, to))) in edges.into_iter().zip(sides).enumerate() {
                            if let (true, Some((kind, hundredths, [r, g, b]))) = (drawn, styled.map(|lines| lines[side])) {
                                // The line as the cell stores it: its kind, its width and its colour.
                                let width = (f32::from(hundredths) / 100.0 * 96.0 / 25.4 * page.zoom).max(1.0);
                                let length = (to.0 - from.0).abs().max((to.1 - from.1).abs());
                                let upright = (to.0 - from.0).abs() < (to.1 - from.1).abs();
                                self.paper.SetColor(&rgb(r, g, b));
                                for (offset, thickness) in line_rails(kind, width) {
                                    for (start, end) in line_strokes(kind, width, length) {
                                        let (a, b) = if upright {
                                            ((from.0 + offset, from.1 + start), (from.0 + offset, from.1 + end))
                                        } else {
                                            ((from.0 + start, from.1 + offset), (from.0 + end, from.1 + offset))
                                        };
                                        self.target.DrawLine(
                                            windows_numerics::Vector2 { X: a.0, Y: a.1 }, windows_numerics::Vector2 { X: b.0, Y: b.1 },
                                            &self.paper, thickness, None::<&ID2D1StrokeStyle>,
                                        );
                                    }
                                }
                                let [r, g, b] = ruled.unwrap_or([255, 255, 255]);
                                self.paper.SetColor(&rgb(r, g, b));
                            } else if drawn {
                                self.target.DrawLine(
                                    windows_numerics::Vector2 { X: from.0, Y: from.1 },
                                    windows_numerics::Vector2 { X: to.0, Y: to.1 },
                                    if ruled.is_some() { &self.paper } else { &self.text }, 1.0, None::<&ID2D1StrokeStyle>,
                                );
                            } else if show_hidden {
                                // Dots every 3 pixels along the edge.
                                self.paper.SetColor(&rgb(230, 60, 60));
                                let length = (to.0 - from.0).abs().max((to.1 - from.1).abs());
                                let steps = (length / 3.0) as i32;
                                for step in 0..=steps {
                                    let t = if steps == 0 { 0.0 } else { step as f32 / steps as f32 };
                                    let x = from.0 + (to.0 - from.0) * t;
                                    let y = from.1 + (to.1 - from.1) * t;
                                    self.target.FillRectangle(&D2D_RECT_F { left: x - 0.5, top: y - 0.5, right: x + 0.5, bottom: y + 0.5 }, &self.paper);
                                }
                                let [r, g, b] = ruled.unwrap_or([255, 255, 255]);
                                self.paper.SetColor(&rgb(r, g, b));
                            }
                        }
                        self.paper.SetColor(&rgb(255, 255, 255));
                    }
                    for bounds in document.tables.iter().filter(|_| self.cell_edges.is_empty()) {
                        self.target.DrawRectangle(
                            &document_rect(*bounds, &page),
                            &self.text,
                            1.0,
                            None::<&ID2D1StrokeStyle>,
                        );
                    }
                    for equation in &document.equations {
                        let bounds = document_rect(equation.bounds, &page);
                        let selected = frame.selected_equation == Some(equation.owner);
                        if inked(equation.owner) {
                            // Painted as Hangul shows it: no box until it is chosen.
                            if selected {
                                self.target.DrawRectangle(&bounds, &self.focus, 1.0, None::<&ID2D1StrokeStyle>);
                            }
                            continue;
                        }
                        if selected {
                            self.target.FillRectangle(&bounds, &self.selection);
                        }
                        self.target.DrawRectangle(
                            &bounds, if selected { &self.focus } else { &self.outline },
                            1.0, None::<&ID2D1StrokeStyle>,
                        );
                    }
                    for (equation, ink) in &equations {
                        if !inked(equation.owner) {
                            ink.draw(&self.target, &self.equation_ink);
                        }
                    }
                }
                draw_plane(2)?;
                for (index, &bounds) in frame.selected_object_bounds.iter().enumerate() {
                    let width = if index + 1 == frame.selected_object_bounds.len() { 2.0 } else { 1.0 };
                    let outline = document_rect(bounds, &page);
                    self.target.DrawRectangle(&outline, &self.focus, width, None::<&ID2D1StrokeStyle>);
                    // Hangul marks each chosen object with eight small handles on its outline.
                    self.paper.SetColor(&rgb(255, 255, 255));
                    for handle in object_handles(outline) {
                        self.target.FillRectangle(&handle, &self.paper);
                        self.target.DrawRectangle(&handle, &self.focus, 1.0, None::<&ID2D1StrokeStyle>);
                    }
                }
                if let Some(composition) = &composition {
                    self.target.DrawTextLayout(
                        composition.origin, &composition.layout, &self.text,
                        D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                    );
                    self.target.FillRectangle(&composition.underline, &self.focus);
                }
                let active = preedit.map(|preedit| preedit.caret)
                    .or_else(|| body_caret.map(|caret| caret.position));
                let text_box_caret = frame.text_box_caret
                    .filter(|(request, _)| Some(*request) == frame.selected_text_box)
                    .zip(selected_story)
                    .and_then(|((_, acp), story)| {
                        if let Some(caret) = selected_empty_caret {
                            let bounds = document_rect(caret, &page);
                            if caret.height == 0.0 {
                                return (acp == 0).then(|| vertical_text::caret_bounds(&paper, bounds.left, bounds.top, bounds.right - bounds.left)).flatten();
                            }
                            return (acp == 0).then(|| caret_bounds(&paper, bounds.left, bounds.top, bounds.bottom - bounds.top)).flatten();
                        }
                        let (run, position, trailing) = rectangle_story_caret_run(document_page?, story, acp)?;
                        let span = spans.get(run)?;
                        if let Some(place) = span.vertical {
                            return vertical_text::caret_at(&paper, place, trailing);
                        }
                        composition_hit(&span.layout, &paper, span.origin, position, trailing).ok().flatten()
                    })
                    .filter(|caret| {
                        caret.left >= paper.left.max(viewport.left) && caret.right <= paper.right.min(viewport.right)
                            && caret.top >= paper.top.max(viewport.top) && caret.bottom <= paper.bottom.min(viewport.bottom)
                    });
                if let Some(bounds) = text_box_caret {
                    self.target.FillRectangle(&bounds, &self.focus);
                    canvas_caret = Some(bounds);
                } else if frame.focused && frame.text_box_caret.is_none() {
                    if let Some(caret) = carets.iter().find(|caret| Some(caret.position) == active) {
                        // On a dark 문서 보기 색 the caret takes the light ink so it stays visible.
                        if matches!(crate::hangul_chrome::view_colour(), 2 | 3) {
                            let [red, green, blue] = crate::hangul_chrome::view_ink([0, 0, 0]);
                            self.paper.SetColor(&rgb(red, green, blue));
                            self.target.FillRectangle(&caret.bounds, &self.paper);
                            self.paper.SetColor(&rgb(255, 255, 255));
                        } else {
                            self.target.FillRectangle(&caret.bounds, &self.text);
                        }
                    }
                }
                object_overlay::draw_grid(&self.target, &self.paper, &page, body_margins, true);
                // Only the edited page: the overlay's places are its own.
                if self.pass.own_sheet.is_none() {
                    object_overlay::draw(&self.target, &self.paper, &page);
                }
                self.target.SetTransform(&view);
                self.target.PopAxisAlignedClip();
                let (memo_left, note_left) = crate::memo_boxes::columns(
                    (paper.left, paper.right), page.zoom, viewport.right, self.memos.column_width(page.zoom),
                    crate::review_notes::column_width(&self.change_marks, page.zoom),
                );
                crate::review_notes::draw_notes(&self.target, &self.paper, status_format, &paper, page.zoom, &self.change_marks, note_left);
                crate::memo_boxes::draw(
                    &self.target, &self.paper, &self.memos, &paper, page.zoom, memo_left, content_left as f32 * dip_per_pixel,
                );
                if clipped_viewport.is_some() {
                    self.target.PopAxisAlignedClip();
                }
            }
            if pane + 1 < panes {
                return Ok(carets);
            }
            if !self.pass.dividers.is_empty() {
                // The grey bars between panes, as Hangul draws them.
                self.status.SetColor(&rgb(200, 200, 200));
                for [left, top, right, bottom] in &self.pass.dividers {
                    let dip = |pixels: i32| pixels as f32 * dip_per_pixel;
                    self.target.FillRectangle(&D2D_RECT_F {
                        left: dip(left - content_left), top: dip(*top), right: dip(right - content_left), bottom: dip(*bottom),
                    }, &self.status);
                }
                self.status.SetColor(&rgb(247, 249, 251));
            }
            self.target.FillRectangle(&status, &self.status);
            self.target.DrawText(
                &label,
                status_format,
                &D2D_RECT_F { left: 14.0, ..status },
                &self.text,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            let sampled = target_probe.map(|probe| probe.sample(&self.target));
            self.target.SetTransform(&Matrix3x2::identity());
            self.target.EndDraw(None, None)?;
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            sampled.transpose()?;
            if let Some(receipt) = frame.painted_object_owners {
                receipt.replace(PaintedObjectOwners {
                    equations: painted_equations,
                    pictures: painted_pictures,
                    floating_pictures: painted_floating_pictures,
                });
            }
            if let Some(receipt) = frame.text_box_caret_painted {
                receipt.set(canvas_caret.is_some());
            }
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            rectangle_story_probe::record_selected_box(selected_text_box.map(|item| item.owner));
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            rectangle_story_probe::record_canvas_caret(canvas_caret);
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            rectangle_story_probe::after_draw(
                &spans, &paper, &viewport, dip_per_pixel, content_left,
                frame.selected_text_box.zip(selected_story),
            );
            Ok(carets)
        }
    }
}

fn page_body_caret(page: &Page, shown_page: u32, caret: &TextCaret) -> Option<DrawnCaret> {
    let source = caret.source;
    if source.page_index != shown_page || ![source.x, source.y, source.height].iter().all(|value| value.is_finite()) {
        return None;
    }
    if source.turned {
        return vertical_text::body_caret(page, &source).map(|bounds| DrawnCaret { position: caret.position, bounds });
    }
    let x = page.left + source.x as f32 * page.zoom;
    let y = page.top + source.y as f32 * page.zoom;
    let height = source.height as f32 * page.zoom;
    caret_bounds(&page_rect(page), x, y, height)
        .map(|bounds| DrawnCaret { position: caret.position, bounds })
}

fn caret_bounds(paper: &D2D_RECT_F, x: f32, y: f32, height: f32) -> Option<D2D_RECT_F> {
    let bottom = y + height;
    if !x.is_finite() || !y.is_finite() || !bottom.is_finite()
        || height <= 0.0 || x < paper.left || x >= paper.right || y < paper.top || bottom > paper.bottom {
        return None;
    }
    Some(D2D_RECT_F { left: x, top: y, right: (x + 1.0).min(paper.right), bottom })
}

fn selected_line(anchor: D2D_RECT_F, active: D2D_RECT_F) -> Option<D2D_RECT_F> {
    if vertical_text::is_level(&anchor) && vertical_text::is_level(&active) {
        return vertical_text::selected_column(anchor, active);
    }
    if (active.top - anchor.top).abs() > 0.1 || active.left == anchor.left {
        return None;
    }
    Some(D2D_RECT_F {
        left: active.left.min(anchor.left),
        top: active.top.min(anchor.top),
        right: active.left.max(anchor.left),
        bottom: active.bottom.max(anchor.bottom),
    })
}

struct CompositionLayout {
    layout: IDWriteTextLayout,
    origin: Vector2,
    underline: D2D_RECT_F,
    carets: Vec<DrawnCaret>,
}

impl CompositionLayout {
    fn new(formats: &mut TextFormats, paper: &D2D_RECT_F, preedit: &LocatedPreedit, anchor: D2D_RECT_F) -> Result<Option<Self>> {
        if vertical_text::is_level(&anchor) {
            return vertical_text::composition(formats, paper, preedit, anchor);
        }
        let text: Vec<_> = preedit.text.encode_utf16().collect();
        let origin = Vector2::new(anchor.left, anchor.top);
        let width = paper.right - origin.X;
        let height = paper.bottom - origin.Y;
        let font_size = ((anchor.bottom - anchor.top) * 0.8).max(1.0);
        let layout = formats.layout(
            &text,
            "Segoe UI",
            font_size,
            (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL),
            (width, height),
        )?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut metrics)? };
        if metrics.widthIncludingTrailingWhitespace > width || metrics.height > height {
            return Ok(None);
        }
        let mut carets = Vec::new();
        let mut offset = 0;
        let mut last = 0;
        for character in preedit.text.chars() {
            if let Some(bounds) = composition_hit(&layout, paper, origin, offset, false)? {
                carets.push(DrawnCaret { position: preedit.acp_start + offset as i32, bounds });
            }
            last = offset;
            offset += character.len_utf16() as u32;
        }
        if let Some(bounds) = composition_hit(&layout, paper, origin, last, true)? {
            carets.push(DrawnCaret { position: preedit.acp_start + offset as i32, bounds });
        }
        let y = (origin.Y + metrics.height).min(paper.bottom);
        let underline = D2D_RECT_F {
            left: origin.X, top: (y - 1.0).max(origin.Y),
            right: origin.X + metrics.widthIncludingTrailingWhitespace, bottom: y,
        };
        Ok(Some(Self { layout, origin, underline, carets }))
    }
}

fn composition_hit(
    layout: &IDWriteTextLayout, paper: &D2D_RECT_F, origin: Vector2, position: u32, trailing: bool,
) -> Result<Option<D2D_RECT_F>> {
    let (mut x, mut y) = (0.0, 0.0);
    let mut hit = DWRITE_HIT_TEST_METRICS::default();
    unsafe { layout.HitTestTextPosition(position, trailing, &mut x, &mut y, &mut hit)? };
    Ok(caret_bounds(paper, origin.X + x, origin.Y + y, hit.height))
}

pub(crate) fn rectangle_story_caret_run(
    page: &jueony_editor_native::DocumentPage, story: jueony_editor_native::TextBoxStoryRuns, acp: u32,
) -> Option<(usize, u32, bool)> {
    if acp == 0 { return Some((story.first, 0, false)); }
    let end = story.first.checked_add(story.count)?;
    let runs = page.text.get(story.first..end)?;
    let baseline = runs.first()?.baseline_y;
    if acp > story.utf16_len || runs.iter().any(|run| (run.baseline_y - baseline).abs() > 0.25) {
        return None;
    }
    if acp == story.utf16_len {
        let text = &runs.last()?.text;
        let leading = text.encode_utf16().count().checked_sub(text.chars().next_back()?.len_utf16())?;
        return Some((end.checked_sub(1)?, leading.try_into().ok()?, true));
    }
    let mut local = acp;
    for (index, run) in runs.iter().enumerate() {
        let units = u32::try_from(run.text.encode_utf16().count()).ok()?;
        if local < units { return Some((story.first + index, local, false)); }
        local -= units;
    }
    None
}

struct TextSpan {
    layout: IDWriteTextLayout,
    origin: Vector2,
    /// 장평: the run is drawn narrowed (or widened) by this factor from its origin.
    width_ratio: f32,
    /// 강조점 over the run.
    marks: Vec<(IDWriteTextLayout, Vector2)>,
    /// The place of a character of vertical text.
    vertical: Option<vertical_text::Place>,
}

/// Isolated observation of the same TextSpan instances passed to DrawTextLayout.
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) mod rectangle_story_probe {
    use super::*;
    use std::{cell::RefCell, ops::Range};
    use windows::core::BOOL;

    type Request = (SelectedTextBoxFrame, u64, usize, Range<u32>);
    thread_local! {
        static REQUEST: RefCell<Option<Request>> = const { RefCell::new(None) };
        static RECEIPT: RefCell<Option<[Hit; 2]>> = const { RefCell::new(None) };
        static SELECTED_BOX: std::cell::Cell<Option<jueony_editor_native::BodyObjectAddress>> = const { std::cell::Cell::new(None) };
        static FRAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        static CANVAS_CARET: std::cell::Cell<Option<D2D_RECT_F>> = const { std::cell::Cell::new(None) };
    }

    pub(crate) struct Hit {
        pub(crate) client_pixel: (i32, i32),
        pub(crate) utf16: u32,
        pub(crate) caret: D2D_RECT_F,
    }

    pub(crate) fn frame() -> u64 { FRAME.get() }

    pub(crate) fn record_canvas_caret(bounds: Option<D2D_RECT_F>) { CANVAS_CARET.set(bounds); }

    pub(crate) fn canvas_caret_drawn() -> bool { CANVAS_CARET.get().is_some() }

    pub(crate) fn canvas_caret_bounds() -> Option<D2D_RECT_F> { CANVAS_CARET.get() }

    pub(crate) fn request(scope: SelectedTextBoxFrame, frame: u64, run: usize, cluster: Range<u32>) {
        REQUEST.replace(Some((scope, frame, run, cluster)));
        RECEIPT.replace(None);
    }

    pub(crate) fn take() -> Option<[Hit; 2]> { RECEIPT.take() }

    pub(crate) fn take_selected_box() -> Option<jueony_editor_native::BodyObjectAddress> {
        SELECTED_BOX.take()
    }

    pub(super) fn record_selected_box(owner: Option<jueony_editor_native::BodyObjectAddress>) {
        SELECTED_BOX.set(owner);
    }

    pub(super) fn after_draw(
        spans: &[TextSpan], paper: &D2D_RECT_F, viewport: &D2D_RECT_F, dip_per_pixel: f32, content_left: i32,
        selected: Option<(SelectedTextBoxFrame, jueony_editor_native::TextBoxStoryRuns)>,
    ) {
        let frame = FRAME.get() + 1;
        FRAME.set(frame);
        let Some((scope, expected_frame, index, cluster)) = REQUEST.take() else { return };
        let Some((selected, proof)) = selected else { return };
        if frame != expected_frame || selected != scope || index < proof.first
            || index - proof.first >= proof.count
        {
            return;
        }
        let Some(span) = spans.get(index) else { return };
        let highlights = span.highlight(cluster.clone());
        let [area] = highlights.as_slice() else { return };
        if area.left < paper.left.max(viewport.left) || area.right > paper.right.min(viewport.right)
            || area.top < paper.top.max(viewport.top) || area.bottom > paper.bottom.min(viewport.bottom)
        {
            return;
        }
        let hit = |fraction: f32| -> Option<Hit> {
            let x = area.left + (area.right - area.left) * fraction;
            let y = (area.top + area.bottom) * 0.5;
            let physical = ((x / dip_per_pixel).round() as i32 + content_left, (y / dip_per_pixel).round() as i32);
            let local_x = (physical.0 - content_left) as f32 * dip_per_pixel - span.origin.X;
            let local_y = physical.1 as f32 * dip_per_pixel - span.origin.Y;
            let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
            let mut metrics = DWRITE_HIT_TEST_METRICS::default();
            unsafe { span.layout.HitTestPoint(local_x, local_y, &mut trailing, &mut inside, &mut metrics) }.ok()?;
            if !inside.as_bool() || metrics.textPosition != cluster.start
                || metrics.textPosition.checked_add(metrics.length)? != cluster.end
            {
                return None;
            }
            let trailing = trailing.as_bool();
            let mut caret = composition_hit(&span.layout, paper, span.origin, metrics.textPosition, trailing).ok()??;
            caret.left += content_left as f32 * dip_per_pixel;
            caret.right += content_left as f32 * dip_per_pixel;
            Some(Hit {
                client_pixel: physical,
                utf16: if trailing { cluster.end } else { cluster.start },
                caret,
            })
        };
        if let (Some(leading), Some(trailing)) = (hit(0.25), hit(0.75)) {
            RECEIPT.replace(Some([leading, trailing]));
        }
    }
}

impl TextSpan {
    /// Draws the run, narrowed about its origin by its 장평 (a 덧말 squeezed over a narrower
    /// 본말, or text whose 글자 모양 has 장평 other than 100 %).
    fn draw_moved(&self, target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, by: Vector2) {
        let origin = Vector2::new(self.origin.X + by.X, self.origin.Y + by.Y);
        unsafe {
            if (self.width_ratio - 1.0).abs() < 1e-4 {
                target.DrawTextLayout(origin, &self.layout, brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                return;
            }
            let mut base = Matrix3x2::identity();
            target.GetTransform(&mut base);
            target.SetTransform(&(Matrix3x2::scale_around(self.width_ratio, 1.0, origin) * base));
            target.DrawTextLayout(origin, &self.layout, brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            target.SetTransform(&base);
        }
    }

    fn highlight(&self, utf16: std::ops::Range<u32>) -> Vec<D2D_RECT_F> {
        if let Some(place) = self.vertical {
            return vec![place.bounds];
        }
        let length = utf16.end - utf16.start;
        let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); length as usize];
        let mut count = 0;
        let hit = unsafe {
            self.layout.HitTestTextRange(
                utf16.start, length, self.origin.X, self.origin.Y, Some(&mut metrics), &mut count,
            )
        };
        if hit.is_err() || count as usize > metrics.len() {
            return Vec::new();
        }
        metrics.truncate(count as usize);
        // The layout is drawn narrowed by its 장평 about its origin.
        let x = |at: f32| self.origin.X + (at - self.origin.X) * self.width_ratio;
        metrics.into_iter().map(|hit| D2D_RECT_F {
            left: x(hit.left), top: hit.top, right: x(hit.left + hit.width), bottom: hit.top + hit.height,
        }).collect()
    }

    #[cfg(test)]
    fn new(write: &IDWriteFactory, run: &PageTextRun, page: &Page) -> Result<Self> {
        Self::with_formats(&mut TextFormats::new(write.clone()), run, page)
    }

    fn with_formats(formats: &mut TextFormats, run: &PageTextRun, page: &Page) -> Result<Self> {
        // 장평 narrows the glyphs, not the 자간 after them: the layout is drawn scaled, so its
        // spacing is given unscaled.
        let width_ratio = if run.width_ratio.is_finite() && run.width_ratio > 0.0 { run.width_ratio as f32 } else { 1.0 };
        let family = if run.font_family.is_empty() { "Segoe UI" } else { &run.font_family };
        // 첨자 is drawn smaller, its baseline off the line's.
        let (font_size, rise) = run.effects.script.unwrap_or((run.font_size, 0.0));
        let size = (font_size as f32 * page.zoom).max(1.0);
        let weight = match run.font_weight {
            FontWeight::Regular => DWRITE_FONT_WEIGHT_NORMAL,
            FontWeight::Bold => DWRITE_FONT_WEIGHT_BOLD,
        };
        let style = match run.font_slant {
            FontSlant::Upright => DWRITE_FONT_STYLE_NORMAL,
            FontSlant::Italic => DWRITE_FONT_STYLE_ITALIC,
        };
        unsafe {
            let layout = formats.body_layout(
                &run.text,
                family,
                size,
                (weight, style),
                (
                    (page.right - page.left).max(1.0),
                    (page.bottom - page.top).max(1.0),
                    page.zoom,
                ),
                (run.underline == BodyUnderline::Single && !run.effects.lines_underline,
                    (run.letter_spacing + run.effects.justified.0) as f32 * page.zoom / width_ratio,
                    run.effects.justified.1 as f32 * page.zoom / width_ratio),
            )?;
            let mut line = [DWRITE_LINE_METRICS::default()];
            let mut line_count = 0;
            layout.GetLineMetrics(Some(&mut line), &mut line_count)?;
            let origin = Vector2::new(
                page.left + run.bounds.x as f32 * page.zoom,
                page.top + (run.baseline_y + rise) as f32 * page.zoom - line[0].baseline,
            );
            let marks = run_effects::marks(formats, run, page)?;
            let placed = vertical_text::place(run, &layout, line[0].baseline, width_ratio, page)?;
            let (vertical, origin) = placed.map_or((None, origin), |(place, origin)| (Some(place), origin));
            Ok(Self { layout, origin, width_ratio, marks, vertical })
        }
    }
}

/// The eight handle squares on an object's outline: corners, then side middles.
fn object_handles(outline: D2D_RECT_F) -> [D2D_RECT_F; 8] {
    const HALF: f32 = 3.0;
    let (middle_x, middle_y) = ((outline.left + outline.right) / 2.0, (outline.top + outline.bottom) / 2.0);
    [
        (outline.left, outline.top), (outline.right, outline.top), (outline.left, outline.bottom), (outline.right, outline.bottom),
        (middle_x, outline.top), (middle_x, outline.bottom), (outline.left, middle_y), (outline.right, middle_y),
    ].map(|(x, y)| D2D_RECT_F { left: x - HALF, top: y - HALF, right: x + HALF, bottom: y + HALF })
}

fn document_rect(bounds: PageRect, page: &Page) -> D2D_RECT_F {
    let left = page.left + bounds.x as f32 * page.zoom;
    let top = page.top + bounds.y as f32 * page.zoom;
    D2D_RECT_F {
        left,
        top,
        right: left + bounds.width as f32 * page.zoom,
        bottom: top + bounds.height as f32 * page.zoom,
    }
}

fn page_rect(page: &Page) -> D2D_RECT_F {
    D2D_RECT_F {
        left: page.left,
        top: page.top,
        right: page.right,
        bottom: page.bottom,
    }
}

const fn rgb(red: u8, green: u8, blue: u8) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: red as f32 / 255.0,
        g: green as f32 / 255.0,
        b: blue as f32 / 255.0,
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directwrite_body_layout_uses_run_weight_slant_and_baseline() -> Result<()> {
        let write: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let page = View::fit().page(800.0, 600.0, Sheet::A4);
        let run = PageTextRun {
            text: "Sample".into(),
            bounds: PageRect { x: 45.0, y: 60.0, width: 100.0, height: 16.0 },
            baseline_y: 72.0,
            font_family: "Segoe UI".into(),
            font_size: 14.0,
            font_weight: FontWeight::Regular,
            font_slant: FontSlant::Upright,
            underline: BodyUnderline::Off,
            color: [0, 0, 0], highlight: None, letter_spacing: 0.0, width_ratio: 1.0, effects: Default::default(),
        };
        for (font_weight, expected_weight) in [
            (FontWeight::Regular, DWRITE_FONT_WEIGHT_NORMAL),
            (FontWeight::Bold, DWRITE_FONT_WEIGHT_BOLD),
        ] {
            for (font_slant, expected_style) in [
                (FontSlant::Upright, DWRITE_FONT_STYLE_NORMAL),
                (FontSlant::Italic, DWRITE_FONT_STYLE_ITALIC),
            ] {
                let run = PageTextRun { font_weight, font_slant, ..run.clone() };
                let span = TextSpan::new(&write, &run, &page)?;
                let mut weight = DWRITE_FONT_WEIGHT::default();
                let mut style = DWRITE_FONT_STYLE::default();
                let mut line = [DWRITE_LINE_METRICS::default()];
                let mut count = 0;
                unsafe {
                    span.layout.GetFontWeight(0, &mut weight, None)?;
                    span.layout.GetFontStyle(0, &mut style, None)?;
                    span.layout.GetLineMetrics(Some(&mut line), &mut count)?;
                }
                assert_eq!(weight, expected_weight);
                assert_eq!(style, expected_style);
                assert_eq!(count, 1);
                let expected_baseline = page.top + run.baseline_y as f32 * page.zoom;
                assert!((span.origin.Y + line[0].baseline - expected_baseline).abs() < 0.001);
            }
        }
        for (underline, expected) in [
            (BodyUnderline::Off, false),
            (BodyUnderline::Single, true),
            (BodyUnderline::Other, false),
        ] {
            let run = PageTextRun { underline, ..run.clone() };
            let span = TextSpan::new(&write, &run, &page)?;
            let mut actual = windows::core::BOOL::default();
            unsafe { span.layout.GetUnderline(0, &mut actual, None)? };
            assert_eq!(actual.as_bool(), expected);
        }
        Ok(())
    }

    /// 장평 (a 덧말 Hangul squeezes over a narrower 본말, 12-15): the run is drawn narrowed about
    /// its origin, its 자간 left as it is, and what is highlighted on it narrows with it.
    #[test]
    fn a_runs_width_ratio_narrows_what_is_drawn_and_highlighted() -> Result<()> {
        let write: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let page = View::fit().page(800.0, 600.0, Sheet::A4);
        let run = PageTextRun {
            text: "가나다".into(),
            bounds: PageRect { x: 45.0, y: 60.0, width: 40.0, height: 16.0 },
            baseline_y: 72.0,
            font_family: "Segoe UI".into(),
            font_size: 14.0,
            font_weight: FontWeight::Regular,
            font_slant: FontSlant::Upright,
            underline: BodyUnderline::Off,
            color: [0, 0, 0], highlight: None, letter_spacing: 1.0, width_ratio: 1.0, effects: Default::default(),
        };
        let natural = TextSpan::new(&write, &run, &page)?;
        let narrow = TextSpan::new(&write, &PageTextRun { width_ratio: 2.0 / 3.0, ..run.clone() }, &page)?;
        assert_eq!((natural.width_ratio, narrow.origin), (1.0, natural.origin));
        assert!((narrow.width_ratio - 2.0 / 3.0).abs() < 1e-6);
        let (wide, thin) = (natural.highlight(0..3), narrow.highlight(0..3));
        assert_eq!((wide.len(), thin.len()), (1, 1));
        assert!((wide[0].left - natural.origin.X).abs() < 0.5 && (thin[0].left - narrow.origin.X).abs() < 0.5);
        // The glyphs narrow to two thirds; the 자간 (scaled back up in the layout) stays.
        let zoom = page.zoom;
        let glyphs = wide[0].right - wide[0].left - 3.0 * zoom;
        let expected = glyphs * 2.0 / 3.0 + 3.0 * zoom;
        assert!((thin[0].right - thin[0].left - expected).abs() < 0.5, "{wide:?} {thin:?}");
        // A ratio that is not a usable number draws at 100 %.
        assert_eq!(TextSpan::new(&write, &PageTextRun { width_ratio: 0.0, ..run }, &page)?.width_ratio, 1.0);
        Ok(())
    }

    #[test]
    fn suppresses_body_carets_beyond_the_rendered_page() {
        let page = View::fit().page(800.0, 600.0, Sheet::A4);
        let source = BodyCaretRect { page_index: 0, x: 25.0, y: 25.0, height: 16.0, turned: false };
        assert!(page_body_caret(&page, 0, &TextCaret { position: 0, source }).is_some());
        assert!(page_body_caret(&page, 1, &TextCaret { position: 0, source }).is_none());
        assert!(page_body_caret(&page, 0, &TextCaret {
            position: 0,
            source: BodyCaretRect { y: -2.0, ..source },
        }).is_none());
    }

    #[test]
    fn paints_a_reverse_selection_between_its_measured_line_endpoints() {
        let anchor = D2D_RECT_F { left: 70.0, right: 71.0, top: 12.0, bottom: 26.0 };
        let active = D2D_RECT_F { left: 42.0, right: 43.0, ..anchor };
        assert_eq!(selected_line(anchor, active), Some(D2D_RECT_F {
            left: 42.0, right: 70.0, top: 12.0, bottom: 26.0,
        }));
        assert!(selected_line(anchor, D2D_RECT_F { top: 28.0, bottom: 42.0, ..active }).is_none());
    }
}

/// 편집 화면 나누기: 0 나누지 않음, 1 가로로 나누기 (top and bottom), 2 세로로 나누기 (left and
/// right), 3 가로 세로 나누기 (four panes). The panes themselves are the window's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Split {
    pub(crate) mode: u8,
}

/// A table cell's four lines (left, right, top, bottom): kind as Hangul numbers it, width in
/// hundredths of a millimetre, colour.
pub(crate) type TableLines = Vec<(jueony_editor_native::TableAddress, u16, u16, [(u8, u16, [u8; 3]); 4])>;

/// The lines of the shown tables' cells, set before each paint.
pub fn set_table_cell_lines(lines: TableLines) {
    TABLE_LINES.with(|cell| *cell.borrow_mut() = lines);
}

fn table_cell_line(table: jueony_editor_native::TableAddress, row: u16, column: u16) -> Option<[(u8, u16, [u8; 3]); 4]> {
    TABLE_LINES.with(|cell| cell.borrow().iter().find(|(address, r, c, _)| *address == table && *r == row && *c == column).map(|(_, _, _, lines)| *lines))
}

/// The stretches of a line of `length` pixels a line kind draws, as (start, end) pairs, as Hangul
/// 2024 draws them (12-23): 파선 (2, HWPX `DOT`) in long strokes and 점선 (3, HWPX `DASH`) in short
/// squares.
fn line_strokes(kind: u8, width: f32, length: f32) -> Vec<(f32, f32)> {
    let pattern: &[f32] = match kind {
        2 => &[7.0, 4.0],
        3 => &[1.5, 1.5],
        4 => &[7.0, 3.0, 1.5, 3.0],
        5 => &[7.0, 3.0, 1.5, 3.0, 1.5, 3.0],
        6 => &[12.0, 4.0],
        7 => &[1.0, 1.0],
        _ => return vec![(0.0, length)],
    };
    let unit = width.max(1.0);
    let (mut at, mut index, mut strokes) = (0.0_f32, 0, Vec::new());
    while at < length {
        let step = pattern[index % pattern.len()] * unit;
        if index % 2 == 0 {
            strokes.push((at, (at + step).min(length)));
        }
        at += step;
        index += 1;
    }
    strokes
}

/// The lines a kind is made of across its width, as (offset from the middle, thickness) in pixels.
fn line_rails(kind: u8, width: f32) -> Vec<(f32, f32)> {
    let whole = width.max(1.0);
    match kind {
        8 => { let rail = (whole / 3.0).max(1.0); let gap = (whole - rail).max(2.0) / 2.0; vec![(-gap, rail), (gap, rail)] }
        9 => { let thin = (whole / 5.0).max(1.0); let thick = (whole * 0.5).max(1.5); vec![(-(whole - thin) / 2.0, thin), ((whole - thick) / 2.0, thick)] }
        10 => { let thin = (whole / 5.0).max(1.0); let thick = (whole * 0.5).max(1.5); vec![(-(whole - thick) / 2.0, thick), ((whole - thin) / 2.0, thin)] }
        11 => { let thin = (whole / 7.0).max(1.0); let thick = (whole * 0.4).max(1.5); vec![(-(whole - thin) / 2.0, thin), (0.0, thick), ((whole - thin) / 2.0, thin)] }
        _ => vec![(0.0, whole)],
    }
}

/// Line colours of tables ruled in a colour other than black (a 원고지), set before each paint.
pub fn set_table_line_colors(colors: Vec<(jueony_editor_native::TableAddress, [u8; 3])>) {
    TABLE_COLORS.with(|cell| *cell.borrow_mut() = colors);
}

fn table_line_color(table: jueony_editor_native::TableAddress) -> Option<[u8; 3]> {
    TABLE_COLORS.with(|cell| cell.borrow().iter().find(|(address, _)| *address == table).map(|(_, color)| *color))
}

thread_local! {
    static TABLE_COLORS: std::cell::RefCell<Vec<(jueony_editor_native::TableAddress, [u8; 3])>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static TABLE_LINES: std::cell::RefCell<TableLines> = const { std::cell::RefCell::new(Vec::new()) };
    static SPLIT: std::cell::Cell<Split> = const { std::cell::Cell::new(Split { mode: 0 }) };
}

pub(crate) fn split() -> Split {
    SPLIT.get()
}

/// Sets 편집 화면 나누기's kind.
pub(crate) fn set_split_mode(mode: u8) {
    SPLIT.set(Split { mode: mode.min(3) });
}

/// A mouse point as the page code takes it. A click makes the pane under it the edited one
/// before it is handled, so points need no moving.
pub(crate) fn split_translate(lparam: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LPARAM {
    lparam
}
