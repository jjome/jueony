//! 스크린 샷 넣기: the windows open now, by title, or 화면 캡처 of an area drawn on the screen.
//! Nothing is captured until the person presses 넣기 or draws the area.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetDC, GetDIBits, GetObjectW, GetStockObject, HBITMAP, HDC, HGDIOBJ, InvalidateRect,
    NULL_BRUSH, PAINTSTRUCT, PS_SOLID, Rectangle, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GetMessageW, GetSystemMetrics, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDC_CROSS, IDOK, IsIconic, IsWindow, IsWindowVisible, LoadCursorW, MSG,
    PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_MINIMIZE, SW_RESTORE,
    SW_SHOW, SetForegroundWindow, ShowWindow, TranslateMessage, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, w};

use crate::hangul_dialog::{Control, Kind, Layout, c};
use crate::picture_files::Pixels;
use crate::picture_form::{self as form, Form};

/// 스크린 샷's choices with the picture taken.
pub(crate) struct ScreenShot {
    pub(crate) picture: Pixels,
    pub(crate) inline: bool,
    pub(crate) drag: bool,
}

#[derive(Clone, Debug)]
struct OpenWindow {
    window: HWND,
    title: String,
}

/// The bitmap's pixels, blue, green, red, alpha from the top left.
pub(crate) fn bitmap_pixels(bitmap: HBITMAP) -> Option<Pixels> {
    let mut shape = BITMAP::default();
    let size = unsafe { GetObjectW(HGDIOBJ(bitmap.0), size_of::<BITMAP>() as i32, Some((&raw mut shape).cast())) };
    let (width, height) = (u32::try_from(shape.bmWidth).ok()?, shape.bmHeight.unsigned_abs());
    if size == 0 || width == 0 || height == 0 || u64::from(width) * u64::from(height) > 200_000_000 {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0_u8; width as usize * height as usize * 4];
    let screen = unsafe { GetDC(None) };
    let rows = unsafe { GetDIBits(screen, bitmap, 0, height, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) };
    unsafe { ReleaseDC(None, screen) };
    (rows as u32 == height).then_some(Pixels { width, height, bgra })
}

/// Draws into a new bitmap of `width`×`height` and reads it back, opaque.
fn drawn(width: i32, height: i32, draw: impl FnOnce(HDC, HDC) -> bool) -> Option<Pixels> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let screen = unsafe { GetDC(None) };
    let canvas = unsafe { CreateCompatibleDC(Some(screen)) };
    let bitmap = unsafe { CreateCompatibleBitmap(screen, width, height) };
    let before = unsafe { SelectObject(canvas, HGDIOBJ(bitmap.0)) };
    let done = draw(canvas, screen);
    unsafe { SelectObject(canvas, before) };
    let mut pixels = done.then(|| bitmap_pixels(bitmap)).flatten();
    let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
    let _ = unsafe { DeleteDC(canvas) };
    unsafe { ReleaseDC(None, screen) };
    if let Some(pixels) = &mut pixels {
        pixels.bgra.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
    }
    pixels
}

fn window_attribute<T: Default>(window: HWND, attribute: u32) -> Option<T> {
    windows::core::link!("dwmapi.dll" "system" fn DwmGetWindowAttribute(
        window: HWND, attribute: u32, value: *mut core::ffi::c_void, size: u32
    ) -> windows::core::HRESULT);
    let mut value = T::default();
    unsafe { DwmGetWindowAttribute(window, attribute, (&raw mut value).cast(), size_of::<T>() as u32) }.is_ok().then_some(value)
}

