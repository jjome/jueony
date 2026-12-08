//! Hangul 2024's 라벨 문서 만들기 dialog. Hangul lists label makers' sheets; Jueony offers its own
//! generic A4 grids instead, and the new document is a borderless table with one cell per label.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetDlgItemInt, GetWindowLongPtrW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SW_HIDE, SW_SHOW, SendMessageW, SetDlgItemInt,
    SetWindowLongPtrW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const OPEN: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const RECENT: u16 = 3000;
const GROUPS: u16 = 3001;
const SHEETS: u16 = 3002;
const PREVIEW: u16 = 3003;
const PAGES: u16 = 3004;
const LBN_SELCHANGE: u16 = 1;
const LBN_DBLCLK: u16 = 2;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// One label sheet: a grid of equal labels on A4, with the page margins around it in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sheet {
    pub(crate) name: &'static str,
    pub(crate) columns: u16,
    pub(crate) rows: u16,
    pub(crate) side: f32,
    pub(crate) top: f32,
}

pub(crate) const PAPER: (f32, f32) = (210.0, 297.0);

impl Sheet {
    /// The size of one label in mm.
    pub(crate) fn label_size(self) -> (f32, f32) {
        // A little height is left over so the grid never spills onto a second page.
        ((PAPER.0 - 2.0 * self.side) / f32::from(self.columns), (PAPER.1 - 2.0 * self.top - 2.0) / f32::from(self.rows))
    }

    fn line(self) -> String {
        let (width, height) = self.label_size();
        format!("{} ({}칸, {width:.1}×{height:.1}mm)", self.name, self.columns * self.rows)
    }
}

const fn sheet(name: &'static str, columns: u16, rows: u16, side: f32, top: f32) -> Sheet {
    Sheet { name, columns, rows, side, top }
}

/// Jueony's own sheet groups.
pub(crate) const GROUP_SHEETS: [(&str, &[Sheet]); 3] = [
    ("A4 일반 라벨", &[
        sheet("1칸 × 1줄", 1, 1, 10.0, 10.0), sheet("1칸 × 2줄", 1, 2, 10.0, 10.0), sheet("2칸 × 2줄", 2, 2, 7.0, 10.0),
        sheet("2칸 × 3줄", 2, 3, 7.0, 10.0), sheet("2칸 × 4줄", 2, 4, 5.0, 10.0), sheet("2칸 × 5줄", 2, 5, 5.0, 10.0),
        sheet("2칸 × 6줄", 2, 6, 5.0, 10.0), sheet("2칸 × 7줄", 2, 7, 5.0, 10.0), sheet("2칸 × 8줄", 2, 8, 5.0, 10.0),
    ]),
    ("A4 주소 라벨", &[
        sheet("3칸 × 7줄", 3, 7, 5.0, 12.0), sheet("3칸 × 8줄", 3, 8, 5.0, 10.0), sheet("3칸 × 10줄", 3, 10, 5.0, 10.0),
        sheet("4칸 × 10줄", 4, 10, 5.0, 10.0), sheet("5칸 × 13줄", 5, 13, 5.0, 10.0),
    ]),
    ("A4 명함·이름표", &[
        sheet("명함 2칸 × 5줄", 2, 5, 15.0, 13.0), sheet("이름표 2칸 × 4줄", 2, 4, 10.0, 13.0), sheet("이름표 3칸 × 3줄", 3, 3, 8.0, 13.0),
    ]),
];

/// What 열기 asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) sheet: Sheet,
    pub(crate) pages: u16,
}

thread_local! {
    /// Sheets opened in this session, newest first: (group, sheet).
    static RECENT_SHEETS: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

fn remember(entry: (usize, usize)) {
    RECENT_SHEETS.with_borrow_mut(|recent| {
        recent.retain(|other| *other != entry);
        recent.insert(0, entry);
    });
}

// Positions follow Hangul 2024's 라벨 문서 만들기 (812 x 482 with its title bar).
static LAYOUT: Layout = Layout { width: 810, height: 451, controls: &CONTROLS, decor: &DECOR };

static DECOR: [Decor; 2] = [
    Decor::Tabs { x: 26, y: 11, labels: &["최근 이용한 라벨 문서", "라벨 문서 꾸러미"] },
    Decor::Frame([16, 40, 668, 356]),
];

static CONTROLS: [Control; 10] = [
    c(OPEN, Kind::DefaultButton, [696, 11, 103, 28], "열기(&D)"),
    c(CANCEL, Kind::Button, [696, 45, 103, 28], "취소"),
    c(RECENT, Kind::List, [32, 56, 430, 324], ""),
    c(GROUPS, Kind::List, [32, 56, 213, 324], ""),
    c(SHEETS, Kind::List, [251, 56, 211, 324], ""),
    c(0, Kind::Label, [467, 59, 120, 20], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [467, 87, 200, 292], ""),
    c(0, Kind::Label, [16, 407, 30, 20], "쪽수"),
    field(PAGES, [49, 408, 64, 18], ""),
    c(PAGES + SPIN, Kind::Spin, [120, 404, 15, 25], ""),
];

struct State {
    tab: Cell<usize>,
    recent: Vec<(usize, usize)>,
    result: Cell<Option<Choice>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Shows 라벨 문서 만들기; returns the sheet and page count for 열기.
pub(crate) fn choose_sheet(owner: HWND) -> Option<Choice> {
    let recent = RECENT_SHEETS.with_borrow(Clone::clone);
    let state = State { tab: Cell::new(0), recent, result: Cell::new(None) };
    let template = hd::template("라벨 문서 만들기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

fn fill(window: HWND, id: u16, lines: &[String], select: usize) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for line in lines {
        let wide: Vec<u16> = line.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if !lines.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(select.min(lines.len() - 1))), None) };
    }
}

