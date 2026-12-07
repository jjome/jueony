//! Hangul 2024's 머리말/꼬리말 dialog: the kind, the pages it applies to and a 머리말/꼬리말 마당
//! layout that starts the new header or footer with a page number or the file name.

use std::cell::Cell;

use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect,
    FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG,
};
use windows::core::w;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const CREATE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const HEADER: u16 = 1700;
const FOOTER: u16 = 1701;
const BOTH: u16 = 1702;
const ODD: u16 = 1703;
const EVEN: u16 = 1704;
const TEMPLATES: u16 = 1705;
const PREVIEW: u16 = 1706;
const NUMBER_SHAPE: u16 = 1707;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// The 마당 rows in Hangul's order: what stands at the left, centre and right of the line.
const TEMPLATE_ROWS: [(HeaderFooterTemplate, [&str; 3]); 6] = [
    (HeaderFooterTemplate::Empty, ["", "(모양 없음)", ""]),
    (HeaderFooterTemplate::PageNumberLeft, ["왼쪽 쪽 번호", "", ""]),
    (HeaderFooterTemplate::PageNumberCenter, ["", "가운데 쪽 번호", ""]),
    (HeaderFooterTemplate::PageNumberRight, ["", "", "오른쪽 쪽 번호"]),
    (HeaderFooterTemplate::PageNumberAndFileName, ["쪽 번호", "", "파일 이름"]),
    (HeaderFooterTemplate::FileNameAndPageNumber, ["파일 이름", "", "쪽 번호"]),
];

static LAYOUT: Layout = Layout {
    width: 694,
    height: 460,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 577, 436]), Decor::Panel([385, 174, 180, 229])],
};