/// The windows of other programs that can be seen now.
fn open_windows() -> Vec<OpenWindow> {
    unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
        const CLOAKED: u32 = 14;
        let list = unsafe { &mut *(list.0 as *mut Vec<OpenWindow>) };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        if process == std::process::id() || !unsafe { IsWindowVisible(window) }.as_bool() || unsafe { IsIconic(window) }.as_bool()
            || window_attribute::<u32>(window, CLOAKED).unwrap_or(0) != 0
        {
            return true.into();
        }
        let length = unsafe { GetWindowTextLengthW(window) }.max(0) as usize;
        let mut buffer = vec![0_u16; length + 1];
        let read = unsafe { GetWindowTextW(window, &mut buffer) }.max(0) as usize;
        let title = String::from_utf16_lossy(&buffer[..read]).trim().to_owned();
        let mut area = RECT::default();
        let sized = unsafe { GetWindowRect(window, &mut area) }.is_ok() && area.right - area.left > 40 && area.bottom - area.top > 40;
        // The desktop itself.
        if !title.is_empty() && title != "Program Manager" && sized && list.len() < 100 {
            list.push(OpenWindow { window, title });
        }
        true.into()
    }
    let mut list: Vec<OpenWindow> = Vec::new();
    let _ = unsafe { EnumWindows(Some(add), LPARAM((&raw mut list) as isize)) };
    list
}

/// One window as it draws itself, without the shadow room around it.
fn capture_window(window: HWND) -> Option<Pixels> {
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    const EXTENDED_FRAME_BOUNDS: u32 = 9;
    const RENDER_FULL_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);
    if !unsafe { IsWindow(Some(window)) }.as_bool() {
        return None;
    }
    let mut area = RECT::default();
    unsafe { GetWindowRect(window, &mut area) }.ok()?;
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let whole = drawn(width, height, |canvas, _| unsafe { PrintWindow(window, canvas, RENDER_FULL_CONTENT) }.as_bool())?;
    let Some(frame) = window_attribute::<RECT>(window, EXTENDED_FRAME_BOUNDS) else { return Some(whole) };
    let inside = |value: i32| u32::try_from(value).unwrap_or(0);
    whole.cropped(inside(frame.left - area.left), inside(frame.top - area.top), inside(frame.right - frame.left), inside(frame.bottom - frame.top))
        .or(Some(whole))
}

const OK: u16 = IDOK.0 as u16;
const LIST: u16 = 11470;
const INLINE: u16 = 11471;
const DRAG: u16 = 11472;
const AREA: u16 = 11473;
static LAYOUT: Layout = Layout { width: 480, height: 310, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 8] = [
    c(OK, Kind::DefaultButton, [384, 11, 84, 28], "넣기(&D)"),
    c(2, Kind::Button, [384, 45, 84, 28], "취소"),
    c(AREA, Kind::Button, [384, 92, 84, 28], "화면 캡처(&S)"),
    c(0, Kind::Label, [16, 14, 340, 20], "사용할 수 있는 창"),
    c(LIST, Kind::List, [16, 38, 352, 180], ""),
    c(INLINE, Kind::Check, [16, 228, 160, 20], "글자처럼 취급(&C)"),
    c(DRAG, Kind::Check, [186, 228, 180, 20], "마우스로 크기 지정(&R)"),
    c(0, Kind::Label, [16, 256, 452, 40], "넣기를 누르면 고른 창을, 화면 캡처를 누르면 끌어서 고른 화면 영역을 넣습니다."),
];

