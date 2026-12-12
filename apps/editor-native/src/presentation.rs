//! 프레젠테이션 실행 (Ctrl+K,P): the document's pages full screen, one at a time.
//!
//! Hangul first asks to make a 프레젠테이션 구역 and sets its background, transitions and sounds.
//! Jueony's documents have no such section, so the show starts at once on a dark background with
//! the keys Hangul's help lists: PageDown, →, ↓, Enter, Space and a left click for the next page;
//! PageUp, ←, ↑ and Backspace for the previous one; Home and End; B hides the screen; Ctrl+Enter
//! (현재 쪽 편집) returns to that page; Esc ends. A right click opens the quick menu.
//!
//! Pages come from the same PDF the print preview uses, drawn by a worker thread a few at a time.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS,
    DT_CENTER, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW, HALFTONE,
    HDC, HGDIOBJ, InvalidateRect, LOGFONTW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, SRCCOPY,
    SelectObject, SetBkMode, SetBrushOrgEx, SetStretchBltMode, SetTextColor, StretchDIBits, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, SetFocus, VK_BACK, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_HREDRAW, CS_VREDRAW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GWLP_USERDATA, GetClientRect, GetCursorPos, GetMessageW, GetWindowLongPtrW, IDC_ARROW, KillTimer,
    LoadCursorW, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostQuitMessage, RegisterClassW, SW_SHOW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, ShowWindow, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage, WM_CLOSE,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_PAINT, WM_QUIT, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use crate::print_raster::{PrintRasterPage, render_page_sequence};

const CLASS: PCWSTR = w!("JueonyPresentation");
const POLL_TIMER: usize = 1;
/// Pages kept drawn on each side of the shown one.
const KEEP: u32 = 2;
/// A4's height in DIPs: the page size the raster resolution is chosen for.
const A4_HEIGHT_DIPS: f64 = 1122.5;

/// A step through the show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Step {
    Next,
    Previous,
    First,
    Last,
    /// B: hide the screen, or show it again.
    Blank,
    /// 현재 쪽 편집 (Ctrl+Enter).
    EditPage,
    /// 끝내기 (Esc).
    End,
}

/// The step a key takes; `control` is Ctrl held down.
pub(crate) fn key_step(key: u16, control: bool) -> Option<Step> {
    Some(match key {
        key if key == VK_RETURN.0 && control => Step::EditPage,
        key if [VK_NEXT.0, VK_RIGHT.0, VK_DOWN.0, VK_RETURN.0, VK_SPACE.0].contains(&key) => Step::Next,
        key if [VK_PRIOR.0, VK_LEFT.0, VK_UP.0, VK_BACK.0].contains(&key) => Step::Previous,
        key if key == VK_HOME.0 => Step::First,
        key if key == VK_END.0 => Step::Last,
        key if key == u16::from(b'B') => Step::Blank,
        key if key == VK_ESCAPE.0 => Step::End,
        _ => return None,
    })
}

/// Where a step leaves the show: the page shown and whether the screen is hidden. Hangul's help:
/// while hidden, B shows it again, and Enter or PageUp/PageDown show it and move on.
pub(crate) fn apply(step: Step, page: u32, count: u32, blank: bool) -> (u32, bool) {
    let last = count.saturating_sub(1);
    match step {
        Step::Next => (page.saturating_add(1).min(last), false),
        Step::Previous => (page.saturating_sub(1), false),
        Step::First => (0, false),
        Step::Last => (last, false),
        Step::Blank => (page, !blank),
        Step::EditPage | Step::End => (page, blank),
    }
}

/// The raster resolution that makes an A4 page about as tall as the screen.
pub(crate) fn render_dpi(screen_width: i32, screen_height: i32) -> u32 {
    let longest = screen_width.max(screen_height).max(1) as f64;
    ((96.0 * longest / A4_HEIGHT_DIPS).round() as u32).clamp(72, 300)
}

