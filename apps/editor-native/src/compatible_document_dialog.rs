//! Hangul 2024's 호환 문서 (`CompatibleDocument`): the program the document keeps compatible
//! with. Laid out as Hangul's window measures (400 x 226 with its title bar, 12-14 UI Automation
//! dump and capture of a private Hangul): 프로그램 선택 and the program list in a frame,
//! 현재 설정 값을 새 문서에 적용 under the list, and 설정 and 취소.
//!
//! What Hangul lists (12-14): 한글 문서 and MS 워드 호환 문서 always, in its target code order,
//! with 한글 2007 호환 문서 between them or 훈민정음 호환 문서 after them only for a document that
//! already has that target; the row of the document's target starts selected. Hangul greys the
//! check box while 훈민정음 is the document's target.
//!
//! 현재 설정 값을 새 문서에 적용 (12-16): the box always opens cleared; 설정 with it ticked changes
//! the document and keeps the chosen program for every new document (새 문서, a new tab or window,
//! and the first blank document Jueony starts with). Hangul keeps that in its 새 문서 template,
//! not in HKCU; Jueony keeps it in its own `compatible_document.txt`. Hangul's Alt+P (the list)
//! and Alt+N (the box) show no letter in the labels, so the dialog takes them itself.

use std::cell::RefCell;

use jueony_editor_native::CompatibleProgram;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_INITDIALOG, WM_SYSCOMMAND,
};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
pub(crate) const LIST: u16 = 3520;
pub(crate) const NEW_DOCUMENTS: u16 = 3521;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// BN_CLICKED.
const CLICKED: u16 = 0;
/// LBN_DBLCLK.
const DOUBLE_CLICKED: u16 = 2;
/// SC_KEYMENU: an Alt+letter that no label's `&` matched.
const KEY_MENU: usize = 0xF100;

/// Hangul's window less its 31-pixel title bar and 1-pixel edges.
static LAYOUT: Layout = Layout {
    width: 398,
    height: 194,
    controls: &CONTROLS,
    decor: &[Decor::Frame([12, 11, 285, 171])],
};

static CONTROLS: [Control; 5] = [
    c(SET, Kind::DefaultButton, [306, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [306, 45, 80, 28], "취소"),
    c(0, Kind::Label, [29, 24, 69, 24], "프로그램 선택"),
    c(LIST, Kind::List, [30, 55, 249, 92], ""),
    c(NEW_DOCUMENTS, Kind::Check, [29, 154, 174, 18], "현재 설정 값을 새 문서에 적용"),
];

/// The list's name for `program`.
pub(crate) fn label(program: CompatibleProgram) -> &'static str {
    match program {
        CompatibleProgram::Hangul => "한글 문서",
        CompatibleProgram::Hangul2007 => "한글 2007 호환 문서",
        CompatibleProgram::MsWord => "MS 워드 호환 문서",
        CompatibleProgram::Hunmin => "훈민정음 호환 문서",
    }
}

/// The rows Hangul lists for a document whose program is `current`, in Hangul's order.
pub(crate) fn programs(current: CompatibleProgram) -> Vec<CompatibleProgram> {
    use CompatibleProgram::*;
    [Hangul, Hangul2007, MsWord, Hunmin].into_iter()
        .filter(|program| matches!(program, Hangul | MsWord) || *program == current)
        .collect()
}

/// Whether 현재 설정 값을 새 문서에 적용 can be ticked: Hangul greys it while the document is a
/// 훈민정음 호환 문서 (12-14) and leaves it on for the other programs (12-16).
pub(crate) fn new_documents_offered(current: CompatibleProgram) -> bool {
    current != CompatibleProgram::Hunmin
}

/// The control Hangul's unshown Alt+letter goes to: P the program list, N the check box.
fn unshown_access_key(key: u16) -> Option<u16> {
    match char::from_u32(u32::from(key))?.to_ascii_uppercase() {
        'P' => Some(LIST),
        'N' => Some(NEW_DOCUMENTS),
        _ => None,
    }
}

/// What 설정 chose: the document's program, and whether new documents start with it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) program: CompatibleProgram,
    pub(crate) new_documents: bool,
}

struct State {
    rows: Vec<CompatibleProgram>,
    current: CompatibleProgram,
    result: RefCell<Option<Choice>>,
}

