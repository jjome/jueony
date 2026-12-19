use std::cell::{Cell, RefCell};
use std::fmt;
use std::io;
use std::ops::{ControlFlow, Range};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use jueony_editor_native::{PageOrientation, PageRect};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, COLOR_APPWORKSPACE, DIB_RGB_COLORS, FillRect,
    GetStockObject, GetSysColorBrush, HALFTONE, HBRUSH, HDC, InvalidateRect, RestoreDC, SRCCOPY, SaveDC,
    SetBrushOrgEx, SetStretchBltMode, StretchDIBits, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowThreadProcessId, IDCANCEL, KillTimer, MB_OK, MessageBoxW,
    SetDlgItemTextW, SetTimer, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG, WM_TIMER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE,
};
use windows::core::{Error, PCWSTR, Result as WinResult, w};

use crate::{
    print_dialog::PrintSettings,
    n_up::{NUpLayout, NUpMode, NUpPage, NUpSize},
    page::Sheet,
    print_raster::{PrintRasterError, PrintRasterPage, render_page_sequence},
};

#[path = "print_preview_pdf.rs"]
mod pdf_copy;
#[path = "print_preview_view.rs"]
mod view;
pub(crate) use view::{PreviewOptions, PreviewOutcome};
use view::{EXTRA_BUTTONS, PreviewLook};

const PREVIOUS: u16 = 580;
const NEXT: u16 = 581;
const PAGE_LABEL: u16 = 582;
const VIEWPORT: u16 = 583;
const ONE_UP: u16 = 584;
const TWO_UP: u16 = 585;
const FOUR_UP: u16 = 586;
const SAVE_COPY: u16 = 587;
const STOCK_FIRST: u16 = 588;
const MARGIN_FIRST: u16 = 592;
const SAVED_COPY: u16 = 595;
const PRINT_PREVIEW: u16 = 596;
const STOCKS: [(u16, OutputSheet); 4] = [
    (STOCK_FIRST, OutputSheet::A4Portrait), (STOCK_FIRST + 1, OutputSheet::A4Landscape),
    (STOCK_FIRST + 2, OutputSheet::LetterPortrait), (STOCK_FIRST + 3, OutputSheet::LetterLandscape),
];
const LAYOUTS: [(u16, NUpMode); 3] = [
    (ONE_UP, NUpMode::One), (TWO_UP, NUpMode::Two), (FOUR_UP, NUpMode::Four),
];
const CLOSE: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 1;
const RENDER_TIMER: usize = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const BASE_DPI: u32 = 96;
const MAX_RENDER_DPI: u32 = 192;
const MAX_PREVIEW_BYTES: usize = 96 * 1024 * 1024;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum OutputSheet {
    #[default]
    A4Portrait,
    A4Landscape,
    LetterPortrait,
    LetterLandscape,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum OutputMargin {
    #[default]
    None,
    HalfInch,
    OneInch,
}

const MARGINS: [(u16, OutputMargin, &str); 3] = [
    (MARGIN_FIRST, OutputMargin::None, "여백 없음"),
    (MARGIN_FIRST + 1, OutputMargin::HalfInch, "여백 12.7 mm"),
    (MARGIN_FIRST + 2, OutputMargin::OneInch, "여백 25.4 mm"),
];

impl OutputMargin {
    fn dips(self) -> f64 {
        match self { Self::None => 0.0, Self::HalfInch => 48.0, Self::OneInch => 96.0 }
    }
}

impl OutputSheet {
    fn label(self) -> &'static str {
        match self {
            Self::A4Portrait => "A4 세로",
            Self::A4Landscape => "A4 가로",
            Self::LetterPortrait => "Letter 세로",
            Self::LetterLandscape => "Letter 가로",
        }
    }

    fn orientation(self) -> PageOrientation {
        match self {
            Self::A4Portrait | Self::LetterPortrait => PageOrientation::Portrait,
            Self::A4Landscape | Self::LetterLandscape => PageOrientation::Landscape,
        }
    }

    fn portrait(self) -> Sheet {
        match self {
            Self::A4Portrait | Self::A4Landscape => Sheet::A4,
            Self::LetterPortrait | Self::LetterLandscape => Sheet { width: 816.0, height: 1056.0 },
        }
    }

    fn size(self) -> Sheet {
        let Sheet { width, height } = self.portrait();
        match self.orientation() {
            PageOrientation::Portrait => Sheet { width, height },
            PageOrientation::Landscape => Sheet { width: height, height: width },
        }
    }
}

#[derive(Debug)]
pub(crate) enum PrintPreviewError {
    InvalidOwner,
    InvalidRange,
    InvalidLayout,
    Render(PrintRasterError),
    Worker(io::Error),
    WorkerFailed,
    Windows(Error),
}

impl From<Error> for PrintPreviewError {
    fn from(error: Error) -> Self { Self::Windows(error) }
}

impl fmt::Display for PrintPreviewError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOwner => output.write_str("현재 편집기 창에서 인쇄 미리보기를 열 수 없습니다."),
            Self::InvalidRange => output.write_str("미리볼 쪽 범위를 선택하세요."),
            Self::InvalidLayout => output.write_str("모아찍기 미리보기의 쪽을 배치할 수 없습니다."),
            Self::Render(error) => write!(output, "인쇄 미리보기 쪽을 그릴 수 없습니다. ({error:?})"),
            Self::Worker(_) | Self::WorkerFailed => output.write_str("인쇄 미리보기 작업을 완료하지 못했습니다."),
            Self::Windows(_) => output.write_str("인쇄 미리보기 창을 표시할 수 없습니다."),
        }
    }
}

impl std::error::Error for PrintPreviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Windows(error) => Some(error),
            Self::Worker(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ApprovedPreviewLayout {
    mode: NUpMode,
    stock: OutputSheet,
    margin: OutputMargin,
    page_count: u32,
}

impl ApprovedPreviewLayout {
    pub(crate) fn compose_selected_sheets(
        self, pdf: &[u8], sheets: std::ops::Range<u32>,
    ) -> Result<Option<(Vec<u8>, (f32, f32))>, String> {
        if self.mode == NUpMode::One { return Ok(None); }
        let per_sheet = self.mode.pages_per_sheet();
        if sheets.is_empty() || sheets.end > self.page_count.div_ceil(per_sheet) {
            return Err("선택한 모아찍기 용지 범위가 잘못되었습니다.".into());
        }
        let first = sheets.start * per_sheet;
        let end = (sheets.end * per_sheet).min(self.page_count);
        let pages = (first..end).collect::<Vec<_>>();
        let bytes = pdf_copy::impose(pdf, &pages, self.mode, self.stock, self.margin)?;
        let size = self.stock.size();
        Ok(Some((bytes, (size.width, size.height))))
    }
}

#[cfg(test)]
pub(crate) fn show_print_preview(
    owner: HWND, pdf: Vec<u8>, document_pages: Vec<u32>,
) -> Result<Option<(Arc<Vec<u8>>, PrintSettings, ApprovedPreviewLayout)>, PrintPreviewError> {
    show_preview(owner, pdf, document_pages, PreviewOptions::default()).map(|outcome| match outcome {
        PreviewOutcome::Print(pdf, settings, layout, _) => Some((pdf, settings, layout)),
        _ => None,
    })
}

/// PDF pages are stored in the same order as the zero-based original document indices.
pub(crate) fn show_preview(
    owner: HWND, pdf: Vec<u8>, document_pages: Vec<u32>, options: PreviewOptions,
) -> Result<PreviewOutcome, PrintPreviewError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(PrintPreviewError::InvalidOwner);
    }
    if document_pages.is_empty() || document_pages.iter().any(|&page| page == u32::MAX) {
        return Err(PrintPreviewError::InvalidRange);
    }
    let state = PreviewState {
        pdf: Arc::new(pdf),
        document_pages,
        mode: Cell::new(NUpMode::One),
        stock: Cell::new(OutputSheet::default()),
        margin: Cell::new(OutputMargin::default()),
        offset: Cell::new(0),
        job: RefCell::new(None),
        bitmap: RefCell::new(None),
        failure: RefCell::new(None),
        export: RefCell::new(None),
        export_notice: RefCell::new(None),
        saved_copy: RefCell::new(None),
        approved_print: RefCell::new(None),
        look: Cell::new(view::kept_look()),
        scroll: Cell::new((0, 0)),
        drag: Cell::new(None),
        page_size: Cell::new((794.0, 1123.0)),
        options,
        #[cfg(test)]
        painted: Cell::new(None),
    };
    let instance = unsafe { GetModuleHandleW(None) }?;
    let template = native_template();
    // DialogBox keeps this stack state and aligned template in scope for its modal loop.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&raw const state) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() {
        return Err(error);
    }
    match result {
        result if result == CLOSE as isize => Ok(PreviewOutcome::Closed),
        result if result == PRINT_PREVIEW as isize => Ok(match state.approved_print.into_inner() {
            Some((settings, layout)) => PreviewOutcome::Print(state.pdf, settings, layout, state.look.get().colours),
            None => PreviewOutcome::Closed,
        }),
        result if result == view::PAGE_SETUP as isize => Ok(PreviewOutcome::PageSetup),
        result if result == view::WATERMARK as isize => Ok(PreviewOutcome::Watermark),
        result if result == view::SELECT_PRINT as isize => Ok(PreviewOutcome::OpenPrint),
        _ => Err(PrintPreviewError::Windows(Error::from_thread())),
    }
}