/// The page rectangle centred in `area`, as large as fits with a small margin.
pub(crate) fn fit(area: RECT, width: f64, height: f64) -> Option<RECT> {
    if !(width > 0.0 && height > 0.0) {
        return None;
    }
    let margin = ((area.bottom - area.top).min(area.right - area.left) / 60).max(4);
    let (room_width, room_height) = ((area.right - area.left - 2 * margin) as f64, (area.bottom - area.top - 2 * margin) as f64);
    if room_width <= 0.0 || room_height <= 0.0 {
        return None;
    }
    let scale = (room_width / width).min(room_height / height);
    let (fitted_width, fitted_height) = ((width * scale).round() as i32, (height * scale).round() as i32);
    let left = area.left + (area.right - area.left - fitted_width) / 2;
    let top = area.top + (area.bottom - area.top - fitted_height) / 2;
    Some(RECT { left, top, right: left + fitted_width, bottom: top + fitted_height })
}

type Drawn = (u32, Option<PrintRasterPage>);

struct Show {
    count: u32,
    page: Cell<u32>,
    blank: Cell<bool>,
    done: Cell<Option<Option<u32>>>,
    pages: RefCell<HashMap<u32, Option<PrintRasterPage>>>,
    asked: RefCell<Vec<u32>>,
    requests: Sender<u32>,
    drawn: Receiver<Drawn>,
}

impl Show {
    /// Asks the worker for the shown page and the next one, and forgets pages far away.
    fn prepare(&self) {
        let page = self.page.get();
        self.pages.borrow_mut().retain(|index, _| index.abs_diff(page) <= KEEP);
        self.asked.borrow_mut().retain(|index| index.abs_diff(page) <= KEEP);
        for wanted in [page, page + 1, page.saturating_sub(1)] {
            if wanted < self.count && !self.pages.borrow().contains_key(&wanted) && !self.asked.borrow().contains(&wanted) {
                self.asked.borrow_mut().push(wanted);
                let _ = self.requests.send(wanted);
            }
        }
    }

    fn receive(&self) -> bool {
        let mut shown = false;
        while let Ok((index, raster)) = self.drawn.try_recv() {
            self.asked.borrow_mut().retain(|asked| *asked != index);
            if index.abs_diff(self.page.get()) <= KEEP {
                shown |= index == self.page.get();
                self.pages.borrow_mut().insert(index, raster);
            }
        }
        shown
    }

    fn take(&self, window: HWND, step: Step) {
        match step {
            Step::EditPage => self.done.set(Some(Some(self.page.get()))),
            Step::End => self.done.set(Some(None)),
            _ => {
                let (page, blank) = apply(step, self.page.get(), self.count, self.blank.get());
                self.page.set(page);
                self.blank.set(blank);
                self.prepare();
                let _ = unsafe { InvalidateRect(Some(window), None, false) };
            }
        }
    }
}

fn register() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(window_proc),
            hInstance: windows::Win32::Foundation::HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

/// Runs the show over `owner`'s monitor from page `first` until Esc. Returns the page to edit
/// when the show ended with 현재 쪽 편집.
pub(crate) fn run(owner: HWND, pdf: Vec<u8>, count: u32, first: u32) -> Result<Option<u32>, String> {
    if count == 0 {
        return Ok(None);
    }
    if !register() {
        return Err("프레젠테이션 창을 만들 수 없습니다.".into());
    }
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("화면 크기를 읽을 수 없어 프레젠테이션을 시작하지 못했습니다.".into());
    }
    let screen = info.rcMonitor;
    let dpi = render_dpi(screen.right - screen.left, screen.bottom - screen.top);
    let (requests, wanted) = channel::<u32>();
    let (finished, drawn) = channel::<Drawn>();
    let pdf = Arc::new(pdf);
    // The worker owns the PDF and its channels; it ends when the show drops its sender.
    let worker = thread::Builder::new().name("jueony-presentation".into()).spawn(move || {
        while let Ok(index) = wanted.recv() {
            let mut page = None;
            let _ = render_page_sequence(&pdf, std::iter::once(index), dpi, |raster| {
                page = Some(raster);
                ControlFlow::Break(())
            });
            if finished.send((index, page)).is_err() {
                break;
            }
        }
    }).map_err(|_| "프레젠테이션 쪽을 그릴 작업을 시작할 수 없습니다.".to_owned())?;
    let show = Show {
        count, page: Cell::new(first.min(count - 1)), blank: Cell::new(false), done: Cell::new(None),
        pages: RefCell::new(HashMap::new()), asked: RefCell::new(Vec::new()), requests, drawn,
    };
    show.prepare();
    let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| windows::Win32::Foundation::HINSTANCE(module.0));
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW, CLASS, w!("프레젠테이션"), WS_POPUP, screen.left, screen.top,
            screen.right - screen.left, screen.bottom - screen.top, Some(owner), None, instance, None,
        )
    }.map_err(|_| "프레젠테이션 창을 만들 수 없습니다.".to_owned())?;
    unsafe {
        SetWindowLongPtrW(window, GWLP_USERDATA, (&raw const show) as isize);
        SetTimer(Some(window), POLL_TIMER, 40, None);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(window));
    }
    let mut quit = None;
    let mut message = MSG::default();
    while show.done.get().is_none() {
        let got = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if got.0 <= 0 {
            if message.message == WM_QUIT {
                quit = Some(message.wParam.0 as i32);
            }
            break;
        }
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    unsafe {
        let _ = KillTimer(Some(window), POLL_TIMER);
        let _ = EnableWindow(owner, true);
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let _ = DestroyWindow(window);
        let _ = SetForegroundWindow(owner);
    }
    let result = show.done.get().flatten();
    drop(show);
    let _ = worker.join();
    if let Some(code) = quit {
        unsafe { PostQuitMessage(code) };
    }
    Ok(result)
}

