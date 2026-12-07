//! Hangul 2024's 스타일 dialog (F6): the document's paragraph styles on the left and the chosen
//! style's shapes on the right. 설정 applies the chosen style; the buttons open the related
//! editors, which the window runs after the dialog closes.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DEFAULT_CHARSET, DT_LEFT, DT_WORDBREAK, DeleteObject, DrawTextW, FillRect, GetStockObject,
    HBRUSH, HGDIOBJ, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::document_menu::MenuCommand;
use crate::hangul_chrome::icons::Icon;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};
use jueony_editor_native::ParagraphStyleDetails;

const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STYLES: u16 = 1500;
const SAMPLE: u16 = 1501;
const LEFT: u16 = 1502;
const RIGHT: u16 = 1503;
const FIRST: u16 = 1504;
const ALIGN: u16 = 1505;
const SPACING: u16 = 1506;
const FONT: u16 = 1507;
const SIZE: u16 = 1508;
const CURRENT: u16 = 1509;
const PARA_SET: u16 = 1510;
const CHAR_SET: u16 = 1511;
const BULLET_SET: u16 = 1512;
const ADD: u16 = 1513;
const EDIT: u16 = 1514;
const DELETE: u16 = 1515;
const IMPORT: u16 = 1516;
const EXPORT: u16 = 1517;
const NEXT: u16 = 1518;
const RATIO: u16 = 1519;
const LETTER: u16 = 1520;
const HEADING: u16 = 1521;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

pub(crate) enum StyleChoice {
    Apply(u8),
    Command(MenuCommand),
}

struct State {
    declarations: Vec<(u8, String)>,
    current: u8,
    /// One entry per declaration: that style's stored shapes, when the engine can read them.
    details: Vec<Option<ParagraphStyleDetails>>,
    /// The 단축키 column, one entry per declaration.
    keys: Vec<String>,
    selected: Cell<usize>,
    result: RefCell<Option<StyleChoice>>,
}

static LAYOUT: Layout = Layout {
    width: 785,
    height: 567,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 668, 542]), Decor::Rule([33, 76, 304])],
};

static CONTROLS: [Control; 44] = [
    c(APPLY, Kind::DefaultButton, [695, 10, 78, 28], "설정(&D)"),
    c(0, Kind::Label, [32, 27, 100, 20], "스타일 목록"),
    c(0, Kind::Label, [41, 55, 60, 20], "이름"),
    c(0, Kind::Label, [232, 55, 60, 20], "단축키"),
    c(STYLES, Kind::List, [33, 78, 304, 432], ""),
    c(ADD, Kind::IconButton(Icon::StyleAdd), [33, 520, 24, 24], ""),
    c(EDIT, Kind::IconButton(Icon::Style), [61, 520, 24, 24], ""),
    c(DELETE, Kind::IconButton(Icon::Reject), [89, 520, 24, 24], ""),
    c(IMPORT, Kind::IconButton(Icon::Open), [145, 520, 24, 24], ""),
    c(EXPORT, Kind::IconButton(Icon::Save), [173, 520, 24, 24], ""),
    c(0, Kind::Label, [358, 27, 100, 20], "문단 모양"),
    c(SAMPLE, Kind::OwnerStatic, [358, 53, 310, 99], ""),
    c(0, Kind::Section, [358, 163, 310, 16], "문단 모양 정보"),
    c(0, Kind::Label, [370, 192, 60, 20], "왼쪽 여백"),
    c(LEFT, Kind::Label, [442, 192, 75, 20], ""),
    c(0, Kind::Label, [520, 192, 32, 20], "첫 줄"),
    c(FIRST, Kind::Label, [553, 192, 66, 20], ""),
    c(PARA_SET, Kind::Button, [622, 189, 46, 25], "설정..."),
    c(0, Kind::Label, [370, 222, 70, 20], "오른쪽 여백"),
    c(RIGHT, Kind::Label, [442, 222, 75, 20], ""),
    c(0, Kind::Label, [520, 222, 32, 20], "정렬"),
    c(ALIGN, Kind::Label, [553, 222, 66, 20], ""),
    c(0, Kind::Label, [370, 252, 60, 20], "줄 간격"),
    c(SPACING, Kind::Label, [442, 252, 75, 20], ""),
    c(0, Kind::Label, [370, 282, 70, 20], "다음 스타일"),
    c(NEXT, Kind::Label, [442, 282, 180, 20], ""),
    c(0, Kind::Section, [358, 311, 310, 16], "글자 모양 정보"),
    c(0, Kind::Label, [370, 341, 60, 20], "글꼴"),
    c(FONT, Kind::Label, [430, 341, 88, 20], ""),
    c(0, Kind::Label, [520, 341, 32, 20], "장평"),
    c(RATIO, Kind::Label, [553, 341, 66, 20], ""),
    c(CHAR_SET, Kind::Button, [622, 338, 46, 25], "설정..."),
    c(0, Kind::Label, [370, 371, 60, 20], "크기"),
    c(SIZE, Kind::Label, [430, 371, 85, 20], ""),
    c(0, Kind::Label, [520, 371, 32, 20], "자간"),
    c(LETTER, Kind::Label, [553, 371, 66, 20], ""),
    c(0, Kind::Section, [358, 404, 310, 16], "글머리표/문단 번호 정보"),
    c(0, Kind::Label, [370, 433, 60, 20], "종류"),
    c(HEADING, Kind::Label, [430, 433, 140, 20], ""),
    c(BULLET_SET, Kind::Button, [622, 430, 46, 25], "설정..."),
    c(0, Kind::Section, [358, 464, 310, 16], "현재 커서 위치 스타일"),
    c(0, Kind::Label, [370, 495, 60, 20], "스타일"),
    c(CURRENT, Kind::Label, [430, 495, 140, 20], ""),
    off(0, Kind::Button, [573, 492, 95, 25], "글자 스타일 해제"),
];