struct PageJob {
    dpi: u32,
    thread: JoinHandle<Result<Vec<PrintRasterPage>, PrintRasterError>>,
}

struct DisplayedPage {
    dpi: u32,
    rasters: Vec<PrintRasterPage>,
}

struct PreviewState {
    pdf: Arc<Vec<u8>>,
    document_pages: Vec<u32>,
    mode: Cell<NUpMode>,
    stock: Cell<OutputSheet>,
    margin: Cell<OutputMargin>,
    offset: Cell<u32>,
    job: RefCell<Option<PageJob>>,
    bitmap: RefCell<Option<DisplayedPage>>,
    failure: RefCell<Option<PrintPreviewError>>,
    export: RefCell<Option<JoinHandle<Result<PathBuf, String>>>>,
    export_notice: RefCell<Option<String>>,
    saved_copy: RefCell<Option<PathBuf>>,
    approved_print: RefCell<Option<(PrintSettings, ApprovedPreviewLayout)>>,
    look: Cell<PreviewLook>,
    /// How far an enlarged page is moved left and up, in pixels.
    scroll: Cell<(i32, i32)>,
    /// Where the hand took hold of the page and the scroll then, and whether it has moved.
    drag: Cell<Option<((i32, i32), (i32, i32), bool)>>,
    /// The shown pages' largest width and height in DIPs.
    page_size: Cell<(f32, f32)>,
    options: PreviewOptions,
    #[cfg(test)]
    painted: Cell<Option<u32>>,
}

impl PreviewState {
    fn count(&self) -> u32 { self.document_pages.len() as u32 }

    fn sheet_count(&self) -> u32 {
        if self.mode.get() == NUpMode::One {
            return self.look.get().arrange.sheets(self.count());
        }
        self.count().div_ceil(self.mode.get().pages_per_sheet())
    }

    fn sheet_pages(&self, offset: u32) -> Range<u32> {
        if self.mode.get() == NUpMode::One {
            return self.look.get().arrange.pages(offset, self.count());
        }
        let length = self.mode.get().pages_per_sheet();
        let first = offset * length;
        first..first.saturating_add(length).min(self.count())
    }

    fn request(&self, window: HWND, offset: u32, dpi: u32) -> Result<(), PrintPreviewError> {
        let pdf = self.pdf.clone();
        let pages = self.sheet_pages(offset).collect::<Vec<_>>();
        // The same pages stay on screen until they are drawn anew at another size or colour.
        let same = self.bitmap.borrow().as_ref().is_some_and(|shown| shown.rasters.iter().map(|page| page.index).eq(pages.iter().copied()));
        if !same {
            self.bitmap.borrow_mut().take();
        }
        let extras = self.options.marks(self.look.get());
        let numbers: Vec<u32> = pages.iter().map(|page| self.document_pages[*page as usize] + 1).collect();
        let total = self.count();
        #[cfg(test)]
        self.painted.set(None);
        // The worker owns its input reference. It never retains or calls the window handle.
        let thread = thread::Builder::new().name("jueony-print-preview".into())
            .spawn(move || {
                let mut rasters = render_sheet(&pdf, &pages, dpi)?;
                for (raster, number) in rasters.iter_mut().zip(numbers) {
                    extras.apply(raster, number, extras.page_total.max(total));
                }
                Ok(rasters)
            })
            .map_err(PrintPreviewError::Worker)?;
        self.offset.set(offset);
        self.job.replace(Some(PageJob { dpi, thread }));
        self.refresh(window)?;
        Ok(())
    }

    fn poll(&self, window: HWND) -> Result<(), PrintPreviewError> {
        if self.export.borrow().as_ref().is_some_and(JoinHandle::is_finished) {
            let export = self.export.borrow_mut().take().ok_or(PrintPreviewError::WorkerFailed)?;
            let notice = match export.join() {
                Ok(Ok(path)) => {
                    self.saved_copy.replace(Some(path));
                    "PDF 사본을 저장했습니다.".to_owned()
                }
                Ok(Err(error)) => error,
                Err(_) => "PDF 사본을 저장하지 못했습니다.".to_owned(),
            };
            self.export_notice.replace(Some(notice));
            self.refresh(window)?;
        }
        let finished = self.job.borrow().as_ref().is_some_and(|job| job.thread.is_finished());
        let desired_dpi = self.desired_dpi(window);
        if finished {
            let job = self.job.borrow_mut().take().ok_or(PrintPreviewError::WorkerFailed)?;
            let rasters = job.thread.join().map_err(|_| PrintPreviewError::WorkerFailed)?
                .map_err(PrintPreviewError::Render)?;
            if !rasters.iter().map(|page| page.index).eq(self.sheet_pages(self.offset.get()))
                || !rasters.iter().all(valid_raster)
            {
                return Err(PrintPreviewError::Render(PrintRasterError::UnexpectedBitmap));
            }
            self.note_page_size(&rasters);
            let desired_dpi = self.desired_dpi(window);
            if job.dpi != desired_dpi {
                drop(rasters);
                return self.request(window, self.offset.get(), desired_dpi);
            }
            self.bitmap.replace(Some(DisplayedPage { dpi: job.dpi, rasters }));
            self.refresh(window)?;
        } else if self.job.borrow().is_none() && self.bitmap.borrow().as_ref().is_some_and(|page| page.dpi != desired_dpi) {
            self.request(window, self.offset.get(), desired_dpi)?;
        }
        Ok(())
    }

    fn print_document_pages(&self, window: HWND) -> Result<(), PrintPreviewError> {
        if self.job.borrow().is_some() || self.export.borrow().is_some() {
            return Ok(());
        }
        let settings = match crate::print_dialog::select_printer(window, self.count().div_ceil(self.mode.get().pages_per_sheet())) {
            Ok(Some(settings)) => settings,
            Ok(None) => return Ok(()),
            Err(error) => {
                self.export_notice.replace(Some(format!("인쇄 설정을 열 수 없습니다. {error:?}")));
                return self.refresh(window).map_err(Into::into);
            }
        };
        let layout = ApprovedPreviewLayout {
            mode: self.mode.get(), stock: self.stock.get(), margin: self.margin.get(), page_count: self.count(),
        };
        self.approved_print.replace(Some((settings, layout)));
        close_dialog(window, PRINT_PREVIEW as isize).map_err(Into::into)
    }

    fn save_pdf_copy(&self, window: HWND) -> Result<(), PrintPreviewError> {
        let mode = self.mode.get();
        if self.job.borrow().is_some() || self.export.borrow().is_some() {
            return Ok(());
        }
        let stock = self.stock.get();
        let margin = self.margin.get();
        let path = match crate::file_dialog::save_new_pdf(window) {
            Ok(Some(path)) => path,
            Ok(None) => return Ok(()),
            Err(error) => {
                self.export_notice.replace(Some(error.to_string()));
                return self.refresh(window).map_err(Into::into);
            }
        };
        let source = self.pdf.clone();
        let count = self.count();
        let worker = thread::Builder::new().name("preview-pdf-copy".into())
            .spawn(move || pdf_copy::save_copy(&source, &(0..count).collect::<Vec<_>>(), mode, stock, margin, path))
            .map_err(PrintPreviewError::Worker)?;
        self.export.replace(Some(worker));
        self.export_notice.replace(None);
        self.refresh(window)?;
        Ok(())
    }

    fn show_saved_copy(&self, window: HWND) -> Result<(), PrintPreviewError> {
        let Some(path) = self.saved_copy.borrow().clone() else { return Ok(()); };
        let text: Vec<_> = format!("저장한 PDF 사본\n{}", path.display()).encode_utf16().chain([0]).collect();
        unsafe { let _ = MessageBoxW(Some(window), PCWSTR(text.as_ptr()), w!("PDF 사본 저장 위치"), MB_OK); }
        Ok(())
    }

    fn navigate(&self, window: HWND, next: bool) -> Result<(), PrintPreviewError> {
        if self.job.borrow().is_some() || self.export.borrow().is_some() { return Ok(()); }
        let current = self.offset.get();
        let offset = if next { current.checked_add(1).filter(|&sheet| sheet < self.sheet_count()) } else { current.checked_sub(1) };
        if let Some(offset) = offset {
            self.export_notice.replace(None);
            self.scroll.set((self.scroll.get().0, 0));
            self.request(window, offset, self.desired_dpi(window))?;
        }
        Ok(())
    }

    fn change_layout(&self, window: HWND, mode: NUpMode) -> Result<(), PrintPreviewError> {
        if self.job.borrow().is_some() || self.export.borrow().is_some() || mode == self.mode.get() { return Ok(()); }
        let first = self.sheet_pages(self.offset.get()).start;
        self.mode.set(mode);
        self.export_notice.replace(None);
        arrange_toolbar(window, self);
        let offset = if mode == NUpMode::One { self.look.get().arrange.sheet_of(first) } else { first / mode.pages_per_sheet() };
        self.request(window, offset, self.desired_dpi(window))
    }