fn quick_menu(window: HWND, show: &Show) -> Option<Step> {
    let menu = unsafe { CreatePopupMenu() }.ok()?;
    let page = show.page.get();
    let last = show.count - 1;
    let items: [(Step, &str, bool); 7] = [
        (Step::Previous, "이전 쪽\tPageUp", page > 0),
        (Step::Next, "다음 쪽\tPageDown", page < last),
        (Step::First, "처음 쪽\tHome", page > 0),
        (Step::Last, "끝 쪽\tEnd", page < last),
        (Step::Blank, if show.blank.get() { "화면 보이기\tB" } else { "화면 숨기기\tB" }, true),
        (Step::EditPage, "현재 쪽 편집\tCtrl+Enter", true),
        (Step::End, "끝내기\tEsc", true),
    ];
    for (index, (_, label, enabled)) in items.iter().enumerate() {
        if index == 4 || index == 5 {
            let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
        }
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let flags = if *enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
        let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(wide.as_ptr())) };
    }
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };
    let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, window, None) };
    let _ = unsafe { DestroyMenu(menu) };
    usize::try_from(chosen.0).ok().and_then(|chosen| items.get(chosen.checked_sub(1)?)).map(|(step, ..)| *step)
}

fn paint(window: HWND, show: &Show) {
    let mut paint = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(window, &mut paint) };
    let mut area = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut area) };
    let background = unsafe { CreateSolidBrush(COLORREF(0x0020_1A16)) };
    unsafe { FillRect(dc, &area, background) };
    let _ = unsafe { DeleteObject(HGDIOBJ(background.0)) };
    if !show.blank.get() {
        let page = show.page.get();
        let pages = show.pages.borrow();
        match pages.get(&page) {
            Some(Some(raster)) => {
                if let Some(target) = fit(area, raster.width.into(), raster.height.into()) {
                    draw_raster(dc, target, raster);
                }
            }
            Some(None) => text(window, dc, area, "이 쪽을 그릴 수 없습니다.", DT_CENTER | DT_VCENTER | DT_SINGLELINE, 16.0),
            None => text(window, dc, area, "쪽을 준비하는 중입니다…", DT_CENTER | DT_VCENTER | DT_SINGLELINE, 16.0),
        }
        let corner = RECT { left: area.right - 200, top: area.bottom - 36, right: area.right - 16, bottom: area.bottom - 8 };
        text(window, dc, corner, &format!("{} / {}", page + 1, show.count), DT_RIGHT | DT_VCENTER | DT_SINGLELINE, 11.0);
    }
    let _ = unsafe { EndPaint(window, &paint) };
}

