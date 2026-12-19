//! 문서 이력 관리: the versions the document keeps inside itself, with 새 버전으로 저장, 버전 설명 보기,
//! 버전 지우기, 열기, 버전 비교 and 저장할 때 자동 저장.

use std::cell::RefCell;

use jueony_editor_native::tracked_changes::KeptVersion;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, LB_ADDSTRING, LB_GETSEL,
    LB_RESETCONTENT, LB_SETSEL, MB_ICONQUESTION, MB_ICONINFORMATION, MB_OKCANCEL, MB_OK, IDOK, MessageBoxW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const CLOSE: u16 = IDCANCEL.0 as u16;
const LIST: u16 = 3400;
const NEW: u16 = 3401;
const SHOW: u16 = 3402;
const REMOVE: u16 = 3403;
const OPEN: u16 = 3404;
const COMPARE: u16 = 3405;
const AUTO: u16 = 3406;
const STATUS: u16 = 3407;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 620, height: 340, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 10] = [
    c(OPEN, Kind::DefaultButton, [508, 14, 100, 26], "열기(&D)"),
    c(COMPARE, Kind::Button, [508, 48, 100, 26], "버전 비교(&C)"),
    c(CLOSE, Kind::Button, [508, 82, 100, 26], "닫기"),
    c(NEW, Kind::Button, [18, 14, 126, 26], "새 버전으로 저장(&N)"),
    c(SHOW, Kind::Button, [150, 14, 110, 26], "버전 설명 보기(&V)"),
    c(REMOVE, Kind::Button, [266, 14, 100, 26], "버전 지우기(&E)"),
    c(0, Kind::Section, [16, 50, 478, 16], "버전 정보  (번호 · 날짜 및 시간 · 지은이 · 설명)"),
    c(LIST, Kind::MultiList, [18, 72, 474, 196], ""),
    c(AUTO, Kind::Check, [18, 280, 300, 20], "저장할 때 자동 저장(&S)"),
    c(STATUS, Kind::Status, [18, 308, 590, 20], ""),
];

/// What the window does after the dialog closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Open(u32),
    /// Two versions, or one and the document as it is now (`None`).
    Compare(u32, Option<u32>),
}

/// What the dialog asks of the document while it is open.
pub(crate) trait Versions {
    fn list(&self) -> Vec<KeptVersion>;
    /// 새 버전으로 저장. A notice when it did not work.
    fn keep(&self, owner: HWND, auto_save: bool) -> Result<(), &'static str>;
    fn remove(&self, number: u32) -> Result<(), &'static str>;
    fn set_auto_save(&self, on: bool) -> Result<(), &'static str>;
}

struct State<'a> {
    document: &'a dyn Versions,
    shown: RefCell<Vec<KeptVersion>>,
    action: RefCell<Option<Action>>,
}

/// Shows 문서 이력 관리; returns 열기 or 버전 비교 when one is chosen.
pub(crate) fn manage(owner: HWND, document: &dyn Versions) -> Option<Action> {
    let state = State { document, shown: RefCell::new(Vec::new()), action: RefCell::new(None) };
    let template = hd::template("문서 이력 관리", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State<'_>) as isize),
        )
    };
    state.action.into_inner()
}

/// One row of the list.
fn row(version: &KeptVersion) -> String {
    format!(
        "{}{}   {}   {}   {}", version.number, if version.locked { " 🔒" } else { "" }, version.when(), version.author,
        version.description.lines().next().unwrap_or(""),
    )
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
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
    }
}

fn chosen(window: HWND, state: &State<'_>) -> Vec<u32> {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return Vec::new() };
    state.shown.borrow().iter().enumerate()
        .filter(|(index, _)| unsafe { SendMessageW(list, LB_GETSEL, Some(WPARAM(*index)), None) }.0 > 0)
        .map(|(_, version)| version.number).collect()
}

