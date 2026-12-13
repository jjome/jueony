//! Hangul 2024's 프레젠테이션 범위 (도구 > 프레젠테이션 > 프레젠테이션 범위): which sections the show
//! goes through. Laid out as Hangul's window measures (268 x 270 with its title bar, 12-13 UI
//! Automation dump and capture): 문서 전체 and 일부분 in a frame, the 구역 list under 일부분, and
//! 설정 and 취소.
//!
//! What Hangul does with it (12-13, a private Hangul saving after each choice): a section takes
//! part in the show when it holds 프레젠테이션 설정, so the list starts with those sections selected
//! and 일부분 chosen when some but not all of them do (문서 전체 otherwise, the list greyed with
//! every row selected). A click turns a row on or off. 설정 gives every newly chosen section
//! Hangul's first settings (white, no effect) and takes the settings out of the sections left
//! out; sections that keep theirs are not touched. A double click opens 프레젠테이션 설정 for that
//! section.

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, HGDIOBJ,
    InvalidateRect, LineTo, MoveToEx, PS_SOLID, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCOUNT, LB_GETSEL, LB_SETSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const WHOLE: u16 = 3500;
const PART: u16 = 3501;
const HEADER: u16 = 3502;
const LIST: u16 = 3503;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// BN_CLICKED.
const CLICKED: u16 = 0;
/// LBN_DBLCLK.
const DOUBLE_CLICKED: u16 = 2;

/// What the dialog shows: 문서 전체 or 일부분 and the selected sections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Range {
    pub(crate) whole: bool,
    pub(crate) selected: Vec<bool>,
}

impl Range {
    /// The range a document's sections stand for: `stored[i]` is whether section `i` holds
    /// 프레젠테이션 설정. 일부분 when some but not all do; under 문서 전체 every row is selected.
    pub(crate) fn of(stored: &[bool]) -> Self {
        let count = stored.iter().filter(|stored| **stored).count();
        let whole = count == 0 || count == stored.len();
        Self { whole, selected: if whole { vec![true; stored.len()] } else { stored.to_vec() } }
    }

    /// The sections that hold 프레젠테이션 설정 after 설정.
    pub(crate) fn chosen(&self) -> Vec<bool> {
        if self.whole { vec![true; self.selected.len()] } else { self.selected.clone() }
    }
}

/// How the dialog closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// 설정: the sections that take part in the show.
    Set(Vec<bool>),
    /// A double click on section `section`: open 프레젠테이션 설정 for it, then this dialog again
    /// with `pending`.
    Edit { section: usize, pending: Range },
}

static LAYOUT: Layout = Layout {
    width: 266,
    height: 239,
    controls: &CONTROLS,
    decor: &[Decor::Frame([13, 11, 153, 215])],
};

static CONTROLS: [Control; 6] = [
    c(SET, Kind::DefaultButton, [175, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [175, 45, 80, 28], "취소"),
    c(WHOLE, Kind::Radio, [30, 24, 74, 18], "문서 전체"),
    c(PART, Kind::Radio, [30, 48, 60, 18], "일부분"),
    c(HEADER, Kind::OwnerStatic, [50, 69, 96, 22], ""),
    c(LIST, Kind::MultiList, [51, 92, 94, 120], ""),
];

struct State {
    start: Range,
    result: RefCell<Option<Outcome>>,
}

/// Shows 프레젠테이션 범위 over `start`.
pub(crate) fn show(owner: HWND, start: Range) -> Option<Outcome> {
    let state = State { start, result: RefCell::new(None) };
    let template = hd::template("프레젠테이션 범위", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn whole(window: HWND) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(WHOLE)) == 1 }
}