    fn change_stock(&self, window: HWND, stock: OutputSheet) -> Result<(), PrintPreviewError> {
        if self.mode.get() == NUpMode::One || self.job.borrow().is_some() || self.export.borrow().is_some() {
            return Ok(());
        }
        self.stock.set(stock);
        self.export_notice.replace(None);
        self.refresh(window).map_err(Into::into)
    }

    fn change_margin(&self, window: HWND, margin: OutputMargin) -> Result<(), PrintPreviewError> {
        if self.mode.get() == NUpMode::One || self.job.borrow().is_some() || self.export.borrow().is_some() {
            return Ok(());
        }
        self.margin.set(margin);
        self.export_notice.replace(None);
        self.refresh(window).map_err(Into::into)
    }

    fn refresh(&self, window: HWND) -> WinResult<()> {
        let offset = self.offset.get();
        let loading = self.job.borrow().is_some();
        let exporting = self.export.borrow().is_some();
        let range = self.sheet_pages(offset);
        let pages = &self.document_pages[range.start as usize..range.end as usize];
        let first = pages[0] + 1;
        let mut caption = match self.mode.get() {
            NUpMode::One => self.look_caption(first, pages[pages.len() - 1] + 1, offset),
            mode => {
                let range = pages.iter().map(|page| (page + 1).to_string()).collect::<Vec<_>>().join(", ") + "쪽";
                format!("{} · {}쪽 모아 보기 · {}/{}장 · 문서 {range}",
                    self.stock.get().label(), mode.pages_per_sheet(), offset + 1, self.sheet_count())
            }
        };
        if loading { caption.push_str(" · 그리는 중"); }
        if exporting { caption = "PDF 사본을 저장하는 중입니다.".to_owned(); }
        else if let Some(notice) = self.export_notice.borrow().as_ref() {
            caption.clone_from(notice);
        }
        let caption: Vec<_> = caption.encode_utf16().chain([0]).collect();
        unsafe {
            SetDlgItemTextW(window, i32::from(PAGE_LABEL), PCWSTR(caption.as_ptr()))?;
            let _ = EnableWindow(control(window, PREVIOUS)?, !loading && !exporting && offset > 0);
            let _ = EnableWindow(control(window, NEXT)?, !loading && !exporting && offset + 1 < self.sheet_count());
            for (id, mode) in LAYOUTS {
                let _ = EnableWindow(control(window, id)?, !loading && !exporting && self.mode.get() != mode);
            }
            for (id, stock) in STOCKS {
                let selectable = !loading && !exporting && self.mode.get() != NUpMode::One && self.stock.get() != stock;
                let _ = EnableWindow(control(window, id)?, selectable);
            }
            for (id, margin, _) in MARGINS {
                let selectable = !loading && !exporting && self.mode.get() != NUpMode::One && self.margin.get() != margin;
                let _ = EnableWindow(control(window, id)?, selectable);
            }
            for (id, _) in EXTRA_BUTTONS {
                let button = control(window, id)?;
                let _ = EnableWindow(button, !exporting);
                let _ = InvalidateRect(Some(button), None, false);
            }
            let _ = EnableWindow(control(window, SAVE_COPY)?, !loading && !exporting);
            let _ = EnableWindow(control(window, PRINT_PREVIEW)?, !loading && !exporting);
            let _ = EnableWindow(control(window, SAVED_COPY)?, !exporting && self.saved_copy.borrow().is_some());
            let _ = EnableWindow(control(window, CLOSE)?, !exporting);
            let _ = InvalidateRect(Some(control(window, VIEWPORT)?), None, false);
        }
        Ok(())
    }

    fn draw(&self, window: HWND, item: &DRAWITEMSTRUCT) -> Result<(), PrintPreviewError> {
        if unsafe { FillRect(item.hDC, &item.rcItem, GetSysColorBrush(COLOR_APPWORKSPACE)) } == 0 {
            return Err(Error::from_thread().into());
        }
        let bitmap = self.bitmap.borrow();
        if let Some(page) = bitmap.as_ref() {
            if self.mode.get() == NUpMode::One && !self.look.get().plain() {
                self.draw_pages(item.hDC, item.rcItem, window_dpi(window), &page.rasters)?;
            } else {
                draw_sheet(item.hDC, item.rcItem, window_dpi(window), self.mode.get(), self.stock.get(), self.margin.get(), &page.rasters)?;
            }
            #[cfg(test)]
            self.painted.set(Some(self.offset.get()));
        }
        Ok(())
    }
}

fn render_sheet(pdf: &[u8], pages: &[u32], dpi: u32) -> Result<Vec<PrintRasterPage>, PrintRasterError> {
    if pages.is_empty() || pages.len() > view::MOST_PAGES {
        return Err(PrintRasterError::InvalidPageRange);
    }
    let mut rasters = Vec::with_capacity(pages.len());
    let mut remaining = if pages.len() == 1 { usize::MAX } else { MAX_PREVIEW_BYTES };
    let result = render_page_sequence(pdf, pages.iter().copied(), dpi, |page| {
        let Some(budget) = remaining.checked_sub(page.bgrx.len()) else { return ControlFlow::Break(()); };
        remaining = budget;
        rasters.push(page);
        ControlFlow::Continue(())
    });
    match result {
        Err(PrintRasterError::Cancelled) => Err(PrintRasterError::RasterTooLarge),
        Err(error) => Err(error),
        Ok(()) => Ok(rasters),
    }
}

fn window_dpi(window: HWND) -> u32 {
    match unsafe { GetDpiForWindow(window) } { 0 => BASE_DPI, dpi => dpi }
}

fn valid_raster(raster: &PrintRasterPage) -> bool {
    raster.width > 0 && i32::try_from(raster.width).is_ok()
        && raster.height > 0 && i32::try_from(raster.height).is_ok()
        && (raster.width as usize).checked_mul(4) == Some(raster.stride)
        && raster.stride.checked_mul(raster.height as usize) == Some(raster.bgrx.len())
}

fn fit_page(viewport: RECT, paper_width: f32, paper_height: f32, dpi: u32) -> Option<RECT> {
    if !paper_width.is_finite() || paper_width <= 0.0 || !paper_height.is_finite() || paper_height <= 0.0 {
        return None;
    }
    let margin = (8.0 * f64::from(dpi) / f64::from(BASE_DPI)).round() as i32;
    let padding = margin.checked_mul(2)?;
    let width = viewport.right.checked_sub(viewport.left)?.checked_sub(padding)?;
    let height = viewport.bottom.checked_sub(viewport.top)?.checked_sub(padding)?;
    if width <= 0 || height <= 0 { return None; }
    let (paper_width, paper_height) = (f64::from(paper_width), f64::from(paper_height));
    let scale = (f64::from(width) / paper_width).min(f64::from(height) / paper_height);
    let fitted_width = ((paper_width * scale).round() as i32).clamp(1, width);
    let fitted_height = ((paper_height * scale).round() as i32).clamp(1, height);
    let left = viewport.left.checked_add(margin)?.checked_add((width - fitted_width) / 2)?;
    let top = viewport.top.checked_add(margin)?.checked_add((height - fitted_height) / 2)?;
    Some(RECT { left, top, right: left.checked_add(fitted_width)?, bottom: top.checked_add(fitted_height)? })
}

fn draw_sheet(
    dc: HDC, viewport: RECT, dpi: u32, mode: NUpMode, stock: OutputSheet, margin: OutputMargin, rasters: &[PrintRasterPage],
) -> Result<(), PrintPreviewError> {
    if mode == NUpMode::One {
        let [raster] = rasters else { return Err(PrintPreviewError::InvalidLayout) };
        if let Some(placement) = fit_page(viewport, raster.source_width_dips, raster.source_height_dips, dpi) {
            draw_bitmap(dc, placement, raster)?;
        }
        return Ok(());
    }
    let size = stock.size();
    let Some(paper) = fit_page(viewport, size.width, size.height, dpi) else { return Ok(()) };
    let layout = preview_sheet_layout(PageRect {
        x: f64::from(paper.left),
        y: f64::from(paper.top),
        width: f64::from(paper.right - paper.left),
        height: f64::from(paper.bottom - paper.top),
    }, mode, stock, margin)
        .map_err(|_| PrintPreviewError::InvalidLayout)?;
    let sources: Vec<_> = rasters.iter().map(|page| NUpPage {
        page_index: page.index,
        size: NUpSize { width: f64::from(page.source_width_dips), height: f64::from(page.source_height_dips) },
    }).collect();
    let sheet = layout.layout_sheet(0, &sources).map_err(|_| PrintPreviewError::InvalidLayout)?;
    let paper = raster_rect(sheet.bounds);
    if unsafe { FillRect(dc, &paper, HBRUSH(GetStockObject(WHITE_BRUSH).0)) } == 0 {
        return Err(Error::from_thread().into());
    }
    for (placement, raster) in sheet.placements.iter().zip(rasters) {
        let target = raster_rect(placement.target);
        if target.left < target.right && target.top < target.bottom {
            draw_bitmap(dc, target, raster)?;
        }
    }
    Ok(())
}