/// Shows 호환 문서 over the document's `current` program; what 설정 chose.
pub(crate) fn show(owner: HWND, current: CompatibleProgram) -> Option<Choice> {
    let state = State { rows: programs(current), current, result: RefCell::new(None) };
    let template = hd::template("호환 문서", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn list(window: HWND) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()
}

fn choose(window: HWND, state: &State) {
    let row = list(window).map_or(-1, |list| unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0);
    let chosen = usize::try_from(row).ok().and_then(|row| state.rows.get(row).copied()).unwrap_or(state.current);
    let new_documents = unsafe { IsDlgButtonChecked(window, i32::from(NEW_DOCUMENTS)) } == BST_CHECKED.0;
    *state.result.borrow_mut() = Some(Choice { program: chosen, new_documents });
    let _ = unsafe { EndDialog(window, SET as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let (Some(state), Some(list)) = (unsafe { (parameter.0 as *const State).as_ref() }, list(window)) {
            for program in &state.rows {
                let wide: Vec<u16> = label(*program).encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            let row = state.rows.iter().position(|program| *program == state.current).unwrap_or(0);
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
            if let Ok(check) = unsafe { GetDlgItem(Some(window), i32::from(NEW_DOCUMENTS)) } {
                let _ = unsafe { EnableWindow(check, new_documents_offered(state.current)) };
            }
            // Hangul opens with the list focused on the document's program.
            let _ = unsafe { SetFocus(Some(list)) };
            return 0;
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_SYSCOMMAND if word.0 & 0xFFF0 == KEY_MENU => {
            let Some(id) = u16::try_from(parameter.0).ok().and_then(unshown_access_key) else { return 0 };
            let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return 0 };
            if unsafe { IsWindowEnabled(control) }.as_bool() {
                let _ = unsafe { SetFocus(Some(control)) };
                if id == NEW_DOCUMENTS {
                    unsafe { SendMessageW(control, BM_CLICK, None, None) };
                }
            }
            1
        }
        WM_COMMAND => {
            match (word.0 as u16, (word.0 >> 16) as u16) {
                (CANCEL, CLICKED) => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                }
                (SET, CLICKED) | (LIST, DOUBLE_CLICKED) => choose(window, state),
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CompatibleProgram::*;

    #[test]
    fn the_list_shows_hanguls_rows_for_each_program() {
        // 12-14: Hangul lists 한글 문서 and MS 워드 always, the older targets only when the
        // document has them, in code order.
        assert_eq!(programs(Hangul), [Hangul, MsWord]);
        assert_eq!(programs(MsWord), [Hangul, MsWord]);
        assert_eq!(programs(Hangul2007), [Hangul, Hangul2007, MsWord]);
        assert_eq!(programs(Hunmin), [Hangul, MsWord, Hunmin]);
        assert_eq!(programs(Hunmin).into_iter().map(label).collect::<Vec<_>>(), ["한글 문서", "MS 워드 호환 문서", "훈민정음 호환 문서"]);
    }

    #[test]
    fn the_window_is_laid_out_as_hangul_s() {
        // Hangul's window is 400 x 226 with a 31-pixel title bar and 1-pixel edges.
        assert_eq!((LAYOUT.width, LAYOUT.height), (398, 194));
        let at = |id: u16| CONTROLS.iter().find(|control| control.id == id).unwrap().rect;
        assert_eq!(at(LIST), [30, 55, 249, 92], "the list's frame is Hangul's 251 x 94 border at (29, 54)");
        assert_eq!(at(SET), [306, 11, 80, 28]);
        assert_eq!(at(CANCEL), [306, 45, 80, 28]);
        assert_eq!(at(NEW_DOCUMENTS), [29, 154, 174, 18]);
    }

    #[test]
    fn new_documents_can_take_every_program_but_hunmin() {
        // 12-16: the box opens cleared and can be ticked unless the document is 훈민정음 호환.
        assert!(CONTROLS.iter().find(|control| control.id == NEW_DOCUMENTS).unwrap().enabled);
        assert!(new_documents_offered(Hangul) && new_documents_offered(Hangul2007) && new_documents_offered(MsWord));
        assert!(!new_documents_offered(Hunmin));
    }

    #[test]
    fn hanguls_unshown_access_keys_reach_the_list_and_the_box() {
        // Hangul's UI Automation names: the list is ALT+P, the box ALT+N; neither label shows it.
        assert_eq!(unshown_access_key(u16::from(b'p')), Some(LIST));
        assert_eq!(unshown_access_key(u16::from(b'N')), Some(NEW_DOCUMENTS));
        assert_eq!(unshown_access_key(u16::from(b'd')), None, "설정(&D) shows its letter");
        assert!(CONTROLS.iter().all(|control| !control.text.contains("(&N)") && !control.text.contains("(&P)")));
    }
}
