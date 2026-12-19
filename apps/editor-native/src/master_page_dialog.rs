//! 바탕쪽 (만들기) and, on the editing screen, 바탕쪽 종류: the kind of 바탕쪽, its options and the
//! sections it applies to, as Hangul 2024's dialog asks for them.

use std::cell::Cell;

use jueony_editor_native::MasterPageKind;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetDlgItemInt, GetWindowLongPtrW, IDCANCEL, IDOK,
    SetDlgItemInt, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const CREATE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// Radios in the dialog's order: 양쪽, 홀수 쪽, 짝수 쪽, 마지막 쪽, 임의 쪽.
const KIND: u16 = 1900;
const KIND_PAGE: u16 = 1904;
const PAGE: u16 = 1906;
const OVERLAP: u16 = 1907;
const FRONT: u16 = 1908;
/// 현재 구역부터 and 첫 구역부터.
const FROM_SECTION: u16 = 1910;
const FROM_FIRST: u16 = 1911;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 372,
    height: 330,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 252, 308])],
};

static CONTROLS: [Control; 16] = [
    c(CREATE, Kind::DefaultButton, [280, 11, 80, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [280, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 222, 16], "종류"),
    c(KIND, Kind::Radio, [42, 45, 200, 20], "양쪽(&B)"),
    c(KIND + 1, Kind::Radio, [42, 68, 200, 20], "홀수 쪽(&O)"),
    c(KIND + 2, Kind::Radio, [42, 91, 200, 20], "짝수 쪽(&E)"),
    c(KIND + 3, Kind::Radio, [42, 114, 200, 20], "현재 구역의 마지막 쪽(&L)"),
    c(KIND_PAGE, Kind::Radio, [42, 137, 140, 20], "현재 구역 안 임의 쪽(&P)"),
    field(PAGE, [186, 138, 40, 18], ""),
    c(PAGE + SPIN, Kind::Spin, [233, 134, 15, 25], ""),
    c(0, Kind::Section, [32, 170, 222, 16], "속성"),
    c(OVERLAP, Kind::Check, [42, 191, 206, 20], "기존 바탕쪽과 겹치게 하기(&V)"),
    c(FRONT, Kind::Check, [42, 214, 206, 20], "인쇄할 때 맨 위로 보내기(&T)"),
    c(0, Kind::Section, [32, 246, 222, 16], "적용 범위"),
    c(FROM_SECTION, Kind::Radio, [42, 267, 200, 20], "현재 구역부터(&S)"),
    c(FROM_FIRST, Kind::Radio, [42, 290, 200, 20], "첫 구역부터(&A)"),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MasterPageChoice {
    pub(crate) kind: MasterPageKind,
    pub(crate) overlap: bool,
    pub(crate) front: bool,
    /// 첫 구역부터.
    pub(crate) whole: bool,
}

struct State {
    start: MasterPageKind,
    /// 구역 임의 쪽's number to begin with: the shown page's place in its section.
    page: u16,
    choice: Cell<Option<MasterPageChoice>>,
}

/// Shows the dialog, titled `title`, with `start` picked; none when cancelled.
pub(crate) fn choose_master_page(owner: HWND, title: &str, start: MasterPageKind, page: u16) -> Option<MasterPageChoice> {
    let state = State { start, page: page.max(1), choice: Cell::new(None) };
    let template = hd::template(title, &LAYOUT);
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

fn ticked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

/// 겹치게 하기 is for the last or a named page; the sections are chosen for the other kinds only.
fn follow_kind(window: HWND) {
    let named = ticked(window, KIND + 3) || ticked(window, KIND_PAGE);
    enable(window, OVERLAP, named);
    if !named {
        let _ = unsafe { CheckDlgButton(window, i32::from(OVERLAP), BST_UNCHECKED) };
    }
    enable(window, PAGE, ticked(window, KIND_PAGE));
    enable(window, PAGE + SPIN, ticked(window, KIND_PAGE));
    enable(window, FROM_SECTION, !named);
    enable(window, FROM_FIRST, !named);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        let (index, page) = match state.start {
            MasterPageKind::Both => (0, state.page),
            MasterPageKind::Odd => (1, state.page),
            MasterPageKind::Even => (2, state.page),
            MasterPageKind::Last => (3, state.page),
            MasterPageKind::Page(page) => (4, page.max(1)),
        };
        unsafe {
            let _ = CheckRadioButton(window, i32::from(KIND), i32::from(KIND_PAGE), i32::from(KIND + index));
            let _ = CheckRadioButton(window, i32::from(FROM_SECTION), i32::from(FROM_FIRST), i32::from(FROM_SECTION));
            let _ = SetDlgItemInt(window, i32::from(PAGE), u32::from(page), false);
        }
        follow_kind(window);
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
        (KIND..=KIND_PAGE, 0) => follow_kind(window),
        (CREATE, 0) => {
            let kind = match (KIND..=KIND_PAGE).position(|id| ticked(window, id)).unwrap_or(0) {
                0 => MasterPageKind::Both,
                1 => MasterPageKind::Odd,
                2 => MasterPageKind::Even,
                3 => MasterPageKind::Last,
                _ => {
                    let number = unsafe { GetDlgItemInt(window, i32::from(PAGE), None, false) };
                    let Some(number) = u16::try_from(number).ok().filter(|number| *number > 0) else {
                        if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(PAGE)) } {
                            let _ = unsafe { SetFocus(Some(field)) };
                        }
                        return 1;
                    };
                    MasterPageKind::Page(number)
                }
            };
            state.choice.set(Some(MasterPageChoice {
                kind, overlap: kind.named_page() && ticked(window, OVERLAP), front: ticked(window, FRONT),
                whole: !kind.named_page() && ticked(window, FROM_FIRST),
            }));
            let _ = unsafe { EndDialog(window, CREATE as isize) };
        }
        _ => return 0,
    }
    1
}