fn preview_sheet_layout(bounds: PageRect, mode: NUpMode, stock: OutputSheet, margin: OutputMargin) -> Result<NUpLayout, crate::n_up::NUpError> {
    let size = stock.portrait();
    NUpLayout::with_outer_margin(bounds, NUpSize { width: size.width.into(), height: size.height.into() },
        stock.orientation(), mode, 16.0, margin.dips())
}

fn raster_rect(rect: PageRect) -> RECT {
    RECT {
        left: rect.x.round() as i32,
        top: rect.y.round() as i32,
        right: (rect.x + rect.width).round() as i32,
        bottom: (rect.y + rect.height).round() as i32,
    }
}

fn draw_bitmap(dc: HDC, placement: RECT, raster: &PrintRasterPage) -> WinResult<()> {
    let width = raster.width as i32;
    let height = raster.height as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let saved = SaveDC(dc);
        if saved == 0 { return Err(Error::from_thread()); }
        let result = if SetStretchBltMode(dc, HALFTONE) != 0 && SetBrushOrgEx(dc, 0, 0, None).as_bool() {
            let lines = StretchDIBits(dc, placement.left, placement.top, placement.right - placement.left,
                placement.bottom - placement.top, 0, 0, width, height, Some(raster.bgrx.as_ptr().cast()), &info,
                DIB_RGB_COLORS, SRCCOPY);
            if lines > 0 { Ok(()) } else { Err(Error::from_thread()) }
        } else { Err(Error::from_thread()) };
        let restored = RestoreDC(dc, saved);
        result?;
        if !restored.as_bool() { return Err(Error::from_thread()); }
    }
    Ok(())
}

fn control(window: HWND, id: u16) -> WinResult<HWND> { unsafe { GetDlgItem(Some(window), i32::from(id)) } }

/// Hangul's 미리 보기 takes over the editor window: cover the owner, put the commands in a
/// toolbar along the top with 닫기 at the right, and give the rest to the page.
fn fill_owner(window: HWND, state: &PreviewState) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetClientRect, GetWindow, GetWindowRect, SWP_NOZORDER, SetWindowPos};
    let Ok(owner) = (unsafe { GetWindow(window, GW_OWNER) }) else { return };
    let mut frame = RECT::default();
    if unsafe { GetWindowRect(owner, &mut frame) }.is_err() {
        return;
    }
    // Sit inside the editor as Hangul's preview mode does: no caption or border of its own,
    // below the editor's title row, over its ribbon and page.
    {
        use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SetWindowLongW, WS_CAPTION, WS_SYSMENU, WS_THICKFRAME, WS_DLGFRAME, WS_BORDER};
        let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
        let plain = style & !(WS_CAPTION.0 | WS_SYSMENU.0 | WS_THICKFRAME.0 | WS_DLGFRAME.0 | WS_BORDER.0);
        unsafe { SetWindowLongW(window, GWL_STYLE, plain as i32) };
        let ex = unsafe { GetWindowLongW(window, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE) } as u32;
        // WS_EX_DLGMODALFRAME draws the dialog's own frame; drop it too.
        unsafe { SetWindowLongW(window, windows::Win32::UI::WindowsAndMessaging::GWL_EXSTYLE, (ex & !0x0001) as i32) };
        let mut area = RECT::default();
        let _ = unsafe { GetClientRect(owner, &mut area) };
        let mut origin = windows::Win32::Foundation::POINT { x: area.left, y: area.top };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut origin) };
        let title = (crate::hangul_chrome::TITLE_ROW * window_dpi(owner) as f32 / 96.0).round() as i32;
        frame = RECT { left: origin.x, top: origin.y + title, right: origin.x + area.right, bottom: origin.y + area.bottom };
        let _ = unsafe {
            SetWindowPos(window, None, frame.left, frame.top, frame.right - frame.left, frame.bottom - frame.top,
                SWP_NOZORDER | SWP_FRAMECHANGED)
        };
    }
    for id in view::all_buttons().chain([CLOSE]) {
        if let Ok(button) = control(window, id) {
            use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetWindowLongW, SetWindowLongW};
            // BS_OWNERDRAW replaces the push button look.
            let style = unsafe { GetWindowLongW(button, GWL_STYLE) };
            unsafe { SetWindowLongW(button, GWL_STYLE, (style & !0xF) | 0xB) };
            view::take_keys(button);
        }
    }
    arrange_toolbar(window, state);
}

/// Places the buttons 모아 찍기's choice needs, hides the rest and gives what is left to the pages.
fn arrange_toolbar(window: HWND, state: &PreviewState) {
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, SW_HIDE, SW_SHOW, SWP_NOZORDER, SetWindowPos, ShowWindow};
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut client) };
    let dpi = window_dpi(window) as i32;
    let s = |value: i32| value * dpi / 96;
    // Hangul's preview ribbon: icon buttons with their label underneath on a white band.
    let (gap, height) = (s(2), s(62));
    let ids = view::toolbar_order(state.mode.get());
    for id in view::all_buttons() {
        if let Ok(button) = control(window, id) {
            let _ = unsafe { ShowWindow(button, if ids.contains(&id) { SW_SHOW } else { SW_HIDE }) };
        }
    }
    let close_width = s(56);
    let right_limit = client.right - gap * 2 - close_width;
    let (mut x, mut y) = (s(6), s(4));
    for id in ids {
        let Ok(button) = control(window, id) else { continue };
        let length = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(button) }.max(1) as usize;
        let mut text = vec![0_u16; length + 1];
        let read = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(button, &mut text) }.max(0) as usize;
        // Hangul syllables are about 12 pixels wide in the label font, Latin letters about 7.
        let label: i32 = String::from_utf16_lossy(&text[..read]).chars().map(|ch| if ch.is_ascii() { 7 } else { 12 }).sum();
        let width = (s(10) + s(label)).max(s(44));
        if x + width > right_limit && x > gap {
            x = gap;
            y += height + gap;
        }
        let _ = unsafe { SetWindowPos(button, None, x, y, width, height, SWP_NOZORDER) };
        x += width + gap;
    }
    if let Ok(close) = control(window, CLOSE) {
        let _ = unsafe { SetWindowPos(close, None, client.right - s(6) - close_width, s(4), close_width, height, SWP_NOZORDER) };
    }
    let top = y + height + s(6);
    let label = s(24);
    if let Ok(viewport) = control(window, VIEWPORT) {
        let _ = unsafe {
            SetWindowPos(viewport, None, 0, top, client.right, (client.bottom - top - label).max(0), SWP_NOZORDER)
        };
    }
    if let Ok(page) = control(window, PAGE_LABEL) {
        let _ = unsafe { SetWindowPos(page, None, gap * 2, client.bottom - label + s(4), client.right / 2, label - s(6), SWP_NOZORDER) };
    }
}

thread_local! {
    static TOOLBAR_PAINTER: std::cell::RefCell<Option<crate::hangul_chrome::ChromePainter>> = const { std::cell::RefCell::new(None) };
}

/// One preview toolbar button in the ribbon's style: icon above, label below.
fn draw_toolbar_button(window: HWND, item: &DRAWITEMSTRUCT, state: &PreviewState) {
    use crate::hangul_chrome::icons::{self, Icon};
    use crate::hangul_chrome::{Align, Font, Rect, rgb};
    let id = item.CtlID as u16;
    let icon = match id {
        PRINT_PREVIEW => Icon::Print,
        PREVIOUS => Icon::PreviousChange,
        NEXT => Icon::NextChange,
        ONE_UP => Icon::ViewPage,
        TWO_UP => Icon::ViewWidth,
        FOUR_UP => Icon::ViewFit,
        SAVE_COPY => Icon::PdfDocument,
        SAVED_COPY => Icon::Open,
        CLOSE => Icon::Reject,
        id if view::icon(id).is_some() => view::icon(id).unwrap_or(Icon::Preview),
        id if (MARGIN_FIRST..MARGIN_FIRST + MARGINS.len() as u16).contains(&id) => Icon::PageMargin,
        _ => Icon::EditPaper,
    };
    let disabled = item.itemState.0 & windows::Win32::UI::Controls::ODS_DISABLED.0 != 0;
    let pressed = item.itemState.0 & windows::Win32::UI::Controls::ODS_SELECTED.0 != 0 || state.look.get().chosen(id);
    let length = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(item.hwndItem) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(item.hwndItem, &mut buffer) }.max(0) as usize;
    let label = String::from_utf16_lossy(&buffer[..read]);
    let (width, height) = (item.rcItem.right - item.rcItem.left, item.rcItem.bottom - item.rcItem.top);
    TOOLBAR_PAINTER.with_borrow_mut(|painter| {
        if painter.is_none() {
            *painter = crate::hangul_chrome::ChromePainter::new().ok();
        }
        let Some(painter) = painter.as_mut() else { return };
        let _ = painter.paint(item.hDC, width, height, window_dpi(window), |canvas| {
            canvas.clear(rgb(255, 255, 255));
            if pressed {
                canvas.fill(Rect::new(0.0, 0.0, canvas.width, canvas.height), rgb(224, 223, 223));
            }
            icons::draw(canvas, icon, (canvas.width - 24.0) / 2.0, 6.0, 24.0, !disabled);
            let colour = if disabled { rgb(170, 170, 170) } else { rgb(34, 34, 34) };
            canvas.text(&label, Rect::new(0.0, 34.0, canvas.width, canvas.height - 4.0), Font::Label, Align::Center, colour);
        });
    });
}

