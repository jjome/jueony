use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result};

pub(super) const TITLE: &str = "자동 복구 저장 설정";
pub(super) const ENABLED: i32 = 610;
pub(super) const ENABLED_LABEL: &str = "자동 복구본 저장 사용";
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const FAILED: isize = 3;

pub(super) fn choose(owner: HWND, current: bool) -> Result<Option<bool>> {
    let mut enabled = current;
    let template = template();
    let module = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut enabled as *mut bool) as isize))
    };
    match result {
        response if response == IDOK.0 as isize => Ok(Some(enabled)),
        response if response == IDCANCEL.0 as isize => Ok(None),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let initial = unsafe { (data.0 as *const bool).as_ref() };
        let button = unsafe { GetDlgItem(Some(hwnd), ENABLED) };
        if let (Some(enabled), Ok(button)) = (initial, button) {
            unsafe {
                SetWindowLongPtrW(hwnd, STATE, data.0);
                SendMessageW(button, BM_SETCHECK, Some(WPARAM(usize::from(*enabled))), None);
            }
        } else {
            let _ = unsafe { EndDialog(hwnd, FAILED) };
        }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && word.0 == IDCANCEL.0 as usize) {
        let _ = unsafe { EndDialog(hwnd, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND || word.0 != IDOK.0 as usize {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, STATE) } as *mut bool;
    let enabled = unsafe { pointer.as_mut() };
    let checked = unsafe { GetDlgItem(Some(hwnd), ENABLED) }.ok()
        .and_then(|button| match unsafe { SendMessageW(button, BM_GETCHECK, None, None) }.0 {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        });
    let response = match (enabled, checked) {
        (Some(enabled), Some(checked)) => {
            *enabled = checked;
            IDOK.0 as isize
        }
        _ => FAILED,
    };
    let _ = unsafe { EndDialog(hwnd, response) };
    1
}

fn template() -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const STATIC: u16 = 0x82;
    let fields = [
        (ENABLED as u16, BUTTON, [10, 10, 210, 15], WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, ENABLED_LABEL),
        (u16::MAX, STATIC, [10, 29, 210, 12], 0, "이 창과 이후 실행에 적용됩니다."),
        (IDOK.0 as u16, BUTTON, [106, 52, 53, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "확인"),
        (IDCANCEL.0 as u16, BUTTON, [167, 52, 53, 16], WS_TABSTOP.0, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 230, 78, 0, 0];
    units.extend(TITLE.encode_utf16().chain([0, 9]));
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
