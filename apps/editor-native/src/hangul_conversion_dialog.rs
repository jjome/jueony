//! Hangul 2024's 한글로 바꾸기 dialogs (Alt+F9): the dialog with 바꿀 방법 (한자를 한글로 with its
//! 표시 방식, 구결을 한글로), and 한글 선택하여 바꾸기, which asks for one Hanja with several
//! readings. Positions follow Hangul's own (400 x 175 and 439 x 181 with their title bars), read
//! through UI Automation on 12-14. Hangul lays the readings out as one row of 36 × 33 tiles in
//! the box (a list whose items start 4 and 8 pixels in, measured 12-16), and so does Jueony, with
//! a multi-column list box. The choices stay while Jueony runs; the first time they are Hangul's
//! defaults (both boxes ticked, 표시 방식 한글).

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_conversion::Options;
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const CONVERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const HANJA: u16 = 2840;
const SHOW_HANGUL: u16 = 2841;
const SHOW_BRACKET: u16 = 2842;
const GUGYEOL: u16 = 2843;
const TARGET: u16 = 2850;
const LIST: u16 = 2851;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static OPTIONS: Layout = Layout { width: 398, height: 144, controls: &OPTION_CONTROLS, decor: &[] };

static OPTION_CONTROLS: [Control; 8] = [
    c(CONVERT, Kind::DefaultButton, [306, 11, 80, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [306, 45, 80, 28], "취소"),
    c(0, Kind::Section, [26, 21, 257, 16], "바꿀 방법"),
    c(HANJA, Kind::Check, [41, 46, 110, 18], "한자를 한글로(&C)"),
    c(0, Kind::Label, [61, 67, 50, 24], "표시 방식"),
    c(SHOW_HANGUL, Kind::Radio, [114, 70, 54, 18], "한글(&H)"),
    c(SHOW_BRACKET, Kind::Radio, [169, 70, 100, 18], "漢字(한글)(&J)"),
    c(GUGYEOL, Kind::Check, [41, 100, 110, 18], "구결을 한글로(&O)"),
];

static CHOICE: Layout = Layout { width: 437, height: 150, controls: &CHOICE_CONTROLS, decor: &[] };

static CHOICE_CONTROLS: [Control; 6] = [
    c(CONVERT, Kind::DefaultButton, [345, 11, 80, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [345, 45, 80, 28], "취소"),
    c(0, Kind::Label, [29, 24, 50, 24], "바꿀 한자(&C)"),
    field(TARGET, [82, 24, 237, 24], ""),
    c(0, Kind::Label, [29, 54, 50, 24], "한글 목록(&H)"),
    c(LIST, Kind::TileList, [26, 81, 296, 49], ""),
];

thread_local! {
    static LAST: Cell<Options> = const { Cell::new(Options::DEFAULT) };
    /// Answers the next dialogs instead of showing them, for window tests: the options, then one
    /// answer per Hanja asked.
    #[cfg(test)]
    pub(crate) static SCRIPTED: RefCell<Option<(Option<Options>, Vec<Option<char>>)>> = const { RefCell::new(None) };
}

enum Purpose {
    Options(Cell<Options>),
    Choice { hanja: char, readings: Vec<char>, chosen: Cell<Option<char>> },
}

struct State {
    purpose: Purpose,
    done: Cell<bool>,
}

fn show(owner: HWND, title: &str, layout: &'static Layout, state: &State) -> bool {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return false };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const State) as isize),
        )
    };
    state.done.get()
}

/// 한글로 바꾸기: the options for 바꾸기, None for 취소.
pub(crate) fn choose_options(owner: HWND) -> Option<Options> {
    #[cfg(test)]
    if let Some(scripted) = SCRIPTED.with_borrow_mut(|scripted| scripted.as_mut().map(|(options, _)| options.take())) {
        return scripted;
    }
    let state = State { purpose: Purpose::Options(Cell::new(LAST.get())), done: Cell::new(false) };
    if !show(owner, "한글로 바꾸기", &OPTIONS, &state) {
        return None;
    }
    let Purpose::Options(options) = &state.purpose else { return None };
    LAST.set(options.get());
    Some(options.get())
}

