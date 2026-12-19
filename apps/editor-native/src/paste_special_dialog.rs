//! Hangul 2024's 골라 붙이기, listing the forms that are really on the clipboard, and 셀 붙이기,
//! which asks how copied cells go into the cells they are pasted on.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGPROC, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL,
    LB_SETCURSEL, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::clipboard::Offer;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};
use crate::preview::clip_piece::CellPaste;

const ACCEPT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 3560;
const ABOUT: u16 = 3561;
const CELLS: u16 = 3570;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// LBN_SELCHANGE and LBN_DBLCLK.
const SELECTED: u16 = 1;
const DOUBLE_CLICKED: u16 = 2;

static FORMS: Layout = Layout { width: 420, height: 250, controls: &FORM_CONTROLS, decor: &[Decor::Frame([12, 11, 307, 227])] };

static FORM_CONTROLS: [Control; 5] = [
    c(ACCEPT, Kind::DefaultButton, [328, 11, 80, 28], "확인(&D)"),
    c(CANCEL, Kind::Button, [328, 45, 80, 28], "취소"),
    c(0, Kind::Label, [26, 22, 200, 20], "데이터 형식(&A)"),
    c(LIST, Kind::List, [26, 46, 279, 132], ""),
    c(ABOUT, Kind::Label, [26, 188, 279, 40], ""),
];

static CELL_CHOICES: Layout = Layout { width: 330, height: 140, controls: &CELL_CONTROLS, decor: &[] };

static CELL_CONTROLS: [Control; 6] = [
    c(ACCEPT, Kind::DefaultButton, [238, 11, 80, 28], "붙이기(&D)"),
    c(CANCEL, Kind::Button, [238, 45, 80, 28], "취소"),
    c(0, Kind::Section, [16, 16, 210, 16], "붙이는 방법"),
    c(CELLS, Kind::Radio, [26, 42, 200, 20], "덮어쓰기(&O)"),
    c(CELLS + 1, Kind::Radio, [26, 68, 200, 20], "내용만 덮어쓰기(&C)"),
    c(CELLS + 2, Kind::Radio, [26, 94, 200, 20], "셀 안에 표로 넣기(&N)"),
];

const CELL_MODES: [CellPaste; 3] = [CellPaste::Overwrite, CellPaste::ContentOnly, CellPaste::Nested];

struct Forms {
    offers: Vec<Offer>,
    chosen: Cell<Option<Offer>>,
}

thread_local! {
    static CELL_CHOICE: RefCell<Option<CellPaste>> = const { RefCell::new(None) };
}

fn open(owner: HWND, title: &str, layout: &'static Layout, procedure: DLGPROC, state: LPARAM) -> bool {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return false };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), procedure, state)
    };
    result == ACCEPT as isize
}

/// 골라 붙이기 over the clipboard's `offers`, best first; the one chosen.
pub(crate) fn choose_form(owner: HWND, offers: Vec<Offer>) -> Option<Offer> {
    let state = Forms { offers, chosen: Cell::new(None) };
    open(owner, "골라 붙이기", &FORMS, Some(form_procedure), LPARAM((&state as *const Forms) as isize)).then(|| state.chosen.get()).flatten()
}

/// 셀 붙이기; None when cancelled.
pub(crate) fn choose_cells(owner: HWND) -> Option<CellPaste> {
    CELL_CHOICE.set(None);
    open(owner, "셀 붙이기", &CELL_CHOICES, Some(cell_procedure), LPARAM(1)).then(|| CELL_CHOICE.take()).flatten()
}

fn selected(window: HWND, state: &Forms) -> Option<Offer> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    state.offers.get(usize::try_from(row).ok()?).copied()
}

fn describe(window: HWND, state: &Forms) {
    let text = selected(window, state).map_or("", |offer| offer.describe().1);
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _ = unsafe { SetDlgItemTextW(window, i32::from(ABOUT), PCWSTR(wide.as_ptr())) };
}

fn owner_of(window: HWND) -> Option<HWND> {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok()
}

unsafe extern "system" fn form_procedure(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        hd::place(window, owner_of(window), &FORMS);
        let Some(state) = (unsafe { (parameter.0 as *const Forms).as_ref() }) else { return 1 };
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
            for offer in &state.offers {
                let wide: Vec<u16> = offer.describe().0.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
        describe(window, state);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Forms).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND {
        let (id, event) = (word.0 as u16, (word.0 >> 16) as u16);
        if id == LIST && event == SELECTED {
            describe(window, state);
            return 1;
        }
        if (id == ACCEPT && event == 0) || (id == LIST && event == DOUBLE_CLICKED) {
            state.chosen.set(selected(window, state));
            let _ = unsafe { EndDialog(window, ACCEPT as isize) };
            return 1;
        }
        if id == CANCEL && event == 0 {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            return 1;
        }
    }
    0
}

unsafe extern "system" fn cell_procedure(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        hd::place(window, owner_of(window), &CELL_CHOICES);
        let _ = unsafe { CheckRadioButton(window, i32::from(CELLS), i32::from(CELLS + 2), i32::from(CELLS)) };
        return 1;
    }
    if unsafe { GetWindowLongPtrW(window, STATE) } == 0 {
        return 0;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && (word.0 >> 16) as u16 == 0 && matches!(word.0 as u16, ACCEPT | CANCEL) {
        if word.0 as u16 == ACCEPT {
            let mode = (0..3).find(|index| unsafe { IsDlgButtonChecked(window, i32::from(CELLS + index)) } == BST_CHECKED.0);
            CELL_CHOICE.set(Some(CELL_MODES[usize::from(mode.unwrap_or(0))]));
        }
        let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
        return 1;
    }
    0
}
