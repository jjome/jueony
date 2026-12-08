//! Hangul 2024's 개요 번호 모양 dialog: the grid of numbering schemes, 시작 번호 방식 and
//! 적용 범위. Jueony keeps the document's own scheme, so only that cell can be chosen; the
//! others are shown as Hangul lists them, greyed.

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW,
    FillRect, FrameRect, HGDIOBJ, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckRadioButton, DRAWITEMSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, IDCANCEL, IDOK, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const CELL: u16 = 2940;
const CONTINUE: u16 = 2960;
const SCOPE: u16 = 2962;

/// The level marks of each scheme, first level first.
const SCHEMES: [[&str; 5]; 12] = [
    ["1.", "가.", "1)", "가)", "(1)"],
    ["1.", "가.", "1)", "가)", "(1)"],
    ["I", "A", "1", "a", "(1)"],
    ["1.", "가.", "▶", "(1)", "(가)"],
    ["I.", "A.", "1.", "a)", "(1)"],
    ["1.", "1.1.", "1.1.1.", "1.1.1.1.", "..."],
    ["1.", "1.1", "1.1.1", "1.1.1.1", "..."],
    ["1.", "가.", "1.", "가)", "(1)"],
    ["제1장", "제1절", "제1항", "-", "..."],
    ["●", "■", "▶", "...", ""],
    ["1.", "없음", "없음", "없음", "..."],
    ["없음", "없음", "없음", "없음", "..."],
];

const fn cell(index: u16) -> Control {
    let rect = [43 + (index % 4) as i32 * 96, 51 + (index / 4) as i32 * 96, 96, 96];
    if index == 0 { c(CELL, Kind::OwnerButton, rect, "") } else { off(CELL + index, Kind::OwnerButton, rect, "") }
}

// Positions follow Hangul 2024's 개요 번호 모양 (576 x 564 with its title bar).
static LAYOUT: Layout = Layout { width: 574, height: 533, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 455, 512])] };

static CONTROLS: [Control; 22] = [
    c(SET, Kind::DefaultButton, [483, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [483, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 426, 16], "개요 번호 모양"),
    cell(0), cell(1), cell(2), cell(3), cell(4), cell(5), cell(6), cell(7), cell(8), cell(9), cell(10), cell(11),
    off(2955, Kind::Button, [42, 350, 82, 24], "사용자 정의"),
    off(2956, Kind::Button, [130, 350, 24, 24], "×"),
    c(0, Kind::Section, [32, 383, 426, 16], "시작 번호 방식"),
    off(CONTINUE, Kind::Radio, [42, 405, 220, 20], "앞 구역의 개요 번호에 이어서"),
    off(CONTINUE + 1, Kind::Radio, [42, 429, 160, 20], "새 번호로 시작"),
    c(0, Kind::Label, [42, 485, 52, 20], "적용 범위"),
    off(SCOPE, Kind::Combo, [96, 483, 150, 23], ""),
];

/// Shows 개요 번호 모양. Nothing can change yet, so there is nothing to return.
pub(crate) fn show(owner: HWND) {
    let template = hd::template("개요 번호 모양", &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(0),
        )
    };
}

fn draw_cell(item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as u16;
    if !(CELL..CELL + 12).contains(&id) {
        return false;
    }
    let index = usize::from(id - CELL);
    let (area, hdc) = (item.rcItem, item.hDC);
    let chosen = index == 0;
    unsafe {
        let face = CreateSolidBrush(COLORREF(if chosen { 0x00F3_E5D9 } else { 0x00FF_FFFF }));
        FillRect(hdc, &area, face);
        let _ = DeleteObject(HGDIOBJ(face.0));
        let edge = CreateSolidBrush(COLORREF(if chosen { 0x00D7_9A4A } else { 0x00E0_E0E0 }));
        FrameRect(hdc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let row = (area.bottom - area.top - 12) / 5;
        let mut font = LOGFONTW { lfHeight: -(row * 3 / 4), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let handle = CreateFontIndirectW(&font);
        let old = SelectObject(hdc, HGDIOBJ(handle.0));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(if chosen { 0x0022_2222 } else { 0x00A0_A0A0 }));
        for (level, mark) in SCHEMES[index].iter().enumerate() {
            let mut wide: Vec<u16> = mark.encode_utf16().collect();
            if wide.is_empty() {
                continue;
            }
            // Each level steps in a little, as an outline does.
            let top = area.top + 6 + level as i32 * row;
            let mut line = RECT { left: area.left + 8 + level as i32 * 6, top, right: area.right - 4, bottom: top + row };
            DrawTextW(hdc, &mut wide, &mut line, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
    true
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(CONTINUE), i32::from(CONTINUE + 1), i32::from(CONTINUE)) };
        hd::fill_combo(window, SCOPE, &["문서 전체"], 0);
        return 1;
    }
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw_cell(item) {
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
    if message == WM_COMMAND && matches!(word.0 as u16, SET | CANCEL) && (word.0 >> 16) as u16 == 0 {
        let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
        return 1;
    }
    0
}
