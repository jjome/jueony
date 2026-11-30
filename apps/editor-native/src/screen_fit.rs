//! Screen fit for the editor window and its own modal dialogs (N023).
//!
//! The editor starts at a DPI-scaled size inside the monitor work area and keeps a usable minimum.
//! A Jueony dialog larger than the work area becomes a scrolling viewport that keeps the focused
//! control in view. A dialog that fits is only moved back inside the work area.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, GW_CHILD, GW_ENABLEDPOPUP, GW_HWNDNEXT, GW_OWNER,
    GWL_STYLE, GetClassNameW, GetClientRect, GetScrollInfo, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsChild, MINMAXINFO, MapDialogRect, PostMessageW, RegisterWindowMessageW,
    SB_BOTTOM, SB_HORZ, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP,
    SB_VERT, SCROLLBAR_COMMAND, SCROLLINFO, SIF_PAGE, SIF_POS, SIF_RANGE, SIF_TRACKPOS, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetTimer, SetWindowPos, WINDOW_LONG_PTR_INDEX, WM_DPICHANGED, WM_GETMINMAXINFO,
    WM_HSCROLL, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCDESTROY, WM_TIMER, WM_VSCROLL, WS_HSCROLL, WS_THICKFRAME,
    WS_VSCROLL,
};
use windows::core::{BOOL, w};

/// Editor frame at 96 DPI, and the smallest frame that still shows a document.
const STARTUP_DIP: (i32, i32) = (1050, 820);
const MINIMUM_DIP: (i32, i32) = (200, 160);
const WM_ENABLE: u32 = 0x000A;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const SUBCLASS_ID: usize = 0x4E023;
const FOCUS_TIMER: usize = 0x4E023;
const FOCUS_INTERVAL_MS: u32 = 120;
// The dialog procedure follows the message result in a dialog's extra window data.
const DIALOG_PROCEDURE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(size_of::<isize>() as i32);

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static TEST_WORK_AREA: Cell<Option<RECT>> = const { Cell::new(None) };
}

thread_local! {
    static FIT_MESSAGE: Cell<u32> = const { Cell::new(0) };
    static ADOPTED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
}

fn scale(value: i32, dpi: u32) -> i32 {
    ((i64::from(value) * i64::from(dpi.max(96)) + 48) / 96) as i32
}

/// A frame placed inside a work area. A scroll flag marks an axis that keeps less than its natural size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FrameFit {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) scroll_x: bool,
    pub(crate) scroll_y: bool,
}

/// Keeps the natural size where the work area allows it and moves the frame inside the area.
pub(crate) fn fit_frame(frame: RECT, area: RECT) -> Option<FrameFit> {
    let (area_width, area_height) = (area.right - area.left, area.bottom - area.top);
    let (natural_width, natural_height) = (frame.right - frame.left, frame.bottom - frame.top);
    if area_width <= 0 || area_height <= 0 || natural_width <= 0 || natural_height <= 0 {
        return None;
    }
    let width = natural_width.min(area_width);
    let height = natural_height.min(area_height);
    Some(FrameFit {
        left: frame.left.clamp(area.left, area.right - width),
        top: frame.top.clamp(area.top, area.bottom - height),
        width,
        height,
        scroll_x: natural_width > area_width,
        scroll_y: natural_height > area_height,
    })
}

/// The editor's first frame: the 96 DPI size scaled for its monitor, inside that monitor's work area.
pub(crate) fn startup_frame(frame: RECT, area: RECT, dpi: u32) -> Option<FrameFit> {
    let sized = RECT {
        right: frame.left + scale(STARTUP_DIP.0, dpi),
        bottom: frame.top + scale(STARTUP_DIP.1, dpi),
        ..frame
    };
    fit_frame(sized, area)
}

pub(crate) fn minimum_track(area: RECT, dpi: u32) -> POINT {
    POINT {
        x: scale(MINIMUM_DIP.0, dpi).min((area.right - area.left).max(1)),
        y: scale(MINIMUM_DIP.1, dpi).min((area.bottom - area.top).max(1)),
    }
}

