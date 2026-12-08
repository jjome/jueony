//! Hangul 2024's 인쇄 dialog: printer tiles, 인쇄 범위, 인쇄 방식 and 역순 인쇄 on 기본, 홀짝 인쇄 on
//! 확장, and the 워터마크 page. The choices map onto the existing print workflow: a contiguous
//! page range, N-up and page order.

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
const SECTION: u16 = 1407;
const BASIC: u16 = 1410;
const NUP: u16 = 1411;
const NUP_COUNT: u16 = 1412;
const REVERSE: u16 = 1413;
const PRESET: u16 = 1414;
const PAPER: u16 = 1415;
const BASIC_KIND: u16 = 1416;
const COLLATE: u16 = 1417;
/// The 확장 tab's controls use 1430–1459 and the 워터마크 tab's 1460–1479.
const EXT: u16 = 1430;
const PARITY: u16 = 1440;
const EXT_LAST: u16 = 1459;
const WATERMARK: u16 = 1460;
const WATERMARK_NONE: u16 = 1470;
const WATERMARK_LAST: u16 = 1479;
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
    /// The pages of the caret's section, for 현재 구역.
    section: Option<Range<u32>>,
    printers: Vec<String>,
    selected: Cell<Option<usize>>,
    device_mode: RefCell<Option<Vec<MaybeUninit<u32>>>>,
    result: RefCell<Option<Result<PrintChoice, PrintDialogError>>>,
    tab: Cell<usize>,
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

