//! Hangul 2024's 글머리표 및 문단 번호 dialog with its three tabs. 글머리표 picks the paragraph's
//! bullet from a grid: none, the bullets the document already has, and the basic characters it
//! can add. 문단 번호 picks the paragraph's numbering the same way: none, the numberings the
//! document defines, and the basic patterns it can add, with 시작 번호 방식 for a new list.
//! 그림 글머리표 picks one of the document's picture bullets. 사용자 정의 makes a new numbering, a
//! bullet of any character or a picture bullet, whichever tab shows.

use std::cell::Cell;

use jueony_editor_native::BasicNumberingPattern;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    FillRect, FrameRect, HGDIOBJ, InvalidateRect, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SW_HIDE, SW_SHOW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::w;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// The twelve 글머리표 모양 cells.
const CELL: u16 = 2830;
/// The four 확인용 글머리표 모양 cells (not available).
const CHECK_CELL: u16 = 2850;
/// The twelve 문단 번호 모양 cells.
const NUMBER_CELL: u16 = 2901;
/// 시작 번호 방식: 앞 번호 목록에 이어, 이전 번호 목록에 이어, 새 번호 목록 시작.
const CONTINUE: u16 = 2915;
const PREVIOUS: u16 = 2916;
const RESTART: u16 = 2917;
const START: u16 = 2919;
/// The twelve 그림 글머리표 모양 cells, and 사용자 정의.
const PICTURE_CELL: u16 = 3000;
const DEFINE: u16 = 2880;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const BULLET_TAB: std::ops::RangeInclusive<u16> = 2830..=2859;
const PICTURE_TAB: std::ops::RangeInclusive<u16> = 3000..=3019;
const NUMBER_TAB: std::ops::RangeInclusive<u16> = 2900..=2929;

/// The dialog's tabs in Hangul's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Bullet,
    Numbering,
    Picture,
}

const fn cell(index: u16) -> Control {
    c(CELL + index, Kind::OwnerButton, [46 + (index % 4) as i32 * 96, 84 + (index / 4) as i32 * 96, 96, 96], "")
}

const fn check_cell(index: u16) -> Control {
    c(CHECK_CELL + index, Kind::OwnerButton, [46 + index as i32 * 96, 405, 96, 96], "")
}

const fn number_cell(index: u16) -> Control {
    c(NUMBER_CELL + index, Kind::OwnerButton, [46 + (index % 4) as i32 * 96, 84 + (index / 4) as i32 * 96, 96, 96], "")
}

const fn picture_cell(index: u16) -> Control {
    c(PICTURE_CELL + index, Kind::OwnerButton, [46 + (index % 4) as i32 * 96, 84 + (index / 4) as i32 * 96, 96, 96], "")
}

// Positions follow Hangul 2024's 글머리표 및 문단 번호 (582 x 612 with its title bar).
static LAYOUT: Layout = Layout {
    width: 580,
    height: 581,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 11, labels: &["글머리표", "문단 번호", "그림 글머리표"] }, Decor::Frame([16, 40, 461, 486])],
};

static CONTROLS: [Control; 54] = [
    c(SET, Kind::DefaultButton, [489, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [489, 45, 80, 28], "취소"),
    c(2856, Kind::Section, [35, 58, 426, 16], "글머리표 모양"),
    cell(0), cell(1), cell(2), cell(3), cell(4), cell(5), cell(6), cell(7), cell(8), cell(9), cell(10), cell(11),
    c(2857, Kind::Section, [35, 379, 426, 16], "확인용 글머리표 모양"),
    check_cell(0), check_cell(1), check_cell(2), check_cell(3),
    c(2900, Kind::Section, [35, 58, 426, 16], "문단 번호 모양"),
    number_cell(0), number_cell(1), number_cell(2), number_cell(3), number_cell(4), number_cell(5),
    number_cell(6), number_cell(7), number_cell(8), number_cell(9), number_cell(10), number_cell(11),
    c(2913, Kind::Section, [35, 389, 426, 16], "시작 번호 방식"),
    c(CONTINUE, Kind::Radio, [45, 410, 170, 20], "앞 번호 목록에 이어"),
    off(PREVIOUS, Kind::Radio, [45, 434, 170, 20], "이전 번호 목록에 이어"),
    c(RESTART, Kind::Radio, [45, 458, 170, 20], "새 번호 목록 시작"),
    c(2918, Kind::Label, [65, 482, 84, 20], "1수준 시작 번호"),
    field(START, [152, 483, 62, 18], ""),
    c(3018, Kind::Section, [35, 58, 426, 16], "그림 글머리표 모양"),
    picture_cell(0), picture_cell(1), picture_cell(2), picture_cell(3), picture_cell(4), picture_cell(5),
    picture_cell(6), picture_cell(7), picture_cell(8), picture_cell(9), picture_cell(10), picture_cell(11),
    c(DEFINE, Kind::Button, [16, 535, 82, 24], "사용자 정의"),
    off(2881, Kind::Button, [104, 535, 24, 24], "×"),
];

/// One cell of the 글머리표 grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bullet {
    /// (없음): the paragraph loses its bullet.
    None,
    /// A bullet the document already defines.
    Existing(u16, char),
    /// A basic character the document can gain.
    New(char),
    /// 확인용 글머리표: the mark and what it turns into when ticked.
    Check(char, char),
}

