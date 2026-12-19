//! Hangul's 개인 정보 보호 password dialogs: setting the password before the first 보호하기,
//! typing it for 보호 해제, and changing it.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const ACCEPT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FIRST: u16 = 2800;
const SECOND: u16 = 2801;
const THIRD: u16 = 2802;
const STATUS: u16 = 2810;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const EM_SETPASSWORDCHAR: u32 = 0x00CC;
const EN_CHANGE: u16 = 0x0300;

/// Which password dialog to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// 개인 정보 보호 암호 설정: the password twice.
    Set,
    /// 개인 정보 보호 해제: the password once.
    Release,
    /// The password of the details already protected, before protecting more with it.
    Confirm,
    /// 개인 정보 보호 암호 변경: the current password, then the new one twice.
    Change,
}

static SET_LAYOUT: Layout = Layout { width: 470, height: 196, controls: &SET_CONTROLS, decor: &[] };
static SET_CONTROLS: [Control; 8] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [16, 20, 100, 20], "보호 암호 설정"),
    field(FIRST, [124, 18, 232, 22], ""),
    c(0, Kind::LabelRight, [16, 52, 100, 20], "암호 확인"),
    field(SECOND, [124, 50, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 90, 440, 20], "암호는 5자 이상 입력하세요."),
    c(0, Kind::Status, [16, 120, 440, 60],
        "설정한 암호는 반드시 기억해야 합니다.\n암호를 잊어버리면 [개인 정보 보호]를 사용해 감춘 정보를 다시 볼 수 없습니다."),
];

static RELEASE_LAYOUT: Layout = Layout { width: 470, height: 120, controls: &RELEASE_CONTROLS, decor: &[] };
static RELEASE_CONTROLS: [Control; 5] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "해제(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [16, 20, 100, 20], "보호 암호"),
    field(FIRST, [124, 18, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 60, 440, 40], "개인 정보를 보호할 때 설정한 암호를 입력하세요."),
];

static CONFIRM_LAYOUT: Layout = Layout { width: 470, height: 120, controls: &CONFIRM_CONTROLS, decor: &[] };
static CONFIRM_CONTROLS: [Control; 5] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [16, 20, 100, 20], "보호 암호"),
    field(FIRST, [124, 18, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 60, 440, 40], "이 문서의 개인 정보를 보호할 때 설정한 암호를 입력하세요."),
];

static CHANGE_LAYOUT: Layout = Layout { width: 470, height: 196, controls: &CHANGE_CONTROLS, decor: &[] };
static CHANGE_CONTROLS: [Control; 9] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "변경(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [16, 20, 100, 20], "현재 암호"),
    field(FIRST, [124, 18, 232, 22], ""),
    c(0, Kind::LabelRight, [16, 52, 100, 20], "새 암호"),
    field(SECOND, [124, 50, 232, 22], ""),
    c(0, Kind::LabelRight, [16, 84, 100, 20], "암호 확인"),
    field(THIRD, [124, 82, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 122, 440, 40], "새 암호는 5자 이상 입력하세요."),
];

struct State {
    mode: Mode,
    result: RefCell<Option<Vec<String>>>,
}

impl Mode {
    fn layout(self) -> &'static Layout {
        match self {
            Mode::Set => &SET_LAYOUT,
            Mode::Release => &RELEASE_LAYOUT,
            Mode::Confirm => &CONFIRM_LAYOUT,
            Mode::Change => &CHANGE_LAYOUT,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Mode::Set => "개인 정보 보호 암호 설정",
            Mode::Release => "개인 정보 보호 해제",
            Mode::Confirm => "개인 정보 보호 암호 확인",
            Mode::Change => "개인 정보 보호 암호 변경",
        }
    }

    fn fields(self) -> &'static [u16] {
        match self {
            Mode::Set => &[FIRST, SECOND],
            Mode::Release | Mode::Confirm => &[FIRST],
            Mode::Change => &[FIRST, SECOND, THIRD],
        }
    }

    /// Why the typed values cannot be accepted yet, if they cannot.
    fn problem(self, values: &[String]) -> Option<&'static str> {
        match self {
            Mode::Set => crate::privacy::password_problem(&values[0], &values[1]),
            Mode::Release | Mode::Confirm => values[0].is_empty().then_some("개인 정보를 보호할 때 설정한 암호를 입력하세요."),
            Mode::Change if values[0].is_empty() => Some("현재 암호를 입력하세요."),
            Mode::Change => crate::privacy::password_problem(&values[1], &values[2]),
        }
    }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

/// Shows the password dialog for `mode`; returns the typed fields in order when accepted.
pub(crate) fn ask(owner: HWND, mode: Mode) -> Option<Vec<String>> {
    let state = State { mode, result: RefCell::new(None) };
    let template = hd::template(mode.title(), mode.layout());
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

/// Greys the accept button until the fields are acceptable and says what is missing.
fn refresh(window: HWND, mode: Mode) {
    let values: Vec<String> = mode.fields().iter().map(|id| text(window, *id)).collect();
    let problem = mode.problem(&values);
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(ACCEPT)) } {
        let _ = unsafe { EnableWindow(button, problem.is_none()) };
        // The button is painted by hand, so it is redrawn when it changes state.
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(button), None, true) };
    }
    if let Ok(status) = unsafe { GetDlgItem(Some(window), i32::from(STATUS)) } {
        let line = problem.unwrap_or("");
        let wide: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(status, PCWSTR(wide.as_ptr())) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, state.mode.layout());
        for id in state.mode.fields() {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(*id)) } {
                unsafe { SendMessageW(control, EM_SETPASSWORDCHAR, Some(WPARAM(usize::from(b'*'))), None) };
            }
        }
        refresh(window, state.mode);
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
        (ACCEPT, 0) => {
            let values: Vec<String> = state.mode.fields().iter().map(|id| text(window, *id)).collect();
            if state.mode.problem(&values).is_none() {
                *state.result.borrow_mut() = Some(values);
                let _ = unsafe { EndDialog(window, ACCEPT as isize) };
            }
        }
        (id, EN_CHANGE) if state.mode.fields().contains(&id) => refresh(window, state.mode),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::Mode;

    #[test]
    fn password_dialogs_accept_only_finished_fields() {
        let values = |list: &[&str]| list.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>();
        assert!(Mode::Set.problem(&values(&["abcde", "abcde"])).is_none());
        assert!(Mode::Set.problem(&values(&["abcd", "abcd"])).is_some());
        assert!(Mode::Release.problem(&values(&[""])).is_some());
        assert!(Mode::Change.problem(&values(&["", "abcde", "abcde"])).is_some());
        assert!(Mode::Change.problem(&values(&["old", "abcde", "abcde"])).is_none());
    }
}
