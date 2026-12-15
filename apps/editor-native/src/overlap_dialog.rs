//! Hangul 2024's 글자 겹치기 dialog: the letters to overlap, the fourteen 겹치기 종류, 글자 크기
//! 조절, 모양 안에 글자 겹치기 and a preview (12-15: the 크기 list is 150 % … 50 % in steps of 10,
//! stored as 2 … −8, and is greyed for 테두리 없음). The shapes are Jueony's own outlines.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    Ellipse, FillRect, FrameRect, GetStockObject, HBRUSH, HDC, HGDIOBJ, InvalidateRect, LOGFONTW, LineTo, MoveToEx, NULL_BRUSH, PS_SOLID,
    Polygon, Rectangle, RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DLG_BUTTON_CHECK_STATE, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const TEXT: u16 = 2770;
/// The fourteen 겹치기 종류 buttons, in Hangul's order.
const SHAPE: u16 = 2771;
const SIZE: u16 = 2790;
const INSIDE: u16 = 2791;
const PREVIEW: u16 = 2792;
const CBN_SELCHANGE: u16 = 1;
/// 글자 크기 조절's list, as Hangul shows it; entry `i` is stored as `2 - i`.
const SIZES: [&str; 11] = ["150 %", "140 %", "130 %", "120 %", "110 %", "100 %", "90 %", "80 %", "70 %", "60 %", "50 %"];
/// The stored size of the dialog's 100 %.
pub(crate) const DEFAULT_SIZE: i8 = -3;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// 테두리 없음 … 반전된 재활용 글자.
const SHAPES: u16 = 14;

const fn shape(index: u16) -> Control {
    let rect = [42 + (index % 5) as i32 * 46, 83 + (index / 5) as i32 * 46, 40, 40];
    c(SHAPE + index, Kind::OwnerButton, rect, "")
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
    c(0, Kind::Label, [42, 229, 130, 20], "글자 크기 조절(&I)"),
    c(SIZE, Kind::Combo, [178, 227, 88, 23], ""),
    c(INSIDE, Kind::Check, [42, 256, 224, 20], "모양 안에 글자 겹치기(&Y)"),
    c(PREVIEW, Kind::OwnerStatic, [286, 80, 183, 195], ""),
];

/// What the dialog's 넣기 gives: the letters, the shape (0 테두리 없음 … 13 반전된 재활용 글자), the
/// stored 글자 크기 조절 and 모양 안에 글자 겹치기.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OverlapChoice {
    pub(crate) chars: String,
    pub(crate) shape: u8,
    pub(crate) size: i8,
    pub(crate) inside: bool,
}

struct State {
    chosen: Cell<u16>,
    start: String,
    /// The stored size the dialog opened with; it is kept unless another entry is picked.
    size: i8,
    inside: bool,
    result: RefCell<Option<OverlapChoice>>,
}

/// One to nine letters with no blank, as 글자 겹치기 takes.
pub(crate) fn overlap_letters(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= 9 && !text.chars().any(|ch| ch.is_control() || ch.is_whitespace())).then(|| text.to_owned())
}

/// The list entry showing stored size `size`; one outside the list shows 100 %, as in Hangul.
fn size_entry(size: i8) -> usize {
    usize::try_from(2 - i32::from(size)).ok().filter(|entry| *entry < SIZES.len()).unwrap_or(5)
}

/// The stored size after the list shows `entry`: the size it opened with when that still shows.
fn stored_size(opened: i8, entry: usize) -> i8 {
    if entry == size_entry(opened) { opened } else { 2 - entry.min(SIZES.len() - 1) as i8 }
}

/// Shows 글자 겹치기 starting from `start` (the selected text), with Hangul's first choices: 원
/// 문자, 100 %, letters side by side.
pub(crate) fn choose_overlap(owner: HWND, start: &str) -> Option<OverlapChoice> {
    let start = overlap_letters(start).unwrap_or_default();
    let state = State { chosen: Cell::new(1), start, size: DEFAULT_SIZE, inside: false, result: RefCell::new(None) };
    show(owner, &state);
    state.result.into_inner()
}

/// 고치기 on a 글자 겹치기 in the document (12-14, Hangul 2024 reopens 글자 겹치기 with its values
/// and 넣기, which changes it in place).
pub(crate) fn edit_overlap(owner: HWND, letters: &str, shape: u8, size: i8, inside: bool) -> Option<OverlapChoice> {
    let state = State {
        chosen: Cell::new(u16::from(shape).min(SHAPES - 1)), start: letters.to_owned(), size, inside, result: RefCell::new(None),
    };
    show(owner, &state);
    state.result.into_inner()
}

