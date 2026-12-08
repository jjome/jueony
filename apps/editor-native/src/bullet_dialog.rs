//! Hangul 2024's 글머리표 및 문단 번호 dialog. 글머리표 picks the paragraph's bullet from a
//! grid: none, the bullets the document already has, and the basic characters it can add.
//! 문단 번호 hands over to the numbering choice; picture bullets are not available.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    FillRect, FrameRect, HGDIOBJ, InvalidateRect, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SW_HIDE, SW_SHOW,
    SetWindowLongPtrW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// The twelve 글머리표 모양 cells.
const CELL: u16 = 2830;
/// The four 확인용 글머리표 모양 cells (not available).
const CHECK_CELL: u16 = 2850;
const NUMBERING: u16 = 2860;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const BULLET_TAB: std::ops::RangeInclusive<u16> = 2830..=2859;
const NUMBER_TAB: std::ops::RangeInclusive<u16> = 2860..=2869;
const PICTURE_TAB: std::ops::RangeInclusive<u16> = 2870..=2879;

const fn cell(index: u16) -> Control {
    c(CELL + index, Kind::OwnerButton, [46 + (index % 4) as i32 * 96, 84 + (index / 4) as i32 * 96, 96, 96], "")
}

const fn check_cell(index: u16) -> Control {
    off(CHECK_CELL + index, Kind::OwnerButton, [46 + index as i32 * 96, 405, 96, 96], "")
}

// Positions follow Hangul 2024's 글머리표 및 문단 번호 (582 x 612 with its title bar).
static LAYOUT: Layout = Layout {
    width: 580,
    height: 581,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 11, labels: &["글머리표", "문단 번호", "그림 글머리표"] }, Decor::Frame([16, 40, 461, 486])],
};

static CONTROLS: [Control; 25] = [
    c(SET, Kind::DefaultButton, [489, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [489, 45, 80, 28], "취소"),
    c(2856, Kind::Section, [35, 58, 426, 16], "글머리표 모양"),
    cell(0), cell(1), cell(2), cell(3), cell(4), cell(5), cell(6), cell(7), cell(8), cell(9), cell(10), cell(11),
    c(2857, Kind::Section, [35, 379, 426, 16], "확인용 글머리표 모양"),
    check_cell(0), check_cell(1), check_cell(2), check_cell(3),
    c(2861, Kind::Label, [35, 62, 420, 40], "문단 번호는 문서에 정의된 번호 가운데에서 고릅니다."),
    c(NUMBERING, Kind::Button, [35, 108, 150, 26], "문단 번호 고르기..."),
    c(2870, Kind::Label, [35, 62, 420, 40], "그림 글머리표는 아직 넣을 수 없습니다."),
    off(2880, Kind::Button, [16, 535, 82, 24], "사용자 정의"),
    off(2881, Kind::Button, [104, 535, 24, 24], "×"),
];

/// One cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bullet {
    /// (없음): the paragraph loses its bullet.
    None,
    /// A bullet the document already defines.
    Existing(u16, char),
    /// A basic character the document can gain.
    New(char),
}

/// What the dialog was closed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Bullet(Bullet),
    /// 문단 번호 고르기: go on to the numbering choice.
    Numbering,
}

struct State {
    cells: Vec<Bullet>,
    chosen: Cell<usize>,
    tab: Cell<usize>,
    result: Cell<Option<Choice>>,
}

/// The grid for a paragraph: (없음), the document's bullets, then characters it can add; at
/// most twelve.
pub(crate) fn cells(existing: &[(u16, char)], new: &[char]) -> Vec<Bullet> {
    let mut cells = vec![Bullet::None];
    cells.extend(existing.iter().map(|(id, mark)| Bullet::Existing(*id, *mark)));
    cells.extend(new.iter().map(|mark| Bullet::New(*mark)));
    cells.truncate(12);
    cells
}

/// Shows the dialog over `cells` with `current` marked; returns the choice on 설정.
pub(crate) fn choose(owner: HWND, cells: Vec<Bullet>, current: usize) -> Option<Choice> {
    let state = State { chosen: Cell::new(current.min(cells.len().saturating_sub(1))), cells, tab: Cell::new(0), result: Cell::new(None) };
    let template = hd::template("글머리표 및 문단 번호", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in [BULLET_TAB, NUMBER_TAB, PICTURE_TAB].into_iter().enumerate() {
        for id in ids {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
}

fn draw_cell(state: &State, item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as u16;
    let index = if (CELL..CELL + 12).contains(&id) {
        Some(usize::from(id - CELL))
    } else if (CHECK_CELL..CHECK_CELL + 4).contains(&id) {
        None
    } else {
        return false;
    };
    let bullet = index.and_then(|index| state.cells.get(index));
    let pressed = index.is_some_and(|index| index == state.chosen.get()) && bullet.is_some();
    let (area, hdc) = (item.rcItem, item.hDC);
    unsafe {
        let face = CreateSolidBrush(COLORREF(if pressed { 0x00F3_E5D9 } else { 0x00FF_FFFF }));
        FillRect(hdc, &area, face);
        let _ = DeleteObject(HGDIOBJ(face.0));
        let edge = CreateSolidBrush(COLORREF(if pressed { 0x00D7_9A4A } else { 0x00E0_E0E0 }));
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let (text, height) = match bullet {
            Some(Bullet::None) => ("(없음)".to_owned(), 13),
            Some(Bullet::Existing(_, mark) | Bullet::New(mark)) => (mark.to_string(), 30),
            None => return true,
        };
        let mut font = LOGFONTW { lfHeight: -(height * (area.bottom - area.top) / 96), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let handle = CreateFontIndirectW(&font);
        let old = SelectObject(hdc, HGDIOBJ(handle.0));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x0022_2222));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rect = area;
        if !wide.is_empty() {
            DrawTextW(hdc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
    true
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        show_tab(window, 0);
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
                for cell in CELL..CELL + 12 {
                    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(cell)) } {
                        let _ = unsafe { InvalidateRect(Some(control), None, true) };
                    }
                }
            }
            (NUMBERING, 0) => {
                state.result.set(Some(Choice::Numbering));
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
            (SET, 0) => {
                if state.tab.get() == 0 {
                    state.result.set(state.cells.get(state.chosen.get()).map(|bullet| Choice::Bullet(*bullet)));
                }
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
    use super::{Bullet, cells};

    #[test]
    fn the_grid_starts_with_none_then_known_then_new_bullets() {
        let grid = cells(&[(3, '●')], &['■', '◆']);
        assert_eq!(grid, [Bullet::None, Bullet::Existing(3, '●'), Bullet::New('■'), Bullet::New('◆')]);
        assert_eq!(cells(&[], &['●'; 20]).len(), 12);
    }
}
