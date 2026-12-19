//! Hangul 2024's 라벨 문서 만들기 dialog. Hangul lists label makers' sheets; Jueony lists the common
//! label sizes by how many fit on a sheet, and sheets the user measured (라벨 용지 만들기). The new
//! document is a borderless table with one cell per label.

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

/// One label sheet: a grid of equal labels, every measure in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sheet {
    pub(crate) name: &'static str,
    pub(crate) paper: (f32, f32),
    pub(crate) columns: u16,
    pub(crate) rows: u16,
    /// The first label's place.
    pub(crate) left: f32,
    pub(crate) top: f32,
    /// One label's width and height.
    pub(crate) label: (f32, f32),
    /// The room between labels side by side and one above the other.
    pub(crate) gap: (f32, f32),
}

const A4: (f32, f32) = (210.0, 297.0);
const LETTER: (f32, f32) = (215.9, 279.4);

impl Sheet {
    /// How far each label is from the next one, which is the size of its table cell. A little
    /// height is left over so the grid never spills onto a second page.
    pub(crate) fn pitch(self) -> (f32, f32) {
        let room = (self.paper.0 - self.left, self.paper.1 - self.top - 2.0);
        let across = (self.label.0 + self.gap.0).min(room.0 / f32::from(self.columns.max(1)));
        (across, (self.label.1 + self.gap.1).min(room.1 / f32::from(self.rows.max(1))))
    }

    /// Whether there are labels, of a size text goes into, and all of them are on the paper.
    pub(crate) fn fits(self) -> bool {
        let (columns, rows) = (f32::from(self.columns), f32::from(self.rows));
        (1..=20).contains(&self.columns) && (1..=60).contains(&self.rows) && self.label.0 >= 8.0 && self.label.1 >= 6.0
            && self.left + columns * self.label.0 + (columns - 1.0) * self.gap.0 <= self.paper.0 + 0.1
            && self.top + rows * self.label.1 + (rows - 1.0) * self.gap.1 <= self.paper.1 + 0.1
    }

    fn line(self) -> String {
        let (width, height) = self.label;
        format!("{} ({}칸, {width:.1}×{height:.1}mm)", self.name, u32::from(self.columns) * u32::from(self.rows))
    }
}

const fn sheet(
    name: &'static str, paper: (f32, f32), (columns, rows): (u16, u16), label: (f32, f32), (left, top): (f32, f32), gap: f32,
) -> Sheet {
    Sheet { name, paper, columns, rows, left, top, label, gap: (gap, 0.0) }
}

