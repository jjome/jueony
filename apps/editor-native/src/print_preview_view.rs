//! 미리 보기's own view choices, as Hangul 2024 arranges them: 컬러·회색조·연한 회색조, 쪽 여백
//! 보기, 한 쪽·맞쪽·여러 쪽, 쪽 맞춤·쪽 폭·확대·축소, 쪽 찾아가기, 편집 용지 and 워터마크.

use super::*;
use crate::hangul_chrome::icons::Icon;
use crate::print_extras::PrintExtras;
use windows::Win32::Foundation::{COLORREF, LRESULT, POINT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreatePen, CreateSolidBrush, DeleteObject, FrameRect, HGDIOBJ, IntersectClipRect, NULL_BRUSH, PS_DOT, Rectangle,
    ScreenToClient, SelectObject,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetParent, PostMessageW};

/// The most pages one screen shows.
pub(super) const MOST_PAGES: usize = 32;
pub(super) const WM_MOUSEMOVE: u32 = 0x0200;
pub(super) const WM_LBUTTONDOWN: u32 = 0x0201;
pub(super) const WM_LBUTTONUP: u32 = 0x0202;
pub(super) const WM_MOUSEWHEEL: u32 = 0x020A;

const GO_PAGE: u16 = 600;
const COLOUR: u16 = 601;
const GREY: u16 = 602;
const LIGHT_GREY: u16 = 603;
const SHOW_MARGINS: u16 = 604;
pub(super) const PAGE_SETUP: u16 = 605;
pub(super) const WATERMARK: u16 = 606;
const SINGLE: u16 = 607;
const FACING: u16 = 608;
const SEVERAL: u16 = 609;
const FIT: u16 = 610;
const WIDTH: u16 = 611;
const LARGER: u16 = 612;
const SMALLER: u16 = 613;
pub(super) const SELECT_PRINT: u16 = 614;
const FIRST_PAGE: u16 = 616;
const LAST_PAGE: u16 = 617;

pub(super) const EXTRA_BUTTONS: [(u16, &str); 15] = [
    (SELECT_PRINT, "선택 인쇄"), (GO_PAGE, "쪽 찾아가기"), (COLOUR, "컬러"), (GREY, "회색조"), (LIGHT_GREY, "연한 회색조"),
    (WATERMARK, "워터마크"), (SHOW_MARGINS, "쪽 여백 보기"), (PAGE_SETUP, "편집 용지"), (SINGLE, "한 쪽"), (FACING, "맞쪽"),
    (SEVERAL, "여러 쪽"), (FIT, "쪽 맞춤"), (WIDTH, "쪽 폭"), (LARGER, "확대"), (SMALLER, "축소"),
];

/// Zoom steps in percent.
const STEPS: [u32; 12] = [10, 25, 50, 75, 100, 125, 150, 200, 250, 300, 400, 500];

/// What the preview draws beside the PDF and needs to know of the document.
#[derive(Clone, Default)]
pub(crate) struct PreviewOptions {
    /// Each document page's body area, for 쪽 여백 보기.
    pub(crate) body: Vec<[f32; 4]>,
    /// 인쇄's choices drawn on the pages, without the watermark (it is in the PDF).
    pub(crate) extras: PrintExtras,
}

impl PreviewOptions {
    pub(super) fn marks(&self, look: PreviewLook) -> PrintExtras {
        PrintExtras { colours: look.colours, watermark: None, ..self.extras.clone() }
    }
}