/// Shows the rows of `pending` (the 일부분 choice), or under 문서 전체 every row selected and the
/// list and its header greyed, as Hangul does.
fn refresh(window: HWND, pending: &[bool]) {
    let Some(list) = item(window, LIST) else { return };
    let whole = whole(window);
    let count = usize::try_from(unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0).unwrap_or(0);
    for index in 0..count {
        let on = whole || pending.get(index).copied().unwrap_or(false);
        unsafe { SendMessageW(list, LB_SETSEL, Some(WPARAM(usize::from(on))), Some(LPARAM(index as isize))) };
    }
    let _ = unsafe { EnableWindow(list, !whole) };
    for id in [LIST, HEADER] {
        if let Some(control) = item(window, id) {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
}

fn selection(list: HWND, count: usize) -> Vec<bool> {
    (0..count).map(|index| unsafe { SendMessageW(list, LB_GETSEL, Some(WPARAM(index)), None) }.0 > 0).collect()
}

fn current(window: HWND) -> Range {
    let list = item(window, LIST);
    let count = list.map_or(0, |list| usize::try_from(unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0).unwrap_or(0));
    Range { whole: whole(window), selected: list.map_or_else(Vec::new, |list| selection(list, count)) }
}

fn colour([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

/// The 구역 header over the list: a light grey band in the list's frame with a second column.
fn draw_header(window: HWND, drawn: &DRAWITEMSTRUCT) {
    let dc = drawn.hDC;
    let area = drawn.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    let enabled = !whole(window);
    unsafe {
        let white = CreateSolidBrush(colour([255, 255, 255]));
        FillRect(dc, &area, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
        let band = CreateSolidBrush(colour([235, 235, 235]));
        let inner = RECT { left: area.left + 1, top: area.top + 1, right: area.right - 1, bottom: area.bottom };
        FillRect(dc, &inner, band);
        let _ = DeleteObject(HGDIOBJ(band.0));
        let pen = CreatePen(PS_SOLID, 1, colour([217, 217, 217]));
        let old = SelectObject(dc, HGDIOBJ(pen.0));
        let _ = MoveToEx(dc, area.left, area.bottom, None);
        let _ = LineTo(dc, area.left, area.top);
        let _ = LineTo(dc, area.right - 1, area.top);
        let _ = LineTo(dc, area.right - 1, area.bottom);
        // The empty second column starts 70 pixels in.
        let _ = MoveToEx(dc, area.left + s(70), area.top + 1, None);
        let _ = LineTo(dc, area.left + s(70), area.bottom);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, colour(if enabled { [118, 118, 118] } else { [180, 180, 180] }));
        let mut text: Vec<u16> = "구역".encode_utf16().collect();
        let mut rect = RECT { left: area.left + s(11), ..inner };
        DrawTextW(dc, &mut text, &mut rect, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    thread_local! {
        /// The 일부분 rows kept while 문서 전체 shows every row selected.
        static PENDING: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let (Some(state), Some(list)) = (state(window), item(window, LIST)) {
            for index in 0..state.start.selected.len() {
                let wide: Vec<u16> = (index + 1).to_string().encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            let chosen = if state.start.whole { WHOLE } else { PART };
            let _ = unsafe { CheckRadioButton(window, i32::from(WHOLE), i32::from(PART), i32::from(chosen)) };
            PENDING.set(state.start.selected.clone());
            PENDING.with_borrow(|pending| refresh(window, pending));
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let drawn = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if drawn.CtlID as u16 == HEADER {
            draw_header(window, drawn);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_COMMAND => {
            let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
            match (id, code) {
                (CANCEL, CLICKED) => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                }
                (SET, CLICKED) => {
                    *state.result.borrow_mut() = Some(Outcome::Set(current(window).chosen()));
                    let _ = unsafe { EndDialog(window, SET as isize) };
                }
                (WHOLE | PART, CLICKED) => {
                    // Leaving 일부분 keeps its rows to show again.
                    if let Some(list) = item(window, LIST).filter(|list| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(*list) }.as_bool()) {
                        PENDING.set(selection(list, state.start.selected.len()));
                    }
                    PENDING.with_borrow(|pending| refresh(window, pending));
                }
                (LIST, DOUBLE_CLICKED) => {
                    let Some(list) = item(window, LIST) else { return 1 };
                    // LB_GETCARETINDEX: the row double-clicked.
                    let row = unsafe { SendMessageW(list, 0x019F, None, None) }.0;
                    let Ok(row) = usize::try_from(row) else { return 1 };
                    *state.result.borrow_mut() = Some(Outcome::Edit { section: row, pending: current(window) });
                    let _ = unsafe { EndDialog(window, SET as isize) };
                }
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_starts_from_the_sections_holding_settings() {
        // 12-13: Hangul opens 일부분 with sections 1 and 3 when only they hold settings, and
        // 문서 전체 when every section or none does.
        assert_eq!(Range::of(&[true, false, true]), Range { whole: false, selected: vec![true, false, true] });
        assert_eq!(Range::of(&[true, true, true]), Range { whole: true, selected: vec![true; 3] });
        assert_eq!(Range::of(&[false]), Range { whole: true, selected: vec![true] });
    }

    #[test]
    fn whole_chooses_every_section() {
        assert_eq!(Range { whole: true, selected: vec![false, true] }.chosen(), vec![true, true]);
        assert_eq!(Range { whole: false, selected: vec![false, true] }.chosen(), vec![false, true]);
    }

    #[test]
    fn the_window_is_laid_out_as_hangul_s() {
        // Hangul's window is 268 x 270 with a 31-pixel title bar and 1-pixel edges.
        assert_eq!((LAYOUT.width, LAYOUT.height), (266, 239));
        let list = CONTROLS.iter().find(|control| control.id == LIST).unwrap();
        assert_eq!(list.rect, [51, 92, 94, 120], "rows below the 구역 header, 24 pixels each");
    }
}
