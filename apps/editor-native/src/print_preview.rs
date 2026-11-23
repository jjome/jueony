use std::cell::{Cell, RefCell};
use std::fmt;
use std::io;
use std::ops::{ControlFlow, Range};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, COLOR_APPWORKSPACE, DIB_RGB_COLORS, FillRect,
    GetSysColorBrush, HALFTONE, HDC, InvalidateRect, RestoreDC, SRCCOPY, SaveDC, SetBrushOrgEx,
    SetStretchBltMode, StretchDIBits,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowThreadProcessId, IDCANCEL, KillTimer,
    SetDlgItemTextW, SetTimer, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG, WM_TIMER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE,
};
use windows::core::{Error, PCWSTR, Result as WinResult};

use crate::print_raster::{PrintRasterError, PrintRasterPage, render_pages};

const PREVIOUS: u16 = 580;
const NEXT: u16 = 581;
const PAGE_LABEL: u16 = 582;
const VIEWPORT: u16 = 583;
const CLOSE: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 1;
const RENDER_TIMER: usize = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const BASE_DPI: u32 = 96;
const MAX_RENDER_DPI: u32 = 192;

#[derive(Debug)]
pub(crate) enum PrintPreviewError {
    InvalidOwner,
    InvalidRange,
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

/// The owned PDF starts with the first approved document page of this zero-based range.
pub(crate) fn show_print_preview(
    owner: HWND, pdf: Vec<u8>, document_pages: Range<u32>,
) -> Result<(), PrintPreviewError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(PrintPreviewError::InvalidOwner);
    }
    if document_pages.is_empty() {
        return Err(PrintPreviewError::InvalidRange);
    }
    let state = PreviewState {
        pdf: Arc::new(pdf),
        document_pages,
        offset: Cell::new(0),
        job: RefCell::new(None),
        bitmap: RefCell::new(None),
        failure: RefCell::new(None),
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
    if result != CLOSE as isize {
        return Err(PrintPreviewError::Windows(Error::from_thread()));
    }
    Ok(())
}

struct PageJob {
    dpi: u32,
    thread: JoinHandle<Result<PrintRasterPage, PrintRasterError>>,
}

struct DisplayedPage {
    dpi: u32,
    raster: PrintRasterPage,
}

struct PreviewState {
    pdf: Arc<Vec<u8>>,
    document_pages: Range<u32>,
    offset: Cell<u32>,
    job: RefCell<Option<PageJob>>,
    bitmap: RefCell<Option<DisplayedPage>>,
    failure: RefCell<Option<PrintPreviewError>>,
    #[cfg(test)]
    painted: Cell<Option<u32>>,
}

impl PreviewState {
    fn count(&self) -> u32 { self.document_pages.end - self.document_pages.start }

    fn request(&self, window: HWND, offset: u32, dpi: u32) -> Result<(), PrintPreviewError> {
        let pdf = self.pdf.clone();
        let count = self.count();
        self.bitmap.borrow_mut().take();
        #[cfg(test)]
        self.painted.set(None);
        // The worker owns its input reference. It never retains or calls the window handle.
        let thread = thread::Builder::new().name("jueony-print-preview".into())
            .spawn(move || render_one(&pdf, offset, count, dpi))
            .map_err(PrintPreviewError::Worker)?;
        self.offset.set(offset);
        self.job.replace(Some(PageJob { dpi, thread }));
        self.refresh(window)?;
        Ok(())
    }

    fn poll(&self, window: HWND) -> Result<(), PrintPreviewError> {
        let finished = self.job.borrow().as_ref().is_some_and(|job| job.thread.is_finished());
        let desired_dpi = window_dpi(window).clamp(BASE_DPI, MAX_RENDER_DPI);
        if finished {
            let job = self.job.borrow_mut().take().ok_or(PrintPreviewError::WorkerFailed)?;
            let raster = job.thread.join().map_err(|_| PrintPreviewError::WorkerFailed)?
                .map_err(PrintPreviewError::Render)?;
            if self.offset.get() != raster.index || !valid_raster(&raster) {
                return Err(PrintPreviewError::Render(PrintRasterError::UnexpectedBitmap));
            }
            if job.dpi != desired_dpi {
                drop(raster);
                return self.request(window, self.offset.get(), desired_dpi);
            }
            self.bitmap.replace(Some(DisplayedPage { dpi: job.dpi, raster }));
            self.refresh(window)?;
        } else if self.job.borrow().is_none() && self.bitmap.borrow().as_ref().is_some_and(|page| page.dpi != desired_dpi) {
            self.request(window, self.offset.get(), desired_dpi)?;
        }
        Ok(())
    }