/// The enclosed character Unicode has for `choice`, for places a control cannot go: only at
/// 100 %, side by side.
pub(crate) fn enclosed_character(choice: &OverlapChoice) -> Option<String> {
    (choice.size == DEFAULT_SIZE && !choice.inside && choice.shape != 0).then(|| overlapped(&choice.chars, u16::from(choice.shape))).flatten()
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
    for id in (SHAPE..SHAPE + SHAPES).chain([PREVIEW]) {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
    let ready = overlap_letters(&typed(window)).is_some();
    // 글자 크기 조절 is for the letters inside a shape (Hangul greys it for 테두리 없음).
    for (id, on) in [(INSERT, ready), (SIZE, state.chosen.get() != 0)] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
        }
    }
}

/// Jueony's own outline for shape `index` inside `area`.
fn draw_shape(hdc: HDC, area: RECT, index: u16, enabled: bool) {
    let ink = COLORREF(if enabled { 0x0040_4040 } else { 0x00C0_C0C0 });
    let filled = matches!(index, 2 | 4 | 6 | 9);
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
            5 | 6 => { let _ = Polygon(hdc, &[POINT { x: middle_x, y: top + 2 }, POINT { x: right, y: bottom - 2 }, POINT { x: left, y: bottom - 2 }]); }
            7 => {
                // A ring with eight rays.
                let (rx, ry) = ((right - left) / 2, (bottom - top) / 2);
                let _ = Ellipse(hdc, middle_x - rx * 6 / 10, middle_y - ry * 6 / 10, middle_x + rx * 6 / 10, middle_y + ry * 6 / 10);
                for ray in 0..8 {
                    let angle = f64::from(ray) * std::f64::consts::FRAC_PI_4;
                    let at = |reach: f64| POINT { x: middle_x + (f64::from(rx) * reach * angle.cos()).round() as i32, y: middle_y + (f64::from(ry) * reach * angle.sin()).round() as i32 };
                    let (from, to) = (at(0.6), at(1.0));
                    let _ = MoveToEx(hdc, from.x, from.y, None);
                    let _ = LineTo(hdc, to.x, to.y);
                }
            }
            11..=13 => {
                // Three arrows chasing round a triangle; the pen grows from 빈 to 반전된.
                let wide = CreatePen(PS_SOLID, i32::from(index) - 10, ink);
                let before = SelectObject(hdc, HGDIOBJ(wide.0));
                let (rx, ry) = (f64::from(right - left) / 2.0, f64::from(bottom - top) / 2.0);
                let corner = |turn: f64| (f64::from(middle_x) + rx * turn.to_radians().cos(), f64::from(middle_y) + 2.0 + ry * turn.to_radians().sin());
                let point = |(x, y): (f64, f64)| POINT { x: x.round() as i32, y: y.round() as i32 };
                for arrow in 0..3 {
                    let (from, to) = (corner(-90.0 + 120.0 * f64::from(arrow)), corner(30.0 + 120.0 * f64::from(arrow)));
                    let along = |share: f64| (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share);
                    let (start, tip, back) = (along(0.12), along(0.8), along(0.55));
                    let side = ((to.1 - from.1) * 0.12, (from.0 - to.0) * 0.12);
                    let _ = MoveToEx(hdc, point(start).x, point(start).y, None);
                    let _ = LineTo(hdc, point(tip).x, point(tip).y);
                    for sign in [1.0, -1.0] {
                        let barb = (back.0 + side.0 * sign, back.1 + side.1 * sign);
                        let _ = MoveToEx(hdc, point(tip).x, point(tip).y, None);
                        let _ = LineTo(hdc, point(barb).x, point(barb).y);
                    }
                }
                SelectObject(hdc, before);
                let _ = DeleteObject(HGDIOBJ(wide.0));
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
    if (SHAPE..SHAPE + SHAPES).contains(&id) {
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
        draw_shape(hdc, inner, index, true);
        return true;
    }
    if id == PREVIEW {
        let letters = overlap_letters(&typed(window)).unwrap_or_default();
        let index = state.chosen.get();
        let inside = unsafe { IsDlgButtonChecked(window, i32::from(INSIDE)) } == BST_CHECKED.0;
        let entry = hd::combo_selection(window, SIZE).unwrap_or(5);
        // The letters' share of the shape's size: 100 % is seven tenths, each step a tenth.
        let scale = if index == 0 { 10 } else { (10 + i32::from(stored_size(state.size, entry))).max(0) };
        unsafe {
            FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
            FrameRect(hdc, &area, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
            let side = (area.bottom - area.top).min(area.right - area.left) / 2;
            let (middle_x, middle_y) = ((area.left + area.right) / 2, (area.top + area.bottom) / 2);
            let frame = RECT { left: middle_x - side / 2, top: middle_y - side / 2, right: middle_x + side / 2, bottom: middle_y + side / 2 };
            draw_shape(hdc, frame, index, true);
            let count = letters.chars().count().max(1) as i32;
            let height = side * scale / 10;
            // Side by side letters are narrowed to share the shape; stacked ones keep their width.
            let width = if inside || count == 1 { 0 } else { (height * 9 / 20 / count).max(1) };
            let mut font = LOGFONTW { lfHeight: -height.max(1), lfWidth: width, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
            for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
                *out = unit;
            }
            let handle = CreateFontIndirectW(&font);
            let old = SelectObject(hdc, HGDIOBJ(handle.0));
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(if matches!(index, 2 | 4 | 6 | 9) { 0x00FF_FFFF } else { 0x0022_2222 }));
            let pieces: Vec<String> = if inside { letters.chars().map(String::from).collect() } else { vec![letters] };
            for piece in pieces.iter().filter(|piece| !piece.is_empty() && scale > 0) {
                let mut wide: Vec<u16> = piece.encode_utf16().collect();
                let mut rect = area;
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

        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(TEXT)) } {
                let wide: Vec<u16> = state.start.encode_utf16().chain([0]).collect();
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(control, windows::core::PCWSTR(wide.as_ptr())) };
            }
            hd::fill_combo(window, SIZE, &SIZES, size_entry(state.size));
            let _ = unsafe { CheckDlgButton(window, i32::from(INSIDE), DLG_BUTTON_CHECK_STATE(u32::from(state.inside))) };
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
        (id, 0) if (SHAPE..SHAPE + SHAPES).contains(&id) => {
            state.chosen.set(id - SHAPE);
            refresh(window, state);
        }
        (TEXT, EN_CHANGE) | (SIZE, CBN_SELCHANGE) | (INSIDE, 0) => refresh(window, state),
        (INSERT, 0) => {
            if let Some(chars) = overlap_letters(&typed(window)) {
                let shape = state.chosen.get() as u8;
                let entry = hd::combo_selection(window, SIZE).unwrap_or_else(|| size_entry(state.size));
                let inside = unsafe { IsDlgButtonChecked(window, i32::from(INSIDE)) } == BST_CHECKED.0;
                *state.result.borrow_mut() = Some(OverlapChoice { chars, shape, size: stored_size(state.size, entry), inside });
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_SIZE, OverlapChoice, SIZES, enclosed_character, overlap_letters, overlapped, size_entry, stored_size};

    /// 겹쳐 쓸 글자 keeps the letters as typed: one to nine, with no blank among them.
    #[test]
    fn the_dialog_takes_up_to_nine_letters_without_blanks() {
        assert_eq!(overlap_letters(" 12 ").as_deref(), Some("12"));
        assert_eq!(overlap_letters("가나다라마바사아자").as_deref(), Some("가나다라마바사아자"));
        assert_eq!(overlap_letters("1234567890"), None);
        assert_eq!(overlap_letters("가 나"), None);
        assert_eq!(overlap_letters("  "), None);
    }

    /// Hangul 2024 (12-15): the list runs 150 % … 50 %, stored 2 … −8; 100 % is −3, and a stored
    /// size outside the list shows 100 % and is kept until another entry is picked.
    #[test]
    fn the_size_list_maps_to_the_stored_steps() {
        assert_eq!((SIZES[size_entry(-3)], SIZES[size_entry(2)], SIZES[size_entry(-8)], SIZES[size_entry(-5)]), ("100 %", "150 %", "50 %", "80 %"));
        assert_eq!((size_entry(-9), size_entry(10), size_entry(3)), (5, 5, 5));
        assert_eq!((stored_size(-3, 0), stored_size(-3, 10), stored_size(-3, 5), stored_size(-3, 7)), (2, -8, -3, -5));
        assert_eq!((stored_size(20, 5), stored_size(20, 6)), (20, -4));
    }

    /// Where a control cannot go only a default circle or square has a character to stand in.
    #[test]
    fn only_default_choices_have_an_enclosed_character() {
        let choice = |shape: u8, size: i8, inside: bool| OverlapChoice { chars: "7".into(), shape, size, inside };
        assert_eq!(enclosed_character(&choice(1, DEFAULT_SIZE, false)).as_deref(), Some("⑦"));
        assert_eq!(enclosed_character(&choice(2, DEFAULT_SIZE, false)).as_deref(), Some("❼"));
        for other in [choice(1, 0, false), choice(1, DEFAULT_SIZE, true), choice(7, DEFAULT_SIZE, false), choice(0, DEFAULT_SIZE, false)] {
            assert_eq!(enclosed_character(&other), None, "{other:?}");
        }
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
