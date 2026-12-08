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
    result: RefCell<Option<String>>,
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
    let state = State { targets, kind: Cell::new(kind), result: RefCell::new(None) };
    let template = hd::template("상호 참조", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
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
            let text = match hd::combo_selection(window, CONTENT).unwrap_or(0) {
                0 => target.page.to_string(),
                1 => target.text.clone(),
                _ => if target.above { "위".to_owned() } else { "아래".to_owned() },
            };
            *state.result.borrow_mut() = Some(text);
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        _ => return 0,
    }
    1
}
