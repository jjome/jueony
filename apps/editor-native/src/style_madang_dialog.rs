//! 스타일마당: built-in sets of paragraph styles, designed for Jueony. Choosing one and pressing
//! 설정 puts its sizes, weights and spacing on the document's 바탕글, 본문 and 개요 styles, and adds
//! the styles the document lacks.

use std::cell::Cell;

use jueony_editor_native::ParagraphAlignment;
use jueony_editor_native::text_format::StyleSetEntry;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL,
    LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 2201;
const NOTE: u16 = 2202;
const LINES: u16 = 2210;
const LBN_SELCHANGE: u16 = 1;
const LBN_DBLCLK: u16 = 2;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// A style of a set: name, size (pt), bold, colour, alignment, left margin, first line, space
/// above and below (pt), line spacing (%).
type Row = (&'static str, i32, bool, [u8; 3], ParagraphAlignment, i32, i32, i32, i32, i32);

struct StyleSet {
    name: &'static str,
    note: &'static str,
    rows: &'static [Row],
}

const BLACK: [u8; 3] = [0, 0, 0];
const NAVY: [u8; 3] = [23, 54, 110];
const TEAL: [u8; 3] = [0, 106, 113];
const GRAY: [u8; 3] = [89, 89, 89];
use ParagraphAlignment::{Center, Justify, Left};

const SET_COUNT: usize = 8;

static SETS: [StyleSet; SET_COUNT] = [
    StyleSet { name: "기본", note: "10pt 본문에 개요 제목만 조금 굵은 차분한 모양", rows: &[
        ("바탕글", 10, false, BLACK, Justify, 0, 0, 0, 0, 160), ("본문", 10, false, BLACK, Justify, 15, 0, 0, 0, 160),
        ("개요 1", 10, true, BLACK, Justify, 10, 0, 0, 0, 160), ("개요 2", 10, false, BLACK, Justify, 20, 0, 0, 0, 160),
        ("개요 3", 10, false, BLACK, Justify, 30, 0, 0, 0, 160), ("개요 4", 10, false, BLACK, Justify, 40, 0, 0, 0, 160),
        ("큰 제목", 18, true, BLACK, Center, 0, 0, 0, 12, 160),
    ] },
    StyleSet { name: "공문서", note: "15pt 본문과 넉넉한 줄 간격의 행정 문서", rows: &[
        ("바탕글", 15, false, BLACK, Justify, 0, 0, 0, 0, 160), ("본문", 15, false, BLACK, Justify, 10, 0, 0, 3, 160),
        ("개요 1", 16, true, BLACK, Justify, 0, 0, 12, 4, 160), ("개요 2", 15, false, BLACK, Justify, 10, 0, 6, 3, 160),
        ("개요 3", 15, false, BLACK, Justify, 25, 0, 3, 3, 160), ("개요 4", 14, false, BLACK, Justify, 40, 0, 2, 2, 160),
        ("큰 제목", 22, true, BLACK, Center, 0, 0, 0, 18, 160),
    ] },
    StyleSet { name: "보고서", note: "11pt 본문, 남색 장·절 제목", rows: &[
        ("바탕글", 11, false, BLACK, Justify, 0, 0, 0, 0, 165), ("본문", 11, false, BLACK, Justify, 0, 10, 0, 4, 165),
        ("개요 1", 16, true, NAVY, Left, 0, 0, 18, 8, 150), ("개요 2", 13, true, NAVY, Left, 0, 0, 12, 6, 150),
        ("개요 3", 12, true, BLACK, Left, 5, 0, 8, 4, 150), ("개요 4", 11, true, GRAY, Left, 10, 0, 6, 3, 150),
        ("큰 제목", 24, true, NAVY, Left, 0, 0, 0, 20, 140),
    ] },
    StyleSet { name: "논문", note: "10pt 본문, 첫 줄 들여쓰기와 넓은 줄 간격", rows: &[
        ("바탕글", 10, false, BLACK, Justify, 0, 0, 0, 0, 180), ("본문", 10, false, BLACK, Justify, 0, 10, 0, 0, 180),
        ("개요 1", 14, true, BLACK, Center, 0, 0, 24, 12, 160), ("개요 2", 12, true, BLACK, Left, 0, 0, 16, 8, 160),
        ("개요 3", 11, true, BLACK, Left, 0, 0, 10, 5, 160), ("개요 4", 10, true, BLACK, Left, 10, 0, 6, 3, 160),
        ("큰 제목", 18, true, BLACK, Center, 0, 0, 0, 16, 160),
    ] },
    StyleSet { name: "제안서", note: "청록 제목과 왼쪽 맞춤의 가벼운 모양", rows: &[
        ("바탕글", 11, false, BLACK, Left, 0, 0, 0, 0, 170), ("본문", 11, false, BLACK, Left, 0, 0, 0, 6, 170),
        ("개요 1", 18, true, TEAL, Left, 0, 0, 20, 10, 140), ("개요 2", 14, true, TEAL, Left, 0, 0, 12, 6, 140),
        ("개요 3", 12, true, BLACK, Left, 0, 0, 8, 4, 150), ("개요 4", 11, false, GRAY, Left, 12, 0, 4, 2, 150),
        ("큰 제목", 28, true, TEAL, Left, 0, 0, 0, 24, 130),
    ] },
    StyleSet { name: "안내문", note: "큰 글자와 넓은 문단 간격의 게시용 모양", rows: &[
        ("바탕글", 14, false, BLACK, Left, 0, 0, 0, 0, 170), ("본문", 14, false, BLACK, Left, 0, 0, 0, 8, 170),
        ("개요 1", 20, true, BLACK, Left, 0, 0, 16, 8, 150), ("개요 2", 17, true, BLACK, Left, 0, 0, 10, 6, 150),
        ("개요 3", 15, true, BLACK, Left, 10, 0, 6, 4, 150), ("개요 4", 14, false, BLACK, Left, 20, 0, 4, 4, 150),
        ("큰 제목", 32, true, BLACK, Center, 0, 0, 0, 24, 140),
    ] },
    StyleSet { name: "회의록", note: "좁은 간격으로 한 쪽에 많이 담는 모양", rows: &[
        ("바탕글", 10, false, BLACK, Justify, 0, 0, 0, 0, 140), ("본문", 10, false, BLACK, Justify, 5, 0, 0, 1, 140),
        ("개요 1", 12, true, BLACK, Left, 0, 0, 8, 3, 140), ("개요 2", 11, true, BLACK, Left, 5, 0, 4, 2, 140),
        ("개요 3", 10, false, BLACK, Left, 15, 0, 2, 1, 140), ("개요 4", 10, false, GRAY, Left, 25, 0, 1, 1, 140),
        ("큰 제목", 16, true, BLACK, Center, 0, 0, 0, 8, 140),
    ] },
    StyleSet { name: "읽기 쉬운 글", note: "13pt 왼쪽 맞춤, 줄 간격 200%", rows: &[
        ("바탕글", 13, false, BLACK, Left, 0, 0, 0, 0, 200), ("본문", 13, false, BLACK, Left, 0, 0, 0, 10, 200),
        ("개요 1", 19, true, BLACK, Left, 0, 0, 20, 10, 170), ("개요 2", 16, true, BLACK, Left, 0, 0, 14, 8, 170),
        ("개요 3", 14, true, BLACK, Left, 0, 0, 10, 6, 170), ("개요 4", 13, true, GRAY, Left, 0, 0, 8, 4, 170),
        ("큰 제목", 26, true, BLACK, Left, 0, 0, 0, 20, 150),
    ] },
];

/// The names of the sets, for a gallery.
pub(crate) fn set_names() -> [&'static str; SET_COUNT] {
    SETS.each_ref().map(|set| set.name)
}

/// The styles of set `index`.
pub(crate) fn set_entries(index: usize) -> Option<Vec<StyleSetEntry>> {
    Some(SETS.get(index)?.rows.iter().map(|&(name, size, bold, color, alignment, left, indent, before, after, line_spacing)| {
        StyleSetEntry {
            name: name.to_owned(), size: size * 100, bold, color, alignment,
            margin_left: left * 200, indent: indent * 200, spacing_before: before * 200, spacing_after: after * 200, line_spacing,
        }
    }).collect())
}

static LAYOUT: Layout = Layout {
    width: 520,
    height: 300,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 390, 278])],
};

