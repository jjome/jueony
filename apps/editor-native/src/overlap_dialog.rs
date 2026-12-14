//! Hangul 2024's 글자 겹치기 dialog: the letters to overlap, the shape that goes around them
//! and a preview. The result is the enclosed character Unicode has for that pair; shapes
//! without one are shown greyed.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    Ellipse, FillRect, FrameRect, GetStockObject, HBRUSH, HDC, HGDIOBJ, InvalidateRect, LOGFONTW, NULL_BRUSH, PS_SOLID, Polygon,
    Rectangle, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const TEXT: u16 = 2770;
/// The fourteen 겹치기 종류 buttons, in Hangul's order.
const SHAPE: u16 = 2771;
const SIZE: u16 = 2790;
const PREVIEW: u16 = 2792;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// Shapes that have enclosed characters: 테두리 없음, 원, 반전된 원, 사각형, 반전된 사각형.
const USABLE: u16 = 5;

const fn shape(index: u16) -> Control {
    let rect = [42 + (index % 5) as i32 * 46, 83 + (index / 5) as i32 * 46, 40, 40];
    if index < USABLE { c(SHAPE + index, Kind::OwnerButton, rect, "") } else { off(SHAPE + index, Kind::OwnerButton, rect, "") }
}

// Positions follow Hangul 2024's 글자 겹치기 (600 x 332 with its title bar).
static LAYOUT: Layout = Layout { width: 598, height: 301, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 23] = [
    c(INSERT, Kind::DefaultButton, [507, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [507, 45, 80, 28], "취소"),
    c(0, Kind::Label, [30, 26, 72, 20], "겹쳐 쓸 글자"),
    field(TEXT, [108, 27, 368, 18], ""),
    c(0, Kind::Section, [32, 58, 450, 16], "겹치기 종류"),
    shape(0), shape(1), shape(2), shape(3), shape(4), shape(5), shape(6), shape(7), shape(8), shape(9),
    shape(10), shape(11), shape(12), shape(13),
    off(0, Kind::Label, [42, 229, 130, 20], "글자 크기 조절"),
    off(SIZE, Kind::Combo, [178, 227, 88, 23], ""),
    off(0, Kind::Check, [42, 256, 224, 20], "모양 안에 글자 겹치기"),
    c(PREVIEW, Kind::OwnerStatic, [286, 80, 183, 195], ""),
];

struct State {
    chosen: Cell<u16>,
    start: String,
    result: RefCell<Option<String>>,
    /// 고치기 on a 글자 겹치기 in the document: the letters and shape come back as chosen.
    edit: bool,
    edited: RefCell<Option<(String, u16)>>,
}

/// The shapes a document's 글자 겹치기 can store: 테두리 없음 to 반전된 삼각형 문자.
const STORED: u16 = 7;

/// Up to nine letters, as 글자 겹치기 takes.
pub(crate) fn overlap_letters(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= 9 && !text.chars().any(char::is_control)).then(|| text.to_owned())
}

fn usable(state: &State) -> u16 {
    if state.edit { STORED } else { USABLE }
}

/// Shows 글자 겹치기 starting from `start`; returns the text to put in.
pub(crate) fn choose_overlap(owner: HWND, start: &str) -> Option<String> {
    let state = State { chosen: Cell::new(1), start: start.to_owned(), result: RefCell::new(None), edit: false, edited: RefCell::new(None) };
    show(owner, &state);
    state.result.into_inner()
}

/// 고치기 on a 글자 겹치기 (12-14, Hangul 2024 reopens 글자 겹치기 with its letters and shape and
/// 넣기, which changes it in place): returns the letters and the shape (0 … 6).
pub(crate) fn edit_overlap(owner: HWND, letters: &str, shape: u8) -> Option<(String, u8)> {
    let state = State {
        chosen: Cell::new(u16::from(shape).min(STORED - 1)), start: letters.to_owned(), result: RefCell::new(None), edit: true, edited: RefCell::new(None),
    };
    show(owner, &state);
    state.edited.into_inner().map(|(letters, shape)| (letters, shape as u8))
}

