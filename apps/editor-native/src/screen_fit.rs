//! Screen fit for the editor window and its own modal dialogs (N023).
//!
//! The editor starts at a DPI-scaled size inside the monitor work area and keeps a usable minimum.
//! A Jueony dialog larger than the work area becomes a scrolling viewport that keeps the focused
//! control in view. A dialog that fits is left exactly as the dialog manager made it: it is not
//! subclassed, moved or given a timer.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::size_of;
use std::rc::Rc;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, EnumThreadWindows, GA_ROOTOWNER, GW_CHILD, GW_HWNDNEXT, GW_OWNER,
    GWL_STYLE, GetAncestor, GetClassNameW, GetClientRect, GetScrollInfo, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsChild, IsWindowVisible, MINMAXINFO, MapDialogRect,
    SB_BOTTOM, SB_HORZ, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP,
    SB_VERT, SCROLLBAR_COMMAND, SCROLLINFO, SIF_PAGE, SIF_POS, SIF_RANGE, SIF_TRACKPOS, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetTimer, SetWindowPos, WINDOW_LONG_PTR_INDEX, WM_DPICHANGED, WM_GETMINMAXINFO,
    WM_HSCROLL, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCDESTROY, WM_SETTINGCHANGE, WM_TIMER, WM_VSCROLL, SPI_SETWORKAREA, WS_HSCROLL, WS_THICKFRAME,
    WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_SIZE, WM_SIZING, WM_WINDOWPOSCHANGED, WS_VSCROLL,
    WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT, WMSZ_LEFT, WMSZ_RIGHT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT,
};
use windows::core::BOOL;

/// Editor frame at 96 DPI, and the smallest frame that still shows a document.
const STARTUP_DIP: (i32, i32) = (1050, 820);
const MINIMUM_DIP: (i32, i32) = (200, 160);
const WM_DISPLAYCHANGE: u32 = 0x007E;
// Sent to a modal dialog's owner whenever the dialog's loop goes idle, with the dialog's handle.
const WM_ENTERIDLE: u32 = 0x0121;
const MSGF_DIALOGBOX: usize = 0;
const SUBCLASS_ID: usize = 0x4E023;
pub(crate) const FOCUS_TIMER: usize = 0x4E023;
const FOCUS_INTERVAL_MS: u32 = 120;
// The dialog procedure follows the message result in a dialog's extra window data.
const DIALOG_PROCEDURE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(size_of::<isize>() as i32);

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static TEST_WORK_AREA: Cell<Option<RECT>> = const { Cell::new(None) };
}

thread_local! {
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

/// Origin for a resizable dialog that repositions its own children while scrolled.
pub(crate) fn dialog_scroll_offset(window: HWND) -> POINT {
    if unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & (WS_HSCROLL | WS_VSCROLL).0 == 0 { return POINT::default(); }
    let position = |bar| {
        let mut info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_POS, ..Default::default() };
        unsafe { GetScrollInfo(window, bar, &mut info) }.map_or(0, |_| info.nPos)
    };
    POINT { x: position(SB_HORZ), y: position(SB_VERT) }
}

fn address(window: HWND) -> isize {
    window.0.addr() as isize
}

fn window_dpi(window: HWND) -> u32 {
    let dpi = unsafe { GetDpiForWindow(window) };
    if dpi == 0 { 96 } else { dpi }
}