/// Shows 스타일 over `owner`. `details` holds one entry per declaration.
pub(crate) fn choose_style(
    owner: HWND, declarations: Vec<(u8, String)>, current: u8, details: Vec<Option<ParagraphStyleDetails>>,
    keys: Vec<String>,
) -> Option<StyleChoice> {
    let selected = declarations.iter().position(|(id, _)| *id == current).unwrap_or(0);
    let state = State { declarations, current, details, keys, selected: Cell::new(selected), result: RefCell::new(None) };
    let template = hd::template("스타일", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn points(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 { format!(": {rounded:.0} pt") } else { format!(": {rounded:.1} pt") }
}

fn first_line(indent: f64) -> String {
    if indent > 0.0 {
        format!(": 들여쓰기 {:.1} pt", indent)
    } else if indent < 0.0 {
        format!(": 내어쓰기 {:.1} pt", -indent)
    } else {
        ": 보통".to_owned()
    }
}

fn initialize(window: HWND, state: &State) {
    if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(STYLES)) } {
        for (index, (_, name)) in state.declarations.iter().enumerate() {
            let key = state.keys.get(index).map_or("-", String::as_str);
            // The draw routine puts the text after the tab in the 단축키 column.
            let row: Vec<u16> = format!("{name}\t{key}").encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
        }
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(state.selected.get())), None) };
    }
    let current = state.declarations.iter().find(|(id, _)| *id == state.current).map_or("-", |(_, name)| name);
    set_text(window, CURRENT, &format!(": {current}"));
    show_details(window, state);
}

/// Fills the 정보 sections for the style chosen in the list, as Hangul does on every selection.
fn show_details(window: HWND, state: &State) {
    match state.details.get(state.selected.get()).and_then(Option::as_ref) {
        Some(info) => {
            set_text(window, LEFT, &points(f64::from(info.margin_left) / 200.0));
            set_text(window, RIGHT, &points(f64::from(info.margin_right) / 200.0));
            set_text(window, FIRST, &first_line(f64::from(info.indent) / 200.0));
            set_text(window, ALIGN, &format!(": {}", info.alignment));
            let spacing = if info.line_spacing_percent {
                format!(": {} %", info.line_spacing)
            } else {
                points(f64::from(info.line_spacing) / 200.0)
            };
            set_text(window, SPACING, &spacing);
            set_text(window, NEXT, &format!(": {}", info.next.as_deref().unwrap_or("-")));
            set_text(window, FONT, &format!(": {}", info.font));
            set_text(window, SIZE, &points(f64::from(info.font_size) / 100.0));
            set_text(window, RATIO, &format!(": {} %", info.ratio));
            set_text(window, LETTER, &format!(": {} %", info.spacing));
            set_text(window, HEADING, &format!(": {}", info.heading));
        }
        None => {
            for id in [LEFT, RIGHT, FIRST, ALIGN, SPACING, NEXT, FONT, SIZE, RATIO, LETTER, HEADING] {
                set_text(window, id, ": -");
            }
        }
    }
}

