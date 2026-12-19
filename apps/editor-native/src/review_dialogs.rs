//! The small 검토 dialogs: 사용자 이름 변경, 변경 추적 보호 암호 설정 and 변경/해제, the password asked
//! for when a protected document stops recording, 새 버전으로 저장, and 문서 비교's two files.

use std::cell::RefCell;
use std::path::PathBuf;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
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
const FIRST: u16 = 3300;
const SECOND: u16 = 3301;
const THIRD: u16 = 3302;
const STATUS: u16 = 3310;
const CHANGE: u16 = 3311;
const RELEASE: u16 = 3312;
const LOCK: u16 = 3313;
const BROWSE_FIRST: u16 = 3314;
const BROWSE_SECOND: u16 = 3315;
const SWAP: u16 = 3316;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const EM_SETPASSWORDCHAR: u32 = 0x00CC;
const EN_CHANGE: u16 = 0x0300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Name,
    SetPassword,
    ChangePassword,
    AskPassword,
    NewVersion,
    Compare,
}

static NAME: Layout = Layout { width: 400, height: 92, controls: &NAME_CONTROLS, decor: &[] };
static NAME_CONTROLS: [Control; 4] = [
    c(ACCEPT, Kind::DefaultButton, [306, 14, 82, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [306, 46, 82, 26], "취소"),
    c(0, Kind::LabelRight, [12, 20, 78, 20], "사용자 이름"),
    field(FIRST, [96, 18, 196, 22], ""),
];

static SET: Layout = Layout { width: 470, height: 176, controls: &SET_CONTROLS, decor: &[] };
static SET_CONTROLS: [Control; 8] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [16, 20, 100, 20], "문서 암호"),
    field(FIRST, [124, 18, 232, 22], ""),
    c(0, Kind::LabelRight, [16, 52, 100, 20], "암호 확인"),
    field(SECOND, [124, 50, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 88, 440, 20], ""),
    c(0, Kind::Status, [16, 114, 440, 50],
        "암호를 잊어버리면 변경 내용 추적을 끄거나 암호를 바꿀 수 없습니다."),
];

static CHANGE_FORM: Layout = Layout { width: 470, height: 190, controls: &CHANGE_CONTROLS, decor: &[] };
static CHANGE_CONTROLS: [Control; 11] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(CHANGE, Kind::Radio, [20, 14, 120, 20], "암호 변경(&C)"),
    c(RELEASE, Kind::Radio, [150, 14, 120, 20], "암호 해제(&R)"),
    c(0, Kind::LabelRight, [16, 50, 100, 20], "현재 암호"),
    field(FIRST, [124, 48, 232, 22], ""),
    c(0, Kind::LabelRight, [16, 82, 100, 20], "새 암호"),
    field(SECOND, [124, 80, 232, 22], ""),
    c(0, Kind::LabelRight, [16, 114, 100, 20], "암호 확인"),
    field(THIRD, [124, 112, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 150, 440, 20], ""),
];

static ASK: Layout = Layout { width: 470, height: 100, controls: &ASK_CONTROLS, decor: &[] };
static ASK_CONTROLS: [Control; 5] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [16, 20, 100, 20], "보호 암호"),
    field(FIRST, [124, 18, 232, 22], ""),
    c(STATUS, Kind::Status, [16, 60, 340, 20], ""),
];

static VERSION: Layout = Layout { width: 470, height: 178, controls: &VERSION_CONTROLS, decor: &[] };
static VERSION_CONTROLS: [Control; 9] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [8, 20, 60, 20], "날짜"),
    c(STATUS, Kind::Label, [76, 20, 280, 20], ""),
    c(0, Kind::LabelRight, [8, 52, 60, 20], "지은이"),
    field(FIRST, [76, 50, 280, 22], ""),
    c(0, Kind::LabelRight, [8, 84, 60, 20], "설명"),
    field(SECOND, [76, 82, 280, 22], ""),
    c(LOCK, Kind::Check, [76, 120, 200, 20], "버전 정보 잠그기(&L)"),
];