static CONTROLS: [Control; 16] = [
    c(CREATE, Kind::DefaultButton, [604, 10, 79, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [604, 45, 79, 28], "취소"),
    c(0, Kind::Section, [32, 24, 545, 16], "종류"),
    c(HEADER, Kind::Radio, [44, 45, 70, 20], "머리말"),
    c(FOOTER, Kind::Radio, [124, 45, 70, 20], "꼬리말"),
    c(0, Kind::Section, [32, 73, 545, 16], "위치"),
    c(BOTH, Kind::Radio, [44, 94, 60, 20], "양쪽"),
    c(ODD, Kind::Radio, [112, 94, 80, 20], "홀수 쪽"),
    c(EVEN, Kind::Radio, [196, 94, 80, 20], "짝수 쪽"),
    c(0, Kind::Section, [32, 120, 545, 16], "머리말/꼬리말 마당"),
    c(0, Kind::Label, [44, 145, 40, 20], "목록"),
    c(0, Kind::Label, [385, 145, 60, 20], "미리 보기"),
    c(TEMPLATES, Kind::List, [43, 178, 330, 225], ""),
    c(PREVIEW, Kind::OwnerStatic, [393, 182, 164, 213], ""),
    off(0, Kind::Label, [30, 415, 72, 20], "쪽 번호 모양"),
    off(NUMBER_SHAPE, Kind::Combo, [104, 413, 90, 23], ""),
];

struct State {
    kind: Cell<HeaderFooterKind>,
    pages: Cell<HeaderFooterPages>,
    template: Cell<usize>,
    accepted: Cell<bool>,
}

/// What 만들기 asks for.
pub(crate) type Choice = (HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate);

/// Shows 머리말/꼬리말 starting on `kind`; returns what to create on 만들기.
pub(crate) fn choose_header_footer(owner: HWND, kind: HeaderFooterKind) -> Option<Choice> {
    let state = State {
        kind: Cell::new(kind),
        pages: Cell::new(HeaderFooterPages::All),
        template: Cell::new(0),
        accepted: Cell::new(false),
    };
    let template = hd::template("머리말/꼬리말", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.accepted.get().then(|| (state.kind.get(), state.pages.get(), TEMPLATE_ROWS[state.template.get()].0))
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// One 마당 row: its words at the left, centre and right of a tall line, as Hangul lists them.
fn draw_template(window: HWND, item: &DRAWITEMSTRUCT) {
    let Some((_, words)) = TEMPLATE_ROWS.get(item.itemID as usize) else { return };
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let pad = 12 * dpi / 96;
    // ODS_SELECTED
    let selected = item.itemState.0 & 0x0001 != 0;
    unsafe {
        let back = CreateSolidBrush(COLORREF(if selected { 0x00E5_E5E5 } else { 0x00FF_FFFF }));
        FillRect(item.hDC, &item.rcItem, back);
        let _ = DeleteObject(HGDIOBJ(back.0));
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, COLORREF(0x0022_2222));
        for (word, side) in words.iter().zip([DT_LEFT, DT_CENTER, DT_RIGHT]) {
            if word.is_empty() {
                continue;
            }
            let mut text: Vec<u16> = word.encode_utf16().collect();
            let mut area = RECT { left: item.rcItem.left + pad, right: item.rcItem.right - pad, ..item.rcItem };
            DrawTextW(item.hDC, &mut text, &mut area, side | DT_SINGLELINE | DT_VCENTER);
        }
    }
}

/// A white page with a grey band where the header or footer goes, marked where the layout puts
/// its page number and file name.
fn draw_preview(window: HWND, item: &DRAWITEMSTRUCT, kind: HeaderFooterKind, template: usize) {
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
        let (left, right) = (rect.left + s(14), rect.right - s(14));
        FillRect(hdc, &RECT { left, top, right, bottom }, band);
        let mark = CreateSolidBrush(COLORREF(0x0080_8080));
        for (slot, word) in TEMPLATE_ROWS[template].1.iter().enumerate() {
            if template == 0 || word.is_empty() {
                continue;
            }
            // A page number is a short mark, a file name a longer one.
            let width = if word.contains("파일") { s(36) } else { s(10) };
            let start = match slot {
                0 => left + s(2),
                1 => (left + right - width) / 2,
                _ => right - s(2) - width,
            };
            FillRect(hdc, &RECT { left: start, top: top + s(4), right: start + width, bottom: bottom - s(4) }, mark);
        }
        let _ = DeleteObject(HGDIOBJ(mark.0));
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let _ = DeleteObject(HGDIOBJ(band.0));
    }
}

fn repaint_preview(window: HWND) {
    if let Ok(preview) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let _ = unsafe { InvalidateRect(Some(preview), None, true) };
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
        let _ = unsafe { CheckRadioButton(window, i32::from(BOTH), i32::from(EVEN), i32::from(BOTH)) };
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(TEMPLATES)) } {
            unsafe {
                // LB_SETITEMHEIGHT: Hangul's 마당 rows are 44 pixels tall.
                let dpi = GetDpiForWindow(window).max(96) as isize;
                SendMessageW(list, 0x01A0, Some(WPARAM(0)), Some(LPARAM(44 * dpi / 96)));
                for _ in TEMPLATE_ROWS {
                    SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(w!("").as_ptr() as isize)));
                }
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
            draw_preview(window, item, state.kind.get(), state.template.get());
            return 1;
        }
        if item.CtlID as u16 == TEMPLATES {
            draw_template(window, item);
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
    let checked = |id: u16| (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0;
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
            state.kind.set(if checked(HEADER) { HeaderFooterKind::Header } else { HeaderFooterKind::Footer });
            repaint_preview(window);
        }
        (BOTH | ODD | EVEN, 0) => {
            state.pages.set(if checked(ODD) {
                HeaderFooterPages::Odd
            } else if checked(EVEN) {
                HeaderFooterPages::Even
            } else {
                HeaderFooterPages::All
            });
        }
        // LBN_SELCHANGE
        (TEMPLATES, 1) => {
            if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(TEMPLATES)) } {
                let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                if (0..TEMPLATE_ROWS.len() as isize).contains(&row) {
                    state.template.set(row as usize);
                }
            }
            repaint_preview(window);
        }
        _ => return 0,
    }
    1
}