/// The common label sheets by paper and use: how many labels are on the sheet, their size and
/// where the first one is.
pub(crate) const GROUP_SHEETS: [(&str, &[Sheet]); 6] = [
    ("A4 물류·큰 라벨", &[
        sheet("1칸 × 1줄", A4, (1, 1), (199.6, 289.1), (5.2, 4.0), 0.0), sheet("1칸 × 2줄", A4, (1, 2), (199.6, 143.5), (5.2, 5.0), 0.0),
        sheet("2칸 × 2줄", A4, (2, 2), (99.1, 139.0), (4.7, 9.5), 2.5), sheet("2칸 × 3줄", A4, (2, 3), (99.1, 93.1), (4.7, 8.9), 2.5),
        sheet("2칸 × 4줄", A4, (2, 4), (99.1, 67.7), (4.7, 13.1), 2.5), sheet("2칸 × 5줄", A4, (2, 5), (99.1, 57.0), (4.7, 6.0), 2.5),
    ]),
    ("A4 주소 라벨", &[
        sheet("2칸 × 6줄", A4, (2, 6), (99.1, 42.3), (4.7, 21.5), 2.5), sheet("2칸 × 7줄", A4, (2, 7), (99.1, 38.1), (4.7, 15.1), 2.5),
        sheet("2칸 × 8줄", A4, (2, 8), (99.1, 33.9), (4.7, 12.9), 2.5), sheet("3칸 × 4줄", A4, (3, 4), (63.5, 72.0), (7.2, 4.5), 2.5),
        sheet("3칸 × 6줄", A4, (3, 6), (63.5, 46.6), (7.2, 8.7), 2.5), sheet("3칸 × 7줄", A4, (3, 7), (63.5, 38.1), (7.2, 15.1), 2.5),
        sheet("3칸 × 8줄", A4, (3, 8), (63.5, 33.9), (7.2, 12.9), 2.5),
    ]),
    ("A4 빈틈없는 라벨", &[
        sheet("3칸 × 8줄", A4, (3, 8), (70.0, 36.0), (0.0, 4.5), 0.0), sheet("3칸 × 10줄", A4, (3, 10), (70.0, 29.0), (0.0, 3.5), 0.0),
        sheet("4칸 × 10줄", A4, (4, 10), (52.5, 29.0), (0.0, 3.5), 0.0), sheet("4칸 × 11줄", A4, (4, 11), (52.5, 25.4), (0.0, 8.8), 0.0),
    ]),
    ("A4 작은 라벨·바코드", &[
        sheet("4칸 × 11줄", A4, (4, 11), (48.5, 25.4), (8.0, 8.8), 0.0), sheet("5칸 × 13줄", A4, (5, 13), (38.1, 21.2), (4.7, 10.7), 2.5),
        sheet("5칸 × 16줄", A4, (5, 16), (35.6, 16.9), (11.0, 13.3), 2.5), sheet("7칸 × 27줄", A4, (7, 27), (25.4, 10.0), (8.6, 13.5), 2.5),
    ]),
    ("A4 명함·이름표", &[
        sheet("명함 2칸 × 5줄", A4, (2, 5), (90.0, 50.0), (15.0, 23.5), 0.0), sheet("카드 2칸 × 5줄", A4, (2, 5), (85.0, 54.0), (15.0, 13.5), 10.0),
        sheet("이름표 2칸 × 4줄", A4, (2, 4), (90.0, 60.0), (15.0, 28.5), 0.0), sheet("이름표 3칸 × 3줄", A4, (3, 3), (64.0, 90.0), (9.0, 13.0), 0.0),
    ]),
    ("레터 라벨", &[
        sheet("2칸 × 3줄", LETTER, (2, 3), (101.6, 84.7), (4.0, 12.7), 4.8), sheet("2칸 × 5줄", LETTER, (2, 5), (101.6, 50.8), (4.0, 12.7), 4.8),
        sheet("2칸 × 7줄", LETTER, (2, 7), (101.6, 33.9), (4.0, 21.2), 4.8), sheet("2칸 × 10줄", LETTER, (2, 10), (101.6, 25.4), (4.0, 12.7), 4.8),
        sheet("3칸 × 10줄", LETTER, (3, 10), (66.7, 25.4), (4.8, 12.7), 3.1), sheet("4칸 × 20줄", LETTER, (4, 20), (44.5, 12.7), (7.6, 12.7), 7.6),
    ]),
];

/// The group of the sheets the user measured.
const OWN_GROUP: &str = "내가 만든 용지";

thread_local! {
    static OWN_SHEETS: RefCell<Option<Vec<Sheet>>> = const { RefCell::new(None) };
}

/// `name|paper|columns|rows|left|top|label|gap` lines, every measure in mm.
fn parse_own_sheets(source: &str) -> Vec<Sheet> {
    source.lines().filter_map(|line| {
        let (name, values) = line.split_once(\x27|\x27)?;
        let values: Vec<f32> = values.split(\x27|\x27).map(|value| value.trim().parse().ok()).collect::<Option<_>>()?;
        let [paper_width, paper_height, columns, rows, left, top, width, height, across, down] = values.try_into().ok()?;
        // The names live as long as the program: a handful of sheets a person typed.
        let sheet = Sheet {
            name: Box::leak(name.to_owned().into_boxed_str()), paper: (paper_width, paper_height), columns: columns as u16,
            rows: rows as u16, left, top, label: (width, height), gap: (across, down),
        };
        sheet.fits().then_some(sheet)
    }).collect()
}

fn own_sheets() -> Vec<Sheet> {
    OWN_SHEETS.with_borrow_mut(|sheets| sheets.get_or_insert_with(|| {
        if cfg!(test) {
            return Vec::new();
        }
        let source = crate::phrases::named_file("label_sheets.txt").and_then(|path| std::fs::read_to_string(path).ok());
        parse_own_sheets(&source.unwrap_or_default())
    }).clone())
}

/// Keeps a sheet from 라벨 용지 만들기 for later documents.
fn keep_own_sheet(name: &str, sheet: Sheet) {
    let mut sheets = own_sheets();
    let name: String = name.chars().filter(|ch| *ch != \x27|\x27 && !ch.is_control()).collect();
    sheets.retain(|kept| kept.name != name);
    sheets.push(Sheet { name: Box::leak(name.into_boxed_str()), ..sheet });
    let source: String = sheets.iter().map(|sheet| format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n", sheet.name, sheet.paper.0, sheet.paper.1, sheet.columns, sheet.rows, sheet.left,
        sheet.top, sheet.label.0, sheet.label.1, sheet.gap.0, sheet.gap.1,
    )).collect();
    OWN_SHEETS.set(Some(sheets));
    if !cfg!(test) {
        if let Some(path) = crate::phrases::named_file("label_sheets.txt") {
            let _ = std::fs::write(path, source);
        }
    }
}

