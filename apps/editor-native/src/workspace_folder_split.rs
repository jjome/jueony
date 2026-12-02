use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::MapWindowPoints,
        UI::{
            Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, SetFocus, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_UP},
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::{
                DLGC_WANTARROWS, DLGC_WANTMESSAGE, GetClientRect, GetParent, GetWindowRect, IDC_SIZENS, LB_GETTOPINDEX, LB_SETTOPINDEX, LoadCursorW, MINMAXINFO, MapDialogRect, MoveWindow, SendMessageW, SetCursor, WM_GETDLGCODE, WM_KEYDOWN, WM_SETCURSOR,
                WM_CANCELMODE, WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY,
            },
        },
    },
    core::{Error, Result, w},
};
use super::{CONTROLS, FOLDER_HEADING, FOLDER_SPLITTER, INLINE_FOLDERS, THREADS, WORKSPACES, control};

const DEFAULT_SHARE: i32 = 570;
const MIN_CLIENT_DLU: (i32, i32) = (392, 242);
pub(super) const RELAYOUT: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 77;

#[derive(Clone, Copy)]
struct Drag {
    start_y: i32,
    upper: i32,
    saved_share: i32,
}

pub(super) struct FolderSplit {
    drag: Cell<Option<Drag>>,
    share: Cell<i32>,
    confirmed_share: Cell<i32>,
    dpi_scroll: Cell<Option<[isize; 2]>>,
}

fn units(window: HWND, x: i32, y: i32) -> Result<(i32, i32)> {
    let mut rect = RECT { right: x, bottom: y, ..RECT::default() };
    unsafe { MapDialogRect(window, &mut rect)? };
    Ok((rect.right, rect.bottom))
}

struct Limits {
    start: i32,
    total: i32,
    minimum: i32,
}

impl Limits {
    fn new(window: HWND) -> Result<Self> {
        let mut client = RECT::default();
        unsafe { GetClientRect(window, &mut client)? };
        let start = units(window, 0, 28)?.1;
        let footer = units(window, 0, 119)?.1;
        let gap = units(window, 0, 22)?.1;
        let height = client.bottom.max(units(window, 0, MIN_CLIENT_DLU.1)?.1);
        Ok(Self { start, total: (height - footer - start - gap).max(0), minimum: units(window, 0, 28)?.1 })
    }

    fn upper(&self, share: i32) -> i32 {
        let (low, high) = self.bounds();
        (self.total * share / 1000).clamp(low, high)
    }

    fn bounds(&self) -> (i32, i32) {
        let min = self.minimum.min(self.total / 2);
        (min, self.total - min)
    }
}

impl FolderSplit {
    pub(super) fn new(saved_share: Option<u16>) -> Self {
        let share = saved_share.map_or(DEFAULT_SHARE, i32::from);
        Self { share: Cell::new(share), confirmed_share: Cell::new(share), dpi_scroll: Cell::new(None), drag: Cell::new(None) }
    }

    pub(super) fn confirmed_share(&self) -> u16 {
        self.confirmed_share.get() as u16
    }

    pub(super) fn install(&self, window: HWND) -> Result<()> {
        let grip = control(window, FOLDER_SPLITTER)?;
        if !unsafe { SetWindowSubclass(grip, Some(grip_proc), 1, self as *const Self as usize) }.as_bool() {
            return Err(Error::from_thread());
        }
        crate::accessibility::set_control_name(grip, Some(w!("채팅 및 연결 폴더 목록 높이 조절")));
        self.layout(window)
    }

    pub(super) fn limit_window(window: HWND, info: &mut MINMAXINFO) -> Result<()> {
        let mut client = RECT::default();
        let mut frame = RECT::default();
        unsafe {
            GetClientRect(window, &mut client)?;
            GetWindowRect(window, &mut frame)?;
        }
        let (width, height) = units(window, MIN_CLIENT_DLU.0, MIN_CLIENT_DLU.1)?;
        info.ptMinTrackSize.x = width + frame.right - frame.left - client.right;
        info.ptMinTrackSize.y = height + frame.bottom - frame.top - client.bottom;
        Ok(())
    }

    pub(super) fn capture_dpi_scroll(&self, window: HWND) {
        if self.dpi_scroll.get().is_none() {
            self.dpi_scroll.set(Some([THREADS, INLINE_FOLDERS].map(|id| {
                control(window, id).map_or(-1, list_top)
            })));
        }
    }

    pub(super) fn finish_dpi_layout(&self, window: HWND) -> Result<()> {
        self.layout(window)?;
        if let Some(indices) = self.dpi_scroll.take() {
            for (id, top) in [THREADS, INLINE_FOLDERS].into_iter().zip(indices) {
                restore_top(control(window, id)?, top);
            }
        }
        Ok(())
    }

    pub(super) fn layout(&self, window: HWND) -> Result<()> {
        let limits = Limits::new(window)?;
        let upper = limits.upper(self.share.get());
        let offset = crate::screen_fit::dialog_scroll_offset(window);
        let start = limits.start - offset.y;
        let y = start + upper;
        let (left, grip) = units(window, 202, 8)?;
        let (right, label) = units(window, 380, 14)?;
        let width = right - left;
        let left = left - offset.x;
        let move_control = |id, x, top, width, height: i32| unsafe {
            MoveWindow(control(window, id)?, x, top, width, height.max(0), true)
        };
        resize_list(control(window, THREADS)?, left, start, width, upper)?;
        move_control(FOLDER_SPLITTER, left, y, width, grip)?;
        move_control(FOLDER_HEADING, left, y + grip, width, label)?;
        resize_list(control(window, INLINE_FOLDERS)?, left, y + grip + label, width, limits.total - upper)?;
        let bottom = start + limits.total + units(window, 0, 22)?.1;
        let (x, _) = units(window, 12, 0)?;
        let (width, _) = units(window, 178, 0)?;
        move_control(WORKSPACES, x - offset.x, start, width, bottom - start)?;
        for &(id, _, [x, y, w, h], _, _) in CONTROLS.iter().filter(|item| item.2[1] >= 200) {
            let (x, y) = units(window, x.into(), i32::from(y) - 200)?;
            let (w, h) = units(window, w.into(), h.into())?;
            move_control(id, x - offset.x, bottom + y, w, h)?;
        }
        Ok(())
    }

