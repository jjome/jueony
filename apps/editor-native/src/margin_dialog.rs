//! 표 여백 and 셀 안 여백: a list of ready margins and four fields with spin buttons, and 모두 to step
//! them together.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked, NMHDR};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, SW_HIDE,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};
use crate::table_property_dialog::{mm_text, mm_units};

const WM_NOTIFY: u32 = 0x004E;
const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const PRESET: u16 = 5201;
const LEFT: u16 = 5211;
const RIGHT: u16 = 5213;
const TOP: u16 = 5215;
const BOTTOM: u16 = 5217;
const ALL_SPIN: u16 = 5219 + SPIN;
const FOLLOW: u16 = 5221;
const FIELDS: [u16; 4] = [LEFT, RIGHT, TOP, BOTTOM];

/// Ready margins in HWP units: 왼쪽, 오른쪽, 위, 아래.
pub(crate) type Presets = [(&'static str, [i16; 4]); 4];
/// 보통 is what a new Hangul table has (1.8 and 0.5 mm).
pub(crate) const INNER: Presets = [
    ("없음", [0; 4]), ("좁게", [283, 283, 71, 71]), ("보통", [510, 510, 141, 141]), ("넓게", [1134, 1134, 567, 567]),
];
/// 좁게 is what a new Hangul table has (1 mm).
pub(crate) const OUTER: Presets = [
    ("없음", [0; 4]), ("좁게", [283; 4]), ("보통", [850; 4]), ("넓게", [1417; 4]),
];

static LAYOUT: Layout = Layout { width: 440, height: 226, controls: &CONTROLS, decor: &[Decor::Frame([16, 10, 318, 202])] };

const fn spin(id: u16, x: i32, y: i32) -> Control {
    c(id + SPIN, Kind::Spin, [x, y, 15, 25], "")
}

static CONTROLS: [Control; 19] = [
    c(SET, Kind::DefaultButton, [346, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [346, 45, 80, 28], "취소"),
    c(5200, Kind::Label, [30, 24, 56, 24], "여백 목록"),
    c(PRESET, Kind::Combo, [92, 24, 130, 24], ""),
    c(5202, Kind::Section, [30, 62, 290, 16], "사용자 정의"),
    c(5210, Kind::Label, [40, 90, 40, 24], "왼쪽"),
    field(LEFT, [84, 93, 50, 18], "mm"),
    spin(LEFT, 161, 89),
    c(5212, Kind::Label, [40, 122, 40, 24], "오른쪽"),
    field(RIGHT, [84, 125, 50, 18], "mm"),
    spin(RIGHT, 161, 121),
    c(5214, Kind::Label, [186, 90, 40, 24], "위쪽"),
    field(TOP, [228, 93, 50, 18], "mm"),
    spin(TOP, 305, 89),
    c(5216, Kind::Label, [186, 122, 40, 24], "아래쪽"),
    field(BOTTOM, [228, 125, 50, 18], "mm"),
    spin(BOTTOM, 305, 121),
    c(FOLLOW, Kind::Check, [40, 180, 220, 18], "표의 안 여백 따르기(&F)"),
    c(ALL_SPIN, Kind::Spin, [84, 150, 15, 25], ""),
];

struct State {
    presets: &'static Presets,
    current: [i16; 4],
    /// Whether the cell follows the table's own margins; `None` hides the choice.
    follows: Option<bool>,
    filling: Cell<bool>,
    result: Cell<Option<Option<[i16; 4]>>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Asks for four margins. `follows` adds 표의 안 여백 따르기, which answers `Some(None)`.
pub(crate) fn edit(owner: HWND, title: &str, presets: &'static Presets, current: [i16; 4], follows: Option<bool>) -> Option<Option<[i16; 4]>> {
    let state = State { presets, current, follows, filling: Cell::new(false), result: Cell::new(None) };
    let template = hd::template(title, &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn show(window: HWND, state: &State, lengths: [i16; 4]) {
    state.filling.set(true);
    for (id, length) in FIELDS.into_iter().zip(lengths) {
        if let Some(control) = item(window, id) {
            let wide: Vec<u16> = mm_text(length).encode_utf16().chain([0]).collect();
            let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
        }
    }
    state.filling.set(false);
}

/// The four fields, or the first that is not 0~100 mm. A field left as shown keeps its exact length.
fn read(window: HWND, state: &State) -> Result<[i16; 4], u16> {
    let mut lengths = [0; 4];
    for (index, id) in FIELDS.into_iter().enumerate() {
        let typed = text(window, id);
        let known = state.presets.iter().map(|(_, preset)| preset[index]).chain([state.current[index]]).find(|&length| mm_text(length) == typed.trim());
        lengths[index] = known.or_else(|| mm_units(&typed)).ok_or(id)?;
    }
    Ok(lengths)
}

fn choose_preset(window: HWND, index: usize) {
    if let Some(combo) = item(window, PRESET) {
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(index)), None) };
    }
}

fn follow_changed(window: HWND) {
    let follows = unsafe { IsDlgButtonChecked(window, i32::from(FOLLOW)) } == BST_CHECKED.0;
    for id in FIELDS.into_iter().flat_map(|id| [id, id + SPIN]).chain([PRESET, ALL_SPIN]) {
        if let Some(control) = item(window, id) {
            let _ = unsafe { EnableWindow(control, !follows) };
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        let names: Vec<&str> = state.presets.iter().map(|(name, _)| *name).chain(["사용자 정의"]).collect();
        let at = state.presets.iter().position(|(_, preset)| *preset == state.current).unwrap_or(state.presets.len());
        hd::fill_combo(window, PRESET, &names, at);
        show(window, state, state.current);
        match state.follows {
            Some(follows) => {
                let _ = unsafe { CheckDlgButton(window, i32::from(FOLLOW), if follows { BST_CHECKED } else { BST_UNCHECKED }) };
                follow_changed(window);
            }
            None => if let Some(control) = item(window, FOLLOW) {
                let _ = unsafe { ShowWindow(control, SW_HIDE) };
            },
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_NOTIFY {
        let header = unsafe { &*(parameter.0 as *const NMHDR) };
        // UDN_DELTAPOS on 모두 steps the four fields by half a millimetre.
        if header.code == 0xFFFF_FD2E && header.idFrom as u16 == ALL_SPIN {
            #[repr(C)]
            struct NmUpDown { hdr: NMHDR, pos: i32, delta: i32 }
            let notice = unsafe { &*(parameter.0 as *const NmUpDown) };
            if let Ok(lengths) = read(window, state) {
                let step = if notice.delta < 0 { -142 } else { 142 };
                show(window, state, lengths.map(|length| (i32::from(length) + step).clamp(0, 28_346) as i16));
                choose_preset(window, state.presets.len());
            }
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match (message, word.0 as u16, (word.0 >> 16) as u16) {
        (WM_CLOSE, ..) | (WM_COMMAND, CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (WM_COMMAND, SET, 0) => {
            let follows = state.follows.is_some() && unsafe { IsDlgButtonChecked(window, i32::from(FOLLOW)) } == BST_CHECKED.0;
            match if follows { Ok(None) } else { read(window, state).map(Some) } {
                Ok(lengths) => {
                    state.result.set(Some(lengths));
                    let _ = unsafe { EndDialog(window, SET as isize) };
                }
                Err(id) => if let Some(control) = item(window, id) {
                    let _ = unsafe { SetFocus(Some(control)) };
                },
            }
        }
        (WM_COMMAND, PRESET, 1) => {
            if let Some((_, lengths)) = hd::combo_selection(window, PRESET).and_then(|index| state.presets.get(index)) {
                show(window, state, *lengths);
            }
        }
        (WM_COMMAND, FOLLOW, 0) => follow_changed(window),
        // EN_CHANGE: typed values are 사용자 정의.
        (WM_COMMAND, LEFT | RIGHT | TOP | BOTTOM, 0x0300) if !state.filling.get() => choose_preset(window, state.presets.len()),
        _ => return 0,
    }
    1
}