/// The sheets of one group; the last group holds the user\x27s own.
fn group_sheets(group: usize) -> Vec<Sheet> {
    GROUP_SHEETS.get(group).map_or_else(own_sheets, |(_, sheets)| sheets.to_vec())
}

fn group_name(group: usize) -> &\x27static str {
    GROUP_SHEETS.get(group).map_or(OWN_GROUP, |(name, _)| name)
}

fn sheet_at((group, sheet): (usize, usize)) -> Option<Sheet> {
    group_sheets(group).get(sheet).copied()
}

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

/// 라벨 용지 만들기
const MAKE: u16 = 3005;

static CONTROLS: [Control; 11] = [
    c(MAKE, Kind::Button, [696, 90, 103, 28], "용지 만들기(&N)"),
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
    let lines: Vec<String> = group_sheets(selection(window, GROUPS).unwrap_or(0)).iter().map(|sheet| sheet.line()).collect();
    fill(window, SHEETS, &lines, 0);
}

/// The (group, sheet) the visible tab has selected.
fn chosen(window: HWND, state: &State) -> Option<(usize, usize)> {
    if state.tab.get() == 0 {
        selection(window, RECENT).and_then(|index| state.recent.get(index).copied())
    } else {
        let group = selection(window, GROUPS)?;
        let sheet = selection(window, SHEETS)?;
        sheet_at((group, sheet)).map(|_| (group, sheet))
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

/// The sheet with the label grid, scaled into the preview box.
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
    let paper = sheet.paper;
    let scale = (box_width / paper.0).min(box_height / paper.1);
    let left = area.left as f32 + (area.right - area.left) as f32 / 2.0 - paper.0 * scale / 2.0;
    let top = area.top as f32 + (area.bottom - area.top) as f32 / 2.0 - paper.1 * scale / 2.0;
    let page = RECT { left: left as i32, top: top as i32, right: (left + paper.0 * scale) as i32, bottom: (top + paper.1 * scale) as i32 };
    let (width, height) = sheet.label;
    unsafe {
        let ink = CreateSolidBrush(COLORREF(0x0000_0000));
        FrameRect(hdc, &page, ink);
        let inner = RECT { left: page.left + 3, top: page.top + 3, right: page.right - 3, bottom: page.bottom - 3 };
        FrameRect(hdc, &inner, ink);
        for row in 0..sheet.rows {
            for column in 0..sheet.columns {
                let x = left + (sheet.left + (width + sheet.gap.0) * f32::from(column)) * scale;
                let y = top + (sheet.top + (height + sheet.gap.1) * f32::from(row)) * scale;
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
    let Some(sheet) = sheet_at(entry) else { return };
    remember(entry);
    state.result.set(Some(Choice { sheet, pages }));
    let _ = unsafe { EndDialog(window, OPEN as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        let recent: Vec<String> = state.recent.iter()
            .filter_map(|entry| Some(format!("{}  ·  {}", group_name(entry.0), sheet_at(*entry)?.line())))
            .collect();
        fill(window, RECENT, &recent, 0);
        let groups: Vec<String> = (0..=GROUP_SHEETS.len()).map(|group| group_name(group).to_owned()).collect();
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
            let sheet = chosen(window, state).and_then(sheet_at);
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
            (MAKE, 0) => {
                if let Some((name, sheet)) = crate::section_dialogs::make_label_paper(window) {
                    keep_own_sheet(&name, sheet);
                    // The new sheet is shown chosen in the user's own group.
                    state.tab.set(1);
                    hd::set_active_tab(window, 1);
                    if let Ok(groups) = unsafe { GetDlgItem(Some(window), i32::from(GROUPS)) } {
                        unsafe { SendMessageW(groups, LB_SETCURSEL, Some(WPARAM(GROUP_SHEETS.len())), None) };
                    }
                    fill_sheets(window);
                    if let Ok(sheets) = unsafe { GetDlgItem(Some(window), i32::from(SHEETS)) } {
                        unsafe { SendMessageW(sheets, LB_SETCURSEL, Some(WPARAM(own_sheets().len().saturating_sub(1))), None) };
                    }
                    show_tab(window, 1);
                }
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
    use super::GROUP_SHEETS;

    #[test]
    fn every_label_sheet_fits_its_paper() {
        for (_, sheets) in GROUP_SHEETS {
            for sheet in sheets {
                assert!(sheet.fits(), "{} {:?}", sheet.name, sheet.label);
                let (width, height) = sheet.pitch();
                assert!(sheet.left + width * f32::from(sheet.columns) <= sheet.paper.0 + 0.01);
                assert!(sheet.top + height * f32::from(sheet.rows) < sheet.paper.1);
            }
        }
    }
}