/// A miniature of the paragraph: grey neighbouring text around a darker sample, as in Hangul.
fn draw_sample(window: HWND, item: &DRAWITEMSTRUCT) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = windows::Win32::Graphics::Gdi::CreateSolidBrush(COLORREF(0x00D9_D9D9));
        windows::Win32::Graphics::Gdi::FrameRect(hdc, &rect, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let mut font = LOGFONTW { lfHeight: -(8 * dpi / 96), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let handle = CreateFontIndirectW(&font);
        let old = SelectObject(hdc, HGDIOBJ(handle.0));
        SetBkMode(hdc, TRANSPARENT);
        let inset = 10 * dpi / 96;
        let line = 11 * dpi / 96;
        let mut top = rect.top + inset / 2;
        for (shade, text, lines) in [
            (0x0099_9999, "이전 문단 ".repeat(18), 2),
            (0x0022_2222, "가나다라마바사AaBbCc12345 ".repeat(9), 3),
            (0x0099_9999, "다음 문단 ".repeat(18), 2),
        ] {
            SetTextColor(hdc, COLORREF(shade));
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let mut area = RECT { left: rect.left + inset, top, right: rect.right - inset, bottom: top + line * lines };
            DrawTextW(hdc, &mut wide, &mut area, DT_LEFT | DT_WORDBREAK);
            top += line * lines + 2;
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
}

fn finish(window: HWND, state: &State, choice: StyleChoice) {
    *state.result.borrow_mut() = Some(choice);
    let _ = unsafe { EndDialog(window, APPLY as isize) };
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
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == SAMPLE {
            draw_sample(window, item);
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
    let id = word.0 as u16;
    let code = (word.0 >> 16) as u16;
    let command = match (id, code) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            return 1;
        }
        // LBN_SELCHANGE / LBN_DBLCLK: a double click applies the style, as in Hangul.
        (STYLES, 1 | 2) => {
            if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(STYLES)) } {
                let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                if row >= 0 && state.selected.replace(row as usize) != row as usize {
                    show_details(window, state);
                }
            }
            if code != 2 {
                return 1;
            }
            None
        }
        (APPLY, 0) => None,
        (PARA_SET, 0) => Some(MenuCommand::ParagraphShapeDialog),
        (CHAR_SET, 0) => Some(MenuCommand::CharacterShapeDialog),
        (BULLET_SET, 0) => Some(MenuCommand::ParagraphBullet),
        (ADD, 0) => Some(MenuCommand::ParagraphStyleCreate),
        (EDIT, 0) => Some(MenuCommand::ParagraphStyleRename),
        (DELETE, 0) => Some(MenuCommand::DeleteUnusedParagraphStyle),
        (IMPORT, 0) => Some(MenuCommand::ParagraphStyleImport),
        (EXPORT, 0) => Some(MenuCommand::ExportParagraphStyle),
        _ => return 0,
    };
    let choice = match command {
        Some(command) => StyleChoice::Command(command),
        None => match state.declarations.get(state.selected.get()) {
            Some(&(id, _)) => StyleChoice::Apply(id),
            None => return 1,
        },
    };
    finish(window, state, choice);
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_lines_read_like_hangul() {
        assert_eq!(points(0.0), ": 0 pt");
        assert_eq!(points(10.04), ": 10 pt");
        assert_eq!(points(12.5), ": 12.5 pt");
        assert_eq!(first_line(0.0), ": 보통");
        assert_eq!(first_line(10.0), ": 들여쓰기 10.0 pt");
        assert_eq!(first_line(-5.0), ": 내어쓰기 5.0 pt");
    }
}