/// 한글 선택하여 바꾸기: the reading chosen for `hanja`, None for 취소 (the Hanja stays).
pub(crate) fn choose_reading(owner: HWND, hanja: char, readings: &[char]) -> Option<char> {
    #[cfg(test)]
    if let Some(answer) = SCRIPTED.with_borrow_mut(|scripted| scripted.as_mut().map(|(_, answers)| {
        if answers.is_empty() { None } else { answers.remove(0) }
    })) {
        return answer;
    }
    let state = State {
        purpose: Purpose::Choice { hanja, readings: readings.to_vec(), chosen: Cell::new(None) },
        done: Cell::new(false),
    };
    if !show(owner, "한글 선택하여 바꾸기", &CHOICE, &state) {
        return None;
    }
    let Purpose::Choice { chosen, .. } = &state.purpose else { return None };
    chosen.get()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn read_options(window: HWND) -> Options {
    Options { hanja: checked(window, HANJA), bracket: checked(window, SHOW_BRACKET), gugyeol: checked(window, GUGYEOL) }
}

/// 표시 방식 belongs to 한자를 한글로, and 바꾸기 needs one of the two boxes.
fn refresh(window: HWND) {
    let options = read_options(window);
    enable(window, SHOW_HANGUL, options.hanja);
    enable(window, SHOW_BRACKET, options.hanja);
    enable(window, CONVERT, options.hanja || options.gugyeol);
}

fn init(window: HWND, state: &State) {
    match &state.purpose {
        Purpose::Options(options) => {
            hd::place(window, unsafe { GetParent(window) }.ok(), &OPTIONS);
            let options = options.get();
            for (id, on) in [(HANJA, options.hanja), (GUGYEOL, options.gugyeol)] {
                let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
            }
            let shown = if options.bracket { SHOW_BRACKET } else { SHOW_HANGUL };
            let _ = unsafe { CheckRadioButton(window, i32::from(SHOW_HANGUL), i32::from(SHOW_BRACKET), i32::from(shown)) };
            refresh(window);
        }
        Purpose::Choice { hanja, readings, .. } => {
            hd::place(window, unsafe { GetParent(window) }.ok(), &CHOICE);
            if let Ok(target) = unsafe { GetDlgItem(Some(window), i32::from(TARGET)) } {
                let text: Vec<u16> = hanja.to_string().encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(target, PCWSTR(text.as_ptr())) };
                // EM_SETREADONLY: the Hanja is shown, not edited.
                unsafe { SendMessageW(target, 0x00CF, Some(WPARAM(1)), None) };
            }
            if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
                for reading in readings {
                    let text: Vec<u16> = reading.to_string().encode_utf16().chain([0]).collect();
                    unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) };
                }
                // Hangul chooses the first reading and gives the list the focus.
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
                const WM_NEXTDLGCTL: u32 = 0x0028;
                let _ = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(list.0 as usize), LPARAM(1))
                };
                let _ = unsafe { SetFocus(Some(list)) };
            }
        }
    }
}

fn accept(window: HWND, state: &State) {
    match &state.purpose {
        Purpose::Options(options) => options.set(read_options(window)),
        Purpose::Choice { readings, chosen, .. } => {
            let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
            let index = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok();
            let Some(reading) = index.and_then(|index| readings.get(index)) else { return };
            chosen.set(Some(*reading));
        }
    }
    state.done.set(true);
    let _ = unsafe { EndDialog(window, CONVERT as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        if let Some(state) = state(window) {
            init(window, state);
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
        // 바꾸기, or a double click on a reading (LBN_DBLCLK).
        (CONVERT, 0) | (LIST, 2) => accept(window, state),
        (HANJA | GUGYEOL | SHOW_HANGUL | SHOW_BRACKET, 0) => refresh(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialogs_keep_hangul_positions_and_defaults() {
        // Hangul's 바꾸기 and 취소 sit 12 DIPs from the right edge of each dialog.
        for layout in [&OPTIONS, &CHOICE] {
            let convert = layout.controls[0];
            assert_eq!(layout.width - (convert.rect[0] + convert.rect[2]), 12);
        }
        assert_eq!(LAST.get(), Options { hanja: true, bracket: false, gugyeol: true });
        let labels: Vec<_> = OPTION_CONTROLS.iter().map(|control| control.text).collect();
        assert_eq!(labels[3..], ["한자를 한글로(&C)", "표시 방식", "한글(&H)", "漢字(한글)(&J)", "구결을 한글로(&O)"]);
    }

    /// 한글 선택하여 바꾸기's 한글 목록 is one row of tiles, as Hangul's (12-16 UI Automation: the
    /// list at 27,112 296×49 in the window, its items 36×33 at 31,120 and 67,120).
    #[test]
    fn the_readings_are_one_row_of_hangul_tiles() {
        let list = CHOICE_CONTROLS.iter().find(|control| control.id == LIST).unwrap();
        assert!(matches!(list.kind, Kind::TileList));
        assert_eq!(list.rect[2..], [296, 49]);
        assert_eq!((hd::TILE, hd::TILE_INSET), ((36, 33), (4, 8)));
        // Every tile fits the box's height, and Hangul's longest list (率, six readings) one row.
        assert!(hd::TILE_INSET.1 + hd::TILE.1 <= list.rect[3]);
        assert!(6 * hd::TILE.0 <= list.rect[2] - 2 * hd::TILE_INSET.0);
        // The first tile sits where Hangul's does: the window's list is 1 and 31 pixels from the
        // layout's (its border and title bar), and Hangul's first item is 4 and 8 pixels in.
        assert_eq!((list.rect[0] + 1 + hd::TILE_INSET.0, list.rect[1] + 31 + hd::TILE_INSET.1), (31, 120));
    }
}