fn close_dialog(window: HWND, result: isize) -> WinResult<()> {
    let _ = unsafe { KillTimer(Some(window), RENDER_TIMER) };
    unsafe { EndDialog(window, result) }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
    }
    let pointer = (unsafe { GetWindowLongPtrW(window, STATE) }) as *const PreviewState;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    let command = word.0 as u16;
    let result = match message {
        WM_INITDIALOG => {
            fill_owner(window, state);
            if unsafe { SetTimer(Some(window), RENDER_TIMER, 30, None) } == 0 {
                Err(Error::from_thread().into())
            } else {
                state.request(window, state.first_sheet(), state.desired_dpi(window))
            }
        }
        WM_TIMER if word.0 == RENDER_TIMER => state.poll(window),
        WM_COMMAND if word.0 >> 16 == 0 && matches!(command, PREVIOUS | NEXT) => state.navigate(window, command == NEXT),
        WM_COMMAND if word.0 >> 16 == 0 && matches!(command, ONE_UP | TWO_UP | FOUR_UP) => {
            let mode = match command { ONE_UP => NUpMode::One, TWO_UP => NUpMode::Two, _ => NUpMode::Four };
            state.change_layout(window, mode)
        }
        WM_COMMAND if word.0 >> 16 == 0 && command == PRINT_PREVIEW => state.print_document_pages(window),
        WM_COMMAND if word.0 >> 16 == 0 && command == SAVE_COPY => state.save_pdf_copy(window),
        WM_COMMAND if word.0 >> 16 == 0 && command == SAVED_COPY => state.show_saved_copy(window),
        WM_COMMAND if word.0 >> 16 == 0 && (STOCK_FIRST..STOCK_FIRST + STOCKS.len() as u16).contains(&command) => {
            state.change_stock(window, STOCKS[usize::from(command - STOCK_FIRST)].1)
        }
        WM_COMMAND if word.0 >> 16 == 0 && (MARGIN_FIRST..MARGIN_FIRST + MARGINS.len() as u16).contains(&command) => {
            state.change_margin(window, MARGINS[usize::from(command - MARGIN_FIRST)].1)
        }
        WM_COMMAND if word.0 >> 16 == 0 && view::is_view_command(command) => state.view_command(window, command),
        view::WM_MOUSEWHEEL => state.wheel(window, word),
        view::WM_LBUTTONDOWN | view::WM_MOUSEMOVE | view::WM_LBUTTONUP => state.hand(window, message, parameter),
        WM_CLOSE | WM_COMMAND if message == WM_CLOSE || command == CLOSE => {
            if state.export.borrow().is_some() { Ok(()) }
            else { close_dialog(window, CLOSE as isize).map_err(Into::into) }
        }
        WM_DRAWITEM if word.0 != usize::from(VIEWPORT) => {
            if let Some(item) = unsafe { (parameter.0 as *const DRAWITEMSTRUCT).as_ref() } {
                draw_toolbar_button(window, item, state);
            }
            return 1;
        }
        // A white band behind the toolbar, as Hangul's ribbon.
        0x0136 => return unsafe { windows::Win32::Graphics::Gdi::GetStockObject(windows::Win32::Graphics::Gdi::WHITE_BRUSH) }.0 as isize,
        WM_DRAWITEM if word.0 == usize::from(VIEWPORT) => {
            let item = parameter.0 as *const DRAWITEMSTRUCT;
            let Some(item) = (unsafe { item.as_ref() }) else { return 0 };
            state.draw(window, item)
        }
        _ => return 0,
    };
    if let Err(error) = result {
        state.failure.replace(Some(error));
        let _ = close_dialog(window, FAILED);
    }
    1
}