fn selection(window: HWND, id: u16) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn fill_sheets(window: HWND) {
    let group = selection(window, GROUPS).unwrap_or(0).min(GROUP_SHEETS.len() - 1);
    let lines: Vec<String> = GROUP_SHEETS[group].1.iter().map(|sheet| sheet.line()).collect();
    fill(window, SHEETS, &lines, 0);
}

/// The (group, sheet) the visible tab has selected.
fn chosen(window: HWND, state: &State) -> Option<(usize, usize)> {
    if state.tab.get() == 0 {
        selection(window, RECENT).and_then(|index| state.recent.get(index).copied())
    } else {
        let group = selection(window, GROUPS)?;
        let sheet = selection(window, SHEETS)?;
        (sheet < GROUP_SHEETS.get(group)?.1.len()).then_some((group, sheet))
    }
}

fn show_tab(window: HWND, tab: usize) {
    for (id, visible) in [(RECENT, tab == 0), (GROUPS, tab == 1), (SHEETS, tab == 1)] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { ShowWindow(control, if visible { SW_SHOW } else { SW_HIDE }) };
        }
    }
    redraw_preview(window);
}

fn redraw_preview(window: HWND) {
    if let Ok(preview) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let _ = unsafe { InvalidateRect(Some(preview), None, true) };
    }
}

/// A4 with the label grid, scaled into the preview box.
fn draw_preview(item: &DRAWITEMSTRUCT, sheet: Option<Sheet>) {
    let hdc = item.hDC;
    let area = item.rcItem;
    unsafe {
        FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let Some(sheet) = sheet else { return };
    let (box_width, box_height) = ((area.right - area.left - 16) as f32, (area.bottom - area.top - 16) as f32);
    let scale = (box_width / PAPER.0).min(box_height / PAPER.1);
    let left = area.left as f32 + (area.right - area.left) as f32 / 2.0 - PAPER.0 * scale / 2.0;
    let top = area.top as f32 + (area.bottom - area.top) as f32 / 2.0 - PAPER.1 * scale / 2.0;
    let page = RECT { left: left as i32, top: top as i32, right: (left + PAPER.0 * scale) as i32, bottom: (top + PAPER.1 * scale) as i32 };
    let (width, height) = sheet.label_size();
    unsafe {
        let ink = CreateSolidBrush(COLORREF(0x0000_0000));
        FrameRect(hdc, &page, ink);
        let inner = RECT { left: page.left + 3, top: page.top + 3, right: page.right - 3, bottom: page.bottom - 3 };
        FrameRect(hdc, &inner, ink);
        for row in 0..sheet.rows {
            for column in 0..sheet.columns {
                let x = left + (sheet.side + width * f32::from(column)) * scale;
                let y = top + (sheet.top + height * f32::from(row)) * scale;
                let cell = RECT { left: x as i32, top: y as i32, right: (x + width * scale) as i32 + 1, bottom: (y + height * scale) as i32 + 1 };
                FrameRect(hdc, &cell, ink);
            }
        }
        let _ = DeleteObject(HGDIOBJ(ink.0));
    }
}

fn accept(window: HWND, state: &State) {
    let Some(entry) = chosen(window, state) else { return };
    let pages = unsafe { GetDlgItemInt(window, i32::from(PAGES), None, false) }.clamp(1, 99) as u16;
    remember(entry);
    state.result.set(Some(Choice { sheet: GROUP_SHEETS[entry.0].1[entry.1], pages }));
    let _ = unsafe { EndDialog(window, OPEN as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        let recent: Vec<String> = state.recent.iter()
            .map(|(group, sheet)| format!("{}  ·  {}", GROUP_SHEETS[*group].0, GROUP_SHEETS[*group].1[*sheet].line()))
            .collect();
        fill(window, RECENT, &recent, 0);
        let groups: Vec<String> = GROUP_SHEETS.iter().map(|(name, _)| (*name).to_owned()).collect();
        fill(window, GROUPS, &groups, 0);
        fill_sheets(window);
        let _ = unsafe { SetDlgItemInt(window, i32::from(PAGES), 1, false) };
        // As in Hangul, the dialog opens on the recent list; with nothing recent, on the catalog.
        let tab = if state.recent.is_empty() { 1 } else { 0 };
        state.tab.set(tab);
        hd::set_active_tab(window, tab);
        show_tab(window, tab);
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            let sheet = chosen(window, state).map(|(group, sheet)| GROUP_SHEETS[group].1[sheet]);
            draw_preview(item, sheet);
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
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
            }
            1
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
                1
            }
            (OPEN, 0) => {
                accept(window, state);
                1
            }
            (GROUPS, LBN_SELCHANGE) => {
                fill_sheets(window);
                redraw_preview(window);
                1
            }
            (SHEETS | RECENT, LBN_SELCHANGE) => {
                redraw_preview(window);
                1
            }
            (SHEETS | RECENT, LBN_DBLCLK) => {
                accept(window, state);
                1
            }
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{GROUP_SHEETS, PAPER};

    #[test]
    fn every_label_sheet_fits_on_a4() {
        for (_, sheets) in GROUP_SHEETS {
            for sheet in sheets {
                let (width, height) = sheet.label_size();
                assert!(width > 20.0 && height > 10.0, "{}", sheet.name);
                assert!(2.0 * sheet.side + width * f32::from(sheet.columns) <= PAPER.0 + 0.01);
                assert!(2.0 * sheet.top + height * f32::from(sheet.rows) < PAPER.1);
            }
        }
        assert_eq!(GROUP_SHEETS[0].1[4].label_size(), (100.0, 68.75));
    }
}