static COMPARE: Layout = Layout { width: 560, height: 150, controls: &COMPARE_CONTROLS, decor: &[] };
static COMPARE_CONTROLS: [Control; 10] = [
    c(ACCEPT, Kind::DefaultButton, [462, 14, 86, 26], "비교(&D)"),
    c(CANCEL, Kind::Button, [462, 46, 86, 26], "취소"),
    c(0, Kind::LabelRight, [8, 20, 84, 20], "원본 문서"),
    field(FIRST, [98, 18, 290, 22], ""),
    c(BROWSE_FIRST, Kind::Button, [394, 16, 56, 26], "열기..."),
    c(0, Kind::LabelRight, [8, 54, 84, 20], "수정한 문서"),
    field(SECOND, [98, 52, 290, 22], ""),
    c(BROWSE_SECOND, Kind::Button, [394, 50, 56, 26], "열기..."),
    c(SWAP, Kind::Button, [98, 86, 110, 26], "서로 바꾸기(&W)"),
    c(STATUS, Kind::Status, [16, 122, 530, 20], ""),
];

impl Form {
    fn layout(self) -> &'static Layout {
        match self {
            Form::Name => &NAME,
            Form::SetPassword => &SET,
            Form::ChangePassword => &CHANGE_FORM,
            Form::AskPassword => &ASK,
            Form::NewVersion => &VERSION,
            Form::Compare => &COMPARE,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Form::Name => "사용자 이름 변경",
            Form::SetPassword => "변경 추적 보호 암호 설정",
            Form::ChangePassword => "변경 추적 보호 암호 변경/해제",
            Form::AskPassword => "변경 추적 보호 암호",
            Form::NewVersion => "새 버전으로 저장",
            Form::Compare => "문서 비교",
        }
    }

    fn fields(self) -> &'static [u16] {
        match self {
            Form::Name | Form::AskPassword => &[FIRST],
            Form::SetPassword | Form::NewVersion | Form::Compare => &[FIRST, SECOND],
            Form::ChangePassword => &[FIRST, SECOND, THIRD],
        }
    }

    fn hides_text(self) -> bool {
        matches!(self, Form::SetPassword | Form::ChangePassword | Form::AskPassword)
    }

    /// Why the typed values cannot be accepted yet, if they cannot. `release` is 암호 해제.
    fn problem(self, values: &[String], release: bool) -> Option<&'static str> {
        let new_password = |first: &str, second: &str| {
            if first.chars().count() < 5 {
                Some("암호는 5자 이상 입력하세요.")
            } else if first != second {
                Some("암호 확인에 같은 암호를 한 번 더 입력하세요.")
            } else {
                None
            }
        };
        match self {
            Form::Name => values[0].trim().is_empty().then_some("사용자 이름을 입력하세요."),
            Form::SetPassword => new_password(&values[0], &values[1]),
            Form::ChangePassword if values[0].is_empty() => Some("현재 암호를 입력하세요."),
            Form::ChangePassword if release => None,
            Form::ChangePassword => new_password(&values[1], &values[2]),
            Form::AskPassword => values[0].is_empty().then_some("암호를 입력하세요."),
            Form::NewVersion => None,
            Form::Compare => values[..2].iter().any(|value| value.trim().is_empty()).then_some("비교할 두 문서를 고르세요."),
        }
    }
}

struct State {
    form: Form,
    start: Vec<String>,
    /// The line 새 버전으로 저장 shows as its date.
    note: String,
    result: RefCell<Option<(Vec<String>, bool)>>,
}