fn show(owner: HWND, state: &State) {
    let template = hd::template("글자 겹치기", &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const State) as isize),
        )
    };
}

/// What `text` becomes inside shape `kind`; `None` when Unicode has no such character.
pub(crate) fn overlapped(text: &str, kind: u16) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let letter = || {
        let mut chars = text.chars();
        let ch = chars.next().filter(|ch| ch.is_ascii_alphabetic())?;
        chars.next().is_none().then(|| u32::from(ch.to_ascii_uppercase()) - u32::from('A'))
    };
    let found = match kind {
        0 => return Some(text.to_owned()),
        1 => crate::romanize::enclosed(text),
        2 => match text.parse::<u32>() {
            Ok(0) => Some('\u{24FF}'),
            Ok(number @ 1..=10) => char::from_u32(0x2776 + number - 1),
            Ok(number @ 11..=20) => char::from_u32(0x24EB + number - 11),
            Ok(_) => None,
            Err(_) => letter().and_then(|index| char::from_u32(0x1F150 + index)),
        },
        3 => letter().and_then(|index| char::from_u32(0x1F130 + index)),
        4 => letter().and_then(|index| char::from_u32(0x1F170 + index)),
        _ => None,
    };
    found.map(String::from)
}

fn typed(window: HWND) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(TEXT)) }) else { return String::new() };
    let mut buffer = [0_u16; 32];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn refresh(window: HWND, state: &State) {
    for id in (SHAPE..SHAPE + 14).chain([PREVIEW]) {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
    let ready = if state.edit { overlap_letters(&typed(window)).is_some() } else { overlapped(&typed(window), state.chosen.get()).is_some() };
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(INSERT)) } {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, ready) };
    }
}

/// Jueony's own outline for shape `index` inside `area`.
fn draw_shape(hdc: HDC, area: RECT, index: u16, enabled: bool) {
    let ink = COLORREF(if enabled { 0x0040_4040 } else { 0x00C0_C0C0 });
    let filled = matches!(index, 2 | 4 | 6 | 9 | 13);
    unsafe {
        let pen = CreatePen(PS_SOLID, 1, ink);
        let fill = CreateSolidBrush(ink);
        let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
        let old_brush = SelectObject(hdc, if filled { HGDIOBJ(fill.0) } else { GetStockObject(NULL_BRUSH) });
        let (left, top, right, bottom) = (area.left, area.top, area.right, area.bottom);
        let (middle_x, middle_y) = ((left + right) / 2, (top + bottom) / 2);
        match index {
            0 => {}
            1 | 2 => { let _ = Ellipse(hdc, left, top, right, bottom); }
            3 | 4 => { let _ = Rectangle(hdc, left, top, right, bottom); }
            5 | 6 | 11 | 12 | 13 => { let _ = Polygon(hdc, &[POINT { x: middle_x, y: top }, POINT { x: right, y: bottom }, POINT { x: left, y: bottom }]); }
            7 => {
                let _ = Ellipse(hdc, left + 3, top + 3, right - 3, bottom - 3);
                let _ = Ellipse(hdc, left, top, right, bottom);
            }
            8 | 9 => { let _ = Polygon(hdc, &[POINT { x: middle_x, y: top }, POINT { x: right, y: middle_y }, POINT { x: middle_x, y: bottom }, POINT { x: left, y: middle_y }]); }
            _ => { let _ = RoundRect(hdc, left, top, right, bottom, 8, 8); }
        }
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        let _ = DeleteObject(HGDIOBJ(fill.0));
    }
}

