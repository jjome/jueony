//! Long conversions, exports, comparisons and searches away from the window's thread, with a small
//! window that shows how far the work is and stops it.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{PBM_SETMARQUEE, PBM_SETPOS, PBM_SETRANGE32, PBS_MARQUEE, PROGRESS_CLASSW};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GWL_STYLE, GetDlgItem, GetWindowLongPtrW, GetWindowRect,
    IDCANCEL, KillTimer, SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowTextW, WINDOW_EX_STYLE,
    WINDOW_LONG_PTR_INDEX, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_TIMER, WS_CHILD, WS_VISIBLE,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

/// How long work may take before its window comes up.
const PATIENCE: Duration = Duration::from_millis(400);
const CANCEL: u16 = IDCANCEL.0 as u16;
const TEXT: u16 = 2900;
const BAR_PLACE: u16 = 2901;
const BAR: u16 = 2902;
const TICK: usize = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 420, height: 108, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 3] = [
    c(TEXT, Kind::Status, [16, 14, 388, 20], ""),
    c(BAR_PLACE, Kind::OwnerStatic, [16, 40, 388, 16], ""),
    c(CANCEL, Kind::Button, [322, 70, 82, 26], "취소"),
];

/// What the working thread tells and asks.
#[derive(Default)]
pub(crate) struct Progress {
    done: AtomicU32,
    /// 0 while nobody knows how much there is.
    total: AtomicU32,
    stopped: AtomicBool,
    text: Mutex<String>,
}

impl Progress {
    pub(crate) fn step(&self, done: u32, total: u32) {
        self.total.store(total, Ordering::Relaxed);
        self.done.store(done, Ordering::Relaxed);
    }

    /// The line over the bar.
    pub(crate) fn tell(&self, text: impl Into<String>) {
        if let Ok(mut kept) = self.text.lock() {
            *kept = text.into();
        }
    }

    /// Whether 취소 was pressed: the work ends as soon as it can.
    pub(crate) fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }
}

/// Why there is no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoResult {
    Cancelled,
    Failed,
}

impl NoResult {
    pub(crate) fn notice(self) -> &'static str {
        match self {
            Self::Cancelled => "작업을 취소했습니다.",
            Self::Failed => "작업을 끝내지 못했습니다.",
        }
    }
}

struct State<'a> {
    progress: &'a Progress,
    /// Takes a finished result in: true once the work is over.
    over: &'a dyn Fn() -> bool,
    bar: Cell<Option<HWND>>,
    total: Cell<u32>,
    shown: RefCell<String>,
    cancelled: Cell<bool>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Runs `work` on a thread of its own and waits with the window alive. The caller holds no borrow
/// of the window's state meanwhile. After 취소 the work goes on unseen until it notices, and its
/// result is dropped.
pub(crate) fn run<T: Send + 'static>(
    owner: HWND, title: &str, text: &str, work: impl FnOnce(&Progress) -> T + Send + 'static,
) -> Result<T, NoResult> {
    let progress = Arc::new(Progress::default());
    progress.tell(text);
    if cfg!(test) {
        return Ok(work(&progress));
    }
    let (send, receive): (_, Receiver<T>) = channel();
    let told = Arc::clone(&progress);
    std::thread::spawn(move || {
        let _ = send.send(work(&told));
    });
    match receive.recv_timeout(PATIENCE) {
        Ok(result) => return Ok(result),
        Err(RecvTimeoutError::Disconnected) => return Err(NoResult::Failed),
        Err(RecvTimeoutError::Timeout) => {}
    }
    let result: RefCell<Option<T>> = RefCell::new(None);
    let over = || match receive.try_recv() {
        Ok(value) => {
            *result.borrow_mut() = Some(value);
            true
        }
        Err(TryRecvError::Disconnected) => true,
        Err(TryRecvError::Empty) => false,
    };
    let state = State {
        progress: &progress, over: &over, bar: Cell::new(None), total: Cell::new(0), shown: RefCell::default(), cancelled: Cell::new(false),
    };
    let template = hd::template(title, &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(|_| NoResult::Failed)?;
    let ended = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&raw const state) as isize),
        )
    };
    if state.cancelled.get() {
        return Err(NoResult::Cancelled);
    }
    if ended <= 0 && result.borrow().is_none() {
        // Without its window the work is waited for.
        return receive.recv().map_err(|_| NoResult::Failed);
    }
    result.into_inner().ok_or(NoResult::Failed)
}

