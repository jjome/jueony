//! 상용구 dialog: the saved phrases, with 넣기, 등록 (from the 준말 and 본말 fields, the 본말
//! starting as the selection) and 지우기.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};
use crate::phrases::{self, Phrase};

const INSERT: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 2200;
const SHORT: u16 = 2201;
const TEXT: u16 = 2202;
const ADD: u16 = 2203;
const REMOVE: u16 = 2204;
const STATUS: u16 = 2205;
const SHORT_LABEL: u16 = 2206;
const TEXT_LABEL: u16 = 2207;
const HEADING: u16 = 2208;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 470, height: 318, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 12] = [
    c(INSERT, Kind::DefaultButton, [378, 14, 80, 26], "넣기(&D)"),
    c(ADD, Kind::Button, [378, 48, 80, 26], "등록(&A)"),
    c(REMOVE, Kind::Button, [378, 82, 80, 26], "지우기(&R)"),
    c(CLOSE, Kind::Button, [378, 116, 80, 26], "닫기"),
    c(HEADING, Kind::Section, [16, 14, 350, 16], "상용구 목록"),
    c(LIST, Kind::List, [18, 38, 346, 168], ""),
    c(SHORT_LABEL, Kind::LabelRight, [8, 222, 56, 20], "준말"),
    field(SHORT, [68, 222, 120, 20], ""),
    c(TEXT_LABEL, Kind::LabelRight, [8, 254, 56, 20], "본말"),
    field(TEXT, [68, 254, 296, 20], ""),
    c(0, Kind::Label, [16, 288, 60, 20], ""),
    c(STATUS, Kind::Status, [68, 288, 390, 20], ""),
];

struct State {
    /// 빠른 교정 내용 instead of 상용구: 틀린 말 → 맞는 말, nothing to put in.
    corrections: bool,
    selection: String,
    phrases: RefCell<Vec<Phrase>>,
    insert: RefCell<Option<String>>,
}

/// Shows 상용구; returns the text to put at the caret when 넣기 is chosen.
pub(crate) fn choose_phrase(owner: HWND, selection: &str) -> Option<String> {
    let state = State { corrections: false, selection: selection.to_owned(), phrases: RefCell::new(phrases::load()), insert: RefCell::new(None) };
    run(owner, &state, "상용구");
    state.insert.into_inner()
}

/// Shows 빠른 교정 내용: the 틀린 말 → 맞는 말 pairs applied after a typed space.
pub(crate) fn edit_corrections(owner: HWND) {
    let state = State { corrections: true, selection: String::new(), phrases: RefCell::new(phrases::load_corrections()), insert: RefCell::new(None) };
    run(owner, &state, "빠른 교정 내용");
}

fn run(owner: HWND, state: &State, title: &str) {
    let template = hd::template(title, &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const State) as isize),
        )
    };
}

fn store(state: &State) -> bool {
    if state.corrections { phrases::save_corrections(&state.phrases.borrow()) } else { phrases::save(&state.phrases.borrow()) }
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn selected(window: HWND) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn fill(window: HWND, state: &State, select: Option<usize>) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for phrase in state.phrases.borrow().iter() {
        let first_line = phrase.text.lines().next().unwrap_or("").replace('\t', " ");
        let wide: Vec<u16> = format!("{}\t{}", phrase.short, first_line).encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if let Some(index) = select.filter(|index| *index < state.phrases.borrow().len()) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            fill(window, state, Some(0));
            set_text(window, TEXT, &state.selection);
            let hint = if state.corrections {
                set_text(window, HEADING, "빠른 교정 사용자 사전");
                set_text(window, SHORT_LABEL, "틀린 말");
                set_text(window, TEXT_LABEL, "맞는 말");
                // Nothing is put in from here; corrections apply as you type.
                if let Ok(insert) = unsafe { GetDlgItem(Some(window), i32::from(INSERT)) } {
                    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::ShowWindow(insert, windows::Win32::UI::WindowsAndMessaging::SW_HIDE) };
                }
                "틀린 말 뒤에 띄어쓰기를 하면 맞는 말로 바뀝니다."
            } else if state.phrases.borrow().is_empty() {
                "준말과 본말을 적고 등록하세요. 본문에서 준말 뒤에 Alt+I를 누르면 본말로 바뀝니다."
            } else {
                "본문에서 준말 뒤에 Alt+I를 누르면 본말로 바뀝니다."
            };
            set_text(window, STATUS, hint);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        // 넣기, or a double click on a phrase (LBN_DBLCLK).
        (INSERT, 0) | (LIST, 2) if !state.corrections => {
            let chosen = selected(window).and_then(|index| state.phrases.borrow().get(index).map(|phrase| phrase.text.clone()));
            match chosen {
                Some(text) => {
                    *state.insert.borrow_mut() = Some(text);
                    let _ = unsafe { EndDialog(window, INSERT as isize) };
                }
                None => set_text(window, STATUS, "넣을 상용구를 목록에서 고르세요."),
            }
        }
        (ADD, 0) => {
            let (short, body) = (text(window, SHORT).trim().to_owned(), text(window, TEXT));
            if short.is_empty() || short.chars().any(char::is_whitespace) || body.is_empty() {
                set_text(window, STATUS, if state.corrections { "띄어쓰기 없는 틀린 말과 맞는 말을 모두 적으세요." } else { "띄어쓰기 없는 준말과 본말을 모두 적으세요." });
            } else if !state.corrections && short.chars().count() > crate::phrase_register_dialog::SHORT_LIMIT {
                // Hangul's 준말 hold up to ten letters.
                set_text(window, STATUS, "준말은 10글자까지 적을 수 있습니다.");
            } else {
                phrases::upsert(&mut state.phrases.borrow_mut(), &short, &body);
                let saved = store(state);
                let index = state.phrases.borrow().iter().position(|phrase| phrase.short == short);
                fill(window, state, index);
                set_text(window, STATUS, if saved { "등록했습니다." } else { "저장하지 못했습니다." });
            }
        }
        (REMOVE, 0) => {
            if let Some(index) = selected(window).filter(|index| *index < state.phrases.borrow().len()) {
                state.phrases.borrow_mut().remove(index);
                let saved = store(state);
                fill(window, state, Some(index.saturating_sub(1)));
                set_text(window, STATUS, if saved { "지웠습니다." } else { "저장하지 못했습니다." });
            }
        }
        // LBN_SELCHANGE: show the chosen phrase in the fields.
        (LIST, 1) => {
            if let Some(phrase) = selected(window).and_then(|index| state.phrases.borrow().get(index).cloned()) {
                set_text(window, SHORT, &phrase.short);
                set_text(window, TEXT, &phrase.text);
            }
        }
        _ => return 0,
    }
    1
}