fn text(window: HWND, dc: HDC, area: RECT, value: &str, format: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT, points: f32) {
    let dpi = match unsafe { GetDpiForWindow(window) } { 0 => 96, dpi => dpi };
    let mut face = LOGFONTW { lfHeight: -((points * dpi as f32 / 72.0).round() as i32), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    let font = unsafe { CreateFontIndirectW(&face) };
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    let mut rect = area;
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00A0_A0A0));
        DrawTextW(dc, &mut wide, &mut rect, format);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}

fn draw_raster(dc: HDC, target: RECT, raster: &PrintRasterPage) {
    let (width, height) = (raster.width as i32, raster.height as i32);
    if raster.bgrx.len() < raster.stride.saturating_mul(raster.height as usize) {
        return;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        StretchDIBits(
            dc, target.left, target.top, target.right - target.left, target.bottom - target.top, 0, 0, width, height,
            Some(raster.bgrx.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY,
        );
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> LRESULT {
    let show = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Show).as_ref() };
    let Some(show) = show else { return unsafe { DefWindowProcW(window, message, word, parameter) } };
    match message {
        WM_PAINT => paint(window, show),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER if word.0 == POLL_TIMER => {
            if show.receive() {
                let _ = unsafe { InvalidateRect(Some(window), None, false) };
            }
        }
        WM_KEYDOWN => {
            let control = unsafe { GetKeyState(i32::from(VK_CONTROL.0)) } < 0;
            match key_step(word.0 as u16, control) {
                Some(step) => show.take(window, step),
                None => return unsafe { DefWindowProcW(window, message, word, parameter) },
            }
        }
        WM_LBUTTONUP => show.take(window, Step::Next),
        WM_MOUSEWHEEL => {
            let delta = ((word.0 >> 16) & 0xffff) as u16 as i16;
            show.take(window, if delta < 0 { Step::Next } else { Step::Previous });
        }
        WM_RBUTTONUP => {
            if let Some(step) = quick_menu(window, show) {
                show.take(window, step);
            }
        }
        WM_CLOSE => show.done.set(Some(None)),
        _ => return unsafe { DefWindowProcW(window, message, word, parameter) },
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presentation_keys_follow_hangul_help() {
        assert_eq!(key_step(VK_NEXT.0, false), Some(Step::Next));
        assert_eq!(key_step(VK_SPACE.0, false), Some(Step::Next));
        assert_eq!(key_step(VK_RETURN.0, false), Some(Step::Next));
        assert_eq!(key_step(VK_RETURN.0, true), Some(Step::EditPage));
        assert_eq!(key_step(VK_BACK.0, false), Some(Step::Previous));
        assert_eq!(key_step(VK_LEFT.0, false), Some(Step::Previous));
        assert_eq!(key_step(VK_HOME.0, false), Some(Step::First));
        assert_eq!(key_step(VK_END.0, false), Some(Step::Last));
        assert_eq!(key_step(u16::from(b'B'), false), Some(Step::Blank));
        assert_eq!(key_step(VK_ESCAPE.0, false), Some(Step::End));
        assert_eq!(key_step(u16::from(b'A'), false), None);
    }

    #[test]
    fn steps_stay_inside_the_pages_and_unhide_the_screen() {
        assert_eq!(apply(Step::Next, 0, 3, false), (1, false));
        assert_eq!(apply(Step::Next, 2, 3, false), (2, false), "the last page stays");
        assert_eq!(apply(Step::Previous, 0, 3, false), (0, false));
        assert_eq!(apply(Step::Last, 0, 3, false), (2, false));
        assert_eq!(apply(Step::Blank, 1, 3, false), (1, true));
        assert_eq!(apply(Step::Blank, 1, 3, true), (1, false));
        assert_eq!(apply(Step::Next, 1, 3, true), (2, false), "Enter or PageDown shows the screen and moves on");
        assert_eq!(apply(Step::End, 1, 3, true), (1, true));
    }

    #[test]
    fn pages_fit_the_screen_centred() {
        assert_eq!(render_dpi(1920, 1080), 164);
        assert_eq!(render_dpi(100, 100), 72);
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let page = fit(area, 794.0, 1123.0).unwrap();
        assert_eq!(page.bottom - page.top, 1080 - 2 * 18);
        assert_eq!((page.left + page.right) / 2, 960);
        assert!(fit(area, 0.0, 10.0).is_none());
    }
}
