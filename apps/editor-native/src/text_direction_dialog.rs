//! Hangul 2024's 글자 방향 설정: 용지 방향, 종류 (가로쓰기, 영문 눕힘, 영문 세움), 머리말/꼬리말에
//! 세로쓰기 적용 and 적용 범위. In a cell or a text box only 종류 applies.

use std::cell::Cell;

use jueony_editor_native::TextDirection;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckDlgButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};
use crate::section_settings_dialog::Scope;

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const PORTRAIT: u16 = 11050;
const LANDSCAPE: u16 = 11051;
const HORIZONTAL: u16 = 11052;
const ROTATED: u16 = 11053;
const UPRIGHT: u16 = 11054;
const HEADERS: u16 = 11055;
const SCOPE: u16 = 11056;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 400,
    height: 262,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 282, 240])],
};

static CONTROLS: [Control; 14] = [
    c(SET, Kind::DefaultButton, [309, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [309, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 251, 16], "용지 방향"),
    c(PORTRAIT, Kind::Radio, [44, 46, 90, 20], "세로(&P)"),
    c(LANDSCAPE, Kind::Radio, [150, 46, 90, 20], "가로(&L)"),
    c(0, Kind::Section, [32, 78, 251, 16], "종류"),
    c(HORIZONTAL, Kind::Radio, [44, 100, 76, 20], "가로쓰기(&H)"),
    c(ROTATED, Kind::Radio, [124, 100, 80, 20], "영문 눕힘(&V)"),
    c(UPRIGHT, Kind::Radio, [206, 100, 80, 20], "영문 세움(&U)"),
    c(0, Kind::Section, [32, 134, 251, 16], "선택 사항"),
    c(HEADERS, Kind::Check, [44, 156, 230, 20], "머리말/꼬리말에 세로쓰기 적용(&F)"),
    c(0, Kind::Label, [44, 188, 60, 20], "적용 범위"),
    c(SCOPE, Kind::Combo, [108, 186, 134, 23], ""),
    c(0, Kind::Label, [44, 218, 230, 20], "개체의 위치와 개체 안의 글은 그대로입니다."),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Values {
    pub(crate) direction: TextDirection,
    pub(crate) vertical_headers: bool,
    /// 용지 방향: 가로. `None` when the section's paper cannot be read.
    pub(crate) landscape: Option<bool>,
}

struct State {
    start: Values,
    /// The 적용 범위 entries; none in a cell or a text box.
    offered: Vec<Scope>,
    result: Cell<Option<(Values, Option<Scope>)>>,
}

/// Shows 글자 방향 설정 over `start`; returns the values and the 적용 범위 on 설정.
pub(crate) fn show(owner: HWND, start: Values, offered: Vec<Scope>) -> Option<(Values, Option<Scope>)> {
    let state = State { start, offered, result: Cell::new(None) };
    let template = hd::template("글자 방향 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), DLG_BUTTON_CHECK_STATE(u32::from(on))) };
}

fn ticked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == 1 }
}

fn choose(window: HWND, ids: &[u16], chosen: u16) {
    for &id in ids {
        tick(window, id, id == chosen);
    }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

/// 머리말/꼬리말에 세로쓰기 적용 goes with 세로쓰기 only.
fn refresh(window: HWND, state: &State) {
    enable(window, HEADERS, !state.offered.is_empty() && !ticked(window, HORIZONTAL));
}

fn fill(window: HWND, state: &State) {
    choose(window, &[HORIZONTAL, ROTATED, UPRIGHT], match state.start.direction {
        TextDirection::Horizontal => HORIZONTAL,
        TextDirection::RotatedLatin => ROTATED,
        TextDirection::UprightLatin => UPRIGHT,
    });
    choose(window, &[PORTRAIT, LANDSCAPE], if state.start.landscape == Some(true) { LANDSCAPE } else { PORTRAIT });
    tick(window, HEADERS, state.start.vertical_headers);
    let in_body = !state.offered.is_empty();
    for id in [PORTRAIT, LANDSCAPE] {
        enable(window, id, in_body && state.start.landscape.is_some());
    }
    let scopes: Vec<&str> = state.offered.iter().map(|scope| scope.name()).collect();
    hd::fill_combo(window, SCOPE, &scopes, 0);
    enable(window, SCOPE, in_body);
    refresh(window, state);
}

fn collect(window: HWND, state: &State) -> (Values, Option<Scope>) {
    let direction = if ticked(window, ROTATED) {
        TextDirection::RotatedLatin
    } else if ticked(window, UPRIGHT) {
        TextDirection::UprightLatin
    } else {
        TextDirection::Horizontal
    };
    let scope = hd::combo_selection(window, SCOPE).and_then(|index| state.offered.get(index).copied())
        .or_else(|| state.offered.first().copied());
    (Values {
        direction,
        vertical_headers: direction != TextDirection::Horizontal && ticked(window, HEADERS),
        landscape: state.start.landscape.map(|_| ticked(window, LANDSCAPE)),
    }, scope)
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            fill(window, state);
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
        (SET, 0) => {
            state.result.set(Some(collect(window, state)));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (id @ (HORIZONTAL | ROTATED | UPRIGHT), 0) => {
            choose(window, &[HORIZONTAL, ROTATED, UPRIGHT], id);
            refresh(window, state);
        }
        (id @ (PORTRAIT | LANDSCAPE), 0) => choose(window, &[PORTRAIT, LANDSCAPE], id),
        _ => return 0,
    }
    1
}