    fn adjust(&self, window: HWND, limits: &Limits, upper: i32) {
        if limits.total == 0 { return; }
        let (low, high) = limits.bounds();
        let upper = upper.clamp(low, high);
        if upper == limits.upper(self.share.get()) { return; }
        let share = if upper == low {
            0
        } else if upper == high {
            1000
        } else {
            // Layout truncates the pixel height. Round the stored ratio up.
            (upper * 1000 + limits.total - 1) / limits.total
        };
        self.share.set(share);
        let _ = self.layout(window);
    }

    fn cancel_drag(&self, window: HWND) -> bool {
        let Some(drag) = self.drag.take() else { return false };
        self.share.set(drag.saved_share);
        let _ = self.layout(window);
        true
    }
}

fn pointer_y(grip: HWND, window: HWND, data: LPARAM) -> i32 {
    let mut point = POINT { x: 0, y: i32::from((data.0 >> 16) as i16) };
    unsafe { MapWindowPoints(Some(grip), Some(window), std::slice::from_mut(&mut point)); }
    point.y + crate::screen_fit::dialog_scroll_offset(window).y
}

fn list_top(list: HWND) -> isize {
    unsafe { SendMessageW(list, LB_GETTOPINDEX, None, None) }.0
}

fn restore_top(list: HWND, top: isize) {
    if top >= 0 && list_top(list) != top {
        unsafe { SendMessageW(list, LB_SETTOPINDEX, Some(WPARAM(top as usize)), None) };
    }
}

fn resize_list(list: HWND, x: i32, y: i32, width: i32, height: i32) -> Result<()> {
    let top = list_top(list);
    unsafe { MoveWindow(list, x, y, width, height, true)? };
    restore_top(list, top);
    Ok(())
}

unsafe extern "system" fn grip_proc(
    grip: HWND, message: u32, word: WPARAM, data: LPARAM, _: usize, reference: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        crate::accessibility::set_control_name(grip, None);
    }
    let split = unsafe { &*(reference as *const FolderSplit) };
    if let Ok(window) = unsafe { GetParent(grip) } {
        match message {
            WM_GETDLGCODE => {
                let original = unsafe { DefSubclassProc(grip, message, word, data) };
                let mut flags = DLGC_WANTARROWS;
                if split.drag.get().is_some() && word.0 as u16 == VK_ESCAPE.0 {
                    flags |= DLGC_WANTMESSAGE;
                }
                return LRESULT(original.0 | flags as isize);
            }
            WM_SETCURSOR => {
                if let Ok(cursor) = unsafe { LoadCursorW(None, IDC_SIZENS) } {
                    let _ = unsafe { SetCursor(Some(cursor)) };
                    return LRESULT(1);
                }
            }
            WM_LBUTTONDOWN => {
                if let Ok(limits) = Limits::new(window) {
                    let start_y = pointer_y(grip, window, data);
                    unsafe { let _ = SetFocus(Some(grip)); let _ = SetCapture(grip); }
                    if unsafe { GetCapture() } == grip {
                        let saved_share = split.share.get();
                        split.drag.set(Some(Drag { start_y, upper: limits.upper(saved_share), saved_share }));
                    }
                }
                return LRESULT(0);
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if unsafe { GetCapture() } == grip && split.drag.get().is_some() => {
                if let (Some(drag), Ok(limits)) = (split.drag.get(), Limits::new(window)) {
                    let delta = pointer_y(grip, window, data) - drag.start_y;
                    if delta == 0 {
                        split.share.set(drag.saved_share);
                        let _ = split.layout(window);
                    } else {
                        split.adjust(window, &limits, drag.upper + delta);
                    }
                }
                if message == WM_LBUTTONUP {
                    split.drag.take();
                    split.confirmed_share.set(split.share.get());
                    let _ = unsafe { ReleaseCapture() };
                }
                return LRESULT(0);
            }
            WM_CANCELMODE | WM_CAPTURECHANGED => {
                if split.cancel_drag(window) && message == WM_CANCELMODE && unsafe { GetCapture() } == grip {
                    let _ = unsafe { ReleaseCapture() };
                }
            }
            WM_KEYDOWN => {
                if word.0 as u16 == VK_ESCAPE.0 && split.cancel_drag(window) {
                    if unsafe { GetCapture() } == grip { let _ = unsafe { ReleaseCapture() }; }
                    return LRESULT(0);
                }
                let Ok(limits) = Limits::new(window) else {
                    return unsafe { DefSubclassProc(grip, message, word, data) };
                };
                let step = units(window, 0, 8).map_or(1, |(_, pixels)| pixels.max(1));
                let upper = limits.upper(split.share.get());
                let wanted = match word.0 as u16 {
                    key if key == VK_UP.0 => Some(upper - step),
                    key if key == VK_DOWN.0 => Some(upper + step),
                    key if key == VK_HOME.0 => Some(0),
                    key if key == VK_END.0 => Some(limits.total),
                    _ => None,
                };
                if let Some(wanted) = wanted {
                    if split.drag.get().is_none() {
                        split.adjust(window, &limits, wanted);
                        split.confirmed_share.set(split.share.get());
                    }
                    return LRESULT(0);
                }
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(grip, message, word, data) }
}
