//! Hangul 2024's 차례 만들기 dialog. The table of contents goes in as text (문자열로 넣기)
//! from the outline paragraphs up to the chosen 개요 수준; the other kinds of list, field form,
//! leader shapes and links are shown as in Hangul but greyed until they exist.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const MAKE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const AS_FIELD: u16 = 2400;
const AS_TEXT: u16 = 2401;
const TITLES: u16 = 2402;
const BY_OUTLINE: u16 = 2403;
const LEVEL: u16 = 2404;
/// 표 차례, 그림 차례, 수식 차례.
const OBJECTS: u16 = 2405;
const CODES: u16 = 2408;
const STYLES: u16 = 2409;
const RIGHT_EDGE: u16 = 2410;
const RIGHT_TAB: u16 = 2411;
const WHERE: u16 = 2412;
const LEADER: u16 = 2413;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 차례 만들기 (500 x 654 with its title bar), read from its
// accessibility tree: 차례 형식, 만들 차례, 탭 모양 and 기타 inside one frame, buttons to the right.
static LAYOUT: Layout = Layout { width: 498, height: 623, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 381, 602])] };

static CONTROLS: [Control; 26] = [
    c(MAKE, Kind::DefaultButton, [407, 10, 80, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [407, 44, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 350, 16], "차례 형식"),
    off(AS_FIELD, Kind::Radio, [42, 44, 160, 20], "필드로 넣기(&F)"),
    c(AS_TEXT, Kind::Radio, [208, 44, 160, 20], "문자열로 넣기(&N)"),
    c(0, Kind::Section, [32, 73, 350, 16], "만들 차례"),
    c(TITLES, Kind::Check, [42, 93, 120, 20], "제목 차례(&S)"),
    c(BY_OUTLINE, Kind::Check, [62, 114, 300, 20], "개요 문단으로 모으기(&O)"),
    c(0, Kind::Label, [66, 141, 50, 20], "개요 수준"),
    c(LEVEL, Kind::Combo, [119, 139, 91, 23], ""),
    c(0, Kind::Label, [216, 141, 30, 20], "까지"),
    off(0, Kind::Check, [62, 168, 300, 20], "스타일로 모으기(&Y)"),
    off(STYLES, Kind::List, [63, 190, 306, 128], ""),
    c(CODES, Kind::Check, [62, 320, 300, 20], "차례 코드로 모으기(&C)"),
    c(OBJECTS, Kind::Check, [42, 347, 320, 20], "표 차례(&T)"),
    c(OBJECTS + 1, Kind::Check, [42, 371, 320, 20], "그림 차례(&G)"),
    c(OBJECTS + 2, Kind::Check, [42, 395, 320, 20], "수식 차례(&M)"),
    c(0, Kind::Section, [32, 424, 350, 16], "탭 모양"),
    off(RIGHT_EDGE, Kind::Radio, [42, 444, 220, 20], "문단 오른쪽 끝 자동 탭(&I)"),
    c(RIGHT_TAB, Kind::Radio, [42, 468, 120, 20], "오른쪽 탭(&R)"),
    c(0, Kind::Label, [62, 495, 56, 20], "채울 모양"),
    c(LEADER, Kind::Combo, [121, 493, 110, 23], ""),
    c(0, Kind::Section, [32, 527, 350, 16], "기타"),
    c(0, Kind::Label, [42, 550, 50, 20], "만들 위치"),
    off(WHERE, Kind::Combo, [95, 548, 150, 23], ""),
    off(0, Kind::Check, [42, 577, 200, 20], "하이퍼링크 만들기(&H)"),
];

/// What 만들기 lists: outline levels for 제목 차례, and 표·그림·수식 차례.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) levels: Option<u8>,
    pub(crate) objects: [bool; 3],
    /// 차례 코드로 모으기: paragraphs carrying a 제목 차례 표시.
    pub(crate) codes: bool,
    /// 채울 모양 before the page number: 0 없음, 1 실선, 2 파선, 3 점선.
    pub(crate) leader: u8,
}

struct State {
    choice: Cell<Option<Choice>>,
}

/// Shows 차례 만들기; returns what to list when 만들기 is chosen.
pub(crate) fn choose_contents(owner: HWND) -> Option<Choice> {
    let state = State { choice: Cell::new(None) };
    let template = hd::template("차례 만들기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.choice.get()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(AS_FIELD), i32::from(AS_TEXT), i32::from(AS_TEXT)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(RIGHT_EDGE), i32::from(RIGHT_TAB), i32::from(RIGHT_TAB)) };
        for id in [TITLES, BY_OUTLINE] {
            let _ = unsafe { CheckDlgButton(window, i32::from(id), BST_CHECKED) };
        }
        hd::fill_combo(window, LEVEL, &["1 수준", "2 수준", "3 수준", "4 수준", "5 수준", "6 수준", "7 수준"], 2);
        hd::fill_combo(window, WHERE, &["현재 문서의 커서 위치"], 0);
        hd::fill_combo(window, LEADER, &["없음", "실선", "파선", "점선"], 3);
        // The style names 스타일로 모으기 would offer, shown as Hangul lists them.
        if let Ok(list) = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(window), i32::from(STYLES)) } {
            for name in ["바탕글", "본문", "개요 1", "개요 2", "개요 3", "개요 4", "개요 5", "개요 6", "개요 7"] {
                let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
                unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(list, windows::Win32::UI::WindowsAndMessaging::LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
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
        (MAKE, 0) => {
            let checked = |id: u16| unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
            let level = hd::combo_selection(window, LEVEL).unwrap_or(2) as u8 + 1;
            let choice = Choice {
                levels: (checked(TITLES) && checked(BY_OUTLINE)).then_some(level),
                codes: checked(TITLES) && checked(CODES),
                objects: [checked(OBJECTS), checked(OBJECTS + 1), checked(OBJECTS + 2)],
                leader: hd::combo_selection(window, LEADER).map_or(3, |index| index.min(3) as u8),
            };
            // Nothing ticked: there is nothing to make, so the dialog stays.
            if choice.levels.is_none() && !choice.codes && choice.objects == [false; 3] {
                return 1;
            }
            state.choice.set(Some(choice));
            let _ = unsafe { EndDialog(window, MAKE as isize) };
        }
        _ => return 0,
    }
    1
}