/// Hangul 2024's four 확인용 글머리표 모양, in its order (read 12-24 from the documents Hangul saved
/// after each one was chosen in its own dialog).
pub(crate) const CHECK_BULLETS: [(char, char); 4] =
    [('\u{2610}', '\u{2611}'), ('\u{F0A8}', '\u{F0FE}'), ('\u{25CB}', '\u{25C9}'), ('\u{F0A1}', '\u{F0A4}')];
/// `State::chosen` from here on names a 확인용 cell.
const CHECK_CHOICE: usize = 1 << 16;

/// One cell of the 문단 번호 grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Number {
    /// (없음): the paragraph loses its numbering.
    None,
    /// A numbering the document defines, with its first levels written out.
    Existing(u16, String),
    /// A basic pattern the document can gain as a new numbering list.
    New(BasicNumberingPattern),
    /// A new numbering with its own kind on every level.
    Scheme(jueony_editor_native::text_format::NumberingSpec),
}

impl Number {
    /// The levels the cell shows, one per line.
    fn lines(&self) -> Vec<String> {
        match self {
            Self::None => vec!["(없음)".to_owned()],
            Self::Existing(_, preview) => preview.split(' ').filter(|level| !level.is_empty()).map(str::to_owned).collect(),
            Self::New(pattern) => {
                let level = match pattern {
                    BasicNumberingPattern::Decimal => "1.",
                    BasicNumberingPattern::Parenthesized => "(1)",
                    BasicNumberingPattern::ClosingParenthesis => "1)",
                };
                vec![level.to_owned(); 3]
            }
            Self::Scheme(spec) => (0..5).map(|level| crate::numbering_define_dialog::shown_level(spec, level)).collect(),
        }
    }
}

/// What the dialog was closed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Bullet(Bullet),
    /// A 문단 번호 cell; for a new list, the number its first level starts from.
    Number(Number, u16),
    /// A picture bullet the document defines, or none.
    Picture(Option<u16>),
    /// 사용자 정의 on a tab; on 문단 번호 with the chosen cell.
    Define(Tab, Option<Number>),
}

struct State {
    cells: Vec<Bullet>,
    numbers: Vec<Number>,
    /// The document's picture bullets, with each picture's pixels (width, height, BGRA).
    pictures: Vec<(u16, Option<(i32, i32, Vec<u8>)>)>,
    chosen_picture: Cell<usize>,
    chosen: Cell<usize>,
    chosen_number: Cell<usize>,
    tab: Cell<usize>,
    result: std::cell::RefCell<Option<Choice>>,
}

/// The character a bullet shows as in dialogs and menus: a bullet stored as a Wingdings or Symbol
/// private-use character (Hangul's default bullet U+F06C) reads as its standard character (●),
/// since the dialog font has no such glyph. The document draws it in its symbol font.
pub(crate) fn bullet_glyph(mark: char) -> char {
    jueony_editor_native::readable_bullet_char(mark)
}

/// The 글머리표 grid for a paragraph: (없음), the document's bullets, then characters it can add;
/// at most twelve.
pub(crate) fn cells(existing: &[(u16, char)], new: &[char]) -> Vec<Bullet> {
    let mut cells = vec![Bullet::None];
    cells.extend(existing.iter().map(|(id, mark)| Bullet::Existing(*id, *mark)));
    cells.extend(new.iter().map(|mark| Bullet::New(*mark)));
    cells.truncate(12);
    cells
}

/// The basic patterns a paragraph can start a new list with.
pub(crate) const NEW_PATTERNS: [BasicNumberingPattern; 3] =
    [BasicNumberingPattern::Decimal, BasicNumberingPattern::Parenthesized, BasicNumberingPattern::ClosingParenthesis];