fn refresh(window: HWND, state: &State<'_>) {
    let count = chosen(window, state).len();
    enable(window, OPEN, count == 1);
    enable(window, SHOW, count == 1);
    enable(window, REMOVE, count >= 1);
    enable(window, COMPARE, count == 1 || count == 2);
}

fn fill(window: HWND, state: &State<'_>) {
    let versions = state.document.list();
    if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for version in &versions {
            let wide: Vec<u16> = row(version).encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
        if let Some(last) = versions.len().checked_sub(1) {
            unsafe { SendMessageW(list, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(last as isize))) };
        }
    }
    let auto = versions.iter().any(|version| version.auto_save);
    let _ = unsafe { CheckDlgButton(window, i32::from(AUTO), DLG_BUTTON_CHECK_STATE(u32::from(auto))) };
    if versions.is_empty() {
        set_text(window, STATUS, "[새 버전으로 저장]을 누르면 지금 내용을 문서 안에 한 버전으로 남깁니다.");
    }
    *state.shown.borrow_mut() = versions;
    refresh(window, state);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const State<'_>).as_ref() } {
            fill(window, state);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State<'_>).as_ref() }) else { return 0 };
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
    let auto = unsafe { IsDlgButtonChecked(window, i32::from(AUTO)) } == BST_CHECKED.0;
    let finish = |action: Action| {
        *state.action.borrow_mut() = Some(action);
        let _ = unsafe { EndDialog(window, OPEN as isize) };
    };
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        (NEW, 0) => match state.document.keep(window, auto) {
            Ok(()) => {
                set_text(window, STATUS, "문서를 저장하면 버전도 함께 저장됩니다.");
                fill(window, state);
            }
            Err(notice) => set_text(window, STATUS, notice),
        },
        (REMOVE, 0) => {
            let numbers = chosen(window, state);
            let locked = state.shown.borrow().iter().any(|version| version.locked && numbers.contains(&version.number));
            if locked {
                set_text(window, STATUS, "잠근 버전은 지울 수 없습니다.");
                return 1;
            }
            let answer = unsafe { MessageBoxW(Some(window), w!("선택한 버전을 지울까요?"), w!("문서 이력 관리"), MB_OKCANCEL | MB_ICONQUESTION) };
            if answer == IDOK {
                let failed = numbers.into_iter().find_map(|number| state.document.remove(number).err());
                fill(window, state);
                set_text(window, STATUS, failed.unwrap_or("버전을 지웠습니다."));
            }
        }
        (SHOW, 0) => {
            let number = chosen(window, state).first().copied();
            let text = state.shown.borrow().iter().find(|version| Some(version.number) == number).map(|version| {
                format!("날짜: {}\n지은이: {}\n설명: {}", version.when(), version.author, version.description)
            });
            if let Some(text) = text {
                let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("버전 설명 보기"), MB_OK | MB_ICONINFORMATION) };
            }
        }
        // 열기, or a double click on a version (LBN_DBLCLK).
        (OPEN, 0) | (LIST, 2) => {
            if let [number] = chosen(window, state)[..] {
                finish(Action::Open(number));
            }
        }
        (COMPARE, 0) => match chosen(window, state)[..] {
            [number] => finish(Action::Compare(number, None)),
            [first, second] => finish(Action::Compare(first, Some(second))),
            _ => {}
        },
        (AUTO, 0) => {
            if state.shown.borrow().is_empty() {
                set_text(window, STATUS, "먼저 새 버전으로 저장하세요. 그 뒤로 저장할 때마다 버전이 남습니다.");
            } else {
                set_text(window, STATUS, state.document.set_auto_save(auto).err().unwrap_or(""));
            }
        }
        (LIST, 1) => refresh(window, state),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_names_the_version_its_time_author_and_first_line() {
        let version = KeptVersion {
            number: 2, time: [2026, 12, 0, 20, 9, 5, 7, 0], author: "가나".into(), description: "첫 줄\n둘째".into(),
            locked: false, auto_save: false,
        };
        assert_eq!(row(&version), "2   2026-12-20 09:05:07   가나   첫 줄");
    }
}