/// The work area of the monitor nearest `window`.
pub(crate) fn work_area(window: HWND) -> Option<RECT> {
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

/// The dialog that a `WM_ENTERIDLE` names in its parameter.
fn idle_dialog(parameter: LPARAM) -> HWND {
    HWND(std::ptr::without_provenance_mut(parameter.0 as usize))
}

/// Owner window procedure hook. Returns true for a message it fully handled.
pub(crate) fn route_owner_message(owner: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> bool {
    match message {
        WM_GETMINMAXINFO => {
            let Some(info) = (unsafe { (parameter.0 as *mut MINMAXINFO).as_mut() }) else { return false };
            let Some(area) = work_area(owner) else { return false };
            info.ptMinTrackSize = minimum_track(area, window_dpi(owner));
            true
        }
        // A modal dialog is still hidden when it disables its owner. Its loop shows it when the queue
        // first goes empty and then sends this, so the dialog is fitted once it is on screen.
        WM_ENTERIDLE if word.0 == MSGF_DIALOGBOX => {
            adopt(idle_dialog(parameter));
            false
        }
        // A dialog that fitted at first idle has no subclass. Broadcast display and work-area
        // changes reach its disabled editor owner too. Check again after an owner monitor move.
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_WINDOWPOSCHANGED | WM_SETTINGCHANGE
            if (message != WM_SETTINGCHANGE || word.0 == SPI_SETWORKAREA.0 as usize) && !unsafe { IsWindowEnabled(owner) }.as_bool() => {
            adopt_open_modals(owner);
            false
        }
        _ => false,
    }
}

fn adopt_open_modals(owner: HWND) {
    unsafe extern "system" fn collect(window: HWND, parameter: LPARAM) -> BOOL {
        unsafe { &mut *(parameter.0 as *mut Vec<HWND>) }.push(window);
        BOOL(1)
    }
    // Size changes can dispatch messages. Finish enumerating before changing any window.
    let mut windows = Vec::<HWND>::new();
    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    let _ = unsafe { EnumThreadWindows(thread, Some(collect), LPARAM((&mut windows as *mut Vec<HWND>) as isize)) };
    for window in windows {
        if window != owner && unsafe { GetAncestor(window, GA_ROOTOWNER) } == owner
            && unsafe { IsWindowVisible(window) }.as_bool()
            && unsafe { GetWindow(window, GW_OWNER) }.is_ok_and(|parent| !unsafe { IsWindowEnabled(parent) }.as_bool()) {
            adopt(window);
        }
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

#[derive(Default)]
struct DialogFit {
    viewport: RefCell<Option<Viewport>>,
    focus: Cell<isize>,
    refit_pending: Cell<bool>,
}

/// True when the dialog's frame is larger than the work area of its owner's monitor.
fn oversized(dialog: HWND) -> bool {
    let mut frame = RECT::default();
    if unsafe { GetWindowRect(dialog, &mut frame) }.is_err() {
        return false;
    }
    work_area(frame_owner(dialog)).and_then(|area| fit_frame(frame, area))
        .is_some_and(|fit| fit.scroll_x || fit.scroll_y)
}

// Ask a resizable dialog for the client area its own layout needs before installing the subclass
// that bounds the tracking size to the monitor. Ordinary fixed templates use their initial size.
fn resizable_minimum(dialog: HWND) -> Option<POINT> {
    if unsafe { GetWindowLongPtrW(dialog, GWL_STYLE) } as u32 & WS_THICKFRAME.0 == 0 { return None; }
    let (mut frame, mut client, mut limits) = (RECT::default(), RECT::default(), MINMAXINFO::default());
    unsafe {
        GetWindowRect(dialog, &mut frame).ok()?;
        GetClientRect(dialog, &mut client).ok()?;
        SendMessageW(dialog, WM_GETMINMAXINFO, None, Some(LPARAM((&mut limits as *mut MINMAXINFO) as isize)));
    }
    let x = limits.ptMinTrackSize.x - (frame.right - frame.left - client.right);
    let y = limits.ptMinTrackSize.y - (frame.bottom - frame.top - client.bottom);
    (x > 0 && y > 0).then_some(POINT { x, y })
}

/// Fits an owned dialog that is larger than the work area. A dialog that fits is left exactly as
/// it is: no subclass, no move and no timer, so its hierarchy, position and messages stay the
/// dialog manager's alone.
fn adopt(dialog: HWND) {
    if ADOPTED.with_borrow(|adopted| adopted.contains(&address(dialog))) || !own_dialog(dialog) {
        return;
    }
    let minimum = resizable_minimum(dialog);
    let mut client = RECT::default();
    let clipped = minimum.is_some_and(|size| unsafe { GetClientRect(dialog, &mut client) }.is_ok()
        && (size.x > client.right || size.y > client.bottom));
    if !oversized(dialog) && !clipped { return; }
    let state = Rc::new(DialogFit::default());
    let binding = Rc::into_raw(Rc::clone(&state));
    if !unsafe { SetWindowSubclass(dialog, Some(fit_proc), SUBCLASS_ID, binding as usize) }.as_bool() {
        drop(unsafe { Rc::from_raw(binding) });
        return;
    }
    ADOPTED.with_borrow_mut(|adopted| adopted.push(address(dialog)));
    fit_dialog(dialog, &state, minimum);
}

fn fit_dialog(dialog: HWND, state: &DialogFit, minimum: Option<POINT>) {
    let Ok(mut slot) = state.viewport.try_borrow_mut() else { return };
    if let Some(viewport) = Viewport::fit(dialog, minimum) {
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

struct UserResize {
    start: POINT,
    width: bool,
    height: bool,
}

/// Scroll state of a dialog that is smaller than its template. Sizes are client pixels.
struct Viewport {
    // Unscrolled template geometry at the DPI where the dialog was first fitted.
    template_dpi: u32,
    resizable: bool,
    user_resize: Option<UserResize>,
    template_frame: POINT,
    template_client: POINT,
    content: POINT,
    client: POINT,
    offset: POINT,
    line: POINT,
}

impl Viewport {
    /// Returns a viewport only when the dialog cannot keep its natural size. A dialog that fits is
    /// not touched.
    fn fit(window: HWND, minimum: Option<POINT>) -> Option<Self> {
        let area = work_area(frame_owner(window))?;
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame) }.ok()?;
        let fit = fit_frame(frame, area)?;
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        if !fit.scroll_x && !fit.scroll_y && minimum.is_none() {
            return None;
        }
        let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32;
        if style & (WS_HSCROLL | WS_VSCROLL).0 != 0 {
            // The dialog already scrolls its own content.
            let _ = unsafe { SetWindowPos(window, None, fit.left, fit.top, 0, 0, flags | SWP_NOSIZE) };
            return None;
        }

        let mut content = RECT::default();
        let mut line = RECT { right: 12, bottom: 12, ..Default::default() };
        unsafe {
            GetClientRect(window, &mut content).ok()?;
            let _ = MapDialogRect(window, &mut line);
        }
        let extent = minimum.unwrap_or(POINT { x: content.right, y: content.bottom });
        let mut viewport = Self {
            template_dpi: window_dpi(window), resizable: minimum.is_some(), user_resize: None,
            template_frame: POINT { x: frame.right - frame.left + (extent.x - content.right).max(0),
                y: frame.bottom - frame.top + (extent.y - content.bottom).max(0) },
            template_client: extent,
            content: extent,
            client: POINT::default(),
            offset: POINT::default(),
            line: POINT { x: line.right.max(1), y: line.bottom.max(1) },
        };
        viewport.layout(window, area, fit)?;
        Some(viewport)
    }

    fn frame_at_template_dpi(&self, window: HWND) -> Option<POINT> {
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame) }.ok()?;
        let dpi = i64::from(window_dpi(window));
        let scale = |size: i32| ((i64::from(size) * i64::from(self.template_dpi) + dpi / 2) / dpi) as i32;
        Some(POINT { x: scale(frame.right - frame.left), y: scale(frame.bottom - frame.top) })
    }

    fn refit(&mut self, window: HWND) -> Option<()> {
        let area = work_area(frame_owner(window))?;
        let dpi = window_dpi(window);
        let scaled = |value: i32| ((i64::from(value) * i64::from(dpi) + i64::from(self.template_dpi) / 2)
            / i64::from(self.template_dpi)) as i32;
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame) }.ok()?;
        frame.right = frame.left + scaled(self.template_frame.x);
        frame.bottom = frame.top + scaled(self.template_frame.y);
        let fit = fit_frame(frame, area)?;
        self.content = POINT { x: scaled(self.template_client.x), y: scaled(self.template_client.y) };
        let mut line = RECT { right: 12, bottom: 12, ..Default::default() };
        if unsafe { MapDialogRect(window, &mut line) }.is_ok() {
            self.line = POINT { x: line.right.max(1), y: line.bottom.max(1) };
        }
        if self.resizable { self.move_to(window, POINT::default()); }
        Self::clear_scrollbars(window);
        self.layout(window, area, fit)?;
        self.move_to(window, self.offset);
        Some(())
    }

    fn layout(&mut self, window: HWND, area: RECT, fit: FrameFit) -> Option<()> {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        let (mut width, mut height) = (fit.width, fit.height);
        unsafe { SetWindowPos(window, None, fit.left, fit.top, width, height, flags) }.ok()?;
        // A bar on one axis takes room from the other. Give that room back while the area allows it.
        for _ in 0..2 {
            self.measure(window)?;
            self.update_scrollbars(window);
            self.measure(window)?;
            let grow_x = if fit.scroll_x { 0 } else {
                (self.content.x - self.client.x).clamp(0, area.right - area.left - width)
            };
            let grow_y = if fit.scroll_y { 0 } else {
                (self.content.y - self.client.y).clamp(0, area.bottom - area.top - height)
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
        self.measure(window)?;
        self.update_scrollbars(window);
        Some(())
    }

    fn clear_scrollbars(window: HWND) {
        // Two existing bars can keep each other visible after the window grows.
        for bar in [SB_HORZ, SB_VERT] {
            let info = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE,
                nMin: 0, nMax: 0, nPage: 1, ..Default::default() };
            unsafe { SetScrollInfo(window, bar, &info, false); }
        }
    }

    fn resized(&mut self, window: HWND) -> Option<()> {
        self.move_to(window, POINT::default());
        Self::clear_scrollbars(window);
        for _ in 0..2 {
            self.measure(window)?;
            self.update_scrollbars(window);
        }
        self.measure(window)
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
        drop(unsafe { Rc::from_raw(data as *const DialogFit) });
        return result;
    }
    // Win32 relayout and the default procedure can send messages or destroy the dialog on this thread.
    let binding = data as *const DialogFit;
    unsafe { Rc::increment_strong_count(binding) };
    let state = unsafe { Rc::from_raw(binding) };
    match message {
        WM_GETMINMAXINFO if unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_THICKFRAME.0 != 0 => {
            let result = unsafe { DefSubclassProc(window, message, word, parameter) };
            if let Some(info) = unsafe { (parameter.0 as *mut MINMAXINFO).as_mut() }
                && let Some(area) = work_area(frame_owner(window)) {
                info.ptMinTrackSize.x = info.ptMinTrackSize.x.min(area.right - area.left);
                info.ptMinTrackSize.y = info.ptMinTrackSize.y.min(area.bottom - area.top);
            }
            return result;
        }
        WM_SIZE | WM_ENTERSIZEMOVE | WM_SIZING | WM_EXITSIZEMOVE => {
            if let Ok(mut slot) = state.viewport.try_borrow_mut() && let Some(viewport) = slot.as_mut()
                && viewport.resizable {
                match message {
                    WM_SIZE => {
                        let _ = viewport.resized(window);
                        state.focus.set(0);
                    }
                    WM_ENTERSIZEMOVE => {
                        viewport.user_resize = viewport.frame_at_template_dpi(window)
                            .map(|start| UserResize { start, width: false, height: false });
                    }
                    WM_SIZING => {
                        if let Some(drag) = &mut viewport.user_resize {
                            let edge = word.0 as u32;
                            let corner = matches!(edge, WMSZ_TOPLEFT | WMSZ_TOPRIGHT | WMSZ_BOTTOMLEFT | WMSZ_BOTTOMRIGHT);
                            drag.width |= corner || matches!(edge, WMSZ_LEFT | WMSZ_RIGHT);
                            drag.height |= corner || matches!(edge, WMSZ_TOP | WMSZ_BOTTOM);
                        }
                    }
                    _ => {
                        if let Some(drag) = viewport.user_resize.take()
                            && (drag.width || drag.height)
                            && let Some(size) = viewport.frame_at_template_dpi(window) {
                            if drag.width && size.x != drag.start.x { viewport.template_frame.x = size.x; }
                            if drag.height && size.y != drag.start.y { viewport.template_frame.y = size.y; }
                        }
                    }
                }
            }
        }
        // A nested modal of this dialog idles with this dialog as its owner.
        WM_ENTERIDLE if word.0 == MSGF_DIALOGBOX => adopt(idle_dialog(parameter)),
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
            let Ok(mut slot) = state.viewport.try_borrow_mut() else { return LRESULT(0) };
            let Some(viewport) = slot.as_mut() else { return LRESULT(0) };
            let refit = state.refit_pending.replace(false);
            if refit {
                let _ = viewport.refit(window);
            }
            let focus = unsafe { GetFocus() };
            let changed = state.focus.replace(address(focus)) != address(focus);
            if (refit || changed) && !focus.0.is_null() && unsafe { IsChild(window, focus) }.as_bool() {
                viewport.reveal(window, focus);
            }
            return LRESULT(0);
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE
            if message != WM_SETTINGCHANGE || word.0 == SPI_SETWORKAREA.0 as usize => {
            // Let the dialog manager scale controls at their unscrolled coordinates. Refit once
            // on the next existing timer tick, after the default DPI/display handling has settled.
            if message == WM_DPICHANGED && let Ok(mut slot) = state.viewport.try_borrow_mut()
                && let Some(viewport) = slot.as_mut() {
                viewport.move_to(window, POINT::default());
            }
            if state.viewport.try_borrow().map_or(true, |slot| slot.is_some()) {
                state.refit_pending.set(true);
                return unsafe { DefSubclassProc(window, message, word, parameter) };
            }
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
    use windows::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetDlgItem, GetNextDlgTabItem, IDCANCEL, KillTimer, SendMessageW, WM_CLOSE, WM_NEXTDLGCTL,
    };

    const AREA: RECT = RECT { left: 20, top: 20, right: 260, bottom: 170 };
    const SMALLER: RECT = RECT { left: -12, top: -4, right: 200, bottom: 132 };
    const RESTORED: RECT = RECT { left: -12, top: -4, right: 1200, bottom: 800 };

    thread_local! {
        static TICK: Cell<u16> = const { Cell::new(0) };
        static PHASE: Cell<&'static str> = const { Cell::new("before modal") };
        static TEMPLATE_SIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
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
        let visible_focus = || {
            let focus = unsafe { GetFocus() };
            let (mut origin, mut client, mut child) = (POINT::default(), RECT::default(), RECT::default());
            !focus.0.is_null() && unsafe {
                IsChild(dialog, focus).as_bool() && ClientToScreen(dialog, &mut origin).as_bool()
                    && GetClientRect(dialog, &mut client).is_ok() && GetWindowRect(focus, &mut child).is_ok()
            } && inside(child, RECT { left: origin.x, top: origin.y, right: origin.x + client.right, bottom: origin.y + client.bottom })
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
                if !visible_focus() || unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.ok() != Some(unsafe { GetFocus() }) {
                    return finish("the focused cancel button stayed outside the dialog viewport");
                }
                if !frame().is_some_and(|frame| inside(frame, AREA)) {
                    return finish("scrolling moved the dialog out of the work area");
                }
                TEST_WORK_AREA.set(Some(SMALLER));
                unsafe { SendMessageW(dialog, WM_DISPLAYCHANGE, None, None); }
            }
            22 => {
                if !frame().is_some_and(|rect| inside(rect, SMALLER)) || !visible_focus()
                    || unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.ok() != Some(unsafe { GetFocus() }) {
                    return finish("a work area change lost the focused button or left the frame outside");
                }
                // Navigate backwards using the dialog manager (Shift+Tab). No global key injection.
                let expected = unsafe { GetNextDlgTabItem(dialog, Some(GetFocus()), true) };
                unsafe { SendMessageW(dialog, WM_NEXTDLGCTL, Some(WPARAM(1)), None); }
                if expected.ok() != Some(unsafe { GetFocus() }) {
                    return finish("dialog navigation failed in the smaller viewport");
                }
            }
            32 => {
                if !visible_focus() { return finish("the next tab stop stayed outside the smaller viewport"); }
                TEST_WORK_AREA.set(Some(RESTORED));
                let Some(suggested) = frame() else { return finish("missing dialog frame"); };
                let dpi = window_dpi(dialog) as usize;
                unsafe {
                    SendMessageW(dialog, WM_DPICHANGED, Some(WPARAM(dpi | dpi << 16)),
                        Some(LPARAM((&suggested as *const RECT) as isize)));
                    SendMessageW(dialog, WM_SETTINGCHANGE, Some(WPARAM(SPI_SETWORKAREA.0 as usize)), None);
                }
            }
            42 => {
                let natural = frame().is_some_and(|rect| inside(rect, RESTORED)
                    && (rect.right - rect.left, rect.bottom - rect.top) == TEMPLATE_SIZE.get());
                let scrollbars = unsafe { GetWindowLongPtrW(dialog, GWL_STYLE) } as u32 & (WS_HSCROLL | WS_VSCROLL).0;
                if !natural || scrollbars != 0 || !visible_focus() {
                    return finish("restoring the work area did not restore the natural dialog and visible focus");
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
                // Start untouched on the real monitor, then shrink the work area while still open.
                TICK.set(u16::MAX / 2);
                assert_ne!(unsafe { SetTimer(Some(owner), 0x4E23, 30, Some(shrink_untouched)) }, 0);
                let answer = crate::insert_table_dialog::insert_table_options(owner);
                unsafe { let _ = KillTimer(Some(owner), 0x4E23); }
                assert!(matches!(answer, Ok(None)));
                assert_eq!(PHASE.get(), "adopted after shrink");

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

    unsafe extern "system" fn shrink_untouched(owner: HWND, _: u32, timer: usize, _: u32) {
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
        let untouched = !scrolls && !ADOPTED.with_borrow(|dialogs| dialogs.contains(&address(dialog)));
        let mut frame = RECT::default();
        if unsafe { GetWindowRect(dialog, &mut frame) }.is_ok() {
            TEMPLATE_SIZE.set((frame.right - frame.left, frame.bottom - frame.top));
        }
        let focus = unsafe { GetFocus() };
        TEST_WORK_AREA.set(Some(AREA));
        // Synchronous owner notification: no second WM_ENTERIDLE is pumped by the driver.
        unsafe { SendMessageW(owner, WM_SETTINGCHANGE, Some(WPARAM(SPI_SETWORKAREA.0 as usize)), None); }
        let fitted = unsafe { GetWindowRect(dialog, &mut frame) }.is_ok() && inside(frame, AREA)
            && ADOPTED.with_borrow(|dialogs| dialogs.contains(&address(dialog))) && unsafe { GetFocus() } == focus;
        PHASE.set(if !untouched { "a dialog that fits became a viewport" } else if !fitted {
            "the owner's work-area change did not fit the initially untouched dialog"
        } else { "adopted after shrink" });
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SendMessageW(dialog, WM_CLOSE, None, None);
        }
    }
}
