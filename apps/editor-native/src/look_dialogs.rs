//! Hangul 2024's 메모 모양 and 스킨 설정 dialogs, laid out as Hangul measures them. Jueony
//! draws memos one way and has one (light) look, so each shows the current state with the
//! choices it cannot keep greyed.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::CheckRadioButton;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const MEMO_WIDTH: u16 = 2970;
const MEMO_COMBO: u16 = 2972;

// Positions follow Hangul 2024's 메모 모양 (343 x 384 with its title bar).
static MEMO_LAYOUT: Layout = Layout { width: 341, height: 353, controls: &MEMO_CONTROLS, decor: &[] };

static MEMO_CONTROLS: [Control; 20] = [
    c(SET, Kind::DefaultButton, [250, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [250, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 28, 194, 16], "크기"),
    off(0, Kind::Label, [39, 58, 30, 20], "너비"),
    Control { enabled: false, ..field(MEMO_WIDTH, [97, 59, 86, 18], "mm") },
    off(MEMO_WIDTH + SPIN, Kind::Spin, [209, 55, 15, 25], ""),
    c(0, Kind::Section, [30, 92, 194, 16], "테두리"),
    off(0, Kind::Label, [39, 122, 30, 20], "색"),
    off(MEMO_COMBO, Kind::Combo, [92, 118, 132, 23], ""),
    off(0, Kind::Label, [39, 152, 30, 20], "종류"),
    off(MEMO_COMBO + 1, Kind::Combo, [92, 148, 132, 23], ""),
    off(0, Kind::Label, [39, 182, 30, 20], "굵기"),
    off(MEMO_COMBO + 2, Kind::Combo, [92, 178, 132, 23], ""),
    c(0, Kind::Section, [30, 216, 194, 16], "메모 색"),
    off(0, Kind::Label, [39, 246, 42, 20], "배경 색"),
    off(MEMO_COMBO + 3, Kind::Combo, [92, 242, 132, 23], ""),
    off(0, Kind::Label, [39, 276, 42, 20], "선택 색"),
    off(MEMO_COMBO + 4, Kind::Combo, [92, 272, 132, 23], ""),
    off(0, Kind::Label, [39, 306, 52, 20], "적용 범위"),
    off(MEMO_COMBO + 5, Kind::Combo, [92, 302, 132, 23], ""),
];

const SKIN_MODE: u16 = 2980;
const SKIN_FILE: u16 = 2986;

// Positions follow Hangul 2024's 스킨 설정 (586 x 421 with its title bar).
static SKIN_LAYOUT: Layout = Layout { width: 584, height: 390, controls: &SKIN_CONTROLS, decor: &[] };

static SKIN_CONTROLS: [Control; 14] = [
    c(SET, Kind::DefaultButton, [493, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [493, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 436, 16], "모드 선택"),
    c(SKIN_MODE, Kind::Radio, [42, 45, 80, 20], "밝게(&B)"),
    off(SKIN_MODE + 1, Kind::Radio, [42, 69, 100, 20], "연한 회색"),
    off(SKIN_MODE + 2, Kind::Radio, [42, 93, 80, 20], "어둡게"),
    off(SKIN_MODE + 3, Kind::Radio, [42, 117, 110, 20], "시스템 설정"),
    off(SKIN_MODE + 4, Kind::Radio, [42, 141, 110, 20], "사용자 정의"),
    c(0, Kind::Section, [32, 199, 436, 16], "스킨 그림"),
    off(0, Kind::Label, [42, 223, 140, 20], "도구 상자 배경용 그림 파일"),
    Control { enabled: false, ..field(SKIN_FILE, [186, 224, 204, 18], "") },
    off(SKIN_FILE + 1, Kind::Button, [401, 221, 24, 24], "..."),
    off(SKIN_FILE + 2, Kind::Button, [431, 221, 24, 24], "×"),
    off(0, Kind::Label, [362, 342, 104, 20], "권장 높이: 78 픽셀"),
];

#[derive(Clone, Copy)]
enum Which {
    Memo,
    Skin,
}

fn show(owner: HWND, title: &str, layout: &'static Layout, which: Which) {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    let state = (layout, which);
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const (&'static Layout, Which)) as isize),
        )
    };
}

/// Shows 메모 모양 with the way memos are drawn now.
pub(crate) fn show_memo_shape(owner: HWND) {
    show(owner, "메모 모양", &MEMO_LAYOUT, Which::Memo);
}

/// Shows 스킨 설정 with the one look Jueony has.
pub(crate) fn show_skin(owner: HWND) {
    show(owner, "스킨 설정", &SKIN_LAYOUT, Which::Skin);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some((layout, which)) = (unsafe { (parameter.0 as *const (&'static Layout, Which)).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, layout);
        match which {
            Which::Memo => {
                if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(MEMO_WIDTH)) } {
                    let wide: Vec<u16> = "55.0".encode_utf16().chain([0]).collect();
                    let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
                }
                for (index, entry) in ["검정", "실선", "0.12 mm", "연한 노랑", "노랑", "문서 전체"].iter().enumerate() {
                    hd::fill_combo(window, MEMO_COMBO + index as u16, &[entry], 0);
                }
            }
            Which::Skin => {
                let _ = unsafe { CheckRadioButton(window, i32::from(SKIN_MODE), i32::from(SKIN_MODE + 4), i32::from(SKIN_MODE)) };
            }
        }
        return 1;
    }
    if unsafe { GetWindowLongPtrW(window, STATE) } == 0 {
        return 0;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && matches!(word.0 as u16, SET | CANCEL) && (word.0 >> 16) as u16 == 0 {
        let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
        return 1;
    }
    0
}