fn draw_item(window: HWND, state: &State, item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as u16;
    let area = item.rcItem;
    let hdc = item.hDC;
    if (SHAPE..SHAPE + 14).contains(&id) {
        let index = id - SHAPE;
        let pressed = state.chosen.get() == index;
        unsafe {
            let face = CreateSolidBrush(COLORREF(if pressed { 0x00F3_E5D9 } else { 0x00FF_FFFF }));
            FillRect(hdc, &area, face);
            let _ = DeleteObject(HGDIOBJ(face.0));
            let edge = CreateSolidBrush(COLORREF(if pressed { 0x00D7_9A4A } else { 0x00D0_D0D0 }));
            FrameRect(hdc, &area, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
        }
        let inner = RECT { left: area.left + 9, top: area.top + 9, right: area.right - 9, bottom: area.bottom - 9 };
        draw_shape(hdc, inner, index, index < usable(state));
        return true;
    }
    if id == PREVIEW {
        let shown = overlapped(&typed(window), state.chosen.get())
            .or_else(|| state.edit.then(|| overlap_letters(&typed(window))).flatten())
            .unwrap_or_default();
        unsafe {
            FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
            FrameRect(hdc, &area, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
            let mut font = LOGFONTW { lfHeight: -(area.bottom - area.top) / 3, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
            for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
                *out = unit;
            }
            let handle = CreateFontIndirectW(&font);
            let old = SelectObject(hdc, HGDIOBJ(handle.0));
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x0022_2222));
            let mut wide: Vec<u16> = shown.encode_utf16().collect();
            let mut rect = area;
            if !wide.is_empty() {
                DrawTextW(hdc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }
            SelectObject(hdc, old);
            let _ = DeleteObject(HGDIOBJ(handle.0));
        }
        return true;
    }
    false
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::fill_combo(window, SIZE, &["100 %"], 0);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(TEXT)) } {
                let wide: Vec<u16> = state.start.encode_utf16().chain([0]).collect();
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(control, windows::core::PCWSTR(wide.as_ptr())) };
            }
            if state.edit {
                for id in SHAPE + USABLE..SHAPE + STORED {
                    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, true) };
                    }
                }
            }
            refresh(window, state);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw_item(window, state, item) {
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (id, 0) if (SHAPE..SHAPE + usable(state)).contains(&id) => {
            state.chosen.set(id - SHAPE);
            refresh(window, state);
        }
        (TEXT, EN_CHANGE) => refresh(window, state),
        (INSERT, 0) if state.edit => {
            if let Some(letters) = overlap_letters(&typed(window)) {
                *state.edited.borrow_mut() = Some((letters, state.chosen.get()));
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        (INSERT, 0) => {
            if let Some(text) = overlapped(&typed(window), state.chosen.get()) {
                *state.result.borrow_mut() = Some(text);
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{overlap_letters, overlapped};

    /// 고치기 keeps the letters as typed, up to nine, as Hangul's 겹쳐 쓸 글자 takes.
    #[test]
    fn editing_takes_up_to_nine_letters() {
        assert_eq!(overlap_letters(" 12 ").as_deref(), Some("12"));
        assert_eq!(overlap_letters("가나다라마바사아자").as_deref(), Some("가나다라마바사아자"));
        assert_eq!(overlap_letters("1234567890"), None);
        assert_eq!(overlap_letters("  "), None);
    }

    #[test]
    fn each_usable_shape_gives_its_enclosed_character() {
        assert_eq!(overlapped(" 7 ", 0).as_deref(), Some("7"));
        assert_eq!(overlapped("7", 1).as_deref(), Some("⑦"));
        assert_eq!(overlapped("7", 2).as_deref(), Some("❼"));
        assert_eq!(overlapped("12", 2).as_deref(), Some("⓬"));
        assert_eq!(overlapped("b", 3).as_deref(), Some("\u{1F131}"));
        assert_eq!(overlapped("B", 4).as_deref(), Some("\u{1F171}"));
        assert_eq!(overlapped("7", 3), None);
        assert_eq!(overlapped("가", 5), None);
        assert_eq!(overlapped("", 1), None);
    }
}
