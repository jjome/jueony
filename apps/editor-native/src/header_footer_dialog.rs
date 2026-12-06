//! Hangul 2024's 머리말/꼬리말 dialog. The editor creates an empty header or footer for every page
//! of the section, so 양쪽 and (모양 없음) are the live choices.

use std::cell::Cell;

use jueony_editor_native::HeaderFooterKind;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM,
    WM_INITDIALOG,
};
use windows::core::w;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const CREATE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const HEADER: u16 = 1700;
const FOOTER: u16 = 1701;
const BOTH: u16 = 1702;
const TEMPLATES: u16 = 1705;
const PREVIEW: u16 = 1706;
const NUMBER_SHAPE: u16 = 1707;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 694,
    height: 460,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 577, 436]), Decor::Panel([385, 174, 180, 229])],
};

static CONTROLS: [Control; 17] = [
    c(CREATE, Kind::DefaultButton, [604, 10, 79, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [604, 45, 79, 28], "취소"),
    c(0, Kind::Section, [32, 24, 545, 16], "종류"),
    c(HEADER, Kind::Radio, [44, 45, 70, 20], "머리말"),
    c(FOOTER, Kind::Radio, [124, 45, 70, 20], "꼬리말"),
    c(0, Kind::Section, [32, 73, 545, 16], "위치"),
    c(BOTH, Kind::Radio, [44, 94, 60, 20], "양쪽"),
    off(1703, Kind::Radio, [112, 94, 80, 20], "홀수 쪽"),
    off(1704, Kind::Radio, [196, 94, 80, 20], "짝수 쪽"),
    c(0, Kind::Section, [32, 120, 545, 16], "머리말/꼬리말 마당"),
    c(0, Kind::Label, [44, 145, 40, 20], "목록"),
    c(0, Kind::Label, [385, 145, 60, 20], "미리 보기"),
    c(TEMPLATES, Kind::List, [43, 178, 330, 225], ""),
    c(PREVIEW, Kind::OwnerStatic, [393, 182, 164, 213], ""),
    off(0, Kind::Label, [30, 415, 72, 20], "쪽 번호 모양"),
    off(NUMBER_SHAPE, Kind::Combo, [104, 413, 90, 23], ""),
    c(0, Kind::Label, [206, 415, 374, 20], "빈 머리말이나 꼬리말을 만든 뒤 내용을 입력합니다."),
];

struct State {
    kind: Cell<HeaderFooterKind>,
    accepted: Cell<bool>,
}

/// Shows 머리말/꼬리말 starting on `kind`; returns the kind to create on 만들기.
pub(crate) fn choose_header_footer(owner: HWND, kind: HeaderFooterKind) -> Option<HeaderFooterKind> {
    let state = State { kind: Cell::new(kind), accepted: Cell::new(false) };
    let template = hd::template("머리말/꼬리말", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.accepted.get().then(|| state.kind.get())
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// A white page with a grey band where the header or footer goes.
fn draw_preview(window: HWND, item: &DRAWITEMSTRUCT, kind: HeaderFooterKind) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreateSolidBrush(COLORREF(0x00A0_A0A0));
        FrameRect(hdc, &rect, edge);
        let band = CreateSolidBrush(COLORREF(0x00E5_E5E5));
        let (top, bottom) = match kind {
            HeaderFooterKind::Header => (rect.top + s(10), rect.top + s(22)),
            HeaderFooterKind::Footer => (rect.bottom - s(22), rect.bottom - s(10)),
        };
        FillRect(hdc, &RECT { left: rect.left + s(14), top, right: rect.right - s(14), bottom }, band);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let _ = DeleteObject(HGDIOBJ(band.0));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            let id = if state.kind.get() == HeaderFooterKind::Header { HEADER } else { FOOTER };
            let _ = unsafe { CheckRadioButton(window, i32::from(HEADER), i32::from(FOOTER), i32::from(id)) };
        }
        let _ = unsafe { CheckRadioButton(window, i32::from(BOTH), 1704, i32::from(BOTH)) };
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(TEMPLATES)) } {
            unsafe {
                SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(w!("(모양 없음)").as_ptr() as isize)));
                SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None);
            }
        }
        hd::fill_combo(window, NUMBER_SHAPE, &["1,2,3"], 0);
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            draw_preview(window, item, state.kind.get());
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
        // 만들기, or a double click on the template (LBN_DBLCLK).
        (CREATE, 0) | (TEMPLATES, 2) => {
            state.accepted.set(true);
            let _ = unsafe { EndDialog(window, CREATE as isize) };
        }
        (HEADER | FOOTER, 0) => {
            let header = (unsafe { IsDlgButtonChecked(window, i32::from(HEADER)) }) == BST_CHECKED.0;
            state.kind.set(if header { HeaderFooterKind::Header } else { HeaderFooterKind::Footer });
            if let Ok(preview) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
                let _ = unsafe { InvalidateRect(Some(preview), None, true) };
            }
        }
        _ => return 0,
    }
    1
}
