//! Hangul 2024's 쪽 번호 매기기 dialog. The editor places decimal numbers at the left, centre or right
//! of the top or bottom of the page; 안쪽, 바깥쪽 and 없음 are shown disabled.

use std::cell::Cell;

use jueony_editor_native::PageNumberLocation;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject,
    DrawTextW, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, LOGFONTW, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    BST_CHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked, TOOLTIPS_CLASS, TTF_ABSOLUTE,
    TTF_IDISHWND, TTF_SUBCLASS, TTF_TRACK, TTM_ADDTOOLW, TTM_TRACKACTIVATE, TTM_TRACKPOSITION, TTM_UPDATETIPTEXTW,
    TTTOOLINFOW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowRect, IDCANCEL,
    IDOK, KillTimer, PostMessageW, SendMessageW, SetDlgItemTextW, SetTimer, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
    WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_TIMER, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const TOP_LEFT: u16 = 1600;
const TOP: u16 = 1601;
const TOP_RIGHT: u16 = 1602;
const BOTTOM_LEFT: u16 = 1605;
const BOTTOM: u16 = 1606;
const BOTTOM_RIGHT: u16 = 1607;

/// The live position radios with the place each one chooses.
const POSITIONS: [(u16, PageNumberLocation); 10] = [
    (1603, PageNumberLocation::InsideTop), (1604, PageNumberLocation::OutsideTop),
    (1608, PageNumberLocation::InsideBottom), (1609, PageNumberLocation::OutsideBottom),
    (TOP_LEFT, PageNumberLocation::TopLeft), (TOP, PageNumberLocation::TopCenter), (TOP_RIGHT, PageNumberLocation::TopRight),
    (BOTTOM_LEFT, PageNumberLocation::BottomLeft), (BOTTOM, PageNumberLocation::BottomCenter),
    (BOTTOM_RIGHT, PageNumberLocation::BottomRight),
];
/// The position radios drawn without a caption, with the names Hangul shows for them in a
/// tooltip under the focused one (a second after the dialog opens) or under the mouse.
const BARE_NAMES: [(u16, &str); 6] = [
    (TOP_LEFT, "왼쪽 위"), (TOP, "가운데 위"), (TOP_RIGHT, "오른쪽 위"),
    (BOTTOM_LEFT, "왼쪽 아래"), (BOTTOM, "가운데 아래"), (BOTTOM_RIGHT, "오른쪽 아래"),
];
const TIP_TIMER: usize = 1;
const TIP_DELAY_MS: u32 = 1000;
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
    c(TOP_LEFT, Kind::Radio, [42, 45, 16, 20], ""),
    c(TOP, Kind::Radio, [93, 45, 16, 20], ""),
    c(TOP_RIGHT, Kind::Radio, [144, 45, 16, 20], ""),
    c(1603, Kind::Radio, [180, 45, 80, 20], "안쪽 위"),
    c(1604, Kind::Radio, [302, 45, 90, 20], "바깥쪽 위"),
    c(BOTTOM_LEFT, Kind::Radio, [42, 224, 16, 20], ""),
    c(BOTTOM, Kind::Radio, [93, 224, 16, 20], ""),
    c(BOTTOM_RIGHT, Kind::Radio, [144, 224, 16, 20], ""),
    c(1608, Kind::Radio, [180, 224, 80, 20], "안쪽 아래"),
    c(1609, Kind::Radio, [302, 224, 90, 20], "바깥쪽 아래"),
    c(NONE, Kind::Radio, [42, 247, 110, 20], "쪽 번호 없음"),
    c(PAGE, Kind::OwnerStatic, [42, 70, 118, 148], ""),
    c(0, Kind::Section, [32, 279, 400, 16], "번호 모양"),
    c(0, Kind::Label, [44, 300, 52, 20], "번호 모양"),
    c(SHAPE, Kind::Combo, [98, 299, 87, 23], ""),
    c(DASHES, Kind::Check, [194, 300, 80, 20], "줄표 넣기"),
    c(0, Kind::Label, [44, 331, 52, 20], "시작 번호"),
    field(START, [102, 334, 60, 18], ""),
    c(START + SPIN, Kind::Spin, [166, 330, 15, 25], ""),
    c(0, Kind::Status, [30, 372, 404, 36], "쪽 번호를 구역의 쪽마다 넣습니다. 위나 아래의 왼쪽, 가운데, 오른쪽, 안쪽, 바깥쪽을 고르세요."),
    c(0, Kind::Status, [30, 412, 404, 36], "시작 번호를 1이 아닌 값으로 두면 커서 자리부터 그 번호로 새로 시작합니다."),
];

thread_local! {
    /// 번호 모양 and 줄표 넣기 the dialog starts with, and as 넣기 left them.
    static STYLE_OFFER: Cell<(u8, bool)> = const { Cell::new((0, true)) };
    static STYLE_CHOICE: Cell<Option<(u8, bool)>> = const { Cell::new(None) };
    static EXTRA_CHOICE: Cell<(bool, u16)> = const { Cell::new((false, 1)) };
    /// The open dialog's tooltip for the focused position radio.
    static FOCUS_TIP: Cell<Option<HWND>> = const { Cell::new(None) };
}