/// How the preview was left.
pub(crate) enum PreviewOutcome {
    Closed,
    /// 인쇄, with the colours the preview showed.
    Print(Arc<Vec<u8>>, PrintSettings, ApprovedPreviewLayout, u8),
    /// 선택 인쇄: the 인쇄 dialog.
    OpenPrint,
    /// 편집 용지, then back to the preview.
    PageSetup,
    /// 워터마크, then back to the preview.
    Watermark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Arrange {
    #[default]
    Single,
    /// 맞쪽: odd pages on the right, so page 1 stands alone.
    Facing,
    Grid { columns: u32, rows: u32 },
}

impl Arrange {
    pub(super) fn sheets(self, count: u32) -> u32 {
        match self {
            Self::Single => count,
            Self::Facing => count / 2 + 1,
            Self::Grid { columns, rows } => count.div_ceil((columns * rows).max(1)),
        }
    }

    pub(super) fn pages(self, sheet: u32, count: u32) -> Range<u32> {
        match self {
            Self::Single => sheet..sheet.saturating_add(1).min(count),
            Self::Facing if sheet == 0 => 0..1.min(count),
            Self::Facing => 2 * sheet - 1..(2 * sheet + 1).min(count),
            Self::Grid { columns, rows } => {
                let size = (columns * rows).max(1);
                sheet * size..((sheet + 1) * size).min(count)
            }
        }
    }

    pub(super) fn sheet_of(self, page: u32) -> u32 {
        match self {
            Self::Single => page,
            Self::Facing => page.div_ceil(2),
            Self::Grid { columns, rows } => page / (columns * rows).max(1),
        }
    }