    fn navigate(&self, window: HWND, next: bool) -> Result<(), PrintPreviewError> {
        if self.job.borrow().is_some() { return Ok(()); }
        let current = self.offset.get();
        let offset = if next { current.checked_add(1).filter(|&page| page < self.count()) } else { current.checked_sub(1) };
        if let Some(offset) = offset {
            self.request(window, offset, window_dpi(window).clamp(BASE_DPI, MAX_RENDER_DPI))?;
        }
        Ok(())
    }

    fn refresh(&self, window: HWND) -> WinResult<()> {
        let offset = self.offset.get();
        let loading = self.job.borrow().is_some();
        let caption = format!("문서 {}쪽 ({}/{}){}", self.document_pages.start + offset + 1,
            offset + 1, self.count(), if loading { " · 그리는 중" } else { "" });
        let caption: Vec<_> = caption.encode_utf16().chain([0]).collect();
        unsafe {
            SetDlgItemTextW(window, i32::from(PAGE_LABEL), PCWSTR(caption.as_ptr()))?;
            let _ = EnableWindow(control(window, PREVIOUS)?, !loading && offset > 0);
            let _ = EnableWindow(control(window, NEXT)?, !loading && offset + 1 < self.count());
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
            let raster = &page.raster;
            if let Some(placement) = fit_page(item.rcItem, raster.source_width_dips, raster.source_height_dips, window_dpi(window)) {
                draw_bitmap(item.hDC, placement, raster)?;
                #[cfg(test)]
                self.painted.set(Some(raster.index));
            }
        }
        Ok(())
    }
}