static CONTROLS: [Control; 111] = [
    c(PRINT, Kind::DefaultButton, [504, 12, 82, 28], "인쇄(&D)"),
    c(CANCEL, Kind::Button, [504, 47, 82, 28], "취소"),
    c(PREVIEW, Kind::Button, [504, 95, 82, 28], "미리 보기(&V)"),
    c(0, Kind::Section, [32, 61, 66, 16], "프린터 선택"),
    c(PRINTERS, Kind::OwnerStatic, [35, 88, 438, 94], ""),
    c(0, Kind::Label, [32, 192, 30, 22], "상태"),
    Control { enabled: false, ..field(STATUS, [66, 195, 180, 18], "") },
    off(0, Kind::Check, [262, 192, 84, 22], "파일로 인쇄"),
    c(SETUP, Kind::Button, [351, 191, 48, 24], "설정..."),
    off(0, Kind::Button, [405, 191, 68, 24], "고급 선택..."),
    c(0, Kind::Section, [32, 231, 222, 16], "인쇄 범위"),
    c(ALL, Kind::Radio, [46, 253, 50, 20], "모두"),
    c(CURRENT, Kind::Radio, [46, 276, 100, 20], "현재 쪽"),
    c(TO_CURRENT, Kind::Radio, [165, 276, 100, 20], "현재까지"),
    c(SECTION, Kind::Radio, [46, 299, 100, 20], "현재 구역"),
    c(FROM_CURRENT, Kind::Radio, [165, 299, 100, 20], "현재부터"),
    off(0, Kind::Radio, [46, 322, 100, 20], "선택한 쪽만"),
    c(SOME, Kind::Radio, [46, 345, 80, 20], "일부분"),
    off(0, Kind::Check, [104, 253, 150, 20], "연결된 문서 포함"),
    field(RANGE, [70, 377, 78, 18], ""),
    c(0, Kind::Label, [158, 375, 90, 22], "예) 3-7"),
    off(0, Kind::Check, [66, 398, 200, 20], "사용자가 입력한 순서대로 인쇄"),
    off(0, Kind::Check, [66, 422, 200, 20], "쪽 번호 기준으로 인쇄"),
    c(0, Kind::Section, [278, 231, 196, 16], "인쇄 매수"),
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
    off(0, Kind::Check, [46, 624, 80, 20], "끊어 찍기"),
    c(REVERSE, Kind::Check, [46, 651, 80, 20], "역순 인쇄"),
    off(0, Kind::Check, [46, 678, 80, 20], "절약 인쇄"),
    c(0, Kind::Label, [298, 626, 80, 20], "프린터 용지"),
    off(PAPER, Kind::Combo, [298, 652, 165, 23], ""),
    c(1430, Kind::Section, [32, 57, 440, 16], "확대/축소"),
    c(1431, Kind::Label, [46, 82, 24, 20], "가로"),
    Control { enabled: false, ..field(1432, [78, 83, 44, 18], "%") },
    c(1433, Kind::Label, [46, 112, 24, 20], "세로"),
    Control { enabled: false, ..field(1434, [78, 113, 44, 18], "%") },
    off(1435, Kind::Check, [46, 139, 200, 20], "가로 세로 같은 비율 유지"),
    c(1436, Kind::Section, [32, 166, 440, 16], "인쇄용 머리말/꼬리말"),
    off(1437, Kind::Check, [46, 191, 120, 20], "머리말 내용"),
    off(1438, Kind::Button, [417, 188, 46, 24], "편집"),
    off(1439, Kind::List, [46, 219, 416, 116], ""),
    off(1441, Kind::Check, [46, 345, 120, 20], "꼬리말 내용"),
    off(1442, Kind::Button, [417, 342, 46, 24], "편집"),
    off(1443, Kind::List, [46, 373, 416, 115], ""),
    c(1444, Kind::Label, [46, 497, 400, 20], "(왼쪽, 가운데, 오른쪽 순으로 머리말/꼬리말 내용을 보여줍니다.)"),
    c(1445, Kind::Section, [32, 528, 440, 16], "선택 사항"),
    off(1446, Kind::Check, [46, 550, 110, 20], "그리기 개체"),
    off(1447, Kind::Check, [161, 550, 110, 20], "그림 개체"),
    off(1448, Kind::Check, [280, 550, 110, 20], "양식 개체"),
    off(1449, Kind::Check, [46, 574, 110, 20], "누름틀 안내문"),
    off(1450, Kind::Check, [161, 574, 110, 20], "형광펜"),
    off(1451, Kind::Check, [280, 574, 110, 20], "교정 부호"),
    off(1452, Kind::Check, [46, 598, 110, 20], "메모"),
    off(1453, Kind::Check, [161, 598, 110, 20], "메모 내용"),
    off(1454, Kind::Check, [280, 598, 120, 20], "편집 용지 표시"),
    off(1455, Kind::Check, [46, 622, 110, 20], "바코드"),
    off(1456, Kind::Check, [161, 622, 120, 20], "한자 발음 표시"),
    off(1457, Kind::Label, [46, 649, 62, 20], "바인더 구멍"),
    off(1458, Kind::Combo, [109, 647, 200, 23], ""),
    c(1459, Kind::Label, [46, 679, 62, 20], "홀짝 인쇄"),
    c(PARITY, Kind::Combo, [109, 677, 200, 23], ""),
    c(WATERMARK_NONE, Kind::Radio, [33, 58, 120, 20], "워터마크 없음"),
    off(1471, Kind::Radio, [33, 82, 120, 20], "그림 워터마크"),
    off(1500, Kind::Label, [53, 104, 52, 20], "그림 파일"),
    off(1501, Kind::Combo, [117, 104, 325, 23], ""),
    off(1502, Kind::Button, [448, 104, 24, 23], "..."),
    off(1503, Kind::Label, [53, 134, 62, 20], "채우기 유형"),
    off(1504, Kind::Combo, [117, 134, 250, 23], ""),
    off(1505, Kind::Button, [53, 163, 115, 38], "효과 없음"),
    off(1506, Kind::Button, [53, 207, 115, 38], "회색조"),
    off(1507, Kind::Button, [53, 251, 115, 38], "흑백"),
    off(1508, Kind::Button, [53, 295, 115, 38], "원래 그림에서"),
    off(1509, Kind::Label, [266, 164, 36, 20], "밝기"),
    Control { enabled: false, ..field(1510, [310, 165, 44, 18], "%") },
    off(1511, Kind::Label, [266, 194, 36, 20], "대비"),
    Control { enabled: false, ..field(1512, [310, 195, 44, 18], "%") },
    off(1513, Kind::Label, [266, 224, 38, 20], "투명도"),
    Control { enabled: false, ..field(1514, [310, 225, 44, 18], "%") },
    off(1515, Kind::Check, [266, 252, 120, 20], "워터마크 효과"),
    off(1472, Kind::Radio, [33, 341, 120, 20], "글자 워터마크"),
    c(1516, Kind::Label, [53, 364, 52, 20], "글자 입력"),
    Control { enabled: false, ..field(1473, [111, 366, 356, 18], "") },
    c(1517, Kind::Label, [53, 394, 30, 20], "글꼴"),
    off(1518, Kind::Combo, [106, 394, 147, 23], ""),
    c(1519, Kind::Label, [273, 394, 52, 20], "글자 크기"),
    Control { enabled: false, ..field(1520, [331, 395, 44, 18], "pt") },
    c(1521, Kind::Label, [53, 424, 42, 20], "글자 색"),
    off(1522, Kind::Combo, [106, 424, 91, 23], ""),
    c(1523, Kind::Label, [273, 424, 30, 20], "각도"),
    Control { enabled: false, ..field(1524, [331, 425, 44, 18], "°") },
    off(1525, Kind::Check, [106, 452, 120, 20], "워터마크 효과"),
    c(1526, Kind::Label, [53, 478, 40, 20], "투명도"),
    Control { enabled: false, ..field(1527, [111, 479, 44, 18], "%") },
    c(1528, Kind::Section, [35, 509, 210, 16], "위치"),
    off(1529, Kind::Radio, [45, 531, 90, 20], "종이 기준"),
    off(1530, Kind::Radio, [45, 555, 90, 20], "쪽 기준"),
    c(1531, Kind::Section, [266, 509, 210, 16], "배치"),
    off(1532, Kind::Radio, [276, 531, 90, 20], "글 뒤로"),
    off(1533, Kind::Radio, [276, 555, 90, 20], "글 앞으로"),
    c(0, Kind::Label, [16, 733, 80, 20], "대화 상자 설정"),
    off(PRESET, Kind::Combo, [95, 729, 345, 23], ""),
];

