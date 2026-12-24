//! Hangul 2024's 개요 번호 모양 dialog: the grid of numbering schemes, 시작 번호 방식 and
//! 적용 범위. Choosing a cell gives the document that scheme's level marks; the deeper levels
//! Hangul does not show in its grid are Jueony's own.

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

// Levels 1 to 7 are as Hangul 2024 stores each scheme (read from its 개요 번호 모양 dialog, 12-24).
/// Every scheme for the engine: format strings (`^1` is level 1's number) with the
/// number format code of each of the seven levels. A level with no mark is empty.
const ENGINE_LEVELS: [Option<[(&str, u8); 7]>; 12] = [
    Some([("^1.", 0), ("^2.", 8), ("^3)", 0), ("^4)", 8), ("(^5)", 0), ("(^6)", 8), ("^7", 1)]),
    Some([("^1.", 0), ("^2.", 8), ("^3)", 0), ("^4)", 8), ("(^5)", 0), ("(^6)", 8), ("^7", 1)]),
    Some([("^1", 2), ("^2", 4), ("^3", 0), ("^4", 5), ("(^5)", 0), ("(^6)", 5), ("^7", 1)]),
    Some([("^1.", 0), ("^2.", 8), ("▶", 0), ("(^4)", 0), ("(^5)", 8), ("-", 0), ("^7", 1)]),
    Some([("^1.", 2), ("^2.", 4), ("^3.", 0), ("^4)", 5), ("(^5)", 0), ("(^6)", 5), ("^7)", 3)]),
    Some([("^1.", 0), ("^1.^2.", 0), ("^1.^2.^3.", 0), ("^1.^2.^3.^4.", 0), ("^1.^2.^3.^4.^5.", 0), ("^1.^2.^3.^4.^5.^6.", 0), ("^1.^2.^3.^4.^5.^6.^7.", 0)]),
    Some([("^1.", 0), ("^1.^2", 0), ("^1.^2.^3", 0), ("^1.^2.^3.^4", 0), ("^1.^2.^3.^4.^5", 0), ("^1.^2.^3.^4.^5.^6", 0), ("^1.^2.^3.^4.^5.^6.^7", 0)]),
    Some([("^1.", 0), ("^2.", 8), ("^3.", 0), ("^4)", 8), ("(^5)", 0), ("(^6)", 8), ("^7)", 3)]),
    Some([("제^1장", 0), ("제^2절", 0), ("제^3항", 0), ("-", 0), ("", 0), ("", 0), ("", 0)]),
    Some([("\u{F06C}", 0), ("\u{F06E}", 0), ("▶", 0), ("\u{F09F}", 0), ("\u{F0A7}", 0), ("\u{25B8}", 0), ("-", 0)]),
    Some([("^1.", 0), ("", 0), ("", 0), ("", 0), ("", 0), ("", 0), ("", 0)]),
    Some([("", 0), ("", 0), ("", 0), ("", 0), ("", 0), ("", 0), ("", 0)]),
];

/// What Hangul 2024 stores beyond the seven laid-out levels of each scheme (read from its dialog,
/// 12-24): levels 8 to 10, 자동 내어 쓰기 and each level's 본문과의 거리 in percent.
const HANGUL_EXTRAS: [([(&str, u8); 3], bool, [u8; 10]); 12] = [
    ([("^8", 9), ("", 10), ("", 3)], true, [50; 10]),
    ([("^8", 9), ("", 0), ("", 0)], false, [50; 10]),
    ([("^8", 7), ("", 0), ("", 0)], true, [50; 10]),
    ([("^8", 9), ("", 0), ("", 0)], true, [50; 10]),
    ([("", 0), ("", 0), ("", 0)], true, [50; 10]),
    ([("^1.^2.^3.^4.^5.^6.^7.^8.", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.^9.", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.^9.^:.", 0)], true, [50; 10]),
    ([("^1.^2.^3.^4.^5.^6.^7.^8", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.^9", 0), ("^1.^2.^3.^4.^5.^6.^7.^8.^9.^:", 0)], true, [50; 10]),
    ([("", 0), ("", 0), ("", 0)], true, [50; 10]),
    ([("", 0), ("", 0), ("", 0)], true, [50; 10]),
    ([("", 0), ("", 0), ("", 0)], true, [50; 10]),
    ([("", 0), ("", 0), ("", 0)], true, [50, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    ([("", 0), ("", 0), ("", 0)], true, [0; 10]),
];

/// Scheme `index` whole, as Hangul stores it.
pub(crate) fn hangul_scheme(index: usize) -> Option<jueony_editor_native::text_format::OutlineScheme<'static>> {
    let seven = engine_levels(index)?;
    let (tail, auto_indent, text_offsets) = *HANGUL_EXTRAS.get(index)?;
    Some(jueony_editor_native::text_format::OutlineScheme {
        levels: std::array::from_fn(|level| if level < 7 { seven[level] } else { tail[level - 7] }),
        auto_indent,
        text_offsets,
    })
}

/// The marks of scheme `index` for the engine, when it can number them.
pub(crate) fn engine_levels(index: usize) -> Option<[(&'static str, u8); 7]> {
    ENGINE_LEVELS.get(index).copied().flatten()
}

/// Which offered scheme a document's outline marks are, if any.
pub(crate) fn scheme_of(levels: &[(String, u8); 7]) -> Option<usize> {
    ENGINE_LEVELS.iter().position(|scheme| scheme.is_some_and(|scheme| {
        scheme.iter().zip(levels).all(|((format, code), (have, have_code))| format == have && code == have_code)
    }))
}

thread_local! {
    /// The highlighted scheme while the dialog is open; none when the document's is not offered.
    static CHOSEN: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

const fn cell(index: u16) -> Control {
    let rect = [43 + (index % 4) as i32 * 96, 51 + (index / 4) as i32 * 96, 96, 96];
    if ENGINE_LEVELS[index as usize].is_some() { c(CELL + index, Kind::OwnerButton, rect, "") } else { off(CELL + index, Kind::OwnerButton, rect, "") }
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

/// Shows 개요 번호 모양 with the document's scheme highlighted; returns the scheme chosen
/// with 설정, when there is one.
pub(crate) fn show(owner: HWND, current: Option<usize>) -> Option<usize> {
    let template = hd::template("개요 번호 모양", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    CHOSEN.set(current);
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(0),
        )
    };
    (result == SET as isize).then(|| CHOSEN.get()).flatten()
}

fn draw_cell(item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as u16;
    if !(CELL..CELL + 12).contains(&id) {
        return false;
    }
    let index = usize::from(id - CELL);
    let (area, hdc) = (item.rcItem, item.hDC);
    let chosen = CHOSEN.get() == Some(index);
    let offered = ENGINE_LEVELS[index].is_some();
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
        SetTextColor(hdc, COLORREF(if offered { 0x0022_2222 } else { 0x00A0_A0A0 }));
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
    if message == WM_COMMAND && (CELL..CELL + 12).contains(&(word.0 as u16)) && (word.0 >> 16) as u16 == 0 {
        let before = CHOSEN.replace(Some(usize::from(word.0 as u16 - CELL)));
        for index in before.into_iter().chain(CHOSEN.get()) {
            if let Ok(cell) = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(window), i32::from(CELL) + index as i32) } {
                let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(cell), None, true) };
            }
        }
        return 1;
    }
    if message == WM_COMMAND && matches!(word.0 as u16, SET | CANCEL) && (word.0 >> 16) as u16 == 0 {
        let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
        return 1;
    }
    0
}
