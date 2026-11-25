use super::super::{BUTTON, BUTTON_STYLE, ControlSpec, DIALOG_STATE, EDIT, EDIT_STYLE, STATIC,
    native_template, read_name, run_native_dialog, set_text};
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        BS_DEFPUSHBUTTON, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
        WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
    },
};
use windows::core::Error;

const NAME: u16 = 105;
const STATUS: u16 = 106;
const CONFIRM: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const CONTROLS: [ControlSpec; 5] = [
    (104, STATIC, [12, 12, 368, 11], 0, "선택한 저장본의 이름"),
    (NAME, EDIT, [12, 28, 368, 16], EDIT_STYLE, ""),
    (STATUS, STATIC, [12, 49, 368, 14], 0, ""),
    (CONFIRM, BUTTON, [230, 69, 72, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "이름 저장"),
    (CANCEL, BUTTON, [308, 69, 72, 16], BUTTON_STYLE, "취소"),
];

pub(super) fn prompt(owner: HWND) -> windows::core::Result<Option<String>> {
    let state = RefCell::new(None::<String>);
    let template = native_template("저장 버전에 이름 붙이기", 96, &CONTROLS);
    match unsafe { run_native_dialog(owner, &template, Some(dialog_proc), &state)? } {
        result if result == CONFIRM as isize => Ok(state.into_inner()),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        return 1;
    }
    if message == WM_CLOSE || message == WM_COMMAND && word.0 == CANCEL as usize {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || word.0 != CONFIRM as usize {
        return 0;
    }
    let state = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) };
    let Some(state) = (unsafe { (state as *const RefCell<Option<String>>).as_ref() }) else { return 0 };
    match read_name(window, NAME) {
        Ok(Some(name)) if name.len() <= 120 && !name.trim().is_empty() && !name.chars().any(char::is_control) => {
            state.replace(Some(name));
            let _ = unsafe { EndDialog(window, CONFIRM as isize) };
        }
        _ => {
            let _ = set_text(window, STATUS, "빈 이름이나 제어 문자는 쓸 수 없습니다. 최대 120바이트입니다.");
        }
    }
    1
}