fn render_one(pdf: &[u8], offset: u32, count: u32, dpi: u32) -> Result<PrintRasterPage, PrintRasterError> {
    let mut first = None;
    // The range validates that every approved page exists. Only its first page is rendered.
    match render_pages(pdf, offset..count, dpi, |page| {
        first = Some(page);
        ControlFlow::Break(())
    }) {
        Err(PrintRasterError::Cancelled) => first.ok_or(PrintRasterError::UnexpectedBitmap),
        Err(error) => Err(error),
        Ok(()) => Err(PrintRasterError::UnexpectedBitmap),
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
            if unsafe { SetTimer(Some(window), RENDER_TIMER, 30, None) } == 0 {
                Err(Error::from_thread().into())
            } else {
                state.request(window, 0, window_dpi(window).clamp(BASE_DPI, MAX_RENDER_DPI))
            }
        }
        WM_TIMER if word.0 == RENDER_TIMER => state.poll(window),
        WM_COMMAND if word.0 >> 16 == 0 && matches!(command, PREVIOUS | NEXT) => state.navigate(window, command == NEXT),
        WM_CLOSE | WM_COMMAND if message == WM_CLOSE || command == CLOSE => close_dialog(window, CLOSE as isize).map_err(Into::into),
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
        (PAGE_LABEL, STATIC, [10, 10, 332, 14], 0, ""),
        (VIEWPORT, STATIC, [10, 29, 332, 213], SS_OWNERDRAW, ""),
        (PREVIOUS, BUTTON, [10, 250, 65, 17], WS_TABSTOP.0, "이전 쪽"),
        (NEXT, BUTTON, [81, 250, 65, 17], WS_TABSTOP.0, "다음 쪽"),
        (CLOSE, BUTTON, [277, 250, 65, 17], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 352, 277, 0, 0];
    units.extend("인쇄 미리보기".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in controls {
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
        let first = render_one(&pdf, 0, 2, 96).unwrap();
        let last = render_one(&pdf, 1, 2, 144).unwrap();
        assert!(valid_raster(&first) && valid_raster(&last));
        assert_eq!((first.index, first.width, first.height), (0, 240, 480));
        assert_eq!((last.index, last.width, last.height), (1, 720, 360));
        assert_eq!(center_color(&first), [0, 0, 255]);
        assert_eq!(center_color(&last), [255, 0, 0]);
        assert!(matches!(render_one(&pdf, 0, 3, 96), Err(PrintRasterError::InvalidPageRange)));
        assert!(matches!(render_one(&pdf, 1, 1, 96), Err(PrintRasterError::InvalidPageRange)));
        assert!(render_one(b"invalid PDF fixture", 0, 1, 96).is_err());
        assert!(matches!(show_print_preview(HWND::default(), pdf, 0..2), Err(PrintPreviewError::InvalidOwner)));
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn owned_preview_navigates_a_real_two_page_pdf() {
        if env::var_os(CHILD).is_some() {
            exercise_modal();
            return;
        }
        let mut child = TestChild(Command::new(env::current_exe().unwrap())
            .args(["--exact", UI_TEST, "--ignored", "--nocapture"])
            .env(CHILD, "1").spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(25);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "the print preview child failed: {status}");
                return;
            }
            assert!(Instant::now() < deadline, "the print preview child timed out");
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn exercise_modal() {
        let owner = Owner(unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Print preview test owner"),
                WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None)
        }.unwrap());
        let driver = Driver { phase: Cell::new(0), failure: Cell::new(None), start: Instant::now() };
        assert!(matches!(show_print_preview(owner.0, Vec::new(), 3..3), Err(PrintPreviewError::InvalidRange)));
        unsafe {
            SetWindowLongPtrW(owner.0, GWLP_USERDATA, (&raw const driver) as isize);
            assert_ne!(SetTimer(Some(owner.0), DRIVER_TIMER, 25, Some(drive_modal)), 0);
        }
        let result = show_print_preview(owner.0, synthetic_pdf(), 2..4);
        unsafe {
            let _ = KillTimer(Some(owner.0), DRIVER_TIMER);
            SetWindowLongPtrW(owner.0, GWLP_USERDATA, 0);
        }
        assert_eq!(driver.failure.get(), None);
        result.unwrap();
        assert_eq!(driver.phase.get(), 3);
        assert!(unsafe { IsWindowEnabled(owner.0) }.as_bool());
    }

    struct Driver {
        phase: Cell<u8>,
        failure: Cell<Option<&'static str>>,
        start: Instant,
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
        let offset = u32::from(phase == 1);
        if state.painted.get() != Some(offset) { return Ok(()); }
        let expected = if offset == 0 { "문서 3쪽 (1/2)" } else { "문서 4쪽 (2/2)" };
        let mut label = [0; 64];
        let length = unsafe { GetDlgItemTextW(dialog, i32::from(PAGE_LABEL), &mut label) } as usize;
        if !label.get(..length).is_some_and(|label| label.iter().copied().eq(expected.encode_utf16())) {
            return Err("preview label does not identify the selected document page");
        }
        let previous = control(dialog, PREVIOUS).map_err(|_| "missing previous button")?;
        let next = control(dialog, NEXT).map_err(|_| "missing next button")?;
        if unsafe { IsWindowEnabled(owner) }.as_bool()
            || unsafe { IsWindowEnabled(previous) }.as_bool() != (offset == 1)
            || unsafe { IsWindowEnabled(next) }.as_bool() != (offset == 0)
        {
            return Err("the modal owner or page-boundary buttons have the wrong state");
        }
        send_command(dialog, if offset == 0 { PREVIOUS } else { NEXT });
        if state.offset.get() != offset || state.job.borrow().is_some() {
            return Err("an out-of-range navigation command moved the preview");
        }
        driver.phase.set(phase + 1);
        send_command(dialog, match phase { 0 => NEXT, 1 => PREVIOUS, _ => CLOSE });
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
        let red = "1 0 0 rg 0 0 180 360 re f\n";
        let blue = "0 0 1 rg 0 0 360 180 re f\n";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 180 360] /Resources << >> /Contents 5 0 R >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 360 180] /Resources << >> /Contents 6 0 R >>".into(),
            format!("<< /Length {} >>\nstream\n{red}endstream", red.len()),
            format!("<< /Length {} >>\nstream\n{blue}endstream", blue.len()),
        ];
        let mut bytes = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            write!(bytes, "{} 0 obj\n{object}\nendobj\n", index + 1).unwrap();
        }
        let xref = bytes.len();
        bytes.extend_from_slice(b"xref\n0 7\n0000000000 65535 f \n");
        for offset in offsets { writeln!(bytes, "{offset:010} 00000 n ").unwrap(); }
        write!(bytes, "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").unwrap();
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