/// The tooltip name of a position radio drawn without a caption.
pub(crate) fn bare_radio_name(id: u16) -> Option<&'static str> {
    BARE_NAMES.iter().find(|(radio, _)| *radio == id).map(|(_, name)| *name)
}

// The tool record without `lpReserved`, which every common controls version accepts.
const TIP_INFO_SIZE: u32 = (size_of::<TTTOOLINFOW>() - size_of::<*mut core::ffi::c_void>()) as u32;

/// Creates the dialog's two tooltips: one that follows the keyboard focus, and one that names a
/// bare radio under the mouse.
fn create_tips(window: HWND) {
    let make = || unsafe {
        // TTS_ALWAYSTIP | TTS_NOPREFIX
        CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASS, None, WS_POPUP | WINDOW_STYLE(0x01 | 0x02), 0, 0, 0, 0, Some(window), None, None, None).ok()
    };
    let focus = make();
    if let Some(tip) = focus {
        let mut tool = TTTOOLINFOW { cbSize: TIP_INFO_SIZE, uFlags: TTF_TRACK | TTF_ABSOLUTE, hwnd: window, uId: 1, ..Default::default() };
        unsafe { SendMessageW(tip, TTM_ADDTOOLW, None, Some(LPARAM(&mut tool as *mut _ as isize))) };
    }
    FOCUS_TIP.set(focus);
    let Some(hover) = make() else { return };
    for (id, name) in BARE_NAMES {
        let Ok(radio) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { continue };
        let mut text: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut tool = TTTOOLINFOW {
            cbSize: TIP_INFO_SIZE, uFlags: TTF_IDISHWND | TTF_SUBCLASS, hwnd: window, uId: radio.0 as usize,
            lpszText: PWSTR(text.as_mut_ptr()), ..Default::default()
        };
        // The tooltip keeps its own copy of the text.
        unsafe { SendMessageW(hover, TTM_ADDTOOLW, None, Some(LPARAM(&mut tool as *mut _ as isize))) };
    }
}

/// Shows the focused bare radio's name just under it, as Hangul does; hides it otherwise.
fn show_focus_tip(window: HWND, show: bool) {
    let Some(tip) = FOCUS_TIP.get() else { return };
    let mut tool = TTTOOLINFOW { cbSize: TIP_INFO_SIZE, hwnd: window, uId: 1, ..Default::default() };
    let focus = unsafe { GetFocus() };
    let named = BARE_NAMES.iter().find(|(id, _)| unsafe { GetDlgItem(Some(window), i32::from(*id)) }.ok() == Some(focus));
    let Some((_, name)) = named.filter(|_| show) else {
        unsafe { SendMessageW(tip, TTM_TRACKACTIVATE, Some(WPARAM(0)), Some(LPARAM(&mut tool as *mut _ as isize))) };
        return;
    };
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(focus, &mut rect) };
    let mut text: Vec<u16> = name.encode_utf16().chain([0]).collect();
    tool.lpszText = PWSTR(text.as_mut_ptr());
    let position = ((rect.bottom as isize & 0xFFFF) << 16) | (rect.left as isize & 0xFFFF);
    unsafe {
        SendMessageW(tip, TTM_UPDATETIPTEXTW, None, Some(LPARAM(&mut tool as *mut _ as isize)));
        SendMessageW(tip, TTM_TRACKPOSITION, None, Some(LPARAM(position)));
        SendMessageW(tip, TTM_TRACKACTIVATE, Some(WPARAM(1)), Some(LPARAM(&mut tool as *mut _ as isize)));
    }
}

/// The number shapes 번호 모양 lists, as Hangul 2024 lists them (12-22, its 쪽 번호 매기기 read
/// through UI Automation), and the code each is stored with (OWPML NumberType1).
const SHAPES: [&str; 9] = ["1,2,3", "①,②,③", "I,II,III", "i,ii,iii", "A,B,C", "가,나,다", "一,二,三", "갑,을,병", "甲,乙,丙"];
const CODES: [u8; 9] = [0, 1, 2, 3, 4, 8, 13, 15, 16];

/// The first page's number in each of `SHAPES`, for the preview.
const FIRST: [&str; 9] = ["1", "①", "I", "i", "A", "가", "一", "갑", "甲"];

/// Lets the next dialog start with the document's 번호 모양 and 줄표 넣기.
pub(crate) fn offer_style(current: Option<(u8, bool)>) {
    STYLE_OFFER.set(current.unwrap_or((0, true)));
    STYLE_CHOICE.set(None);
}

/// 번호 모양 and 줄표 넣기 as the last dialog's 넣기 left them.
pub(crate) fn take_style() -> Option<(u8, bool)> {
    STYLE_CHOICE.take()
}