/// The 문단 번호 grid: (없음), the new patterns (when the paragraph can take one), then the
/// document's numberings; at most twelve. New patterns come first so they stay in the grid.
#[cfg(test)]
pub(crate) fn number_cells(existing: &[(u16, String)], new: &[BasicNumberingPattern]) -> Vec<Number> {
    let mut cells = vec![Number::None];
    cells.extend(new.iter().map(|pattern| Number::New(*pattern)));
    cells.extend(existing.iter().map(|(id, preview)| Number::Existing(*id, preview.clone())));
    cells.truncate(12);
    cells
}

/// The ten shapes of Hangul 2024's 문단 번호 모양 list, in its order: each level's text and number kind
/// (read 12-24 from the documents Hangul saved after each one was chosen in its own dialog).
const HANGUL_NUMBERINGS: [[(&str, u8); 10]; 10] = [
    [("^1.", 0), ("^2.", 8), ("^3)", 0), ("^4)", 8), ("(^5)", 0), ("(^6)", 8), ("^7", 1), ("^8", 9), ("", 0), ("", 0)],
    [("(^1)", 0), ("(^2)", 8), ("(^3)", 5), ("^4)", 0), ("^5)", 8), ("^6)", 5), ("^7", 1), ("^8", 9), ("^9", 7), ("", 0)],
    [("^1)", 0), ("^2)", 8), ("^3)", 5), ("(^4)", 0), ("(^5)", 8), ("(^6)", 5), ("^7", 1), ("^8", 9), ("^9", 7), ("", 0)],
    [("^1", 1), ("(^2)", 10), ("(^3)", 5), ("^4)", 0), ("^5)", 10), ("^6)", 5), ("-", 0), ("", 0), ("", 0), ("", 0)],
    [("^1)", 8), ("^2)", 5), ("(^3)", 0), ("(^4)", 8), ("(^5)", 5), ("^6", 1), ("-", 0), ("", 0), ("", 0), ("", 0)],
    [("(^1)", 10), ("(^2)", 0), ("(^3)", 5), ("^4)", 0), ("^5)", 5), ("^6", 1), ("-", 0), ("", 0), ("", 0), ("", 0)],
    [("^1.", 2), ("^2.", 4), ("^3.", 0), ("^4)", 3), ("^5)", 5), ("^6)", 0), ("^7", 1), ("^8", 7), ("", 0), ("", 0)],
    [("^1.", 3), ("^2.", 5), ("(^3)", 3), ("(^4)", 5), ("^5)", 3), ("^6)", 5), ("-", 0), ("", 0), ("", 0), ("", 0)],
    [("^1.", 4), ("^2.", 0), ("^3,", 8), ("(^4)", 5), ("(^5)", 0), ("(^6)", 8), ("^7", 7), ("^8", 1), ("^9", 9), ("", 0)],
    [("^1.", 0), ("^1.^2.", 0), ("^1.^2.^3.", 0), ("^1.^2.^3.^4.", 0), ("^1.^2.^3.^4.^5.", 0), ("^1.^2.^3.^4.^5.^6.", 0), ("^1.^2.^3.^4.^5.^6.^7.", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.^9.", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.^9.^:.", 0)],
];

/// The 문단 번호 grid: (없음), Hangul's ten shapes, then the document's numberings while there is room;
/// the paragraph's own numbering keeps its cell.
pub(crate) fn number_grid(existing: &[(u16, String)], new: &[BasicNumberingPattern], current: Option<u16>) -> Vec<Number> {
    // Hangul's own ten shapes come first, in its order; a paragraph that can start a list takes any of them.
    let _ = new;
    let schemes = HANGUL_NUMBERINGS.iter().map(|levels| {
        Number::Scheme(jueony_editor_native::text_format::NumberingSpec {
            levels: std::array::from_fn(|level| (levels[level].0.to_owned(), levels[level].1)),
            start: 1,
        })
    });
    let mut cells = vec![Number::None];
    cells.extend(schemes);
    let room = 12_usize.saturating_sub(cells.len());
    let own = existing.iter().filter(|(id, _)| Some(*id) == current);
    let others = existing.iter().rev().filter(|(id, _)| Some(*id) != current);
    cells.extend(own.chain(others).take(room).map(|(id, preview)| Number::Existing(*id, preview.clone())));
    cells
}

