//! Hangul 2024's 공공누리 넣기 dialog: whether commercial use and changes are allowed, the
//! language and how the mark is shown: Jueony's own plain mark (`licence_mark`), the type's
//! name, or both.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const COMMERCIAL: u16 = 3970;
const CHANGES: u16 = 3972;
const LANGUAGE: u16 = 3974;
const SHOW: u16 = 3975;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 공공누리 넣기 (450 x 400 with its title bar).
static LAYOUT: Layout = Layout { width: 448, height: 369, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 17] = [
    c(INSERT, Kind::DefaultButton, [357, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [357, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 300, 16], "문서 저작물 영리 목적 허용 설정"),
    c(COMMERCIAL, Kind::Radio, [42, 45, 80, 20], "허용(&Y)"),
    c(COMMERCIAL + 1, Kind::Radio, [42, 69, 130, 20], "허용하지 않음(&N)"),
    c(0, Kind::Section, [32, 97, 300, 16], "저작물 변경 또는 2차 저작 허용 설정"),
    c(CHANGES, Kind::Radio, [42, 118, 80, 20], "허용(&B)"),
    c(CHANGES + 1, Kind::Radio, [42, 142, 130, 20], "허용하지 않음(&E)"),
    c(0, Kind::Section, [32, 170, 300, 16], "표시 언어"),
    c(0, Kind::Label, [42, 194, 52, 20], "언어 설정"),
    c(LANGUAGE, Kind::Combo, [95, 192, 224, 23], ""),
    c(0, Kind::Section, [32, 225, 300, 16], "유형 표시 방법"),
    c(SHOW, Kind::Radio, [42, 246, 170, 20], "그림과 글자 함께 표시(&G)"),
    c(SHOW + 1, Kind::Radio, [42, 270, 120, 20], "그림만 표시(&P)"),
    c(SHOW + 2, Kind::Radio, [42, 294, 120, 20], "글자만 표시(&T)"),
    off(0, Kind::Label, [42, 321, 78, 20], "그림 표시 형태"),
    off(3979, Kind::Combo, [120, 319, 199, 23], ""),
];

/// The licence type as text: 제1유형 allows everything with attribution, 제2유형 bars
/// commercial use, 제3유형 bars changes and 제4유형 bars both.
pub(crate) fn licence(commercial: bool, changes: bool, english: bool) -> String {
    let kind = match (commercial, changes) {
        (true, true) => 1,
        (false, true) => 2,
        (true, false) => 3,
        (false, false) => 4,
    };
    if english {
        let mut terms = vec!["Attribution"];
        if !commercial {
            terms.push("No Commercial Use");
        }
        if !changes {
            terms.push("No Derivatives");
        }
        format!("KOGL Type {kind} ({})", terms.join(", "))
    } else {
        let mut terms = vec!["출처표시"];
        if !commercial {
            terms.push("상업적 이용금지");
        }
        if !changes {
            terms.push("변경금지");
        }
        format!("공공누리 제{kind}유형 ({})", terms.join(" + "))
    }
}

/// Shows 공공누리 넣기; returns the type to put in.
pub(crate) fn choose(owner: HWND) -> Option<crate::licence_mark::LicenceChoice> {
    let state: Cell<Option<(bool, bool, bool, u8)>> = Cell::new(None);
    let template = hd::template("공공누리 넣기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const Cell<Option<(bool, bool, bool, u8)>>) as isize),
        )
    };
    state.get().map(|(commercial, changes, english, show)| {
        let text = licence(commercial, changes, english);
        crate::licence_mark::LicenceChoice {
            show,
            // The mark's label is the name without the conditions, which it draws.
            label: text.split(" (").next().unwrap_or_default().to_owned(),
            terms: crate::licence_mark::kogl_terms(commercial, changes, english),
            text,
        }
    })
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(COMMERCIAL), i32::from(COMMERCIAL + 1), i32::from(COMMERCIAL)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(CHANGES), i32::from(CHANGES + 1), i32::from(CHANGES)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(SHOW), i32::from(SHOW + 2), i32::from(SHOW)) };
        hd::fill_combo(window, LANGUAGE, &["한국어", "영어"], 0);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Cell<Option<(bool, bool, bool, u8)>>).as_ref() }) else { return 0 };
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
    let checked = |id: u16| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (id @ COMMERCIAL..=3971, 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(COMMERCIAL), i32::from(COMMERCIAL + 1), i32::from(id)) };
        }
        (id @ CHANGES..=3973, 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(CHANGES), i32::from(CHANGES + 1), i32::from(id)) };
        }
        (id @ SHOW..=3977, 0) => {
            let _ = unsafe { CheckRadioButton(window, i32::from(SHOW), i32::from(SHOW + 2), i32::from(id)) };
        }
        (INSERT, 0) => {
            let show = if checked(SHOW) { 0 } else if checked(SHOW + 1) { 1 } else { 2 };
            state.set(Some((checked(COMMERCIAL), checked(CHANGES), hd::combo_selection(window, LANGUAGE) == Some(1), show)));
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_four_types_follow_the_two_choices() {
        assert_eq!(super::licence(true, true, false), "공공누리 제1유형 (출처표시)");
        assert_eq!(super::licence(false, true, false), "공공누리 제2유형 (출처표시 + 상업적 이용금지)");
        assert_eq!(super::licence(true, false, false), "공공누리 제3유형 (출처표시 + 변경금지)");
        assert_eq!(super::licence(false, false, true), "KOGL Type 4 (Attribution, No Commercial Use, No Derivatives)");
    }
}