/// Smallest scroll change that brings `near..far` into a viewport of `room` at `offset`.
pub(crate) fn reveal_offset(offset: i32, near: i32, far: i32, room: i32) -> i32 {
    if near < offset { near } else { offset.max(far - room).min(near) }
}

fn address(window: HWND) -> isize {
    window.0.addr() as isize
}

fn window_dpi(window: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(window) };
    if dpi == 0 { 96 } else { dpi }
}

fn work_area(window: HWND) -> Option<RECT> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(area) = TEST_WORK_AREA.get() {
        return Some(area);
    }
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool().then_some(info.rcWork)
}

/// Sizes the new editor window for its monitor before it is shown.
pub(crate) fn fit_startup_window(window: HWND, dpi: u32) {
    let mut frame = RECT::default();
    if unsafe { GetWindowRect(window, &mut frame) }.is_err() {
        return;
    }
    let Some(fit) = work_area(window).and_then(|area| startup_frame(frame, area, dpi)) else { return };
    if (fit.left, fit.top, fit.width, fit.height)
        != (frame.left, frame.top, frame.right - frame.left, frame.bottom - frame.top)
    {
        let _ = unsafe {
            SetWindowPos(window, None, fit.left, fit.top, fit.width, fit.height, SWP_NOACTIVATE | SWP_NOZORDER)
        };
    }
}

fn fit_message() -> Option<u32> {
    let known = FIT_MESSAGE.get();
    if known != 0 {
        return Some(known);
    }
    // A registered message cannot collide with a dialog's own WM_APP range.
    let registered = unsafe { RegisterWindowMessageW(w!("Jueony.OwnedDialogFit")) };
    FIT_MESSAGE.set(registered);
    (registered != 0).then_some(registered)
}

fn request_modal_fit(owner: HWND) {
    if let Some(message) = fit_message() {
        let _ = unsafe { PostMessageW(Some(owner), message, WPARAM(0), LPARAM(0)) };
    }
}

/// Owner window procedure hook. Returns true for a message it fully handled.
pub(crate) fn route_owner_message(owner: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> bool {
    if fit_message() == Some(message) {
        adopt_modal_of(owner);
        return true;
    }
    match message {
        WM_GETMINMAXINFO => {
            let Some(info) = (unsafe { (parameter.0 as *mut MINMAXINFO).as_mut() }) else { return false };
            let Some(area) = work_area(owner) else { return false };
            info.ptMinTrackSize = minimum_track(area, window_dpi(owner));
            true
        }
        // A modal dialog disables its owner just before it is shown. Fit it once it is visible.
        WM_ENABLE if word.0 == 0 => {
            request_modal_fit(owner);
            false
        }
        _ => false,
    }
}

/// True for a dialog built from one of this executable's templates.
fn own_dialog(window: HWND) -> bool {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    windows::core::link!("kernel32.dll" "system" fn GetModuleHandleExW(flags: u32, address: *const c_void,
        module: *mut *mut c_void) -> BOOL);
    // GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT.
    const FROM_ADDRESS: u32 = 0x4 | 0x2;

    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return false;
    }
    let mut class = [0_u16; 16];
    let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
    if String::from_utf16_lossy(&class[..length.min(class.len())]) != "#32770" {
        return false;
    }
    // Shell and system dialogs place themselves and keep their own layout.
    let procedure = unsafe { GetWindowLongPtrW(window, DIALOG_PROCEDURE) };
    let mut module = std::ptr::null_mut();
    procedure != 0
        && unsafe { GetModuleHandleExW(FROM_ADDRESS, procedure as *const c_void, &mut module) }.as_bool()
        && unsafe { GetModuleHandleW(None) }.is_ok_and(|own| own.0 == module)
}

