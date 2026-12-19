//! Hangul 2024's 스크립트 매크로 정의 (Alt+Shift+H) and 매크로 실행 (Alt+Shift+L) dialogs, laid out
//! from Hangul's own: the 22 slots with name, kind and shortcut. A recorded macro's kind reads 키,
//! one whose code was changed 스크립트.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field};
use crate::keyboard_macro::{MAX_REPEAT, MacroSlot, slot_shortcut};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 2501;
const NAME: u16 = 2502;
const DESCRIPTION: u16 = 2503;
const TIMES: u16 = 2504;
const SHOWN: u16 = 2505;
const DELETE: u16 = 2506;
const CODE: u16 = 2507;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// LBN_SELCHANGE and LBN_DBLCLK.
const CHANGED: u16 = 1;
const DOUBLE: u16 = 2;

static DEFINE_LAYOUT: Layout = Layout { width: 515, height: 639, controls: &DEFINE_CONTROLS, decor: &[] };

static DEFINE_CONTROLS: [Control; 11] = [
    c(OK, Kind::DefaultButton, [423, 11, 80, 28], "정의(&D)"),
    c(CANCEL, Kind::Button, [423, 45, 80, 28], "취소"),
    c(0, Kind::Label, [29, 24, 368, 24], "정의할 매크로를 선택하세요."),
    c(0, Kind::Label, [40, 54, 150, 22], "매크로 이름"),
    c(0, Kind::Label, [210, 54, 70, 22], "종류"),
    c(0, Kind::Label, [290, 54, 80, 22], "단축키"),
    c(LIST, Kind::List, [26, 78, 374, 463], ""),
    c(0, Kind::Label, [29, 546, 26, 24], "이름"),
    field(NAME, [63, 549, 330, 18], ""),
    c(0, Kind::Label, [29, 576, 26, 24], "설명"),
    field(DESCRIPTION, [63, 579, 330, 18], ""),
];

static RUN_LAYOUT: Layout = Layout { width: 518, height: 649, controls: &RUN_CONTROLS, decor: &[] };

static RUN_CONTROLS: [Control; 15] = [
    c(OK, Kind::DefaultButton, [425, 11, 80, 28], "실행(&D)"),
    c(CANCEL, Kind::Button, [425, 45, 80, 28], "취소"),
    c(CODE, Kind::Button, [425, 93, 80, 28], "코드 편집(&C)"),
    c(0, Kind::Label, [29, 24, 368, 24], "실행할 매크로를 선택하세요."),
    c(0, Kind::Label, [40, 54, 150, 22], "매크로 이름"),
    c(0, Kind::Label, [210, 54, 70, 22], "종류"),
    c(0, Kind::Label, [290, 54, 80, 22], "단축키"),
    c(LIST, Kind::List, [26, 78, 374, 440], ""),
    c(0, Kind::Label, [29, 526, 88, 24], "매크로 반복 횟수"),
    field(TIMES, [122, 529, 62, 18], ""),
    c(TIMES + SPIN, Kind::Spin, [210, 525, 15, 25], ""),
    c(0, Kind::Label, [29, 556, 40, 24], "설명"),
    c(SHOWN, Kind::Label, [122, 556, 276, 40], ""),
    c(DELETE, Kind::Button, [29, 606, 70, 26], "지우기(&E)"),
    c(0, Kind::Label, [110, 606, 290, 26], "정의를 끝낼 때는 Alt+Shift+X를 누릅니다."),
];

struct State {
    slots: Vec<MacroSlot>,
    run: bool,
    chosen: RefCell<Option<MacroChoice>>,
    selected: Cell<usize>,
}

/// What a macro dialog chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MacroChoice {
    /// 정의: record into this slot, with its name and description.
    Define { slot: usize, name: String, description: String },
    /// 실행: play this slot so many times.
    Run { slot: usize, times: u32 },
    /// 지우기: empty this slot.
    Delete { slot: usize },
    /// 코드 편집: show this slot's macro as a script.
    EditCode { slot: usize },
}