/// The pixels of a stored picture (PNG, JPEG, BMP and the rest Windows reads) as StretchDIBits
/// takes them, on white.
fn pixels(bytes: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    let bytes = crate::clipboard::as_png(bytes)?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes.as_slice()));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size().filter(|size| *size <= 64 * 1024 * 1024)?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let on_white = |value: u8, alpha: u8| (255 - (255 - u32::from(value)) * u32::from(alpha) / 255) as u8;
    let data = &buffer[..frame.buffer_size()];
    let out = match frame.color_type {
        png::ColorType::Rgba => data.chunks_exact(4).flat_map(|p| [on_white(p[2], p[3]), on_white(p[1], p[3]), on_white(p[0], p[3]), 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| { let g = on_white(p[0], p[1]); [g, g, g, 255] }).collect(),
        _ => return None,
    };
    Some((frame.width as i32, frame.height as i32, out))
}

/// Shows the dialog on `tab` over the bullet `cells` and number cells with `current` and
/// `current_number` marked; returns the choice on 설정.
pub(crate) fn choose(
    owner: HWND, tab: Tab, cells: Vec<Bullet>, current: usize, numbers: Vec<Number>, current_number: usize,
    pictures: &[(u16, Vec<u8>)], current_picture: Option<u16>,
) -> Option<Choice> {
    // The newest eleven fit beside (없음).
    let shown = &pictures[pictures.len().saturating_sub(11)..];
    let state = State {
        pictures: shown.iter().map(|(id, bytes)| (*id, pixels(bytes))).collect(),
        chosen_picture: Cell::new(shown.iter().position(|(id, _)| Some(*id) == current_picture).map_or(0, |index| index + 1)),
        chosen: Cell::new(current.min(cells.len().saturating_sub(1))),
        chosen_number: Cell::new(current_number.min(numbers.len().saturating_sub(1))),
        cells,
        numbers,
        tab: Cell::new(match tab { Tab::Bullet => 0, Tab::Numbering => 1, Tab::Picture => 2 }),
        result: std::cell::RefCell::new(None),
    };
    let template = hd::template("글머리표 및 문단 번호", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

/// The tab a control belongs to; `None` for the buttons every tab shares.
fn tab_of(id: u16) -> Option<usize> {
    if BULLET_TAB.contains(&id) {
        Some(0)
    } else if NUMBER_TAB.contains(&id) || id == START + SPIN {
        Some(1)
    } else if PICTURE_TAB.contains(&id) {
        Some(2)
    } else {
        None
    }
}

fn show_tab(window: HWND, tab: usize) {
    for control in CONTROLS.iter() {
        if let Some(owner) = tab_of(control.id) {
            if let Ok(handle) = unsafe { GetDlgItem(Some(window), i32::from(control.id)) } {
                let _ = unsafe { ShowWindow(handle, if owner == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
}

/// 시작 번호 방식 follows the chosen cell: a document numbering continues its list, a new pattern
/// starts one whose first number can be typed.
fn refresh_start(window: HWND, state: &State) {
    let new = matches!(state.numbers.get(state.chosen_number.get()), Some(Number::New(_) | Number::Scheme(_)));
    let existing = matches!(state.numbers.get(state.chosen_number.get()), Some(Number::Existing(..)));
    let checked = if new { RESTART } else { CONTINUE };
    let _ = unsafe { CheckRadioButton(window, i32::from(CONTINUE), i32::from(RESTART), i32::from(checked)) };
    for (id, on) in [(CONTINUE, existing), (RESTART, new), (START, new), (2918, new)] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { EnableWindow(control, on) };
        }
    }
}

fn start_number(window: HWND) -> Option<u16> {
    let control = unsafe { GetDlgItem(Some(window), i32::from(START)) }.ok()?;
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    crate::new_number_dialog::parse_start(&String::from_utf16_lossy(&buffer[..read]))
}

fn cell_font(hdc: windows::Win32::Graphics::Gdi::HDC, height: i32) -> (HGDIOBJ, HGDIOBJ) {
    let mut font = LOGFONTW { lfHeight: -height, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    let handle = unsafe { CreateFontIndirectW(&font) };
    let old = unsafe { SelectObject(hdc, HGDIOBJ(handle.0)) };
    (HGDIOBJ(handle.0), old)
}

fn draw_cell(state: &State, item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as u16;
    let (lines, pressed, big) = if (CELL..CELL + 12).contains(&id) {
        let index = usize::from(id - CELL);
        let lines = match state.cells.get(index) {
            Some(Bullet::None) => vec!["(없음)".to_owned()],
            Some(Bullet::Existing(_, mark) | Bullet::New(mark) | Bullet::Check(mark, _)) => vec![bullet_glyph(*mark).to_string()],
            None => Vec::new(),
        };
        let big = !matches!(state.cells.get(index), Some(Bullet::None));
        (lines, index == state.chosen.get() && index < state.cells.len(), big)
    } else if (NUMBER_CELL..NUMBER_CELL + 12).contains(&id) {
        let index = usize::from(id - NUMBER_CELL);
        let lines = state.numbers.get(index).map(Number::lines).unwrap_or_default();
        (lines, index == state.chosen_number.get() && index < state.numbers.len(), false)
    } else if (PICTURE_CELL..PICTURE_CELL + 12).contains(&id) {
        let index = usize::from(id - PICTURE_CELL);
        let lines = match index.checked_sub(1) {
            None => vec!["(없음)".to_owned()],
            Some(at) => state.pictures.get(at).filter(|(_, pixels)| pixels.is_none()).map(|_| "그림".to_owned()).into_iter().collect(),
        };
        (lines, index == state.chosen_picture.get() && index <= state.pictures.len(), false)
    } else if (CHECK_CELL..CHECK_CELL + 4).contains(&id) {
        let index = usize::from(id - CHECK_CELL);
        let (open, ticked) = CHECK_BULLETS[index];
        (vec![bullet_glyph(open).to_string(), bullet_glyph(ticked).to_string()], state.chosen.get() == CHECK_CHOICE + index, false)
    } else {
        return false;
    };
    let (area, hdc) = (item.rcItem, item.hDC);
    unsafe {
        let face = CreateSolidBrush(COLORREF(if pressed { 0x00F3_E5D9 } else { 0x00FF_FFFF }));
        FillRect(hdc, &area, face);
        let _ = DeleteObject(HGDIOBJ(face.0));
        let edge = CreateSolidBrush(COLORREF(if pressed { 0x00D7_9A4A } else { 0x00E0_E0E0 }));
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let picture = (PICTURE_CELL + 1..PICTURE_CELL + 12).contains(&id).then(|| state.pictures.get(usize::from(id - PICTURE_CELL - 1)))
        .flatten().and_then(|(_, pixels)| pixels.as_ref());
    if let Some((width, height, bytes)) = picture {
        draw_picture(hdc, &area, *width, *height, bytes);
    }
    if lines.is_empty() {
        return true;
    }
    let size = area.bottom - area.top;
    let height = if big { 30 * size / 96 } else { 12 * size / 96 };
    let (font, old) = cell_font(hdc, height);
    unsafe {
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x0022_2222));
    }
    // Several levels stack from the top, one per line, as Hangul's number cells show them.
    let shown = lines.len().min(5) as i32;
    let line = height * 3 / 2;
    let top = area.top + (size - line * shown) / 2;
    for (index, text) in lines.iter().take(5).enumerate() {
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rect = area;
        if shown > 1 {
            rect.top = top + line * index as i32;
            rect.bottom = rect.top + line;
        }
        unsafe { DrawTextW(hdc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE) };
    }
    unsafe {
        SelectObject(hdc, old);
        let _ = DeleteObject(font);
    }
    true
}

/// A picture bullet in the middle of its cell, square as the page draws it.
fn draw_picture(hdc: windows::Win32::Graphics::Gdi::HDC, area: &windows::Win32::Foundation::RECT, width: i32, height: i32, bytes: &[u8]) {
    use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HALFTONE, SRCCOPY, SetStretchBltMode, StretchDIBits};
    let side = (area.bottom - area.top) / 2;
    let (left, top) = (area.left + (area.right - area.left - side) / 2, area.top + (area.bottom - area.top - side) / 2);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32,
            biCompression: BI_RGB.0, ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        SetStretchBltMode(hdc, HALFTONE);
        StretchDIBits(hdc, left, top, side, side, 0, 0, width, height, Some(bytes.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
    }
}

fn repaint(window: HWND, first: u16) {
    for cell in first..first + 12 {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(cell)) } {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Ok(start) = unsafe { GetDlgItem(Some(window), i32::from(START)) } {
            let _ = unsafe { SetWindowTextW(start, w!("1")) };
        }
        let tab = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }.map_or(0, |state| {
            refresh_start(window, state);
            state.tab.get()
        });
        hd::set_active_tab(window, tab);
        show_tab(window, tab);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw_cell(state, item) {
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
            }
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
            }
            (id, 0) if (CELL..CELL + 12).contains(&id) && usize::from(id - CELL) < state.cells.len() => {
                state.chosen.set(usize::from(id - CELL));
                repaint(window, CELL);
            }
            (id, 0) if (CHECK_CELL..CHECK_CELL + 4).contains(&id) => {
                state.chosen.set(CHECK_CHOICE + usize::from(id - CHECK_CELL));
                repaint(window, CELL);
                repaint(window, CHECK_CELL);
            }
            (id, 0) if (NUMBER_CELL..NUMBER_CELL + 12).contains(&id) && usize::from(id - NUMBER_CELL) < state.numbers.len() => {
                state.chosen_number.set(usize::from(id - NUMBER_CELL));
                repaint(window, NUMBER_CELL);
                refresh_start(window, state);
            }
            (id, 0) if (PICTURE_CELL..PICTURE_CELL + 12).contains(&id) && usize::from(id - PICTURE_CELL) <= state.pictures.len() => {
                state.chosen_picture.set(usize::from(id - PICTURE_CELL));
                repaint(window, PICTURE_CELL);
            }
            (DEFINE, 0) => {
                let choice = match state.tab.get() {
                    0 => Choice::Define(Tab::Bullet, None),
                    1 => Choice::Define(Tab::Numbering, state.numbers.get(state.chosen_number.get()).cloned()),
                    _ => Choice::Define(Tab::Picture, None),
                };
                *state.result.borrow_mut() = Some(choice);
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
            (SET, 0) => {
                let choice = match state.tab.get() {
                    0 => match state.chosen.get().checked_sub(CHECK_CHOICE).and_then(|index| CHECK_BULLETS.get(index)) {
                        Some((open, ticked)) => Some(Choice::Bullet(Bullet::Check(*open, *ticked))),
                        None => state.cells.get(state.chosen.get()).map(|bullet| Choice::Bullet(*bullet)),
                    },
                    1 => {
                        let number = state.numbers.get(state.chosen_number.get()).cloned();
                        let restart = unsafe { IsDlgButtonChecked(window, i32::from(RESTART)) } == BST_CHECKED.0;
                        let start = if restart { start_number(window) } else { Some(1) };
                        let Some(start) = start else {
                            // Hangul keeps the dialog open on a bad 시작 번호.
                            if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(START)) } {
                                let _ = unsafe { SetFocus(Some(field)) };
                            }
                            return 1;
                        };
                        number.map(|number| Choice::Number(number, start))
                    }
                    _ => Some(Choice::Picture(state.chosen_picture.get().checked_sub(1).and_then(|at| state.pictures.get(at)).map(|(id, _)| *id))),
                };
                *state.result.borrow_mut() = choice;
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_starts_with_none_then_known_then_new_bullets() {
        let grid = cells(&[(3, '●')], &['■', '◆']);
        assert_eq!(grid, [Bullet::None, Bullet::Existing(3, '●'), Bullet::New('■'), Bullet::New('◆')]);
        assert_eq!(cells(&[], &['●'; 20]).len(), 12);
    }

    #[test]
    fn the_number_grid_keeps_new_patterns_ahead_of_many_document_numberings() {
        let existing: Vec<(u16, String)> = (1..=20).map(|id| (id, format!("{id}."))).collect();
        let grid = number_cells(&existing, &NEW_PATTERNS);
        assert_eq!(grid.len(), 12);
        assert_eq!(grid[0], Number::None);
        assert_eq!(grid[1], Number::New(BasicNumberingPattern::Decimal));
        assert_eq!(grid[4], Number::Existing(1, "1.".into()));
        assert_eq!(number_cells(&[], &[]), [Number::None]);
    }

    #[test]
    fn number_cells_show_one_level_per_line() {
        assert_eq!(Number::Existing(2, "1. 가. 1)".into()).lines(), ["1.", "가.", "1)"]);
        assert_eq!(Number::New(BasicNumberingPattern::Parenthesized).lines(), ["(1)", "(1)", "(1)"]);
        assert_eq!(Number::None.lines(), ["(없음)"]);
    }

    #[test]
    fn every_tab_control_sits_on_one_tab_and_the_spin_follows_its_field() {
        assert_eq!(tab_of(CELL), Some(0));
        assert_eq!(tab_of(NUMBER_CELL + 11), Some(1));
        assert_eq!(tab_of(START), Some(1));
        assert_eq!(tab_of(START + SPIN), Some(1));
        assert_eq!(tab_of(3000), Some(2));
        assert_eq!(tab_of(SET), None);
    }
}