fn adopt_modal_of(owner: HWND) {
    let Ok(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if popup != owner && unsafe { GetWindow(popup, GW_OWNER) }.ok() == Some(owner) {
        adopt(popup);
    }
}

#[derive(Default)]
struct DialogFit {
    viewport: RefCell<Option<Viewport>>,
    focus: Cell<isize>,
}

fn adopt(dialog: HWND) {
    if ADOPTED.with_borrow(|adopted| adopted.contains(&address(dialog))) || !own_dialog(dialog) {
        return;
    }
    let state = Box::into_raw(Box::new(DialogFit::default()));
    if !unsafe { SetWindowSubclass(dialog, Some(fit_proc), SUBCLASS_ID, state as usize) }.as_bool() {
        drop(unsafe { Box::from_raw(state) });
        return;
    }
    ADOPTED.with_borrow_mut(|adopted| adopted.push(address(dialog)));
    // The subclass owns the allocation until WM_NCDESTROY.
    fit_dialog(dialog, unsafe { &*state });
}

fn fit_dialog(dialog: HWND, state: &DialogFit) {
    let Ok(mut slot) = state.viewport.try_borrow_mut() else { return };
    if slot.is_some() {
        return keep_inside(dialog);
    }
    if let Some(viewport) = Viewport::fit(dialog) {
        *slot = Some(viewport);
        state.focus.set(0);
        // Dialog navigation moves focus without telling the dialog, so follow it on a timer.
        let _ = unsafe { SetTimer(Some(dialog), FOCUS_TIMER, FOCUS_INTERVAL_MS, None) };
    }
}

fn frame_owner(dialog: HWND) -> HWND {
    unsafe { GetWindow(dialog, GW_OWNER) }.ok().filter(|owner| !owner.0.is_null()).unwrap_or(dialog)
}

/// Moves a dialog back inside the work area without changing its size.
fn keep_inside(dialog: HWND) {
    let mut frame = RECT::default();
    if unsafe { GetWindowRect(dialog, &mut frame) }.is_err() {
        return;
    }
    let Some(fit) = work_area(frame_owner(dialog)).and_then(|area| fit_frame(frame, area)) else { return };
    if (fit.left, fit.top) != (frame.left, frame.top) {
        let _ = unsafe {
            SetWindowPos(dialog, None, fit.left, fit.top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER)
        };
    }
}

/// Scroll state of a dialog that is smaller than its template. Sizes are client pixels.
struct Viewport {
    content: POINT,
    client: POINT,
    offset: POINT,
    line: POINT,
}

impl Viewport {
    /// Returns a viewport only when the dialog cannot keep its natural size.
    fn fit(window: HWND) -> Option<Self> {
        let area = work_area(frame_owner(window))?;
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame) }.ok()?;
        let fit = fit_frame(frame, area)?;
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        if !fit.scroll_x && !fit.scroll_y {
            if (fit.left, fit.top) != (frame.left, frame.top) {
                let _ = unsafe { SetWindowPos(window, None, fit.left, fit.top, 0, 0, flags | SWP_NOSIZE) };
            }
            return None;
        }
        let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32;
        if style & (WS_HSCROLL | WS_VSCROLL).0 != 0 {
            // The dialog already scrolls its own content.
            let _ = unsafe { SetWindowPos(window, None, fit.left, fit.top, 0, 0, flags | SWP_NOSIZE) };
            return None;
        }
        if style & WS_THICKFRAME.0 != 0 {
            // A resizable dialog lays its controls out again for the smaller frame.
            let _ = unsafe { SetWindowPos(window, None, fit.left, fit.top, fit.width, fit.height, flags) };
            return None;
        }

        let mut content = RECT::default();
        let mut line = RECT { right: 12, bottom: 12, ..Default::default() };
        unsafe {
            GetClientRect(window, &mut content).ok()?;
            let _ = MapDialogRect(window, &mut line);
        }
        let (mut width, mut height) = (fit.width, fit.height);
        unsafe { SetWindowPos(window, None, fit.left, fit.top, width, height, flags) }.ok()?;
        let mut viewport = Self {
            content: POINT { x: content.right, y: content.bottom },
            client: POINT::default(),
            offset: POINT::default(),
            line: POINT { x: line.right.max(1), y: line.bottom.max(1) },
        };
        // A bar on one axis takes room from the other. Give that room back while the area allows it.
        for _ in 0..2 {
            viewport.measure(window)?;
            viewport.update_scrollbars(window);
            viewport.measure(window)?;
            let grow_x = if fit.scroll_x { 0 } else {
                (viewport.content.x - viewport.client.x).clamp(0, area.right - area.left - width)
            };
            let grow_y = if fit.scroll_y { 0 } else {
                (viewport.content.y - viewport.client.y).clamp(0, area.bottom - area.top - height)
            };
            if grow_x == 0 && grow_y == 0 {
                break;
            }
            width += grow_x;
            height += grow_y;
            let left = fit.left.min(area.right - width).max(area.left);
            let top = fit.top.min(area.bottom - height).max(area.top);
            unsafe { SetWindowPos(window, None, left, top, width, height, flags) }.ok()?;
        }
        viewport.measure(window)?;
        viewport.update_scrollbars(window);
        Some(viewport)
    }

    fn measure(&mut self, window: HWND) -> Option<()> {
        let mut client = RECT::default();
        unsafe { GetClientRect(window, &mut client) }.ok()?;
        (client.right > 0 && client.bottom > 0).then(|| self.client = POINT { x: client.right, y: client.bottom })
    }

    fn update_scrollbars(&self, window: HWND) {
        for (bar, extent, room, offset) in [
            (SB_HORZ, self.content.x, self.client.x, self.offset.x),
            (SB_VERT, self.content.y, self.client.y, self.offset.y),
        ] {
            // Windows shows a standard bar only while the range exceeds the page.
            let info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32,
                fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                nMin: 0, nMax: extent - 1, nPage: room.max(0) as u32, nPos: offset, ..Default::default() };
            unsafe { SetScrollInfo(window, bar, &info, true); }
        }
    }

    fn scrolls(&self, horizontal: bool) -> bool {
        if horizontal { self.content.x > self.client.x } else { self.content.y > self.client.y }
    }

    fn scroll(&mut self, window: HWND, message: u32, word: WPARAM) {
        let horizontal = matches!(message, WM_HSCROLL | WM_MOUSEHWHEEL);
        let (bar, extent, room, current, line) = if horizontal {
            (SB_HORZ, self.content.x, self.client.x, self.offset.x, self.line.x)
        } else {
            (SB_VERT, self.content.y, self.client.y, self.offset.y, self.line.y)
        };
        let target = if matches!(message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
            let delta = i32::from((word.0 >> 16) as i16) * 3 * line / 120;
            if horizontal { current + delta } else { current - delta }
        } else {
            match SCROLLBAR_COMMAND(i32::from(word.0 as u16)) {
                SB_TOP => 0,
                SB_BOTTOM => extent,
                SB_LINEUP => current - line,
                SB_LINEDOWN => current + line,
                SB_PAGEUP => current - room,
                SB_PAGEDOWN => current + room,
                SB_THUMBPOSITION | SB_THUMBTRACK => {
                    let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..Default::default() };
                    if unsafe { GetScrollInfo(window, bar, &mut info) }.is_err() {
                        return;
                    }
                    info.nTrackPos
                }
                _ => return,
            }
        };
        self.move_to(window, if horizontal { POINT { x: target, ..self.offset } } else { POINT { y: target, ..self.offset } });
    }

    /// Brings one control, at any depth, into the visible part of the dialog.
    fn reveal(&mut self, window: HWND, control: HWND) {
        let (mut origin, mut rect) = (POINT::default(), RECT::default());
        if !unsafe { ClientToScreen(window, &mut origin) }.as_bool() || unsafe { GetWindowRect(control, &mut rect) }.is_err() {
            return;
        }
        // Control edges in content coordinates.
        let (left, top) = (rect.left - origin.x + self.offset.x, rect.top - origin.y + self.offset.y);
        let (right, bottom) = (left + rect.right - rect.left, top + rect.bottom - rect.top);
        self.move_to(window, POINT {
            x: reveal_offset(self.offset.x, left, right, self.client.x),
            y: reveal_offset(self.offset.y, top, bottom, self.client.y),
        });
    }

    fn move_to(&mut self, window: HWND, target: POINT) {
        let x = target.x.clamp(0, (self.content.x - self.client.x).max(0));
        let y = target.y.clamp(0, (self.content.y - self.client.y).max(0));
        let (dx, dy) = (x - self.offset.x, y - self.offset.y);
        if (dx, dy) == (0, 0) {
            return;
        }
        let mut origin = POINT::default();
        if !unsafe { ClientToScreen(window, &mut origin) }.as_bool() {
            return;
        }
        // Move the children that exist now, so controls a dialog adds later still scroll.
        let mut children = Vec::new();
        let mut next = unsafe { GetWindow(window, GW_CHILD) }.ok();
        while let Some(child) = next {
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(child, &mut rect) }.is_ok() {
                children.push((child, rect.left - origin.x - dx, rect.top - origin.y - dy));
            }
            next = unsafe { GetWindow(child, GW_HWNDNEXT) }.ok();
        }
        let Ok(mut moves) = (unsafe { BeginDeferWindowPos(children.len() as i32) }) else { return };
        for (child, left, top) in children {
            match unsafe { DeferWindowPos(moves, child, None, left, top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) } {
                Ok(next) => moves = next,
                Err(_) => return,
            }
        }
        if unsafe { EndDeferWindowPos(moves) }.is_err() {
            return;
        }
        self.offset = POINT { x, y };
        self.update_scrollbars(window);
        let _ = unsafe { InvalidateRect(Some(window), None, true) };
    }
}