fn run(owner: HWND, form: Form, start: Vec<String>, note: String) -> Option<(Vec<String>, bool)> {
    let state = State { form, start, note, result: RefCell::new(None) };
    let template = hd::template(form.title(), form.layout());
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

/// 사용자 이름 변경.
pub(crate) fn change_author(owner: HWND, name: &str) -> Option<String> {
    run(owner, Form::Name, vec![name.to_owned()], String::new()).map(|(values, _)| values[0].trim().to_owned())
}

/// 변경 추적 보호 암호 설정: the new password.
pub(crate) fn set_password(owner: HWND) -> Option<String> {
    run(owner, Form::SetPassword, Vec::new(), String::new()).map(|(mut values, _)| values.swap_remove(0))
}

/// 변경 추적 보호 암호 변경/해제: the current password and the new one, `None` for 해제.
pub(crate) fn change_password(owner: HWND) -> Option<(String, Option<String>)> {
    run(owner, Form::ChangePassword, Vec::new(), String::new()).map(|(mut values, release)| {
        let new = values.swap_remove(1);
        (values.swap_remove(0), (!release).then_some(new))
    })
}

/// Asks for the protection password.
pub(crate) fn ask_password(owner: HWND) -> Option<String> {
    run(owner, Form::AskPassword, Vec::new(), String::new()).map(|(mut values, _)| values.swap_remove(0))
}

/// 새 버전으로 저장: the author, the description and 버전 정보 잠그기.
pub(crate) fn new_version(owner: HWND, when: &str, author: &str) -> Option<(String, String, bool)> {
    run(owner, Form::NewVersion, vec![author.to_owned()], when.to_owned()).map(|(mut values, locked)| {
        let description = values.swap_remove(1);
        (values.swap_remove(0), description, locked)
    })
}

/// 문서 비교: the original and the changed document.
pub(crate) fn documents_to_compare(owner: HWND, original: &str, changed: &str) -> Option<(PathBuf, PathBuf)> {
    run(owner, Form::Compare, vec![original.to_owned(), changed.to_owned()], String::new())
        .map(|(values, _)| (PathBuf::from(values[0].trim()), PathBuf::from(values[1].trim())))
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

fn enable(window: HWND, id: u16, enabled: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, enabled) };
        // Buttons are painted by hand, so they are redrawn when they change state.
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
    }
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn values(window: HWND, form: Form) -> Vec<String> {
    form.fields().iter().map(|id| text(window, *id)).collect()
}

fn refresh(window: HWND, form: Form) {
    let release = form == Form::ChangePassword && checked(window, RELEASE);
    if form == Form::ChangePassword {
        enable(window, SECOND, !release);
        enable(window, THIRD, !release);
    }
    let problem = form.problem(&values(window, form), release);
    enable(window, ACCEPT, problem.is_none());
    if form != Form::NewVersion && form != Form::Name {
        set_text(window, STATUS, problem.unwrap_or(""));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, state.form.layout());
        for (index, id) in state.form.fields().iter().enumerate() {
            if state.form.hides_text()
                && let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(*id)) }
            {
                unsafe { SendMessageW(control, EM_SETPASSWORDCHAR, Some(WPARAM(usize::from(b'*'))), None) };
            }
            if let Some(start) = state.start.get(index) {
                set_text(window, *id, start);
            }
        }
        if state.form == Form::ChangePassword {
            let _ = unsafe { CheckRadioButton(window, i32::from(CHANGE), i32::from(RELEASE), i32::from(CHANGE)) };
        }
        if state.form == Form::NewVersion {
            set_text(window, STATUS, &state.note);
            let _ = unsafe { CheckDlgButton(window, i32::from(LOCK), DLG_BUTTON_CHECK_STATE(0)) };
        }
        refresh(window, state.form);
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
            let release = state.form == Form::ChangePassword && checked(window, RELEASE);
            let locked = state.form == Form::NewVersion && checked(window, LOCK);
            let typed = values(window, state.form);
            if state.form.problem(&typed, release).is_none() {
                *state.result.borrow_mut() = Some((typed, release || locked));
                let _ = unsafe { EndDialog(window, ACCEPT as isize) };
            }
        }
        (CHANGE | RELEASE, 0) => refresh(window, state.form),
        (id @ (BROWSE_FIRST | BROWSE_SECOND), 0) => {
            if let Ok(Some(path)) = crate::file_dialog::open_document_to_insert(window) {
                set_text(window, if id == BROWSE_FIRST { FIRST } else { SECOND }, &path.to_string_lossy());
                refresh(window, state.form);
            }
        }
        (SWAP, 0) => {
            let (first, second) = (text(window, FIRST), text(window, SECOND));
            set_text(window, FIRST, &second);
            set_text(window, SECOND, &first);
            refresh(window, state.form);
        }
        (id, EN_CHANGE) if state.form.fields().contains(&id) => refresh(window, state.form),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::Form;

    #[test]
    fn a_password_needs_five_letters_twice_and_release_only_the_current_one() {
        let values = |list: &[&str]| list.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>();
        assert!(Form::SetPassword.problem(&values(&["abcd", "abcd"]), false).is_some());
        assert!(Form::SetPassword.problem(&values(&["abcde", "abcde"]), false).is_none());
        assert!(Form::ChangePassword.problem(&values(&["old", "", ""]), true).is_none());
        assert!(Form::ChangePassword.problem(&values(&["old", "", ""]), false).is_some());
    }
}
