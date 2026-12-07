//! Hangul 2024's 인쇄 dialog (기본 tab): printer tiles, 인쇄 범위, 인쇄 방식 and 역순 인쇄. The
//! choices map onto the existing print workflow: a contiguous page range, N-up and page order.

use std::cell::{Cell, RefCell};
use std::mem::MaybeUninit;
use std::ops::Range;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DT_CENTER, DT_WORDBREAK, DeleteObject, DrawTextW, FillRect, GetStockObject,
    HBRUSH, HGDIOBJ, InvalidateRect, LineTo, MoveToEx, PS_SOLID, Rectangle, ScreenToClient, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH, NULL_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetCursorPos, GetDlgItem, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK, MB_ICONWARNING, MessageBoxW, PostMessageW,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
    WM_LBUTTONDOWN,
};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::n_up::NUpMode;
use crate::print_dialog::{PrintDialogError, PrintSettings, installed_printers, printer_device_mode, printer_settings, set_copies};
use crate::print_workflow::{PageOrder, PageParity};

const PRINT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const PREVIEW: u16 = 1420;
const PRINTERS: u16 = 1421;
const STATUS: u16 = 1422;
const SETUP: u16 = 1423;
const ALL: u16 = 1400;
const CURRENT: u16 = 1401;
const TO_CURRENT: u16 = 1402;
const FROM_CURRENT: u16 = 1403;
const SOME: u16 = 1404;
const RANGE: u16 = 1405;
const COPIES: u16 = 1406;
const BASIC: u16 = 1410;
const NUP: u16 = 1411;
const NUP_COUNT: u16 = 1412;
const REVERSE: u16 = 1413;
const PRESET: u16 = 1414;
const PAPER: u16 = 1415;
const BASIC_KIND: u16 = 1416;
const COLLATE: u16 = 1417;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const TILE: i32 = 80;

/// What 인쇄 or 미리 보기 asked for.
pub(crate) enum PrintChoice {
    Print { settings: PrintSettings, order: PageOrder, mode: NUpMode },
    Preview,
}

struct State {
    page_count: u32,
    /// Zero-based page shown in the editor.
    current: u32,
    printers: Vec<String>,
    selected: Cell<Option<usize>>,
    device_mode: RefCell<Option<Vec<MaybeUninit<u32>>>>,
    result: RefCell<Option<Result<PrintChoice, PrintDialogError>>>,
}

static LAYOUT: Layout = Layout {
    width: 598,
    height: 774,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 11, labels: &["기본", "확장", "워터마크"] },
        Decor::Frame([16, 41, 476, 678]),
        Decor::Frame([34, 87, 440, 96]),
        Decor::Panel([292, 283, 170, 138]),
        Decor::PagePreview([298, 476, 165, 135]),
    ],
};