unsafe extern "system" fn fit_proc(
    window: HWND, message: u32, word: WPARAM, parameter: LPARAM, id: usize, data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        ADOPTED.with_borrow_mut(|adopted| adopted.retain(|&item| item != address(window)));
        let _ = unsafe { RemoveWindowSubclass(window, Some(fit_proc), id) };
        let result = unsafe { DefSubclassProc(window, message, word, parameter) };
        // Release the state this subclass has owned since the dialog was adopted.
        drop(unsafe { Box::from_raw(data as *mut DialogFit) });
        return result;
    }
    let state = unsafe { &*(data as *const DialogFit) };
    if fit_message() == Some(message) {
        // This dialog disabled itself for a nested modal of its own.
        adopt_modal_of(window);
        return LRESULT(0);
    }
    match message {
        WM_ENABLE if word.0 == 0 => request_modal_fit(window),
        // A zero parameter marks the dialog's own bars, not a scroll bar control.
        WM_VSCROLL | WM_HSCROLL if parameter.0 == 0 => {
            if let Ok(mut slot) = state.viewport.try_borrow_mut() && let Some(viewport) = slot.as_mut() {
                viewport.scroll(window, message, word);
                return LRESULT(0);
            }
        }
        // A wheel message arrives here only after the focused control declined it.
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            if let Ok(mut slot) = state.viewport.try_borrow_mut() && let Some(viewport) = slot.as_mut()
                && viewport.scrolls(message == WM_MOUSEHWHEEL)
            {
                viewport.scroll(window, message, word);
                return LRESULT(0);
            }
        }
        WM_TIMER if word.0 == FOCUS_TIMER => {
            let focus = unsafe { GetFocus() };
            if state.focus.replace(address(focus)) != address(focus)
                && !focus.0.is_null() && unsafe { IsChild(window, focus) }.as_bool()
                && let Ok(mut slot) = state.viewport.try_borrow_mut() && let Some(viewport) = slot.as_mut()
            {
                viewport.reveal(window, focus);
            }
            return LRESULT(0);
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            let result = unsafe { DefSubclassProc(window, message, word, parameter) };
            keep_inside(window);
            return result;
        }
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, word, parameter) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn n023_startup_frame_scales_with_dpi_and_stays_in_the_work_area() {
        let full_hd = rect(0, 0, 1920, 1032);
        let fit = startup_frame(rect(100, 80, 1150, 900), full_hd, 96).unwrap();
        assert_eq!((fit.left, fit.top, fit.width, fit.height), (100, 80, 1050, 820));
        assert!(!fit.scroll_x && !fit.scroll_y);

        // 150 percent on the same monitor: larger than the area, so the frame fills what exists.
        let fit = startup_frame(rect(100, 80, 1150, 900), full_hd, 144).unwrap();
        assert_eq!((fit.left, fit.top, fit.width, fit.height), (100, 0, 1575, 1032));

        // A 1366 by 768 laptop at 100 percent keeps the width and loses only height.
        let fit = startup_frame(rect(260, 140, 1310, 960), rect(0, 0, 1366, 728), 96).unwrap();
        assert_eq!((fit.left, fit.top, fit.width, fit.height), (260, 0, 1050, 728));

        // A second monitor left of the primary one has negative coordinates.
        let fit = startup_frame(rect(-300, 500, 750, 1320), rect(-1280, 0, 0, 984), 120).unwrap();
        assert_eq!((fit.left, fit.top, fit.width, fit.height), (-1280, 0, 1280, 984));
        assert_eq!(startup_frame(rect(0, 0, 1050, 820), rect(0, 0, 0, 0), 96), None);
    }

    #[test]
    fn n023_minimum_track_scales_and_never_exceeds_the_work_area() {
        let area = rect(0, 0, 1920, 1032);
        let track = |area, dpi| {
            let point = minimum_track(area, dpi);
            (point.x, point.y)
        };
        assert_eq!(track(area, 96), (200, 160));
        assert_eq!(track(area, 120), (250, 200));
        assert_eq!(track(area, 192), (400, 320));
        assert_eq!(track(rect(0, 0, 320, 240), 192), (320, 240));
        // An unreported DPI is treated as 96.
        assert_eq!(track(area, 0), (200, 160));
    }

    #[test]
    fn n023_dialog_frame_keeps_natural_size_or_scrolls_inside_the_work_area() {
        let area = rect(0, 0, 683, 344);
        let inside = fit_frame(rect(100, 60, 500, 300), area).unwrap();
        assert_eq!(inside, FrameFit { left: 100, top: 60, width: 400, height: 240, scroll_x: false, scroll_y: false });

        // A dialog centered on an owner that hangs off the screen is moved, not resized.
        let moved = fit_frame(rect(500, 200, 900, 440), area).unwrap();
        assert_eq!(moved, FrameFit { left: 283, top: 104, width: 400, height: 240, scroll_x: false, scroll_y: false });

        let tall = fit_frame(rect(100, -80, 500, 520), area).unwrap();
        assert_eq!(tall, FrameFit { left: 100, top: 0, width: 400, height: 344, scroll_x: false, scroll_y: true });

        let large = fit_frame(rect(-200, -80, 900, 520), area).unwrap();
        assert_eq!(large, FrameFit { left: 0, top: 0, width: 683, height: 344, scroll_x: true, scroll_y: true });
        assert_eq!(fit_frame(rect(0, 0, 0, 10), area), None);
    }

    #[test]
    fn n023_reveal_moves_only_as_far_as_the_control_needs() {
        // Visible controls leave the offset alone.
        assert_eq!(reveal_offset(40, 60, 90, 200), 40);
        // A control below the viewport is brought to its bottom edge.
        assert_eq!(reveal_offset(0, 300, 330, 200), 130);
        // A control above the viewport is brought to its top edge.
        assert_eq!(reveal_offset(150, 20, 50, 200), 20);
        // A control taller than the viewport shows its start.
        assert_eq!(reveal_offset(0, 100, 500, 200), 100);
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod desktop_tests {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{IsWindowEnabled, SetActiveWindow, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, IDCANCEL, KillTimer, SendMessageW, WM_CLOSE};

    const AREA: RECT = RECT { left: 20, top: 20, right: 260, bottom: 170 };

    thread_local! {
        static TICK: Cell<u16> = const { Cell::new(0) };
        static PHASE: Cell<&'static str> = const { Cell::new("before modal") };
    }

    fn inside(inner: RECT, outer: RECT) -> bool {
        inner.left >= outer.left && inner.top >= outer.top && inner.right <= outer.right && inner.bottom <= outer.bottom
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
            return;
        }
        let finish = |phase: &'static str| unsafe {
            PHASE.set(phase);
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_CLOSE, None, None);
        };
        let tick = TICK.replace(TICK.get() + 1);
        let frame = || {
            let mut frame = RECT::default();
            unsafe { GetWindowRect(dialog, &mut frame) }.ok().map(|()| frame)
        };
        match tick {
            // The owner's fit request is handled between two timer ticks.
            1 => {
                if !frame().is_some_and(|frame| inside(frame, AREA)) {
                    return finish("the oversized dialog was left outside the work area");
                }
                let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, ..Default::default() };
                if unsafe { GetScrollInfo(dialog, SB_VERT, &mut info) }.is_err() || info.nMax < info.nPage as i32 || info.nPos != 0 {
                    return finish("the shortened dialog has no vertical scroll range");
                }
                let Ok(cancel) = (unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }) else {
                    return finish("the table dialog has no cancel button");
                };
                let _ = unsafe { SetFocus(Some(cancel)) };
            }
            // Several focus timer periods later the focused button must be visible.
            12 => {
                let (mut origin, mut client, mut button) = (POINT::default(), RECT::default(), RECT::default());
                let visible = unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.is_ok_and(|cancel| unsafe {
                    ClientToScreen(dialog, &mut origin).as_bool()
                        && GetClientRect(dialog, &mut client).is_ok()
                        && GetWindowRect(cancel, &mut button).is_ok()
                }) && inside(button, RECT {
                    left: origin.x, top: origin.y, right: origin.x + client.right, bottom: origin.y + client.bottom,
                });
                if !visible {
                    return finish("the focused cancel button stayed outside the dialog viewport");
                }
                if !frame().is_some_and(|frame| inside(frame, AREA)) {
                    return finish("scrolling moved the dialog out of the work area");
                }
                finish("passed");
            }
            _ => {}
        }
    }

    #[test]
    fn n023_oversized_owned_dialog_scrolls_inside_the_work_area() {
        crate::window::on_test_desktop("N023OwnedDialogFit", |_| {
            crate::window::with_test_editor_window(|owner| {
                unsafe {
                    let _ = SetActiveWindow(owner);
                    let _ = SetFocus(Some(owner));
                }
                // The real monitor leaves this small dialog alone.
                TICK.set(u16::MAX / 2);
                assert_ne!(unsafe { SetTimer(Some(owner), 0x4E23, 30, Some(close_untouched)) }, 0);
                let answer = crate::insert_table_dialog::insert_table_options(owner);
                unsafe { let _ = KillTimer(Some(owner), 0x4E23); }
                assert!(matches!(answer, Ok(None)));
                assert_eq!(PHASE.get(), "untouched");

                TEST_WORK_AREA.set(Some(AREA));
                TICK.set(0);
                assert_ne!(unsafe { SetTimer(Some(owner), 0x4E23, 30, Some(drive)) }, 0);
                let answer = crate::insert_table_dialog::insert_table_options(owner);
                unsafe { let _ = KillTimer(Some(owner), 0x4E23); }
                TEST_WORK_AREA.set(None);
                assert_eq!(PHASE.get(), "passed");
                assert!(matches!(answer, Ok(None)));
                assert!(unsafe { IsWindowEnabled(owner) }.as_bool());
            });
        });
    }

    unsafe extern "system" fn close_untouched(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
            return;
        }
        // Wait two ticks so the owner's fit request has run.
        if TICK.replace(TICK.get() + 1) < u16::MAX / 2 + 2 {
            return;
        }
        let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE, ..Default::default() };
        let scrolls = unsafe { GetScrollInfo(dialog, SB_VERT, &mut info) }.is_ok() && info.nMax >= info.nPage as i32 && info.nPage != 0;
        PHASE.set(if scrolls { "a dialog that fits became a viewport" } else { "untouched" });
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_CLOSE, None, None);
        }
    }
}