/// Whether the last dialog's 넣기 chose 쪽 번호 없음, and its 시작 번호.
pub(crate) fn take_extra() -> (bool, u16) {
    EXTRA_CHOICE.replace((false, 1))
}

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
        let inset = 8 * dpi / 96;
        let row = if location.is_top() { RECT { bottom: rect.top + band, ..rect } } else { RECT { top: rect.bottom - band, ..rect } };
        let mut area = RECT { left: row.left + inset, right: row.right - inset, ..row };
        let align = match location {
            PageNumberLocation::TopLeft | PageNumberLocation::BottomLeft | PageNumberLocation::InsideTop | PageNumberLocation::InsideBottom => DT_LEFT,
            PageNumberLocation::TopRight | PageNumberLocation::BottomRight | PageNumberLocation::OutsideTop | PageNumberLocation::OutsideBottom => DT_RIGHT,
            _ => DT_CENTER,
        };
        // The preview shows the chosen 번호 모양 and 줄표, and nothing for 쪽 번호 없음.
        let first = FIRST[hd::combo_selection(window, SHAPE).unwrap_or(0).min(FIRST.len() - 1)];
        let shown = if checked(window, DASHES) { format!("- {first} -") } else { first.to_owned() };
        let mut text: Vec<u16> = shown.encode_utf16().collect();
        if !checked(window, NONE) {
            DrawTextW(hdc, &mut text, &mut area, align | DT_SINGLELINE | DT_VCENTER);
        }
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
            let id = POSITIONS.iter().find(|(_, place)| *place == location.get()).map_or(BOTTOM, |(id, _)| *id);
            let _ = unsafe { CheckRadioButton(window, i32::from(TOP_LEFT), i32::from(NONE), i32::from(id)) };
            // Hangul opens with the chosen position focused (after `place` queued its own move).
            if let Ok(radio) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                const WM_NEXTDLGCTL: u32 = 0x0028;
                let _ = unsafe { PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(radio.0 as usize), LPARAM(1)) };
            }
        }
        create_tips(window);
        let _ = unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };
        let (shape, dashes) = STYLE_OFFER.get();
        hd::fill_combo(window, SHAPE, &SHAPES, CODES.iter().position(|code| *code == shape).unwrap_or(0));
        if dashes {
            let _ = unsafe { CheckDlgButton(window, i32::from(DASHES), BST_CHECKED) };
        }
        let _ = unsafe { SetDlgItemTextW(window, i32::from(START), w!("1")) };
        return 1;
    }
    let Some(&(location, accepted)) = state(window) else { return 0 };
    if message == WM_TIMER && word.0 == TIP_TIMER {
        let _ = unsafe { KillTimer(Some(window), TIP_TIMER) };
        show_focus_tip(window, true);
        return 1;
    }
    if message == WM_COMMAND {
        show_focus_tip(window, false);
        // Arrow keys move the choice and the focus together; the new radio is named a moment later.
        if POSITIONS.iter().any(|(radio, _)| *radio == word.0 as u16) {
            let _ = unsafe { SetTimer(Some(window), TIP_TIMER, TIP_DELAY_MS, None) };
        }
    }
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
    if message == WM_COMMAND && matches!(word.0 as u16, SHAPE | DASHES | NONE) {
        if let Ok(page) = unsafe { GetDlgItem(Some(window), i32::from(PAGE)) } {
            let _ = unsafe { InvalidateRect(Some(page), None, true) };
        }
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
            let start = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItemInt(window, i32::from(START), None, false) };
            EXTRA_CHOICE.set((checked(window, NONE), u16::try_from(start).unwrap_or(1).max(1)));
            STYLE_CHOICE.set(Some((CODES[hd::combo_selection(window, SHAPE).unwrap_or(0).min(CODES.len() - 1)], checked(window, DASHES))));
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        id if POSITIONS.iter().any(|(radio, _)| *radio == id) => {
            if let Some((_, place)) = POSITIONS.iter().find(|(radio, _)| checked(window, *radio)) {
                location.set(*place);
            }
            if let Ok(page) = unsafe { GetDlgItem(Some(window), i32::from(PAGE)) } {
                let _ = unsafe { InvalidateRect(Some(page), None, true) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{BARE_NAMES, CONTROLS, bare_radio_name};
    use crate::hangul_dialog::Kind;

    #[test]
    fn every_position_radio_without_a_caption_has_hangul_s_tooltip_name() {
        let bare: Vec<u16> = CONTROLS.iter().filter(|control| matches!(control.kind, Kind::Radio) && control.text.is_empty())
            .map(|control| control.id).collect();
        assert_eq!(bare.len(), BARE_NAMES.len());
        for id in bare {
            assert!(bare_radio_name(id).is_some(), "radio {id} has no name");
        }
        assert_eq!(bare_radio_name(super::BOTTOM), Some("가운데 아래"));
        assert_eq!(bare_radio_name(super::NONE), None, "쪽 번호 없음 has its own caption");
    }
}