static CONTROLS: [Control; 43] = [
    c(PRINT, Kind::DefaultButton, [504, 12, 82, 28], "인쇄(&D)"),
    c(CANCEL, Kind::Button, [504, 47, 82, 28], "취소"),
    c(PREVIEW, Kind::Button, [504, 95, 82, 28], "미리 보기(&V)"),
    c(0, Kind::Section, [32, 61, 66, 16], "프린터 선택"),
    c(PRINTERS, Kind::OwnerStatic, [35, 88, 438, 94], ""),
    c(0, Kind::Label, [32, 198, 30, 22], "상태"),
    Control { enabled: false, ..field(STATUS, [66, 201, 180, 18], "") },
    off(0, Kind::Check, [262, 198, 84, 22], "파일로 인쇄"),
    c(SETUP, Kind::Button, [351, 195, 48, 26], "설정..."),
    off(0, Kind::Button, [405, 195, 68, 26], "고급 선택..."),
    c(0, Kind::Section, [32, 239, 222, 16], "인쇄 범위"),
    c(ALL, Kind::Radio, [46, 253, 50, 20], "모두"),
    c(CURRENT, Kind::Radio, [46, 276, 100, 20], "현재 쪽"),
    c(TO_CURRENT, Kind::Radio, [165, 276, 100, 20], "현재까지"),
    off(0, Kind::Radio, [46, 299, 100, 20], "현재 구역"),
    c(FROM_CURRENT, Kind::Radio, [165, 299, 100, 20], "현재부터"),
    off(0, Kind::Radio, [46, 322, 100, 20], "선택한 쪽만"),
    c(SOME, Kind::Radio, [46, 345, 80, 20], "일부분"),
    off(0, Kind::Check, [104, 253, 150, 20], "연결된 문서 포함"),
    field(RANGE, [70, 377, 78, 18], ""),
    c(0, Kind::Label, [158, 375, 90, 22], "예) 3-7"),
    off(0, Kind::Check, [66, 398, 200, 20], "사용자가 입력한 순서대로 인쇄"),
    off(0, Kind::Check, [66, 422, 200, 20], "쪽 번호 기준으로 인쇄"),
    c(0, Kind::Section, [278, 239, 196, 16], "인쇄 매수"),
    c(0, Kind::Label, [292, 256, 30, 22], "매수"),
    field(COPIES, [322, 260, 58, 18], ""),
    c(COPIES + SPIN, Kind::Spin, [386, 256, 15, 25], ""),
    c(COLLATE, Kind::Check, [292, 425, 100, 20], "한 부씩 인쇄"),
    c(0, Kind::Section, [32, 452, 440, 16], "인쇄 방식"),
    c(BASIC, Kind::Radio, [46, 476, 80, 20], "기본 인쇄"),
    off(0, Kind::Radio, [46, 505, 80, 20], "나눠 찍기"),
    c(NUP, Kind::Radio, [46, 534, 80, 20], "모아 찍기"),
    off(0, Kind::Radio, [46, 587, 160, 20], "소책자 모양으로 찍기"),
    off(BASIC_KIND, Kind::Combo, [128, 476, 149, 23], ""),
    off(NUP_COUNT, Kind::Combo, [128, 534, 90, 23], ""),
    off(0, Kind::Check, [62, 563, 180, 20], "빈 쪽 없이 이어서 인쇄"),
    off(0, Kind::Check, [46, 621, 80, 20], "끊어 찍기"),
    c(REVERSE, Kind::Check, [46, 647, 80, 20], "역순 인쇄"),
    off(0, Kind::Check, [46, 673, 80, 20], "절약 인쇄"),
    c(0, Kind::Label, [298, 626, 80, 20], "프린터 용지"),
    off(PAPER, Kind::Combo, [298, 652, 165, 23], ""),
    c(0, Kind::Label, [16, 733, 80, 20], "대화 상자 설정"),
    off(PRESET, Kind::Combo, [95, 729, 345, 23], ""),
];

/// Shows 인쇄. `current` is the zero-based page the editor shows.
pub(crate) fn hangul_print(owner: HWND, page_count: u32, current: u32) -> Result<Option<PrintChoice>, PrintDialogError> {
    if owner.is_invalid() || page_count == 0 {
        return Err(PrintDialogError::InvalidRequest);
    }
    let (printers, default) = installed_printers();
    let selected = default.and_then(|name| printers.iter().position(|printer| *printer == name))
        .or_else(|| (!printers.is_empty()).then_some(0));
    let state = State {
        page_count,
        current: current.min(page_count - 1),
        printers,
        selected: Cell::new(selected),
        device_mode: RefCell::new(None),
        result: RefCell::new(None),
    };
    let template = hd::template("인쇄", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(PrintDialogError::Dialog)?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner().transpose()
}

/// "7" or "3-7" (one-based, inclusive) as a zero-based range; the workflow prints one span.
fn parse_range(text: &str, page_count: u32) -> Option<Range<u32>> {
    let text = text.trim();
    let (first, last) = match text.split_once('-') {
        Some((first, last)) => (first.trim().parse::<u32>().ok()?, last.trim().parse::<u32>().ok()?),
        None => {
            let page = text.parse::<u32>().ok()?;
            (page, page)
        }
    };
    (first >= 1 && first <= last && last <= page_count).then(|| (first - 1)..last)
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn get_text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn enable(window: HWND, id: u16, enabled: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, enabled) };
    }
}

fn warn(window: HWND, message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("인쇄"), MB_ICONWARNING) };
}

/// Loads the selected printer's defaults and shows whether it is usable.
fn choose_printer(window: HWND, state: &State, index: usize) {
    state.selected.set(Some(index));
    let mode = printer_device_mode(window, &state.printers[index], None, false).ok().flatten();
    set_text(window, STATUS, if mode.is_some() { "준비됨" } else { "사용할 수 없음" });
    *state.device_mode.borrow_mut() = mode;
    if let Some(strip) = item(window, PRINTERS) {
        let _ = unsafe { InvalidateRect(Some(strip), None, true) };
    }
}

