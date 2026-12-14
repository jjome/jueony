//! Hangul 2024's 상호 참조 dialog: what kind of thing to refer to, what to say about it, and
//! which one. Jueony lists 개요 headings and 책갈피; the reference goes in as text.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FILE: u16 = 2500;
const KIND: u16 = 2501;
const CONTENT: u16 = 2502;
const LIST: u16 = 2503;
const STATUS: u16 = 2504;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// Hangul's kinds in its order; Jueony fills 개요 and 책갈피.
pub(crate) const KINDS: [&str; 7] = ["표", "그림", "수식", "각주", "미주", "개요", "책갈피"];

// Positions follow Hangul 2024's 상호 참조 (543 x 545 with its title bar).
static LAYOUT: Layout = Layout { width: 541, height: 514, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 18] = [
    c(INSERT, Kind::DefaultButton, [450, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [450, 45, 80, 28], "취소"),
    c(0, Kind::Label, [30, 26, 72, 20], "파일"),
    off(FILE, Kind::Combo, [108, 24, 286, 23], ""),
    off(0, Kind::Button, [400, 24, 24, 23], "..."),
    off(0, Kind::Button, [108, 54, 124, 24], "절대 경로↔상대 경로"),
    c(0, Kind::Label, [30, 86, 78, 20], "참조 대상 종류"),
    c(KIND, Kind::Combo, [108, 84, 316, 23], ""),
    c(0, Kind::Label, [30, 116, 78, 20], "참조 내용"),
    c(CONTENT, Kind::Combo, [108, 114, 316, 23], ""),
    c(0, Kind::Label, [30, 146, 120, 20], "참조 대상 선택"),
    c(LIST, Kind::List, [28, 172, 398, 248], ""),
    off(0, Kind::Check, [30, 423, 150, 20], "하이퍼링크로 연결(&H)"),
    c(0, Kind::Section, [32, 448, 393, 16], "연결 문서 열기"),
    off(0, Kind::Radio, [42, 469, 90, 20], "현재 탭으로"),
    off(0, Kind::Radio, [133, 469, 78, 20], "새 탭으로"),
    off(0, Kind::Radio, [213, 469, 78, 20], "새 창으로"),
    c(STATUS, Kind::Status, [30, 492, 400, 18], ""),
];

/// One thing that can be referred to: its list label and the texts a reference can show.
#[derive(Clone, Debug)]
pub(crate) struct Target {
    pub(crate) label: String,
    pub(crate) page: u32,
    pub(crate) text: String,
    pub(crate) above: bool,
}

struct State {
    targets: Vec<Vec<Target>>,
    kind: Cell<usize>,
    /// 고치기: the 참조 내용 and the target to choose at the start.
    edit: Option<(usize, String)>,
    /// The kind, 참조 내용 and target chosen.
    result: RefCell<Option<(usize, usize, Target)>>,
}

/// The text a reference shows: the target's page, its own text, or 위/아래.
fn reference_text(target: &Target, content: usize) -> String {
    match content {
        0 => target.page.to_string(),
        1 => target.text.clone(),
        _ => if target.above { "위".to_owned() } else { "아래".to_owned() },
    }
}

/// Hangul's command codes for the 참조 내용 entries (쪽 번호, 책갈피 이름, 위/아래), read from
/// references to a 책갈피 that Hangul 2024 saved (12-14).
pub(crate) const BOOKMARK_CONTENTS: [u8; 3] = [0, 1, 3];

/// What 상호 참조 고치기 changes a reference to a 책갈피 to: (참조 내용 code, bookmark name, shown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReferenceEdit {
    pub(crate) content: u8,
    pub(crate) target: String,
    pub(crate) shown: String,
}

fn reference_edit(kind: usize, content: usize, target: &Target) -> Option<ReferenceEdit> {
    (kind == 6).then(|| ReferenceEdit {
        content: BOOKMARK_CONTENTS.get(content).copied().unwrap_or(0),
        target: target.text.clone(),
        shown: reference_text(target, content),
    })
}

