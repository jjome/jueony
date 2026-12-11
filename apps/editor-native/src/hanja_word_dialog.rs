//! Hangul 2024's 한자 단어 등록 (Ctrl+Alt+F9): a Hangul word and the Hanja it is written in, and
//! 바꾸기, how 한자로 바꾸기 (F9) uses the registered words.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const REGISTER: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const HANGUL: u16 = 2201;
const HANJA: u16 = 2202;
const MODE_FIRST: u16 = 2210;
const MODE_LAST: u16 = 2212;
const CONVERT: u16 = 2220;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// EN_CHANGE
const CHANGED: u16 = 0x0300;

static LAYOUT: Layout = Layout { width: 379, height: 223, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 12] = [
    c(REGISTER, Kind::DefaultButton, [286, 11, 81, 28], "등록(&D)"),
    c(CANCEL, Kind::Button, [286, 45, 81, 28], "취소"),
    c(CONVERT, Kind::Button, [286, 93, 81, 28], "한자로(&V)..."),
    c(0, Kind::Section, [26, 21, 237, 16], "등록할 한자 단어"),
    c(0, Kind::Label, [41, 46, 27, 24], "한글"),
    field(HANGUL, [74, 49, 170, 18], ""),
    c(0, Kind::Label, [41, 76, 27, 24], "한자"),
    field(HANJA, [74, 79, 170, 18], ""),
    c(0, Kind::Section, [26, 106, 237, 16], "바꾸기"),
    c(MODE_FIRST, Kind::Radio, [41, 131, 220, 18], "등록된 단어를 참조하여 한 번 바꾸기"),
    c(MODE_FIRST + 1, Kind::Radio, [41, 155, 150, 18], "한 글자씩 연속 바꾸기"),
    c(MODE_LAST, Kind::Radio, [41, 179, 220, 18], "등록된 단어를 참조하여 연속 바꾸기"),
];

struct State {
    word: String,
    mode: Cell<u8>,
    chosen: RefCell<Option<(String, String, u8)>>,
}

/// Shows 한자 단어 등록 with `word` in both fields; returns the Hangul word, its Hanja and the
/// 바꾸기 mode when 등록 is pressed.
pub(crate) fn register(owner: HWND, word: &str, mode: u8) -> Option<(String, String, u8)> {
    let state = State { word: word.to_owned(), mode: Cell::new(mode), chosen: RefCell::new(None) };
    let template = hd::template("한자 단어 등록", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 256];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length]).trim().to_owned()
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// 등록 turns on once the 한자 field holds a word worth registering.
fn refresh(window: HWND) {
    let ready = crate::hanja_words::valid_pair(&text(window, HANGUL), &text(window, HANJA));
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(REGISTER)) } {
        let _ = unsafe { EnableWindow(button, ready) };
    }
}

/// 한자로: 한자로 바꾸기 for each syllable of the 한자 field in turn; 닫기 stops there.
fn convert(window: HWND) {
    let mut written: Vec<char> = text(window, HANJA).chars().collect();
    for index in 0..written.len() {
        if !crate::hanja::is_syllable(written[index]) || crate::hanja::candidates(written[index]).is_empty() {
            continue;
        }
        match crate::hanja_dialog::choose_hanja(window, written[index]) {
            Some((hanja, _)) => written[index] = hanja,
            None => break,
        }
    }
    set_text(window, HANJA, &written.iter().collect::<String>());
    refresh(window);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            set_text(window, HANGUL, &state.word);
            set_text(window, HANJA, &state.word);
            let mode = MODE_FIRST + u16::from(state.mode.get().min(2));
            let _ = unsafe { CheckRadioButton(window, i32::from(MODE_FIRST), i32::from(MODE_LAST), i32::from(mode)) };
        }
        refresh(window);
        return 0;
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
        (REGISTER, 0) => {
            let (hangul, hanja) = (text(window, HANGUL), text(window, HANJA));
            if crate::hanja_words::valid_pair(&hangul, &hanja) {
                let mode = (MODE_FIRST..=MODE_LAST).position(|id| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0)
                    .map_or(state.mode.get(), |index| index as u8);
                *state.chosen.borrow_mut() = Some((hangul, hanja, mode));
                let _ = unsafe { EndDialog(window, REGISTER as isize) };
            }
        }
        (CONVERT, 0) => convert(window),
        (HANGUL | HANJA, CHANGED) => refresh(window),
        _ => return 0,
    }
    1
}