fn initialize(window: HWND, state: &State) {
    let _ = unsafe { CheckRadioButton(window, i32::from(ALL), i32::from(SOME), i32::from(ALL)) };
    let _ = unsafe { CheckRadioButton(window, i32::from(BASIC), i32::from(NUP), i32::from(BASIC)) };
    hd::fill_combo(window, BASIC_KIND, &["자동 인쇄"], 0);
    hd::fill_combo(window, NUP_COUNT, &["2쪽씩", "4쪽씩"], 0);
    hd::fill_combo(window, PAPER, &["프린터 설정에 따름"], 0);
    hd::fill_combo(window, PRESET, &["사용자 지정"], 0);
    set_text(window, COPIES, "1");
    let _ = unsafe { CheckDlgButton(window, i32::from(COLLATE), BST_CHECKED) };
    match state.selected.get() {
        Some(index) => choose_printer(window, state, index),
        None => {
            set_text(window, STATUS, "설치된 프린터 없음");
            enable(window, PRINT, false);
            enable(window, SETUP, false);
        }
    }
    // Hangul opens with 인쇄 focused; this runs after the toolkit's first-field focus.
    if let Some(button) = item(window, PRINT) {
        const WM_NEXTDLGCTL: u32 = 0x0028;
        let _ = unsafe { PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(button.0 as usize), LPARAM(1)) };
    }
}

fn chosen_pages(window: HWND, state: &State) -> Result<Range<u32>, &'static str> {
    let (count, current) = (state.page_count, state.current);
    if checked(window, CURRENT) {
        Ok(current..current + 1)
    } else if checked(window, TO_CURRENT) {
        Ok(0..current + 1)
    } else if checked(window, FROM_CURRENT) {
        Ok(current..count)
    } else if checked(window, SOME) {
        parse_range(&get_text(window, RANGE), count).ok_or("일부분에 문서에 있는 쪽 번호나 연속된 범위를 입력하세요. 예) 3-7")
    } else {
        Ok(0..count)
    }
}

fn accept(window: HWND, state: &State) {
    let pages = match chosen_pages(window, state) {
        Ok(pages) => pages,
        Err(message) => return warn(window, message),
    };
    let Some(index) = state.selected.get() else { return };
    let Some(mut mode) = state.device_mode.borrow().clone() else {
        return warn(window, "선택한 프린터의 설정을 읽을 수 없습니다.");
    };
    let Some(copies) = get_text(window, COPIES).trim().parse::<u16>().ok().filter(|copies| (1..=9999).contains(copies)) else {
        return warn(window, "매수에 1~9999 사이의 수를 입력하세요.");
    };
    set_copies(&mut mode, copies, checked(window, COLLATE));
    let layout = if !checked(window, NUP) {
        NUpMode::One
    } else if hd::combo_selection(window, NUP_COUNT) == Some(1) {
        NUpMode::Four
    } else {
        NUpMode::Two
    };
    let order = PageOrder { parity: PageParity::All, reverse: checked(window, REVERSE) };
    let result = printer_settings(&state.printers[index], mode, pages, state.page_count)
        .map(|settings| PrintChoice::Print { settings, order, mode: layout });
    *state.result.borrow_mut() = Some(result);
    let _ = unsafe { EndDialog(window, PRINT as isize) };
}

fn tile_under_cursor(window: HWND, state: &State) -> Option<usize> {
    let strip = item(window, PRINTERS)?;
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.ok()?;
    let _ = unsafe { ScreenToClient(strip, &mut point) };
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let index = (point.x / (TILE * dpi / 96)) as usize;
    (point.x >= 0 && index < state.printers.len()).then_some(index)
}