/// Shows 인쇄. `current` is the zero-based page the editor shows.
pub(crate) fn hangul_print(owner: HWND, page_count: u32, current: u32, section: Option<Range<u32>>) -> Result<Option<PrintChoice>, PrintDialogError> {
    if owner.is_invalid() || page_count == 0 {
        return Err(PrintDialogError::InvalidRequest);
    }
    let (printers, default) = installed_printers();
    let selected = default.and_then(|name| printers.iter().position(|printer| *printer == name))
        .or_else(|| (!printers.is_empty()).then_some(0));
    let state = State {
        page_count,
        current: current.min(page_count - 1),
        section: section.filter(|pages| pages.start < pages.end && pages.end <= page_count),
        printers,
        selected: Cell::new(selected),
        device_mode: RefCell::new(None),
        result: RefCell::new(None),
        tab: Cell::new(0),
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

/// Shows the controls of tab `tab`: 0 기본, 1 확장, 2 워터마크.
fn show_tab(window: HWND, tab: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetDlgCtrlID, GetWindow, SW_HIDE, SW_SHOW, ShowWindow};
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        let mut buffer = [0_u16; 16];
        let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
        let shared = matches!(id, PRINT | CANCEL | PREVIEW | PRESET)
            || String::from_utf16_lossy(&buffer[..length]) == "대화 상자 설정";
        if !shared {
            let page = match id {
                EXT..=EXT_LAST => 1,
                WATERMARK..=WATERMARK_LAST | 1500..=1539 => 2,
                _ => 0,
            };
            let _ = unsafe { ShowWindow(control, if page == tab { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    hd::set_active_tab(window, tab);
}

fn initialize(window: HWND, state: &State) {
    hd::set_first_page_decor(window, 2);
    hd::fill_combo(window, PARITY, &["모두 인쇄", "홀수 쪽", "짝수 쪽"], 0);
    set_text(window, 1432, "100");
    set_text(window, 1434, "100");
    hd::fill_combo(window, 1458, &["없음"], 0);
    for id in [1435_u16, 1446, 1447, 1448, 1449, 1450, 1451, 1452] {
        let _ = unsafe { CheckDlgButton(window, i32::from(id), BST_CHECKED) };
    }
    let _ = unsafe { CheckRadioButton(window, i32::from(WATERMARK_NONE), i32::from(WATERMARK_NONE + 2), i32::from(WATERMARK_NONE)) };
    show_tab(window, 0);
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
    enable(window, SECTION, state.section.is_some());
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
    } else if let (true, Some(section)) = (checked(window, SECTION), &state.section) {
        Ok(section.clone())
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
    let parity = match hd::combo_selection(window, PARITY) {
        Some(1) => PageParity::Odd,
        Some(2) => PageParity::Even,
        _ => PageParity::All,
    };
    let order = PageOrder { parity, reverse: checked(window, REVERSE) };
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
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                show_tab(window, tab);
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
        assert!(matches!(hangul_print(HWND::default(), 3, 0, None), Err(PrintDialogError::InvalidRequest)));
    }
}
