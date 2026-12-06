//! Hangul 2024's 쪽 번호 매기기 dialog. The editor places centred decimal numbers at the top or
//! bottom of the page, so those two positions are live and the rest are shown disabled.

use std::cell::Cell;

use jueony_editor_native::PageNumberLocation;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject,
    DrawTextW, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, LOGFONTW, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SetDlgItemTextW,
    SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};
use windows::core::w;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const TOP_LEFT: u16 = 1600;
const TOP: u16 = 1601;
const BOTTOM: u16 = 1606;
const NONE: u16 = 1610;
const PAGE: u16 = 1611;
const SHAPE: u16 = 1612;
const DASHES: u16 = 1613;
const START: u16 = 1614;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 548,
    height: 469,
    controls: &CONTROLS,
    decor: &[
        Decor::Frame([16, 11, 431, 448]),
        Decor::Frame([179, 70, 121, 148]),
        Decor::Frame([299, 70, 120, 148]),
        Decor::Rule([32, 362, 400]),
    ],
};

// The position radios form one group, in Hangul's order: top row, bottom row, then 없음.
static CONTROLS: [Control; 24] = [
    c(INSERT, Kind::DefaultButton, [457, 10, 82, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [457, 45, 82, 28], "취소"),
    c(0, Kind::Section, [32, 24, 400, 16], "번호 위치"),
    off(TOP_LEFT, Kind::Radio, [42, 45, 16, 20], ""),
    c(TOP, Kind::Radio, [93, 45, 16, 20], ""),
    off(1602, Kind::Radio, [144, 45, 16, 20], ""),
    off(1603, Kind::Radio, [180, 45, 80, 20], "안쪽 위"),
    off(1604, Kind::Radio, [302, 45, 90, 20], "바깥쪽 위"),
    off(1605, Kind::Radio, [42, 224, 16, 20], ""),
    c(BOTTOM, Kind::Radio, [93, 224, 16, 20], ""),
    off(1607, Kind::Radio, [144, 224, 16, 20], ""),
    off(1608, Kind::Radio, [180, 224, 80, 20], "안쪽 아래"),
    off(1609, Kind::Radio, [302, 224, 90, 20], "바깥쪽 아래"),
    off(NONE, Kind::Radio, [42, 247, 110, 20], "쪽 번호 없음"),
    c(PAGE, Kind::OwnerStatic, [42, 70, 118, 148], ""),
    c(0, Kind::Section, [32, 279, 400, 16], "번호 모양"),
    c(0, Kind::Label, [44, 300, 52, 20], "번호 모양"),
    off(SHAPE, Kind::Combo, [98, 299, 87, 23], ""),
    off(DASHES, Kind::Check, [194, 300, 80, 20], "줄표 넣기"),
    c(0, Kind::Label, [44, 331, 52, 20], "시작 번호"),
    Control { enabled: false, ..field(START, [102, 334, 60, 18], "") },
    off(START + SPIN, Kind::Spin, [166, 330, 15, 25], ""),
    c(0, Kind::Status, [30, 372, 404, 36], "쪽 번호는 구역의 쪽마다 가운데에 아라비아 숫자로 넣습니다. 위나 아래 가운데를 고르세요."),
    c(0, Kind::Status, [30, 412, 404, 36], "다른 위치, 번호 모양과 시작 번호는 이 편집기에서 아직 바꿀 수 없습니다."),
];

/// Shows 쪽 번호 매기기 and returns the chosen position on 넣기.
pub(crate) fn choose_page_number_location(owner: HWND, current: Option<PageNumberLocation>) -> Option<PageNumberLocation> {
    let state = Cell::new(current.unwrap_or(PageNumberLocation::BottomCenter));
    let accepted = Cell::new(false);
    let pair = (&state, &accepted);
    let template = hd::template("쪽 번호 매기기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&pair as *const (&Cell<PageNumberLocation>, &Cell<bool>)) as isize),
        )
    };
    accepted.get().then(|| state.get())
}

type State<'a> = (&'a Cell<PageNumberLocation>, &'a Cell<bool>);

fn state(window: HWND) -> Option<&'static State<'static>> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// The page drawing with "- 1 -" where the number will go.
fn draw_page(window: HWND, item: &DRAWITEMSTRUCT, location: PageNumberLocation) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let ink = CreateSolidBrush(COLORREF(0x0000_0000));
        FrameRect(hdc, &rect, ink);
        let _ = DeleteObject(HGDIOBJ(ink.0));
        let mut font = LOGFONTW { lfHeight: -(12 * dpi / 96), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let handle = CreateFontIndirectW(&font);
        let old = SelectObject(hdc, HGDIOBJ(handle.0));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x0022_2222));
        let band = 20 * dpi / 96;
        let mut area = match location {
            PageNumberLocation::TopCenter => RECT { bottom: rect.top + band, ..rect },
            PageNumberLocation::BottomCenter => RECT { top: rect.bottom - band, ..rect },
        };
        let mut text: Vec<u16> = "-1-".encode_utf16().collect();
        DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some((location, _)) = state(window) {
            let id = if location.get() == PageNumberLocation::TopCenter { TOP } else { BOTTOM };
            let _ = unsafe { CheckRadioButton(window, i32::from(TOP_LEFT), i32::from(NONE), i32::from(id)) };
        }
        hd::fill_combo(window, SHAPE, &["1,2,3"], 0);
        let _ = unsafe { CheckDlgButton(window, i32::from(DASHES), BST_CHECKED) };
        let _ = unsafe { SetDlgItemTextW(window, i32::from(START), w!("1")) };
        return 1;
    }
    let Some(&(location, accepted)) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PAGE {
            draw_page(window, item, location.get());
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
    if message != WM_COMMAND || word.0 >> 16 != 0 {
        return 0;
    }
    match word.0 as u16 {
        CANCEL => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        INSERT => {
            accepted.set(true);
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        TOP | BOTTOM => {
            location.set(if checked(window, TOP) { PageNumberLocation::TopCenter } else { PageNumberLocation::BottomCenter });
            if let Ok(page) = unsafe { GetDlgItem(Some(window), i32::from(PAGE)) } {
                let _ = unsafe { InvalidateRect(Some(page), None, true) };
            }
        }
        _ => return 0,
    }
    1
}
