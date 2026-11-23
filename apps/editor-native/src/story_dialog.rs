use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{Error, PCWSTR, Result as WinResult, w};

const EDIT: u16 = 610;
const MESSAGE: u16 = 611;
const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const MAX_UNITS: usize = 4096;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

#[derive(Debug)]
pub(crate) enum StoryDialogError {
    InvalidOwner,
    InvalidText,
    Windows(Error),
}

impl fmt::Display for StoryDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner | Self::Windows(_) => "텍스트 편집 창을 열 수 없습니다.",
            Self::InvalidText => "한 줄의 텍스트만 편집할 수 있습니다.",
        })
    }
}

impl std::error::Error for StoryDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { Self::Windows(error) => Some(error), _ => None }
    }
}

pub(crate) fn edit_story_text(
    owner: HWND, kind: HeaderFooterKind, pages: HeaderFooterPages, original: &str,
) -> Result<Option<String>, StoryDialogError> {
    let title = match kind { HeaderFooterKind::Header => "머리말 편집", HeaderFooterKind::Footer => "꼬리말 편집" };
    let label = match pages {
        HeaderFooterPages::All => "모든 쪽에 적용되는 원본 선언 편집",
        HeaderFooterPages::Even => "짝수 쪽에 적용되는 원본 선언 편집",
        HeaderFooterPages::Odd => "홀수 쪽에 적용되는 원본 선언 편집",
    };
    edit_single_line(owner, title, label, original)
}

pub(crate) fn edit_object_caption(owner: HWND, original: &str) -> Result<Option<String>, StoryDialogError> {
    edit_single_line(owner, "개체 캡션 마지막 문단 편집", "선택한 본문 표 또는 그림에 적용", original)
}

pub(crate) fn edit_single_line(
    owner: HWND, title: &str, label: &str, original: &str,
) -> Result<Option<String>, StoryDialogError> {
    show_native_text(owner, title, label, original, false)
}

pub(crate) fn inspect_text(owner: HWND, title: &str, label: &str, text: &str) -> Result<(), StoryDialogError> {
    show_native_text(owner, title, label, text, true).map(|_| ())
}

fn show_native_text(
    owner: HWND, title: &str, label: &str, original: &str, read_only: bool,
) -> Result<Option<String>, StoryDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(StoryDialogError::InvalidOwner);
    }
    if !read_only && !valid_text(original) {
        return Err(StoryDialogError::InvalidText);
    }
    let state = DialogState {
        initial: original.encode_utf16().chain([0]).collect(), applied: RefCell::new(None), failure: Cell::new(None),
    };
    let template = native_template(title, label, read_only);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(StoryDialogError::Windows)?;
    // The DWORD-aligned template and modal state stay live through the dialog loop.
    let response = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const DialogState) as isize))
    };
    if let Some(error) = state.failure.take() {
        return Err(StoryDialogError::Windows(error));
    }
    match response {
        response if response == APPLY as isize => Ok(state.applied.into_inner()),
        response if response == CANCEL as isize => Ok(None),
        _ => Err(StoryDialogError::Windows(Error::from_thread())),
    }
}

struct DialogState {
    initial: Vec<u16>,
    applied: RefCell<Option<String>>,
    failure: Cell<Option<Error>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(data.0 as *const DialogState) };
        unsafe { SetWindowLongPtrW(window, STATE, data.0) };
        let initialized = (|| -> WinResult<()> {
            let edit = unsafe { GetDlgItem(Some(window), EDIT.into())? };
            unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_UNITS + 1)), None) };
            unsafe { SetDlgItemTextW(window, EDIT.into(), PCWSTR(state.initial.as_ptr())) }
        })();
        if let Err(error) = initialized { fail(window, state, error); }
        return 1;
    }
    if message == WM_CLOSE || message == WM_COMMAND && word.0 == usize::from(CANCEL) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || word.0 != usize::from(APPLY) {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, STATE) } as *const DialogState;
    if let Some(state) = unsafe { pointer.as_ref() } {
        if let Err(error) = apply_text(window, state) { fail(window, state, error); }
    }
    1
}