/// Printer tiles: a simple printer drawing over the printer's name, the chosen one shaded.
fn draw_printers(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let shade = CreateSolidBrush(COLORREF(0x00E5_E5E5));
        let ink = CreatePen(PS_SOLID, s(1).max(1), COLORREF(0x0050_5050));
        let accent = CreatePen(PS_SOLID, s(1).max(1), COLORREF(0x00EA_9314));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x0022_2222));
        let old_pen = SelectObject(hdc, HGDIOBJ(ink.0));
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        if state.printers.is_empty() {
            let mut text: Vec<u16> = "설치된 프린터가 없습니다.".encode_utf16().collect();
            let mut area = RECT { top: rect.top + s(36), ..rect };
            DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_WORDBREAK);
        }
        for (index, name) in state.printers.iter().enumerate() {
            let left = rect.left + index as i32 * s(TILE);
            if left >= rect.right {
                break;
            }
            if state.selected.get() == Some(index) {
                FillRect(hdc, &RECT { left, top: rect.top, right: left + s(TILE), bottom: rect.bottom }, shade);
            }
            // Printer: paper tray, body and output slot.
            let cx = left + s(TILE) / 2;
            SelectObject(hdc, HGDIOBJ(ink.0));
            let _ = Rectangle(hdc, cx - s(7), rect.top + s(8), cx + s(7), rect.top + s(16));
            let _ = Rectangle(hdc, cx - s(12), rect.top + s(16), cx + s(12), rect.top + s(28));
            let _ = MoveToEx(hdc, cx - s(7), rect.top + s(24), None);
            let _ = LineTo(hdc, cx + s(7), rect.top + s(24));
            SelectObject(hdc, HGDIOBJ(accent.0));
            let _ = MoveToEx(hdc, cx + s(6), rect.top + s(31), None);
            let _ = LineTo(hdc, cx + s(14), rect.top + s(31));
            let mut text: Vec<u16> = name.encode_utf16().collect();
            let mut area = RECT { left: left + s(4), top: rect.top + s(40), right: left + s(TILE) - s(4), bottom: rect.bottom };
            DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_WORDBREAK);
        }
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        let _ = DeleteObject(HGDIOBJ(shade.0));
        let _ = DeleteObject(HGDIOBJ(ink.0));
        let _ = DeleteObject(HGDIOBJ(accent.0));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            initialize(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let draw = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw.CtlID as u16 == PRINTERS {
            draw_printers(window, draw, state);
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
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != 0) {
                let name = ["기본", "확장", "워터마크"][tab];
                warn(window, &format!("'{name}' 설정은 아직 지원하지 않습니다."));
            }
            1
        }
        WM_COMMAND => {
            let id = word.0 as u16;
            let code = (word.0 >> 16) as u16;
            match (id, code) {
                (CANCEL, 0) => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                }
                (PRINT, 0) => accept(window, state),
                (PREVIEW, 0) => {
                    *state.result.borrow_mut() = Some(Ok(PrintChoice::Preview));
                    let _ = unsafe { EndDialog(window, PREVIEW as isize) };
                }
                (SETUP, 0) => {
                    if let Some(index) = state.selected.get() {
                        let current = state.device_mode.borrow().clone();
                        match printer_device_mode(window, &state.printers[index], current.as_deref(), true) {
                            Ok(Some(mode)) => *state.device_mode.borrow_mut() = Some(mode),
                            Ok(None) => {}
                            Err(error) => warn(window, &error.to_string()),
                        }
                    }
                }
                (PRINTERS, 0) => {
                    if let Some(index) = tile_under_cursor(window, state) {
                        choose_printer(window, state, index);
                    }
                }
                // Typing a range chooses 일부분, as in Hangul.
                (RANGE, 0x0300) if !get_text(window, RANGE).is_empty() => {
                    let _ = unsafe { CheckRadioButton(window, i32::from(ALL), i32::from(SOME), i32::from(SOME)) };
                }
                (BASIC | NUP, 0) => enable(window, NUP_COUNT, checked(window, NUP)),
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
    fn page_ranges_are_one_based_inclusive_and_inside_the_document() {
        assert_eq!(parse_range("3-7", 10), Some(2..7));
        assert_eq!(parse_range(" 4 ", 10), Some(3..4));
        assert_eq!(parse_range("2 - 2", 2), Some(1..2));
        for invalid in ["", "0", "5-3", "1-11", "1,3", "a", "-2"] {
            assert_eq!(parse_range(invalid, 10), None, "{invalid}");
        }
    }

    #[test]
    fn rejects_a_missing_owner() {
        assert!(matches!(hangul_print(HWND::default(), 3, 0), Err(PrintDialogError::InvalidRequest)));
    }
}