/// Shows 스크린 샷. `Ok(None)`: given up; `Err`: the picture could not be taken.
pub(crate) fn take(owner: HWND) -> Result<Option<ScreenShot>, String> {
    let windows = open_windows();
    let chosen: Cell<Option<(bool, bool, Option<usize>)>> = Cell::new(None);
    let last = crate::picture_files::last_insert_options();
    let open = |window: HWND| {
        let titles: Vec<String> = windows.iter().map(|item| item.title.clone()).collect();
        form::fill_list(window, LIST, &titles, Some(0));
        form::enable(window, OK, !windows.is_empty());
        form::set_checked(window, INLINE, last.inline);
        form::set_checked(window, DRAG, last.drag);
    };
    let command = |window: HWND, id: u16, code: u16| {
        let row = match (id, code) {
            (OK, 0) | (LIST, 2) => match form::list_row(window, LIST) {
                Some(row) => Some(row),
                None => return true,
            },
            (AREA, 0) => None,
            _ => return false,
        };
        chosen.set(Some((form::checked(window, INLINE), form::checked(window, DRAG), row)));
        form::close(window, OK);
        true
    };
    form::run(owner, &Form { title: "스크린 샷", layout: &LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    let Some((inline, drag, row)) = chosen.get() else { return Ok(None) };
    let picture = match row {
        Some(row) => {
            let item = windows.get(row).ok_or("고른 창이 없습니다.")?;
            capture_window(item.window).ok_or("고른 창의 화면을 가져올 수 없습니다.")?
        }
        None => match capture_area(owner)? {
            Some(picture) => picture,
            None => return Ok(None),
        },
    };
    Ok(Some(ScreenShot { picture, inline, drag }))
}

/// What the area window shows and where the pointer went.
struct AreaState {
    canvas: HDC,
    size: (i32, i32),
    from: Cell<Option<POINT>>,
    to: Cell<POINT>,
    done: Cell<Option<RECT>>,
}

thread_local! {
    static AREA_STATE: RefCell<Option<std::rc::Rc<AreaState>>> = const { RefCell::new(None) };
}

fn area_rect(from: POINT, to: POINT) -> RECT {
    RECT { left: from.x.min(to.x), top: from.y.min(to.y), right: from.x.max(to.x), bottom: from.y.max(to.y) }
}

/// The screen as it stands with Jueony out of the way, then the area the person draws on it.
fn capture_area(owner: HWND) -> Result<Option<Pixels>, String> {
    let _ = unsafe { ShowWindow(owner, SW_MINIMIZE) };
    // The window's closing movement ends before the screen is read.
    std::thread::sleep(std::time::Duration::from_millis(350));
    let outcome = pick_area();
    let _ = unsafe { ShowWindow(owner, SW_RESTORE) };
    let _ = unsafe { SetForegroundWindow(owner) };
    outcome
}

fn pick_area() -> Result<Option<Pixels>, String> {
    let metric = |index| unsafe { GetSystemMetrics(index) };
    let (left, top) = (metric(SM_XVIRTUALSCREEN), metric(SM_YVIRTUALSCREEN));
    let (width, height) = (metric(SM_CXVIRTUALSCREEN), metric(SM_CYVIRTUALSCREEN));
    let failed = || "화면을 가져올 수 없습니다.".to_owned();
    let instance = HINSTANCE(unsafe { GetModuleHandleW(None) }.map_err(|_| failed())?.0);
    let class = w!("JueonyScreenArea");
    let description = WNDCLASSW {
        lpfnWndProc: Some(area_proc), hInstance: instance, hCursor: unsafe { LoadCursorW(None, IDC_CROSS) }.unwrap_or_default(),
        lpszClassName: class, ..Default::default()
    };
    // Registered once; a second time fails and the first stays.
    unsafe { RegisterClassW(&description) };

    let screen = unsafe { GetDC(None) };
    let canvas = unsafe { CreateCompatibleDC(Some(screen)) };
    let bitmap = unsafe { CreateCompatibleBitmap(screen, width, height) };
    let before = unsafe { SelectObject(canvas, HGDIOBJ(bitmap.0)) };
    let copied = unsafe { BitBlt(canvas, 0, 0, width, height, Some(screen), left, top, SRCCOPY | CAPTUREBLT) }.is_ok();
    let state = std::rc::Rc::new(AreaState {
        canvas, size: (width, height), from: Cell::new(None), to: Cell::new(POINT::default()), done: Cell::new(None),
    });
    AREA_STATE.set(Some(state.clone()));
    let window = if copied {
        unsafe { CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!(""), WS_POPUP, left, top, width, height, None, None, Some(instance), None) }.ok()
    } else {
        None
    };
    if let Some(window) = window {
        let _ = unsafe { ShowWindow(window, SW_SHOW) };
        let _ = unsafe { SetForegroundWindow(window) };
        let _ = unsafe { SetFocus(Some(window)) };
        let mut message = MSG::default();
        while unsafe { IsWindow(Some(window)) }.as_bool() {
            let more = unsafe { GetMessageW(&mut message, None, 0, 0) };
            if more.0 <= 0 {
                // The app is being closed: its own loop must see that too.
                if more.0 == 0 {
                    unsafe { PostQuitMessage(message.wParam.0 as i32) };
                }
                let _ = unsafe { DestroyWindow(window) };
                break;
            }
            let _ = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
    AREA_STATE.set(None);
    unsafe { SelectObject(canvas, before) };
    let whole = (window.is_some()).then(|| bitmap_pixels(bitmap)).flatten();
    let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
    let _ = unsafe { DeleteDC(canvas) };
    unsafe { ReleaseDC(None, screen) };
    let mut whole = whole.ok_or_else(failed)?;
    whole.bgra.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
    let Some(area) = state.done.get() else { return Ok(None) };
    Ok(whole.cropped(area.left as u32, area.top as u32, (area.right - area.left) as u32, (area.bottom - area.top) as u32))
}

fn pointer(parameter: LPARAM, size: (i32, i32)) -> POINT {
    let (x, y) = (i32::from(parameter.0 as u16 as i16), i32::from((parameter.0 >> 16) as u16 as i16));
    POINT { x: x.clamp(0, size.0), y: y.clamp(0, size.1) }
}

unsafe extern "system" fn area_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> LRESULT {
    let Some(state) = AREA_STATE.with_borrow(Clone::clone) else { return unsafe { DefWindowProcW(window, message, word, parameter) } };
    match message {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let canvas = unsafe { BeginPaint(window, &mut paint) };
            let part = paint.rcPaint;
            unsafe {
                let _ = BitBlt(canvas, part.left, part.top, part.right - part.left, part.bottom - part.top, Some(state.canvas), part.left, part.top, SRCCOPY);
            }
            if let Some(from) = state.from.get() {
                let area = area_rect(from, state.to.get());
                unsafe {
                    let pen = CreatePen(PS_SOLID, 2, COLORREF(0x00EA_9314));
                    let (old_pen, old_brush) = (SelectObject(canvas, HGDIOBJ(pen.0)), SelectObject(canvas, GetStockObject(NULL_BRUSH)));
                    let _ = Rectangle(canvas, area.left, area.top, area.right, area.bottom);
                    SelectObject(canvas, old_pen);
                    SelectObject(canvas, old_brush);
                    let _ = DeleteObject(HGDIOBJ(pen.0));
                }
            }
            let _ = unsafe { EndPaint(window, &paint) };
        }
        WM_LBUTTONDOWN => {
            let at = pointer(parameter, state.size);
            state.from.set(Some(at));
            state.to.set(at);
            unsafe { SetCapture(window) };
        }
        WM_MOUSEMOVE if state.from.get().is_some() => {
            state.to.set(pointer(parameter, state.size));
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }
        WM_LBUTTONUP => {
            let Some(from) = state.from.take() else { return LRESULT(0) };
            let _ = unsafe { ReleaseCapture() };
            let area = area_rect(from, pointer(parameter, state.size));
            // A click without a drag keeps waiting.
            if area.right - area.left >= 4 && area.bottom - area.top >= 4 {
                state.done.set(Some(area));
                let _ = unsafe { DestroyWindow(window) };
            }
        }
        WM_RBUTTONDOWN | WM_CLOSE => {
            let _ = unsafe { DestroyWindow(window) };
        }
        WM_KEYDOWN if word.0 == usize::from(VK_ESCAPE.0) => {
            let _ = unsafe { DestroyWindow(window) };
        }
        _ => return unsafe { DefWindowProcW(window, message, word, parameter) },
    }
    LRESULT(0)
}