fn apply_text(window: HWND, state: &DialogState) -> WinResult<()> {
    let edit = unsafe { GetDlgItem(Some(window), EDIT.into())? };
    let length = unsafe { GetWindowTextLengthW(edit) } as usize;
    if length <= MAX_UNITS {
        let mut units = vec![0; length + 1];
        let read = unsafe { GetWindowTextW(edit, &mut units) } as usize;
        if read == length {
            if let Ok(value) = String::from_utf16(&units[..read]) {
                if valid_text(&value) {
                    state.applied.replace(Some(value));
                    return unsafe { EndDialog(window, APPLY as isize) };
                }
            }
        }
    }
    unsafe { SetDlgItemTextW(window, MESSAGE.into(), w!("한 줄의 일반 텍스트를 입력하세요.")) }
}

fn valid_text(value: &str) -> bool {
    value.encode_utf16().count() <= MAX_UNITS && !value.chars().any(char::is_control)
}

#[cfg(test)]
pub(crate) unsafe extern "system" fn apply_sample_story(owner: HWND, _: u32, timer: usize, _: u32) {
    apply_sample_story_text(owner, timer, w!("가새 머리말📝다"), APPLY);
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) unsafe extern "system" fn apply_sample_footer(owner: HWND, _: u32, timer: usize, _: u32) {
    apply_sample_story_text(owner, timer, w!("꼬리 새📝로"), APPLY);
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) unsafe extern "system" fn cancel_sample_story(owner: HWND, _: u32, timer: usize, _: u32) {
    apply_sample_story_text(owner, timer, w!("취소할 한글📝"), CANCEL);
}

#[cfg(test)]
fn apply_sample_story_text(owner: HWND, timer: usize, replacement: PCWSTR, button: u16) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GetWindow, KillTimer, PostQuitMessage};

    thread_local! { static ATTEMPTS: Cell<u32> = const { Cell::new(0) }; }
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&dialog| dialog != owner);
    let Some(dialog) = popup.filter(|&dialog| unsafe { GetDlgItem(Some(dialog), EDIT.into()) }.is_ok()) else {
        let attempts = ATTEMPTS.with(|n| { let count = n.get() + 1; n.set(count); count });
        if attempts >= 160 {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if let Some(popup) = popup {
                unsafe { SendMessageW(popup, WM_CLOSE, None, None) };
            } else {
                unsafe { PostQuitMessage(1) };
            }
        }
        return;
    };
    let _ = unsafe { KillTimer(Some(owner), timer) };
    unsafe {
        let _ = SetDlgItemTextW(dialog, EDIT.into(), replacement);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.into())), Some(LPARAM(0)));
        let state = GetWindowLongPtrW(dialog, STATE) as *const DialogState;
        if state.as_ref().is_some_and(|state| state.applied.borrow().is_none()) {
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(CANCEL.into())), Some(LPARAM(0)));
        }
    }
}

fn fail(window: HWND, state: &DialogState, error: Error) {
    state.failure.set(Some(error));
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn native_template(title: &str, label: &str, read_only: bool) -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const FIELD: u16 = 0x81;
    const STATIC: u16 = 0x82;
    let (height, fields) = if read_only {
        (144, vec![
            (CANCEL, BUTTON, [230, 115, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
            (u16::MAX, STATIC, [10, 12, 282, 20], 0, label),
            (EDIT, FIELD, [10, 36, 282, 72], WS_TABSTOP.0 | WS_BORDER.0
                | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32, ""),
        ])
    } else {
        (100, vec![
            (CANCEL, BUTTON, [230, 75, 62, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
            (u16::MAX, STATIC, [10, 12, 282, 12], 0, label),
            (EDIT, FIELD, [10, 29, 282, 17], WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32, ""),
            (MESSAGE, STATIC, [10, 53, 282, 14], 0, ""),
            (APPLY, BUTTON, [160, 75, 62, 16], WS_TABSTOP.0, "적용"),
        ])
    };
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 304, height, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in fields {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}