fn native_template() -> Vec<u32> {
    const STATIC: u16 = 0x0082;
    const BUTTON: u16 = 0x0080;
    const SS_OWNERDRAW: u32 = 13;
    let controls = [
        (PAGE_LABEL, STATIC, [10, 10, 251, 14], 0, ""),
        (SAVED_COPY, BUTTON, [264, 7, 78, 17], WS_TABSTOP.0, "저장 위치 확인"),
        (VIEWPORT, STATIC, [10, 29, 332, 213], SS_OWNERDRAW, ""),
        (PRINT_PREVIEW, BUTTON, [10, 318, 106, 17], WS_TABSTOP.0, "이 미리보기 인쇄"),
        (PREVIOUS, BUTTON, [10, 250, 48, 17], WS_TABSTOP.0, "이전"),
        (NEXT, BUTTON, [62, 250, 48, 17], WS_TABSTOP.0, "다음"),
        (ONE_UP, BUTTON, [122, 250, 36, 17], WS_TABSTOP.0, "1쪽"),
        (TWO_UP, BUTTON, [162, 250, 44, 17], WS_TABSTOP.0, "2쪽씩"),
        (FOUR_UP, BUTTON, [210, 250, 44, 17], WS_TABSTOP.0, "4쪽씩"),
        (SAVE_COPY, BUTTON, [258, 250, 48, 17], WS_TABSTOP.0, "PDF 사본"),
        (CLOSE, BUTTON, [310, 250, 32, 17], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let count = (controls.len() + STOCKS.len() + MARGINS.len() + EXTRA_BUTTONS.len()) as u16;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, count, 0, 0, 352, 345, 0, 0];
    units.extend("인쇄 미리보기".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    let stock_controls = STOCKS.into_iter().enumerate().map(|(index, (id, stock))| {
        (id, BUTTON, [10 + 82 * index as u16, 273, 78, 17], WS_TABSTOP.0, stock.label())
    });
    let margin_controls = MARGINS.into_iter().enumerate().map(|(index, (id, _, label))| {
        (id, BUTTON, [10 + 110 * index as u16, 296, 104, 17], WS_TABSTOP.0, label)
    });
    let extra_controls = EXTRA_BUTTONS.into_iter().map(|(id, label)| (id, BUTTON, [0, 0, 10, 10], WS_TABSTOP.0, label));
    for (id, class, bounds, style, text) in controls.into_iter().chain(stock_controls).chain(margin_controls).chain(extra_controls) {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::io::Write;
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetPixel, HGDIOBJ, SelectObject,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GW_OWNER, GWLP_USERDATA, GetDlgItemTextW,
        GetWindow, PostQuitMessage, SendMessageW, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    const UI_TEST: &str = "print_preview::tests::owned_preview_navigates_a_real_two_page_pdf";
    const CHILD: &str = "JUEONY_PRINT_PREVIEW_SMOKE_CHILD";
    const DRIVER_TIMER: usize = 92;

    #[test]
    fn viewport_keeps_portrait_and_landscape_ratios_with_dpi_scaled_padding() {
        let viewport = RECT { left: 0, top: 0, right: 400, bottom: 400 };
        assert_eq!(fit_page(viewport, 200.0, 400.0, 96), Some(RECT { left: 104, top: 8, right: 296, bottom: 392 }));
        assert_eq!(fit_page(viewport, 200.0, 400.0, 192), Some(RECT { left: 108, top: 16, right: 292, bottom: 384 }));
        assert_eq!(fit_page(viewport, 400.0, 200.0, 96), Some(RECT { left: 8, top: 104, right: 392, bottom: 296 }));
        assert!(fit_page(RECT { right: 7, ..viewport }, 200.0, 200.0, 96).is_none());
        assert!(fit_page(RECT { left: i32::MIN, right: i32::MAX, ..viewport }, 200.0, 200.0, 96).is_none());
        assert!(fit_page(viewport, f32::NAN, 200.0, 96).is_none());
        assert!(fit_page(viewport, 200.0, 0.0, 96).is_none());
    }

    #[test]
    fn real_winrt_raster_renders_only_the_requested_page_and_validates_boundaries() {
        let pdf = synthetic_pdf();
        let first = render_sheet(&pdf, &[0], 96).unwrap().remove(0);
        let last = render_sheet(&pdf, &[1], 144).unwrap().remove(0);
        assert!(valid_raster(&first) && valid_raster(&last));
        assert_eq!((first.index, first.width, first.height), (0, 240, 480));
        assert_eq!((last.index, last.width, last.height), (1, 720, 360));
        assert_eq!(center_color(&first), [0, 0, 255]);
        assert_eq!(center_color(&last), [255, 0, 0]);
        let group = render_sheet(&pdf, &[0, 1], 96).unwrap();
        assert_eq!(group.iter().map(center_color).collect::<Vec<_>>(), [[0, 0, 255], [255, 0, 0]]);
        assert_four_up_pixels(&group);
        let reversed = render_sheet(&pdf, &[1, 0], 96).unwrap();
        assert!(reversed.iter().map(center_color).eq([[255, 0, 0], [0, 0, 255]]));
        assert!(matches!(render_sheet(&pdf, &[0, 2], 96), Err(PrintRasterError::InvalidPageRange)));
        assert!(matches!(render_sheet(&pdf, &[], 96), Err(PrintRasterError::InvalidPageRange)));
        assert!(render_sheet(b"invalid PDF fixture", &[0], 96).is_err());
        assert!(matches!(show_print_preview(HWND::default(), pdf, vec![0, 1]), Err(PrintPreviewError::InvalidOwner)));
    }

    fn assert_four_up_pixels(group: &[PrintRasterPage]) {
        let viewport = RECT { left: 0, top: 0, right: 400, bottom: 400 };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 400, biHeight: -400,
                biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid());
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let original = SelectObject(dc, HGDIOBJ(bitmap.0));
            assert!(!original.is_invalid());
            let result = draw_sheet(dc, viewport, BASE_DPI, NUpMode::Four, OutputSheet::default(), OutputMargin::default(), group);
            let pixels = [(130, 100), (270, 100), (130, 295), (270, 295)]
                .map(|(x, y)| GetPixel(dc, x, y).0);
            let _ = SelectObject(dc, original);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(dc);
            result.unwrap();
            assert_eq!(pixels, [0x0000ff, 0xff0000, 0xffffff, 0xffffff]);
        }
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn owned_preview_navigates_a_real_two_page_pdf() {
        run_preview_child(UI_TEST, PreviewTest::Navigate);
    }

    #[test]
    #[ignore = "requires Windows Microsoft Print to PDF; no spool submission"]
    fn one_up_preview_native_print_dialog_returns_approval_without_spooling() {
        run_preview_child("print_preview::tests::one_up_preview_native_print_dialog_returns_approval_without_spooling", PreviewTest::ApproveOneUp);
    }

    #[test]
    #[ignore = "explicitly submits one synthetic job to Microsoft Print to PDF"]
    fn one_up_preview_saves_through_microsoft_print_to_pdf() {
        run_preview_child("print_preview::tests::one_up_preview_saves_through_microsoft_print_to_pdf", PreviewTest::SaveOneUp);
    }

    #[test]
    #[ignore = "requires the Microsoft Print to PDF dialog; stops before submission"]
    fn two_up_preview_approves_one_composed_sheet_in_preview_order() {
        run_preview_child("print_preview::tests::two_up_preview_approves_one_composed_sheet_in_preview_order", PreviewTest::ApproveTwoUp);
    }

    #[test]
    #[ignore = "explicitly submits one imposed synthetic sheet to Microsoft Print to PDF"]
    fn two_up_preview_saves_one_sheet_through_microsoft_print_to_pdf() {
        run_preview_child("print_preview::tests::two_up_preview_saves_one_sheet_through_microsoft_print_to_pdf", PreviewTest::SaveTwoUp);
    }

    #[test]
    #[ignore = "requires Microsoft Print to PDF configured for portrait A4"]
    fn imposed_preview_rejects_mismatched_stock_before_submission() {
        run_preview_child("print_preview::tests::imposed_preview_rejects_mismatched_stock_before_submission", PreviewTest::RejectMismatchedStock);
    }

    #[test]
    #[ignore = "explicitly submits one four-up synthetic sheet to Microsoft Print to PDF"]
    fn four_up_preview_saves_one_sheet_through_microsoft_print_to_pdf() {
        run_preview_child("print_preview::tests::four_up_preview_saves_one_sheet_through_microsoft_print_to_pdf", PreviewTest::SaveFourUp);
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PreviewTest { Navigate, ApproveOneUp, SaveOneUp, ApproveTwoUp, SaveTwoUp, SaveFourUp, RejectMismatchedStock }

    fn run_preview_child(test: &str, action: PreviewTest) {
        if env::var_os(CHILD).is_some() {
            use std::ffi::c_void;
            use windows::Win32::Foundation::HANDLE;
            windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
                mode: *const c_void, flags: u32, access: u32, attrs: *const c_void) -> HANDLE);
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            let name = format!("Jueony-G127-{}", std::process::id()).encode_utf16().chain([0]).collect::<Vec<_>>();
            let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(),
                std::ptr::null(), 0, 0x0087, std::ptr::null()) };
            assert!(!desktop.is_invalid());
            assert!(unsafe { SetThreadDesktop(desktop) }.as_bool());
            // Keep the handle until child exit, when WinRT can no longer hold desktop references.
            if action != PreviewTest::Navigate {
                exercise_native_print_dialog(action);
            } else if env::var_os("JUEONY_G127_PREVIEW_DIR").is_some() {
                let root = std::path::PathBuf::from(env::var_os("JUEONY_G127_PREVIEW_DIR").unwrap());
                for stock in ["a4-portrait", "a4-landscape", "letter-portrait", "letter-landscape"] {
                    for format in ["hwp", "hwpx"] {
                        let source = std::fs::read(root.join(format!("{stock}.{format}"))).unwrap();
                        let mut editor = jueony_editor_native::open();
                        let version = editor.open_document(&source).unwrap();
                        let pdf = editor.preview_pdf_pages(version, &[4, 2]).unwrap();
                        exercise_modal(pdf, false);
                        println!("{stock} {format}: actual preview painted 1-, 2-, and 4-up");
                    }
                }
            } else {
                exercise_modal(synthetic_pdf(), true);
            }
            return;
        }
        let mut child = TestChild(Command::new(env::current_exe().unwrap())
            .args(["--exact", test, "--ignored", "--nocapture"])
            .env(CHILD, "1").spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(50);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "the print preview child failed: {status}");
                return;
            }
            assert!(Instant::now() < deadline, "the print preview child timed out");
            thread::sleep(Duration::from_millis(25));
        }
    }

    struct NativePrintDriver {
        start: Instant,
        preview: Cell<Option<HWND>>,
        mode: NUpMode,
        stock: OutputSheet,
        phase: Cell<u8>,
    }

    fn exercise_native_print_dialog(action: PreviewTest) {
        let owner = Owner(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Native print approval test"),
                WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None)
        }.unwrap());
        let mode = match action {
            PreviewTest::SaveFourUp => NUpMode::Four,
            PreviewTest::ApproveTwoUp | PreviewTest::SaveTwoUp | PreviewTest::RejectMismatchedStock => NUpMode::Two,
            _ => NUpMode::One,
        };
        let stock = if action == PreviewTest::RejectMismatchedStock { OutputSheet::LetterLandscape } else { OutputSheet::A4Portrait };
        let driver = NativePrintDriver { start: Instant::now(), preview: Cell::new(None), mode, stock, phase: Cell::new(0) };
        unsafe {
            SetWindowLongPtrW(owner.0, GWLP_USERDATA, (&raw const driver) as isize);
            assert_ne!(SetTimer(Some(owner.0), DRIVER_TIMER, 25, Some(drive_native_print)), 0);
        }
        let document_pages = if mode == NUpMode::Four { vec![4, 2, 1, 0] } else { vec![4, 2] };
        let pdf = synthetic_color_pdf(mode == NUpMode::Four);
        let result = show_print_preview(owner.0, pdf.clone(), document_pages.clone());
        unsafe {
            let _ = KillTimer(Some(owner.0), DRIVER_TIMER);
            SetWindowLongPtrW(owner.0, GWLP_USERDATA, 0);
        }
        assert_eq!(driver.phase.get(), 5, "native print dialog did not finish");
        let (approved_pdf, settings, layout) = result.unwrap().expect("native Print action returned no approval");
        assert_eq!(settings.device_name_for_test(), "Microsoft Print to PDF");
        assert_eq!(settings.pages(), if mode == NUpMode::One { 0..2 } else { 0..1 });
        assert_eq!(approved_pdf.as_slice(), pdf.as_slice());
        assert!(unsafe { IsWindowEnabled(owner.0) }.as_bool());
        println!("approved virtual device and unchanged PDF: sheets {:?}, zero-based document order {document_pages:?}", settings.pages());
        if mode != NUpMode::One {
            assert!(layout.mode == mode && layout.stock == stock && layout.margin == OutputMargin::HalfInch);
            assert!(layout.compose_selected_sheets(&approved_pdf, 1..2).is_err());
            let (sheets, stock) = layout.compose_selected_sheets(&approved_pdf, settings.pages()).unwrap().unwrap();
            let size = layout.stock.size();
            assert_eq!(stock, (size.width, size.height));
            let bounds = PageRect { x: 0.0, y: 0.0, width: size.width.into(), height: size.height.into() };
            let grid = preview_sheet_layout(bounds, layout.mode, layout.stock, layout.margin).unwrap();
            let mut rendered = 0;
            crate::print_raster::render_pages(&sheets, 0..1, 96, |page| {
                assert_eq!((page.width, page.height), if layout.stock == OutputSheet::A4Portrait { (794, 1123) } else { (1056, 816) });
                let colors = [
                    (0, 240.0, 480.0, [0, 0, 255]), (1, 480.0, 240.0, [255, 0, 0]),
                    (2, 240.0, 480.0, [0, 255, 0]), (3, 480.0, 240.0, [0, 255, 255]),
                ];
                for (slot, width, height, color) in colors.into_iter().take(mode.pages_per_sheet() as usize) {
                    let placement = grid.place_page(slot, NUpPage { page_index: slot as u32, size: NUpSize { width, height } }).unwrap();
                    let rect = placement.target;
                    let x = (rect.x + rect.width / 2.0) as usize;
                    let y = (rect.y + rect.height / 2.0) as usize;
                    let at = y * page.stride + x * 4;
                    assert_eq!(&page.bgrx[at..at + 3], &color);
                }
                rendered += 1;
                ControlFlow::Continue(())
            }).unwrap();
            assert_eq!(rendered, 1);
        }
        if matches!(action, PreviewTest::SaveOneUp | PreviewTest::SaveTwoUp | PreviewTest::SaveFourUp | PreviewTest::RejectMismatchedStock) {
            save_virtual_print_output(approved_pdf, settings, layout, action == PreviewTest::RejectMismatchedStock);
        }
    }

    fn save_virtual_print_output(
        pdf: Arc<Vec<u8>>, settings: PrintSettings, layout: ApprovedPreviewLayout, mismatch: bool,
    ) {
        let directory = std::path::PathBuf::from(env::var_os("JUEONY_NR07_VIRTUAL_PRINT_OUTPUT")
            .expect("supply a new, empty verification directory"));
        assert!(directory.is_absolute());
        assert!(std::fs::read_dir(&directory).unwrap().next().is_none());
        let output = directory.join("microsoft-print-to-pdf.pdf");
        let count = settings.pages().len() as u32;
        let worker = crate::print_workflow::start_virtual_preview_output_for_test(pdf, settings, layout,
            format!("Jueony NR-07 synthetic {}", std::process::id()), output.clone()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        while !worker.is_finished() {
            assert!(Instant::now() < deadline, "virtual printer worker did not finish");
            thread::sleep(Duration::from_millis(25));
        }
        let result = worker.join().unwrap();
        if mismatch {
            assert!(matches!(result, Err(crate::print_workflow::PrintWorkflowError::PreviewLayout(message))
                if message == "프린터의 용지 크기와 방향을 미리보기와 같게 설정하세요."));
            assert!(!output.exists());
            println!("mismatched preview stock rejected before starting a GDI job");
            return;
        }
        let queued = result.unwrap();
        assert_eq!((queued.pages, queued.sheets, queued.clipped_pages), (count, count, 0));
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if std::fs::read(&output).is_ok_and(|bytes| bytes.starts_with(b"%PDF-") && bytes.trim_ascii_end().ends_with(b"%%EOF")) {
                break;
            }
            assert!(Instant::now() < deadline, "virtual printer did not finish writing its PDF");
            thread::sleep(Duration::from_millis(25));
        }
        println!("saved virtual job {}: {} pages, {} sheets, {} clipped", queued.id, queued.pages, queued.sheets, queued.clipped_pages);
    }

    unsafe extern "system" fn drive_native_print(owner: HWND, _: u32, timer: usize, _: u32) {
        use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, IDCANCEL, IDOK, PostMessageW};
        let pointer = unsafe { GetWindowLongPtrW(owner, GWLP_USERDATA) } as *const NativePrintDriver;
        let Some(driver) = (unsafe { pointer.as_ref() }) else { return; };
        let popup = |parent| unsafe { GetWindow(parent, GW_ENABLEDPOPUP) }.ok()
            .filter(|&window| window != parent && unsafe { GetWindow(window, GW_OWNER) }.ok() == Some(parent));
        let click = |button| unsafe { PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0)) }.is_ok();
        let preview = driver.preview.get().or_else(|| {
            let window = popup(owner).filter(|&window| control(window, PRINT_PREVIEW).is_ok())?;
            driver.preview.set(Some(window));
            Some(window)
        });
        if driver.start.elapsed() >= Duration::from_secs(20) {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let Some(preview) = preview {
                if let Some(native) = popup(preview) {
                    let _ = unsafe { PostMessageW(Some(native), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
                let _ = unsafe { PostMessageW(Some(preview), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            } else {
                unsafe { PostQuitMessage(1) };
            }
            return;
        }
        let Some(preview) = preview else { return; };
        let phase = driver.phase.get();
        if matches!(phase, 1 | 4) {
            let Some(native) = popup(preview) else { return; };
            if unsafe { IsWindowEnabled(preview) }.as_bool()
                || unsafe { GetDlgItem(Some(native), IDCANCEL.0) }.is_err()
                || unsafe { GetDlgItem(Some(native), IDOK.0) }.is_err()
            {
                return;
            }
            let id = if phase == 1 { IDCANCEL } else { IDOK };
            if unsafe { GetDlgItem(Some(native), id.0) }.is_ok_and(click) {
                driver.phase.set(phase + 1);
                println!("clicked native PrintDlgExW {}", if phase == 1 { "Cancel" } else { "Print" });
            }
            return;
        }
        if phase == 5 || !unsafe { IsWindowEnabled(preview) }.as_bool() { return; }
        let pointer = (unsafe { GetWindowLongPtrW(preview, STATE) }) as *const PreviewState;
        let Some(state) = (unsafe { pointer.as_ref() }) else { return; };
        if phase == 2 {
            if state.approved_print.borrow().is_some() {
                send_command(preview, CLOSE);
            } else if control(preview, match driver.mode { NUpMode::One => NEXT, NUpMode::Two => TWO_UP, NUpMode::Four => FOUR_UP }).is_ok_and(click) {
                driver.phase.set(3);
            }
            return;
        }
        if phase == 3 && driver.mode != NUpMode::One && state.painted.get() == Some(0) {
            if state.stock.get() != driver.stock {
                if let Some((id, _)) = STOCKS.iter().find(|(_, stock)| *stock == driver.stock) {
                    let _ = control(preview, *id).is_ok_and(click);
                }
                return;
            }
            if state.margin.get() != OutputMargin::HalfInch {
                let _ = control(preview, MARGIN_FIRST + 1).is_ok_and(click);
                return;
            }
        }
        let (offset, expected) = if phase == 0 {
            (0, if driver.mode == NUpMode::Four { "문서 5쪽 (1/4)" } else { "문서 5쪽 (1/2)" })
        } else if driver.mode == NUpMode::Four {
            (0, "A4 세로 · 4쪽 모아 보기 · 1/1장 · 문서 5, 3, 2, 1쪽")
        } else if driver.mode == NUpMode::Two {
            (0, if driver.stock == OutputSheet::A4Portrait {
                "A4 세로 · 2쪽 모아 보기 · 1/1장 · 문서 5, 3쪽"
            } else { "Letter 가로 · 2쪽 모아 보기 · 1/1장 · 문서 5, 3쪽" })
        } else {
            (1, "문서 3쪽 (2/2)")
        };
        if state.painted.get() != Some(offset) { return; }
        let mut label = [0; 64];
        let len = unsafe { GetDlgItemTextW(preview, i32::from(PAGE_LABEL), &mut label) } as usize;
        if label.get(..len).is_some_and(|actual| actual.iter().copied().eq(expected.encode_utf16()))
            && control(preview, PRINT_PREVIEW).is_ok_and(|button| {
                unsafe { IsWindowEnabled(button) }.as_bool() && click(button)
            })
        {
            driver.phase.set(phase + 1);
        }
    }

    fn exercise_modal(pdf: Vec<u8>, color_fixture: bool) {
        let owner = Owner(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Print preview test owner"),
                WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None)
        }.unwrap());
        let driver = Driver {
            phase: Cell::new(0), failure: Cell::new(None), start: Instant::now(), color_fixture,
            #[cfg(feature = "native-isolated-desktop-tests")]
            saved_copy: RefCell::new(None),
        };
        assert!(matches!(show_print_preview(owner.0, Vec::new(), vec![]), Err(PrintPreviewError::InvalidRange)));
        unsafe {
            SetWindowLongPtrW(owner.0, GWLP_USERDATA, (&raw const driver) as isize);
            assert_ne!(SetTimer(Some(owner.0), DRIVER_TIMER, 25, Some(drive_modal)), 0);
        }
        let result = if color_fixture {
            show_print_preview(owner.0, pdf, vec![2, 3])
        } else {
            show_print_preview(owner.0, pdf, vec![4, 2])
        };
        unsafe {
            let _ = KillTimer(Some(owner.0), DRIVER_TIMER);
            SetWindowLongPtrW(owner.0, GWLP_USERDATA, 0);
        }
        assert_eq!(driver.failure.get(), None);
        result.unwrap();
        assert_eq!(driver.phase.get(), 6);
        assert!(unsafe { IsWindowEnabled(owner.0) }.as_bool());
    }

    struct Driver {
        phase: Cell<u8>,
        failure: Cell<Option<&'static str>>,
        start: Instant,
        color_fixture: bool,
        #[cfg(feature = "native-isolated-desktop-tests")]
        saved_copy: RefCell<Option<tempfile::TempDir>>,
    }

    unsafe extern "system" fn drive_modal(owner: HWND, _: u32, timer: usize, _: u32) {
        let driver = unsafe { GetWindowLongPtrW(owner, GWLP_USERDATA) } as *const Driver;
        let Some(driver) = (unsafe { driver.as_ref() }) else { return };
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&window| window != owner)
            .filter(|&window| unsafe { GetWindow(window, GW_OWNER) }.ok() == Some(owner))
            .filter(|&window| control(window, VIEWPORT).is_ok() && control(window, PAGE_LABEL).is_ok());
        if driver.start.elapsed() >= Duration::from_secs(15) {
            driver.failure.set(Some("preview did not draw a requested page"));
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let Some(dialog) = dialog {
                send_command(dialog, CLOSE);
            } else {
                unsafe { PostQuitMessage(1) };
            }
            return;
        }
        let Some(dialog) = dialog else { return };
        if let Err(error) = check_phase(owner, dialog, driver) {
            driver.failure.set(Some(error));
            let _ = unsafe { KillTimer(Some(owner), timer) };
            send_command(dialog, CLOSE);
        }
    }

    fn check_phase(owner: HWND, dialog: HWND, driver: &Driver) -> Result<(), &'static str> {
        let pointer = (unsafe { GetWindowLongPtrW(dialog, STATE) }) as *const PreviewState;
        let Some(state) = (unsafe { pointer.as_ref() }) else { return Ok(()) };
        let phase = driver.phase.get();
        if phase == u8::MAX { return Ok(()); } // Nested Shell save dialog.
        let offset = u32::from(phase == 1);
        if state.painted.get() != Some(offset) { return Ok(()); }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if phase == 4 && driver.color_fixture && driver.saved_copy.borrow().is_some() {
            if state.export.borrow().is_some() { return Ok(()); }
            let directory = driver.saved_copy.borrow();
            let pdf = std::fs::read(directory.as_ref().unwrap().path().join("saved.pdf"))
                .map_err(|_| "accepted PDF copy was not written")?;
            if !pdf.starts_with(b"%PDF-") { return Err("accepted PDF copy is invalid"); }
            if !pdf.windows(b"/MediaBox [0 0 792 612]".len()).any(|window| window == b"/MediaBox [0 0 792 612]") {
                return Err("saved PDF did not use the selected Letter landscape sheet");
            }
            driver.phase.set(phase + 1);
            send_command(dialog, ONE_UP);
            return Ok(());
        }
        let (first, second) = if driver.color_fixture { (3, 4) } else { (5, 3) };
        let expected = match phase {
            1 => format!("문서 {second}쪽 (2/2)"),
            3 | 4 => {
                let stock = if cfg!(feature = "native-isolated-desktop-tests") && driver.color_fixture && phase == 4 {
                    "Letter 가로"
                } else { "A4 세로" };
                format!("{stock} · {}쪽 모아 보기 · 1/1장 · 문서 {first}, {second}쪽", if phase == 3 { 2 } else { 4 })
            }
            _ => format!("문서 {first}쪽 (1/2)"),
        };
        let mut label = [0; 64];
        let length = unsafe { GetDlgItemTextW(dialog, i32::from(PAGE_LABEL), &mut label) } as usize;
        if !label.get(..length).is_some_and(|label| label.iter().copied().eq(expected.encode_utf16())) {
            return Err("preview label does not identify the selected document page");
        }
        let previous = control(dialog, PREVIOUS).map_err(|_| "missing previous button")?;
        let next = control(dialog, NEXT).map_err(|_| "missing next button")?;
        if unsafe { IsWindowEnabled(owner) }.as_bool()
            || unsafe { IsWindowEnabled(previous) }.as_bool() != (offset == 1)
            || unsafe { IsWindowEnabled(next) }.as_bool() != (offset == 0 && !matches!(phase, 3 | 4))
        {
            return Err("the modal owner or page-boundary buttons have the wrong state");
        }
        send_command(dialog, if offset == 0 { PREVIOUS } else { NEXT });
        if state.offset.get() != offset || state.job.borrow().is_some() {
            return Err("an out-of-range navigation command moved the preview");
        }
        if matches!(phase, 3 | 4) {
            if !unsafe { IsWindowEnabled(control(dialog, SAVE_COPY).map_err(|_| "missing PDF copy button")?) }.as_bool() {
                return Err("PDF copy should be available for imposed preview");
            }
            let bitmap = state.bitmap.borrow();
            let Some(displayed) = bitmap.as_ref() else { return Err("missing imposed sheet") };
            if driver.color_fixture && !displayed.rasters.iter().map(center_color).eq([[0, 0, 255], [255, 0, 0]]) {
                return Err("the source pages did not retain order and color on the imposed sheet");
            }
            if !driver.color_fixture {
                let [first, second] = displayed.rasters.as_slice() else { return Err("missing source pages") };
                let ink = |page: &PrintRasterPage| page.bgrx.chunks_exact(4).filter(|pixel| pixel[0] < 128).count();
                let (first_ink, second_ink) = (ink(first), ink(second));
                if (first.index, second.index) != (0, 1) || second_ink == 0 || first_ink <= second_ink {
                    return Err("the two source labels did not retain their order on the imposed sheet");
                }
            }
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if phase == 3 && driver.color_fixture {
            send_command(dialog, STOCK_FIRST + 3);
            send_command(dialog, MARGIN_FIRST + 1);
            if state.stock.get() != OutputSheet::LetterLandscape || state.job.borrow().is_some() {
                return Err("paper selection did not update the rendered sheet");
            }
            if state.margin.get() != OutputMargin::HalfInch {
                return Err("margin selection did not update the rendered sheet");
            }
            let scratch = tempfile::tempdir().map_err(|_| "could not create synthetic PDF directory")?;
            let path = scratch.path().join("cancelled.pdf");
            crate::file_dialog::modal_test::PDF_SAVE_REQUEST.set(Some((path.clone(), true)));
            driver.phase.set(u8::MAX);
            send_command(dialog, SAVE_COPY);
            driver.phase.set(phase);
            if crate::file_dialog::modal_test::PDF_SAVE_REQUEST.take().is_some()
                || crate::file_dialog::modal_test::take_hook_failure().is_some()
                || path.exists() || state.export.borrow().is_some()
                || state.stock.get() != OutputSheet::LetterLandscape
                || state.margin.get() != OutputMargin::HalfInch
            {
                return Err("cancelled PDF copy started an export or created a file");
            }
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if phase == 4 && driver.color_fixture {
            let scratch = tempfile::tempdir().map_err(|_| "could not create synthetic PDF directory")?;
            let path = scratch.path().join("saved.pdf");
            crate::file_dialog::modal_test::PDF_SAVE_REQUEST.set(Some((path, false)));
            driver.phase.set(u8::MAX);
            send_command(dialog, SAVE_COPY);
            driver.phase.set(phase);
            if crate::file_dialog::modal_test::PDF_SAVE_REQUEST.take().is_some() || state.export.borrow().is_none()
                || crate::file_dialog::modal_test::take_hook_failure().is_some()
            {
                return Err("accepted PDF copy did not start an export");
            }
            driver.saved_copy.replace(Some(scratch));
            return Ok(());
        }
        driver.phase.set(phase + 1);
        send_command(dialog, match phase {
            0 => NEXT, 1 => PREVIOUS, 2 => TWO_UP, 3 => FOUR_UP, 4 => ONE_UP, _ => CLOSE,
        });
        Ok(())
    }

    fn send_command(dialog: HWND, command: u16) {
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(command))), Some(LPARAM(0))) };
    }

    fn center_color(page: &PrintRasterPage) -> [u8; 3] {
        let offset = (page.height as usize / 2) * page.stride + (page.width as usize / 2) * 4;
        page.bgrx[offset..offset + 3].try_into().unwrap()
    }

    fn synthetic_pdf() -> Vec<u8> {
        synthetic_color_pdf(false)
    }

    fn synthetic_color_pdf(four: bool) -> Vec<u8> {
        let pages = [
            (180, 360, "1 0 0"), (360, 180, "0 0 1"),
            (180, 360, "0 1 0"), (360, 180, "1 1 0"),
        ];
        let pages = &pages[..if four { 4 } else { 2 }];
        let kids = (3..3 + pages.len()).map(|id| format!("{id} 0 R")).collect::<Vec<_>>().join(" ");
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()),
        ];
        for (index, &(width, height, _)) in pages.iter().enumerate() {
            let stream = 3 + pages.len() + index;
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << >> /Contents {stream} 0 R >>"));
        }
        for &(width, height, color) in pages {
            let fill = format!("{color} rg 0 0 {width} {height} re f\n");
            objects.push(format!("<< /Length {} >>\nstream\n{fill}endstream", fill.len()));
        }
        let mut bytes = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            write!(bytes, "{} 0 obj\n{object}\nendobj\n", index + 1).unwrap();
        }
        let xref = bytes.len();
        let size = offsets.len() + 1;
        write!(bytes, "xref\n0 {size}\n0000000000 65535 f \n").unwrap();
        for offset in offsets { writeln!(bytes, "{offset:010} 00000 n ").unwrap(); }
        write!(bytes, "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").unwrap();
        bytes
    }

    struct Owner(HWND);

    impl Drop for Owner {
        fn drop(&mut self) { let _ = unsafe { DestroyWindow(self.0) }; }
    }

    struct TestChild(Child);

    impl Drop for TestChild {
        fn drop(&mut self) {
            if !matches!(self.0.try_wait(), Ok(Some(_))) {
                let _ = self.0.kill();
                let deadline = Instant::now() + Duration::from_secs(5);
                while Instant::now() < deadline && !matches!(self.0.try_wait(), Ok(Some(_))) {
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
    }
}
