//! 현재 탭으로's save question, as Hangul 2024 asks it (12-19): a box titled 하이퍼링크 with a
//! warning sign, `main0.hwpx를 저장할까요?` and the buttons 저장 (Y), 저장 안 함 (N) and 취소 (C),
//! the focus on 저장.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW, EndDialog, GetDlgItem,
    IDCANCEL, IDI_WARNING, IDNO, IDYES, LoadIconW, MESSAGEBOX_RESULT, SendMessageW, SetDlgItemTextW, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG, WS_CAPTION, WS_CHILD, WS_GROUP, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const TITLE: &str = "하이퍼링크";
const ICON: u16 = 5281;
const QUESTION: u16 = 5282;
const BUTTON: u16 = 0x80;
const STATIC: u16 = 0x82;
/// SS_ICON
const ICON_STYLE: u32 = 0x3;
const STM_SETICON: u32 = 0x0170;

/// The box's controls in dialog units: (ID, class, bounds, style, text).
fn controls() -> [(u16, u16, [i16; 4], u32, &'static str); 5] {
    let button = WS_TABSTOP.0 | BS_PUSHBUTTON as u32;
    [
        (ICON, STATIC, [12, 10, 20, 20], ICON_STYLE, ""),
        (QUESTION, STATIC, [40, 16, 132, 10], 0, ""),
        (IDYES.0 as u16, BUTTON, [14, 39, 48, 14], WS_GROUP.0 | WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "저장(&Y)"),
        (IDNO.0 as u16, BUTTON, [66, 39, 52, 14], button, "저장 안 함(&N)"),
        (IDCANCEL.0 as u16, BUTTON, [122, 39, 48, 14], button, "취소(&C)"),
    ]
}

/// The box's in-memory dialog template.
fn template() -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let controls = controls();
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 184, 60, 0, 0];
    units.extend(TITLE.encode_utf16().chain([0, 9]));
    units.extend("맑은 고딕".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds.map(|value| value as u16));
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

/// Asks `question` over `owner`: IDYES for 저장, IDNO for 저장 안 함, IDCANCEL for 취소 (and Esc
/// or the close box), as `MessageBoxW` with MB_YESNOCANCEL answers.
pub(super) fn ask(owner: HWND, question: &str) -> MESSAGEBOX_RESULT {
    let text: Vec<u16> = question.encode_utf16().chain([0]).collect();
    let template = template();
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else { return IDCANCEL };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner), Some(dialog_proc), LPARAM(text.as_ptr() as isize))
    };
    match i32::try_from(result) {
        Ok(choice) if choice == IDYES.0 || choice == IDNO.0 => MESSAGEBOX_RESULT(choice),
        _ => IDCANCEL,
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            unsafe {
                let _ = SetDlgItemTextW(hwnd, i32::from(QUESTION), windows::core::PCWSTR(data.0 as *const u16));
                if let (Ok(icon), Ok(sign)) = (GetDlgItem(Some(hwnd), i32::from(ICON)), LoadIconW(None, IDI_WARNING)) {
                    SendMessageW(icon, STM_SETICON, Some(WPARAM(sign.0 as usize)), None);
                }
                // 저장 takes the focus, as in Hangul.
                if let Ok(save) = GetDlgItem(Some(hwnd), IDYES.0) {
                    let _ = SetFocus(Some(save));
                }
            }
            0
        }
        WM_CLOSE => {
            let _ = unsafe { EndDialog(hwnd, IDCANCEL.0 as isize) };
            1
        }
        WM_COMMAND => {
            let id = (word.0 & 0xffff) as i32;
            if id == IDYES.0 || id == IDNO.0 || id == IDCANCEL.0 {
                let _ = unsafe { EndDialog(hwnd, id as isize) };
                return 1;
            }
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_is_hangul_s_with_save_first() {
        let controls = controls();
        let buttons: Vec<_> = controls.iter().filter(|control| control.1 == BUTTON).map(|control| (control.0, control.4)).collect();
        assert_eq!(buttons, [(IDYES.0 as u16, "저장(&Y)"), (IDNO.0 as u16, "저장 안 함(&N)"), (IDCANCEL.0 as u16, "취소(&C)")]);
        let defaults: Vec<_> = controls.iter().filter(|control| control.1 == BUTTON && control.3 & BS_DEFPUSHBUTTON as u32 != 0).map(|control| control.0).collect();
        assert_eq!(defaults, [IDYES.0 as u16]);
        // The buttons stand in a row from left to right inside the box.
        let lefts: Vec<_> = controls[2..].iter().map(|control| control.2[0]).collect();
        assert!(lefts.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(controls.iter().all(|control| control.2[0] + control.2[2] <= 184 && control.2[1] + control.2[3] <= 60));
        let template = template();
        let units: Vec<u16> = template.iter().flat_map(|pair| [*pair as u16, (*pair >> 16) as u16]).collect();
        let title: Vec<u16> = TITLE.encode_utf16().collect();
        assert_eq!(units[11..11 + title.len()], title[..]);
        assert_eq!(units[4], 5);
    }
}