/// 상호 참조 고치기 (Hangul 2024, 12-14: the same window, its target chosen, 넣기): a reference to
/// the 책갈피 `target` showing `content` (Hangul's code). Jueony changes references to a 책갈피
/// only; returns the new 참조 내용, bookmark and text.
pub(crate) fn edit_reference(owner: HWND, targets: Vec<Vec<Target>>, content: u8, target: &str) -> Option<ReferenceEdit> {
    let content = BOOKMARK_CONTENTS.iter().position(|&code| code == content).unwrap_or(0);
    let state = State { targets, kind: Cell::new(6), edit: Some((content, target.to_owned())), result: RefCell::new(None) };
    let template = hd::template("상호 참조 고치기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    let (kind, content, target) = state.result.into_inner()?;
    reference_edit(kind, content, &target)
}

/// The 참조 내용 choices for a kind: the page it is on, its own text, or 위/아래.
fn contents(kind: usize) -> [String; 3] {
    let name = KINDS[kind];
    let own = if kind == 6 { "책갈피 이름".to_owned() } else { format!("{name} 내용") };
    // 이 after a final consonant (그림이), 가 otherwise (표가).
    let has_final = name.chars().last().is_some_and(|ch| (u32::from(ch).wrapping_sub(0xAC00)) % 28 != 0);
    let particle = if has_final { "이" } else { "가" };
    [format!("{name}{particle} 있는 쪽 번호"), own, "위/아래".to_owned()]
}

/// Shows 상호 참조 with the targets of each kind (`targets[kind]`); returns the text to insert.
pub(crate) fn choose_reference(owner: HWND, targets: Vec<Vec<Target>>) -> Option<String> {
    // Start on 개요 when there are headings, else 책갈피.
    let kind = if targets.get(5).is_some_and(|list| !list.is_empty()) { 5 } else { 6 };
    let state = State { targets, kind: Cell::new(kind), edit: None, result: RefCell::new(None) };
    let template = hd::template("상호 참조", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner().map(|(_, content, target)| reference_text(&target, content))
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn set_status(window: HWND, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(STATUS)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn fill(window: HWND, state: &State) {
    let kind = state.kind.get();
    let names = contents(kind);
    hd::fill_combo(window, CONTENT, &[names[0].as_str(), names[1].as_str(), names[2].as_str()], 0);
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    let targets = state.targets.get(kind).map_or(&[][..], Vec::as_slice);
    for target in targets {
        let wide: Vec<u16> = format!("{}\t{}쪽", target.label, target.page).encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if targets.is_empty() {
        set_status(window, &format!("이 문서에는 참조할 {}이(가) 없습니다.", KINDS[kind]));
    } else {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        set_status(window, "");
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::fill_combo(window, FILE, &["[현재 문서]"], 0);
        if let Some(state) = state(window) {
            hd::fill_combo(window, KIND, &KINDS, state.kind.get());
            fill(window, state);
            if let Some((content, target)) = &state.edit {
                hd::fill_combo(window, CONTENT, &contents(state.kind.get()).each_ref().map(String::as_str), *content);
                let found = state.targets.get(state.kind.get()).and_then(|list| list.iter().position(|item| item.text == *target));
                if let (Some(index), Ok(list)) = (found, unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) {
                    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
                }
            }
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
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
        // CBN_SELCHANGE on the kind list.
        (KIND, 1) => {
            state.kind.set(hd::combo_selection(window, KIND).unwrap_or(5).min(KINDS.len() - 1));
            fill(window, state);
        }
        (INSERT, 0) | (LIST, 2) => {
            let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok();
            let index = list.and_then(|list| usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok());
            let target = index.and_then(|index| state.targets.get(state.kind.get())?.get(index).cloned());
            let Some(target) = target else {
                set_status(window, "참조할 대상을 목록에서 고르세요.");
                return 1;
            };
            let content = hd::combo_selection(window, CONTENT).unwrap_or(0);
            if state.edit.is_some() && reference_edit(state.kind.get(), content, &target).is_none() {
                set_status(window, "고치기에서는 책갈피를 참조하는 것으로만 바꿀 수 있습니다.");
                return 1;
            }
            *state.result.borrow_mut() = Some((state.kind.get(), content, target));
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 상호 참조 고치기 keeps Hangul's 참조 내용 codes for a 책갈피 (12-14: 0 shows its page, 1 its
    /// name, 3 위 or 아래) and changes references to a 책갈피 only.
    #[test]
    fn modify_writes_hangul_s_codes_for_a_bookmark_reference() {
        let target = Target { label: "갈피1".into(), page: 3, text: "갈피1".into(), above: true };
        let edit = |content| reference_edit(6, content, &target);
        assert_eq!(edit(0), Some(ReferenceEdit { content: 0, target: "갈피1".into(), shown: "3".into() }));
        assert_eq!(edit(1), Some(ReferenceEdit { content: 1, target: "갈피1".into(), shown: "갈피1".into() }));
        assert_eq!(edit(2), Some(ReferenceEdit { content: 3, target: "갈피1".into(), shown: "위".into() }));
        assert_eq!(reference_edit(5, 0, &target), None, "a heading");
        assert_eq!(contents(6), ["책갈피가 있는 쪽 번호".to_owned(), "책갈피 이름".to_owned(), "위/아래".to_owned()]);
    }
}