/// 스크립트 매크로 정의.
pub(crate) fn define(owner: HWND, slots: Vec<MacroSlot>) -> Option<MacroChoice> {
    show(owner, slots, false)
}

/// 매크로 실행.
pub(crate) fn run(owner: HWND, slots: Vec<MacroSlot>) -> Option<MacroChoice> {
    show(owner, slots, true)
}

fn show(owner: HWND, slots: Vec<MacroSlot>, run: bool) -> Option<MacroChoice> {
    let first = if run { slots.iter().position(|slot| !slot.is_empty()).unwrap_or(0) } else { 0 };
    let state = State { slots, run, chosen: RefCell::new(None), selected: Cell::new(first) };
    let (title, layout) = if run { ("매크로 실행", &RUN_LAYOUT) } else { ("스크립트 매크로 정의", &DEFINE_LAYOUT) };
    let template = hd::template(title, layout);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
}

/// A list row: name, kind and shortcut in three columns.
pub(crate) fn row(index: usize, slot: &MacroSlot) -> String {
    let kind = match (slot.is_empty(), &slot.script) {
        (true, _) => "",
        (_, Some(_)) => "스크립트",
        _ => "키",
    };
    format!("{}\t{kind}\t{}", slot.name, slot_shortcut(index))
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 512];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length]).trim().to_owned()
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

/// Shows the chosen slot: its name and description, and whether it can run.
fn show_selected(window: HWND, state: &State) {
    let index = state.selected.get();
    let Some(slot) = state.slots.get(index) else { return };
    if state.run {
        set_text(window, SHOWN, &slot.description);
        enable(window, OK, !slot.is_empty());
        enable(window, DELETE, !slot.is_empty());
        enable(window, CODE, !slot.is_empty());
    } else {
        let name = if slot.name.is_empty() { format!("매크로 {}", index + 1) } else { slot.name.clone() };
        set_text(window, NAME, &name);
        set_text(window, DESCRIPTION, &slot.description);
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = state(window) else { return 0 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, if state.run { &RUN_LAYOUT } else { &DEFINE_LAYOUT });
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
            for (index, slot) in state.slots.iter().enumerate() {
                let wide: Vec<u16> = row(index, slot).encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(state.selected.get())), None) };
        }
        if state.run {
            set_text(window, TIMES, "1");
        }
        show_selected(window, state);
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
    let slot = state.selected.get();
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (OK, 0) | (LIST, DOUBLE) => {
            let choice = if state.run {
                let times = text(window, TIMES).parse::<u32>().ok().filter(|times| (1..=MAX_REPEAT).contains(times));
                match (times, state.slots.get(slot).is_some_and(|slot| !slot.is_empty())) {
                    (Some(times), true) => Some(MacroChoice::Run { slot, times }),
                    _ => None,
                }
            } else {
                Some(MacroChoice::Define { slot, name: text(window, NAME), description: text(window, DESCRIPTION) })
            };
            if let Some(choice) = choice {
                *state.chosen.borrow_mut() = Some(choice);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (DELETE, 0) if state.run => {
            *state.chosen.borrow_mut() = Some(MacroChoice::Delete { slot });
            let _ = unsafe { EndDialog(window, OK as isize) };
        }
        (CODE, 0) if state.run && state.slots.get(slot).is_some_and(|slot| !slot.is_empty()) => {
            *state.chosen.borrow_mut() = Some(MacroChoice::EditCode { slot });
            let _ = unsafe { EndDialog(window, OK as isize) };
        }
        (LIST, CHANGED) => {
            if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
                if let Ok(index) = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0) {
                    state.selected.set(index);
                    show_selected(window, state);
                }
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::row;
    use crate::keyboard_macro::{MacroKey, MacroSlot};

    #[test]
    fn rows_show_name_kind_and_shortcut() {
        assert_eq!(row(0, &MacroSlot::default()), "\t\tAlt+1");
        let slot = MacroSlot { name: "인사".to_owned(), description: String::new(), keys: vec![MacroKey::default()], script: None };
        assert_eq!(row(12, &slot), "인사\t키\tAlt+Shift+2");
    }
}
