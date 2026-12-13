//! Hangul 2024's 글머리표 및 문단 번호 dialog with its three tabs. 글머리표 picks the paragraph's
//! bullet from a grid: none, the bullets the document already has, and the basic characters it
//! can add. 문단 번호 picks the paragraph's numbering the same way: none, the numberings the
//! document defines, and the basic patterns it can add, with 시작 번호 방식 for a new list.
//! Picture bullets are not available.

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
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const BULLET_TAB: std::ops::RangeInclusive<u16> = 2830..=2859;
const PICTURE_TAB: std::ops::RangeInclusive<u16> = 2870..=2879;
const NUMBER_TAB: std::ops::RangeInclusive<u16> = 2900..=2929;

/// The dialog's tabs in Hangul's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Bullet,
    Numbering,
}

const fn cell(index: u16) -> Control {
    c(CELL + index, Kind::OwnerButton, [46 + (index % 4) as i32 * 96, 84 + (index / 4) as i32 * 96, 96, 96], "")
}

const fn check_cell(index: u16) -> Control {
    off(CHECK_CELL + index, Kind::OwnerButton, [46 + index as i32 * 96, 405, 96, 96], "")
}

const fn number_cell(index: u16) -> Control {
    c(NUMBER_CELL + index, Kind::OwnerButton, [46 + (index % 4) as i32 * 96, 84 + (index / 4) as i32 * 96, 96, 96], "")
}

// Positions follow Hangul 2024's 글머리표 및 문단 번호 (582 x 612 with its title bar).
static LAYOUT: Layout = Layout {
    width: 580,
    height: 581,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 11, labels: &["글머리표", "문단 번호", "그림 글머리표"] }, Decor::Frame([16, 40, 461, 486])],
};

static CONTROLS: [Control; 42] = [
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
    c(2870, Kind::Label, [35, 62, 420, 40], "그림 글머리표는 아직 넣을 수 없습니다."),
    off(2880, Kind::Button, [16, 535, 82, 24], "사용자 정의"),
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
}

/// One cell of the 문단 번호 grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Number {
    /// (없음): the paragraph loses its numbering.
    None,
    /// A numbering the document defines, with its first levels written out.
    Existing(u16, String),
    /// A basic pattern the document can gain as a new numbering list.
    New(BasicNumberingPattern),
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
        }
    }
}

/// What the dialog was closed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Bullet(Bullet),
    /// A 문단 번호 cell; for a new list, the number its first level starts from.
    Number(Number, u16),
}

struct State {
    cells: Vec<Bullet>,
    numbers: Vec<Number>,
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
pub(crate) fn number_cells(existing: &[(u16, String)], new: &[BasicNumberingPattern]) -> Vec<Number> {
    let mut cells = vec![Number::None];
    cells.extend(new.iter().map(|pattern| Number::New(*pattern)));
    cells.extend(existing.iter().map(|(id, preview)| Number::Existing(*id, preview.clone())));
    cells.truncate(12);
    cells
}

/// Shows the dialog on `tab` over the bullet `cells` and number cells with `current` and
/// `current_number` marked; returns the choice on 설정.
pub(crate) fn choose(
    owner: HWND, tab: Tab, cells: Vec<Bullet>, current: usize, numbers: Vec<Number>, current_number: usize,
) -> Option<Choice> {
    let state = State {
        chosen: Cell::new(current.min(cells.len().saturating_sub(1))),
        chosen_number: Cell::new(current_number.min(numbers.len().saturating_sub(1))),
        cells,
        numbers,
        tab: Cell::new(match tab { Tab::Bullet => 0, Tab::Numbering => 1 }),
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
    let new = matches!(state.numbers.get(state.chosen_number.get()), Some(Number::New(_)));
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
            Some(Bullet::Existing(_, mark) | Bullet::New(mark)) => vec![bullet_glyph(*mark).to_string()],
            None => Vec::new(),
        };
        let big = !matches!(state.cells.get(index), Some(Bullet::None));
        (lines, index == state.chosen.get() && index < state.cells.len(), big)
    } else if (NUMBER_CELL..NUMBER_CELL + 12).contains(&id) {
        let index = usize::from(id - NUMBER_CELL);
        let lines = state.numbers.get(index).map(Number::lines).unwrap_or_default();
        (lines, index == state.chosen_number.get() && index < state.numbers.len(), false)
    } else if (CHECK_CELL..CHECK_CELL + 4).contains(&id) {
        (Vec::new(), false, false)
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
            (id, 0) if (NUMBER_CELL..NUMBER_CELL + 12).contains(&id) && usize::from(id - NUMBER_CELL) < state.numbers.len() => {
                state.chosen_number.set(usize::from(id - NUMBER_CELL));
                repaint(window, NUMBER_CELL);
                refresh_start(window, state);
            }
            (SET, 0) => {
                let choice = match state.tab.get() {
                    0 => state.cells.get(state.chosen.get()).map(|bullet| Choice::Bullet(*bullet)),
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
                    _ => None,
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
        assert_eq!(tab_of(2870), Some(2));
        assert_eq!(tab_of(SET), None);
    }
}