static CONTROLS: [Control; 12] = [
    c(SET, Kind::DefaultButton, [422, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [422, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 130, 16], "스타일마당 목록"),
    c(LIST, Kind::List, [32, 46, 130, 228], ""),
    c(0, Kind::Section, [178, 24, 212, 16], "스타일 모양"),
    c(NOTE, Kind::Label, [178, 46, 212, 34], ""),
    c(LINES, Kind::Label, [178, 90, 212, 20], ""),
    c(LINES + 1, Kind::Label, [178, 114, 212, 20], ""),
    c(LINES + 2, Kind::Label, [178, 138, 212, 20], ""),
    c(LINES + 3, Kind::Label, [178, 162, 212, 20], ""),
    c(LINES + 4, Kind::Label, [178, 186, 212, 20], ""),
    c(LINES + 5, Kind::Label, [178, 210, 212, 20], ""),
];

struct State {
    chosen: Cell<usize>,
    done: Cell<bool>,
}

/// Shows 스타일마당; returns the chosen set's number on 설정.
pub(crate) fn choose(owner: HWND) -> Option<usize> {
    let state = State { chosen: Cell::new(0), done: Cell::new(false) };
    let template = hd::template("스타일마당", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.done.get().then(|| state.chosen.get())
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn show_set(window: HWND, index: usize) {
    let Some(set) = SETS.get(index) else { return };
    set_text(window, NOTE, set.note);
    for (line, (name, size, bold, ..)) in set.rows.iter().filter(|row| row.0 != "바탕글").take(6).enumerate() {
        set_text(window, LINES + line as u16, &format!("{name}  {size}pt{}", if *bold { " 진하게" } else { "" }));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
            for set in &SETS {
                let wide: Vec<u16> = set.name.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
        show_set(window, 0);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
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
        (LIST, code @ (LBN_SELCHANGE | LBN_DBLCLK)) => {
            if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
                let chosen = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
                state.chosen.set(usize::try_from(chosen).unwrap_or(0));
            }
            show_set(window, state.chosen.get());
            if code == LBN_DBLCLK {
                state.done.set(true);
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
        }
        (SET, 0) => {
            state.done.set(true);
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_dresses_the_base_styles_once() {
        for index in 0..set_names().len() {
            let entries = set_entries(index).unwrap();
            assert!(entries.iter().any(|entry| entry.name == "바탕글"));
            for entry in &entries {
                assert_eq!(entries.iter().filter(|other| other.name == entry.name).count(), 1);
            }
        }
        assert!(set_entries(SETS.len()).is_none());
    }
}