    fn cells(self) -> (u32, u32) {
        match self {
            Self::Single => (1, 1),
            Self::Facing => (2, 1),
            Self::Grid { columns, rows } => (columns, rows),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Zoom {
    /// 쪽 맞춤.
    #[default]
    Page,
    /// 쪽 폭.
    Width,
    Percent(u32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PreviewLook {
    pub(super) colours: u8,
    margins: bool,
    pub(super) arrange: Arrange,
    zoom: Zoom,
}

impl PreviewLook {
    /// One whole page, as the preview opens.
    pub(super) fn plain(self) -> bool {
        self.arrange == Arrange::Single && self.zoom == Zoom::Page && !self.margins
    }

    /// Whether the button `id` shows as chosen.
    pub(super) fn chosen(self, id: u16) -> bool {
        match id {
            COLOUR | GREY | LIGHT_GREY => u16::from(self.colours) == id - COLOUR,
            SHOW_MARGINS => self.margins,
            SINGLE => self.arrange == Arrange::Single,
            FACING => self.arrange == Arrange::Facing,
            SEVERAL => matches!(self.arrange, Arrange::Grid { .. }),
            FIT => self.zoom == Zoom::Page,
            WIDTH => self.zoom == Zoom::Width,
            _ => false,
        }
    }
}

thread_local! {
    /// The look and the place the preview was left on to open 편집 용지 or 워터마크.
    static KEPT: Cell<Option<(PreviewLook, u32)>> = const { Cell::new(None) };
    static KEPT_PAGE: Cell<u32> = const { Cell::new(0) };
}

/// The look the next preview starts with; a fresh one unless it comes back from 편집 용지 or 워터마크.
pub(super) fn kept_look() -> PreviewLook {
    let (look, page) = KEPT.take().unwrap_or_default();
    KEPT_PAGE.set(page);
    look
}

pub(super) fn all_buttons() -> impl Iterator<Item = u16> {
    EXTRA_BUTTONS.into_iter().map(|(id, _)| id).chain([PRINT_PREVIEW, PREVIOUS, NEXT, ONE_UP, TWO_UP, FOUR_UP, SAVE_COPY, SAVED_COPY])
        .chain(STOCKS.into_iter().map(|(id, _)| id)).chain(MARGINS.into_iter().map(|(id, _, _)| id))
}

/// The buttons shown, in Hangul's order; 용지 and 여백 belong to 모아 찍기 alone.
pub(super) fn toolbar_order(mode: NUpMode) -> Vec<u16> {
    let mut ids = vec![PRINT_PREVIEW, SELECT_PRINT, PREVIOUS, NEXT, GO_PAGE, COLOUR, GREY, LIGHT_GREY, WATERMARK];
    if mode == NUpMode::One {
        ids.extend([SHOW_MARGINS, PAGE_SETUP, SINGLE, FACING, SEVERAL, FIT, WIDTH, LARGER, SMALLER, ONE_UP, TWO_UP, FOUR_UP]);
    } else {
        ids.extend([ONE_UP, TWO_UP, FOUR_UP]);
        ids.extend(STOCKS.iter().map(|(id, _)| *id));
        ids.extend(MARGINS.iter().map(|(id, _, _)| *id));
    }
    ids.extend([SAVE_COPY, SAVED_COPY]);
    ids
}

pub(super) fn icon(id: u16) -> Option<Icon> {
    Some(match id {
        SELECT_PRINT => Icon::Print,
        GO_PAGE => Icon::Find,
        COLOUR => Icon::DocumentColor,
        GREY | LIGHT_GREY => Icon::ShowChanges,
        WATERMARK => Icon::Glyph,
        SHOW_MARGINS => Icon::PageMargin,
        PAGE_SETUP => Icon::EditPaper,
        SINGLE => Icon::BindOne,
        FACING => Icon::BindTwo,
        SEVERAL => Icon::Grid,
        FIT => Icon::FitPage,
        WIDTH => Icon::FitWidth,
        LARGER => Icon::ZoomIn,
        SMALLER => Icon::ZoomOut,
        _ => return None,
    })
}

pub(super) fn is_view_command(id: u16) -> bool {
    (GO_PAGE..=LAST_PAGE).contains(&id)
}

/// Lets a toolbar button pass page, Home, End and zoom keys to the preview.
pub(super) fn take_keys(button: HWND) {
    let _ = unsafe { SetWindowSubclass(button, Some(key_proc), 7, 0) };
}

unsafe extern "system" fn key_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM, _id: usize, _data: usize) -> LRESULT {
    const WM_KEYDOWN: u32 = 0x0100;
    if message == WM_KEYDOWN {
        let command = match word.0 {
            0x21 => Some(PREVIOUS),
            0x22 => Some(NEXT),
            0x23 => Some(LAST_PAGE),
            0x24 => Some(FIRST_PAGE),
            0xBB | 0x6B => Some(LARGER),
            0xBD | 0x6D => Some(SMALLER),
            _ => None,
        };
        if let (Some(command), Ok(dialog)) = (command, unsafe { GetParent(window) }) {
            let _ = unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(usize::from(command)), LPARAM(0)) };
            return LRESULT(0);
        }
    }
    unsafe { DefSubclassProc(window, message, word, parameter) }
}

impl PreviewState {
    /// Where a preview that comes back from 편집 용지 or 워터마크 opens.
    pub(super) fn first_sheet(&self) -> u32 {
        let page = KEPT_PAGE.take().min(self.count() - 1);
        self.look.get().arrange.sheet_of(page)
    }

    pub(super) fn note_page_size(&self, rasters: &[PrintRasterPage]) {
        let size = rasters.iter().fold((0.0_f32, 0.0_f32), |size, page| {
            (size.0.max(page.source_width_dips), size.1.max(page.source_height_dips))
        });
        if size.0 > 0.0 && size.1 > 0.0 {
            self.page_size.set(size);
        }
    }

    fn viewport(&self, window: HWND) -> RECT {
        let mut area = RECT::default();
        if let Ok(viewport) = control(window, VIEWPORT) {
            let _ = unsafe { GetClientRect(viewport, &mut area) };
        }
        area
    }

    /// Pixels per page DIP for the pages on screen, and the gap between them.
    fn page_scale(&self, area: RECT, dpi: u32) -> (f64, i32) {
        let unit = f64::from(dpi) / f64::from(BASE_DPI);
        let gap = (10.0 * unit).round() as i32;
        let look = self.look.get();
        let (columns, rows) = look.arrange.cells();
        let (width, height) = self.page_size.get();
        let free = |side: i32, cells: u32| f64::from((side - gap * (cells as i32 + 1)).max(16));
        let across = free(area.right - area.left, columns) / (f64::from(width) * f64::from(columns));
        let scale = match look.zoom {
            Zoom::Page => across.min(free(area.bottom - area.top, rows) / (f64::from(height) * f64::from(rows))),
            Zoom::Width => across,
            Zoom::Percent(percent) => unit * f64::from(percent) / 100.0,
        };
        (scale, gap)
    }

    pub(super) fn desired_dpi(&self, window: HWND) -> u32 {
        let dpi = window_dpi(window);
        let look = self.look.get();
        if self.mode.get() != NUpMode::One || (look.arrange == Arrange::Single && look.zoom == Zoom::Page) {
            return dpi.clamp(BASE_DPI, MAX_RENDER_DPI);
        }
        let (scale, _) = self.page_scale(self.viewport(window), dpi);
        let (columns, rows) = look.arrange.cells();
        let (width, height) = self.page_size.get();
        // All pages together stay within the preview's memory.
        let pixels = MAX_PREVIEW_BYTES as f64 * 0.8 / 4.0 / f64::from(columns * rows) / (f64::from(width) * f64::from(height)).max(1.0);
        let wanted = (96.0 * scale / 12.0).ceil() * 12.0;
        wanted.min((96.0 * pixels.sqrt()).floor()).clamp(24.0, 480.0) as u32
    }

    /// Each shown page's place in the viewport, and how far the whole goes beyond it.
    fn places(&self, area: RECT, dpi: u32, rasters: &[PrintRasterPage]) -> (Vec<RECT>, (i32, i32)) {
        let (scale, gap) = self.page_scale(area, dpi);
        let facing = self.look.get().arrange == Arrange::Facing;
        let (columns, rows) = self.look.get().arrange.cells();
        let (page_width, page_height) = self.page_size.get();
        let pixels = |side: f32| (f64::from(side) * scale).round() as i32;
        let cell = (pixels(page_width), pixels(page_height));
        let whole = (cell.0 * columns as i32 + gap * (columns as i32 + 1), cell.1 * rows as i32 + gap * (rows as i32 + 1));
        let view = (area.right - area.left, area.bottom - area.top);
        let over = ((whole.0 - view.0).max(0), (whole.1 - view.1).max(0));
        let (x, y) = self.scroll.get();
        let left = area.left + if over.0 > 0 { -x.clamp(0, over.0) } else { (view.0 - whole.0) / 2 };
        let top = area.top + if over.1 > 0 { -y.clamp(0, over.1) } else { (view.1 - whole.1) / 2 };
        // 맞쪽 leaves the left of page 1 empty.
        let skip = usize::from(facing && self.offset.get() == 0);
        let places = rasters.iter().enumerate().map(|(index, page)| {
            let at = index + skip;
            let (column, row) = ((at % columns as usize) as i32, (at / columns as usize) as i32);
            let (w, h) = (pixels(page.source_width_dips), pixels(page.source_height_dips));
            // Facing pages meet in the middle; others stand centred in their own cell.
            let x = match (facing, column) {
                (true, 0) => left + gap + cell.0 - w,
                (true, _) => left + gap + cell.0 + 1,
                _ => left + gap + column * (cell.0 + gap) + (cell.0 - w) / 2,
            };
            let y = top + gap + row * (cell.1 + gap);
            RECT { left: x, top: y, right: x + w.max(1), bottom: y + h.max(1) }
        }).collect();
        (places, over)
    }

    pub(super) fn draw_pages(&self, dc: HDC, area: RECT, dpi: u32, rasters: &[PrintRasterPage]) -> Result<(), PrintPreviewError> {
        let (places, _) = self.places(area, dpi, rasters);
        let saved = unsafe { SaveDC(dc) };
        unsafe { IntersectClipRect(dc, area.left, area.top, area.right, area.bottom) };
        let mut result: WinResult<()> = Ok(());
        for (place, raster) in places.iter().zip(rasters) {
            if place.right <= area.left || place.left >= area.right || place.bottom <= area.top || place.top >= area.bottom {
                continue;
            }
            if result.is_ok() {
                result = draw_bitmap(dc, *place, raster);
            }
            unsafe {
                let edge = CreateSolidBrush(COLORREF(0x0080_8080));
                FrameRect(dc, place, edge);
                let _ = DeleteObject(HGDIOBJ(edge.0));
            }
            let page = self.document_pages[raster.index as usize] as usize;
            if let Some(body) = self.options.body.get(page).filter(|_| self.look.get().margins) {
                draw_margins(dc, *place, raster, body);
            }
        }
        if saved != 0 {
            let _ = unsafe { RestoreDC(dc, saved) };
        }
        result.map_err(Into::into)
    }

    /// The line under the pages: what is shown, of how many, how large.
    pub(super) fn look_caption(&self, first: u32, last: u32, offset: u32) -> String {
        let look = self.look.get();
        let mut caption = match look.arrange {
            Arrange::Single => format!("문서 {first}쪽 ({}/{})", offset + 1, self.count()),
            _ if first == last => format!("문서 {first}쪽 / 전체 {}쪽", self.count()),
            _ => format!("문서 {first}~{last}쪽 / 전체 {}쪽", self.count()),
        };
        match look.zoom {
            Zoom::Page => {}
            Zoom::Width => caption.push_str(" · 쪽 폭"),
            Zoom::Percent(percent) => caption.push_str(&format!(" · {percent}%")),
        }
        match look.colours {
            1 => caption.push_str(" · 회색조"),
            2 => caption.push_str(" · 연한 회색조"),
            _ => {}
        }
        caption
    }

    /// Shows `look`, keeping the first page on screen.
    fn change_look(&self, window: HWND, look: PreviewLook) -> Result<(), PrintPreviewError> {
        let before = self.look.get();
        if before == look {
            return Ok(());
        }
        let first = self.sheet_pages(self.offset.get()).start;
        self.look.set(look);
        self.scroll.set((0, 0));
        self.export_notice.replace(None);
        let offset = if self.mode.get() == NUpMode::One { look.arrange.sheet_of(first) } else { self.offset.get() };
        let dpi = self.desired_dpi(window);
        let redraw = before.colours != look.colours || before.arrange != look.arrange
            || self.bitmap.borrow().as_ref().is_none_or(|page| page.dpi != dpi);
        if redraw { self.request(window, offset, dpi) } else { self.refresh(window).map_err(Into::into) }
    }

    fn step_zoom(&self, window: HWND, larger: bool) -> Result<(), PrintPreviewError> {
        let dpi = window_dpi(window);
        let (scale, _) = self.page_scale(self.viewport(window), dpi);
        let now = (scale * f64::from(BASE_DPI) / f64::from(dpi) * 100.0).round() as u32;
        let next = if larger { STEPS.into_iter().find(|step| *step > now) } else { STEPS.into_iter().rev().find(|step| *step < now) };
        match next {
            Some(percent) => self.change_look(window, PreviewLook { zoom: Zoom::Percent(percent), ..self.look.get() }),
            None => Ok(()),
        }
    }

    fn show_sheet(&self, window: HWND, sheet: u32) -> Result<(), PrintPreviewError> {
        let sheet = sheet.min(self.sheet_count() - 1);
        if sheet == self.offset.get() {
            return Ok(());
        }
        self.scroll.set((0, 0));
        self.export_notice.replace(None);
        self.request(window, sheet, self.desired_dpi(window))
    }

    pub(super) fn view_command(&self, window: HWND, command: u16) -> Result<(), PrintPreviewError> {
        if self.export.borrow().is_some() {
            return Ok(());
        }
        let look = self.look.get();
        match command {
            COLOUR | GREY | LIGHT_GREY => self.change_look(window, PreviewLook { colours: (command - COLOUR) as u8, ..look }),
            SHOW_MARGINS => self.change_look(window, PreviewLook { margins: !look.margins, ..look }),
            SINGLE => self.change_look(window, PreviewLook { arrange: Arrange::Single, ..look }),
            FACING => self.change_look(window, PreviewLook { arrange: Arrange::Facing, zoom: Zoom::Page, ..look }),
            SEVERAL => match crate::page_grid_dialog::choose(window) {
                Some((1, 1)) => self.change_look(window, PreviewLook { arrange: Arrange::Single, ..look }),
                Some((columns, rows)) => self.change_look(window, PreviewLook { arrange: Arrange::Grid { columns, rows }, zoom: Zoom::Page, ..look }),
                None => Ok(()),
            },
            FIT => self.change_look(window, PreviewLook { zoom: Zoom::Page, ..look }),
            WIDTH => self.change_look(window, PreviewLook { zoom: Zoom::Width, ..look }),
            LARGER | SMALLER if self.mode.get() == NUpMode::One => self.step_zoom(window, command == LARGER),
            FIRST_PAGE => self.show_sheet(window, 0),
            LAST_PAGE => self.show_sheet(window, self.sheet_count() - 1),
            GO_PAGE => self.ask_page(window),
            PAGE_SETUP | WATERMARK | SELECT_PRINT => {
                if command != SELECT_PRINT {
                    KEPT.set(Some((look, self.sheet_pages(self.offset.get()).start)));
                }
                close_dialog(window, command as isize).map_err(Into::into)
            }
            _ => Ok(()),
        }
    }

    fn ask_page(&self, window: HWND) -> Result<(), PrintPreviewError> {
        let first = self.document_pages[self.sheet_pages(self.offset.get()).start as usize] + 1;
        let label = format!("이동할 쪽 (1~{})", self.count());
        let Ok(Some(typed)) = crate::story_dialog::edit_single_line(window, "쪽 찾아가기", &label, &first.to_string()) else { return Ok(()) };
        let page = typed.trim().parse::<u32>().ok().and_then(|page| page.checked_sub(1))
            .and_then(|page| self.document_pages.iter().position(|shown| *shown == page));
        let Some(page) = page else {
            self.export_notice.replace(Some("문서에 있는 쪽 번호를 입력하세요.".to_owned()));
            return self.refresh(window).map_err(Into::into);
        };
        let sheet = match self.mode.get() {
            NUpMode::One => self.look.get().arrange.sheet_of(page as u32),
            mode => page as u32 / mode.pages_per_sheet(),
        };
        self.show_sheet(window, sheet)
    }

    /// How far an enlarged page may be moved; zero both ways when it fits.
    fn overflow(&self, window: HWND) -> (i32, i32) {
        if self.mode.get() != NUpMode::One || self.look.get().plain() {
            return (0, 0);
        }
        self.places(self.viewport(window), window_dpi(window), &[]).1
    }

    fn repaint_pages(&self, window: HWND) -> Result<(), PrintPreviewError> {
        let _ = unsafe { InvalidateRect(Some(control(window, VIEWPORT)?), None, false) };
        Ok(())
    }

    /// The wheel moves an enlarged page, then turns pages; with <Ctrl> it zooms.
    pub(super) fn wheel(&self, window: HWND, word: WPARAM) -> Result<(), PrintPreviewError> {
        const MK_CONTROL: usize = 0x0008;
        let delta = i32::from((word.0 >> 16) as u16 as i16);
        if delta == 0 || self.export.borrow().is_some() {
            return Ok(());
        }
        if word.0 & MK_CONTROL != 0 {
            return if self.mode.get() == NUpMode::One { self.step_zoom(window, delta > 0) } else { Ok(()) };
        }
        let over = self.overflow(window).1;
        let (x, y) = self.scroll.get();
        let y = y.clamp(0, over);
        let next = (y - delta * window_dpi(window) as i32 / 96).clamp(0, over);
        if next != y {
            self.scroll.set((x, next));
            return self.repaint_pages(window);
        }
        self.navigate(window, delta < 0)
    }

    /// Dragging moves an enlarged page; a plain click on one of several pages shows it alone,
    /// and on a single page switches between 쪽 맞춤 and 100%.
    pub(super) fn hand(&self, window: HWND, message: u32, parameter: LPARAM) -> Result<(), PrintPreviewError> {
        let point = (i32::from(parameter.0 as u16 as i16), i32::from((parameter.0 >> 16) as u16 as i16));
        match message {
            WM_LBUTTONDOWN => {
                self.drag.set(Some((point, self.scroll.get(), false)));
                unsafe { SetCapture(window) };
                Ok(())
            }
            WM_MOUSEMOVE => {
                let Some((from, start, moved)) = self.drag.get() else { return Ok(()) };
                let (dx, dy) = (point.0 - from.0, point.1 - from.1);
                if !moved && dx.abs() + dy.abs() < 4 {
                    return Ok(());
                }
                let over = self.overflow(window);
                self.scroll.set(((start.0.clamp(0, over.0) - dx).clamp(0, over.0), (start.1.clamp(0, over.1) - dy).clamp(0, over.1)));
                self.drag.set(Some((from, start, true)));
                self.repaint_pages(window)
            }
            _ => {
                let Some((_, _, moved)) = self.drag.take() else { return Ok(()) };
                let _ = unsafe { ReleaseCapture() };
                if moved || self.mode.get() != NUpMode::One { Ok(()) } else { self.click(window, point) }
            }
        }
    }

    fn click(&self, window: HWND, point: (i32, i32)) -> Result<(), PrintPreviewError> {
        let mut at = POINT { x: point.0, y: point.1 };
        let viewport = control(window, VIEWPORT)?;
        unsafe {
            let _ = ClientToScreen(window, &mut at);
            let _ = ScreenToClient(viewport, &mut at);
        }
        let look = self.look.get();
        let page = self.bitmap.borrow().as_ref().and_then(|shown| {
            let (places, _) = self.places(self.viewport(window), window_dpi(window), &shown.rasters);
            let hit = places.iter().position(|place| at.x >= place.left && at.x < place.right && at.y >= place.top && at.y < place.bottom)?;
            Some(shown.rasters[hit].index)
        });
        let Some(page) = page else { return Ok(()) };
        if look.arrange == Arrange::Single {
            let zoom = if look.zoom == Zoom::Page { Zoom::Percent(100) } else { Zoom::Page };
            return self.change_look(window, PreviewLook { zoom, ..look });
        }
        self.look.set(PreviewLook { arrange: Arrange::Single, zoom: Zoom::Page, ..look });
        self.scroll.set((0, 0));
        self.request(window, page, self.desired_dpi(window))
    }
}

/// 쪽 여백 보기: dotted lines round the body area.
fn draw_margins(dc: HDC, place: RECT, raster: &PrintRasterPage, body: &[f32; 4]) {
    let across = (place.right - place.left) as f32 / raster.source_width_dips.max(1.0);
    let down = (place.bottom - place.top) as f32 / raster.source_height_dips.max(1.0);
    unsafe {
        let pen = CreatePen(PS_DOT, 1, COLORREF(0x00EA_9314));
        let old_pen = SelectObject(dc, HGDIOBJ(pen.0));
        let old_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let _ = Rectangle(
            dc, place.left + (body[0] * across) as i32, place.top + (body[1] * down) as i32,
            place.left + (body[2] * across) as i32, place.top + (body[3] * down) as i32,
        );
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}