fn start_bar(window: HWND) -> Option<HWND> {
    let place = unsafe { GetDlgItem(Some(window), i32::from(BAR_PLACE)) }.ok()?;
    let mut area = windows::Win32::Foundation::RECT::default();
    unsafe { GetWindowRect(place, &mut area) }.ok()?;
    let mut corners = [
        windows::Win32::Foundation::POINT { x: area.left, y: area.top },
        windows::Win32::Foundation::POINT { x: area.right, y: area.bottom },
    ];
    unsafe { MapWindowPoints(None, Some(window), &mut corners) };
    let bar = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0), PROGRESS_CLASSW, PCWSTR::null(), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(PBS_MARQUEE),
            corners[0].x, corners[0].y, corners[1].x - corners[0].x, corners[1].y - corners[0].y, Some(window),
            Some(windows::Win32::UI::WindowsAndMessaging::HMENU(usize::from(BAR) as *mut core::ffi::c_void)), None, None,
        )
    }.ok()?;
    unsafe { SendMessageW(bar, PBM_SETMARQUEE, Some(WPARAM(1)), Some(LPARAM(30))) };
    Some(bar)
}

fn refresh(window: HWND, state: &State) {
    let text = state.progress.text.lock().map(|text| text.clone()).unwrap_or_default();
    if *state.shown.borrow() != text {
        if let Ok(line) = unsafe { GetDlgItem(Some(window), i32::from(TEXT)) } {
            let shown = wide(&text);
            let _ = unsafe { SetWindowTextW(line, PCWSTR(shown.as_ptr())) };
        }
        *state.shown.borrow_mut() = text;
    }
    let total = state.progress.total.load(Ordering::Relaxed);
    let Some(bar) = state.bar.get().filter(|_| total > 0) else { return };
    unsafe {
        if state.total.replace(total) != total {
            SendMessageW(bar, PBM_SETMARQUEE, Some(WPARAM(0)), Some(LPARAM(0)));
            let style = GetWindowLongPtrW(bar, GWL_STYLE);
            SetWindowLongPtrW(bar, GWL_STYLE, style & !(PBS_MARQUEE as isize));
            SendMessageW(bar, PBM_SETRANGE32, Some(WPARAM(0)), Some(LPARAM(total as isize)));
        }
        SendMessageW(bar, PBM_SETPOS, Some(WPARAM(state.progress.done.load(Ordering::Relaxed) as usize)), Some(LPARAM(0)));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        state.bar.set(start_bar(window));
        refresh(window, state);
        unsafe { SetTimer(Some(window), TICK, 50, None) };
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    let end = |code: isize| {
        let _ = unsafe { KillTimer(Some(window), TICK) };
        let _ = unsafe { EndDialog(window, code) };
    };
    match message {
        WM_TIMER if word.0 == TICK => {
            if (state.over)() {
                end(1);
            } else {
                refresh(window, state);
            }
            return 1;
        }
        WM_CLOSE => {}
        WM_COMMAND if word.0 as u16 == CANCEL => {}
        _ => return hd::handle(window, message, word, parameter).unwrap_or(0),
    }
    // A result that came in the same moment is kept.
    if !(state.over)() {
        state.progress.stopped.store(true, Ordering::Relaxed);
        state.cancelled.set(true);
    }
    end(1);
    1
}
