//! Hangul 2024's 참고 문헌 추가하기 and 참고 문헌 관리 dialogs.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::citations::{self, FIELDS, KINDS, Source};
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const KIND: u16 = 2600;
const LANGUAGE: u16 = 2601;
const FIELD_FIRST: u16 = 2610;
const TAG: u16 = 2630;
const STATUS: u16 = 2631;
const LIST: u16 = 2640;
const REMOVE: u16 = 2641;
const EDIT: u16 = 2642;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const fn row(index: u16) -> [Control; 2] {
    let y = 92 + index as i32 * 28;
    [c(0, Kind::LabelRight, [16, y, 70, 20], ""), field(FIELD_FIRST + index, [94, y, 262, 20], "")]
}

static ADD_LAYOUT: Layout = Layout { width: 470, height: 470, controls: &ADD_CONTROLS, decor: &[] };

static ADD_CONTROLS: [Control; 31] = {
    let head = [
        c(OK, Kind::DefaultButton, [380, 14, 80, 26], "설정(&D)"),
        c(CANCEL, Kind::Button, [380, 46, 80, 26], "취소"),
        c(0, Kind::LabelRight, [16, 16, 70, 20], "출처 종류"),
        c(KIND, Kind::Combo, [94, 14, 262, 23], ""),
        c(0, Kind::LabelRight, [16, 44, 70, 20], "언어"),
        c(LANGUAGE, Kind::Combo, [94, 42, 262, 23], ""),
        c(0, Kind::Section, [16, 70, 340, 16], "참고 문헌 필드"),
    ];
    let tail = [
        c(0, Kind::LabelRight, [16, 384, 70, 20], "태그"),
        field(TAG, [94, 384, 262, 20], ""),
        c(STATUS, Kind::Status, [94, 412, 366, 40], "태그는 중복하여 설정할 수 없습니다."),
        c(0, Kind::Label, [0, 0, 0, 0], ""),
    ];
    let mut all = [c(0, Kind::Label, [0, 0, 0, 0], ""); 31];
    let mut index = 0;
    while index < 7 {
        all[index] = head[index];
        index += 1;
    }
    let mut field_index = 0;
    while field_index < 10 {
        let pair = row(field_index as u16);
        all[7 + field_index * 2] = pair[0];
        all[8 + field_index * 2] = pair[1];
        field_index += 1;
    }
    let mut rest = 0;
    while rest < 4 {
        all[27 + rest] = tail[rest];
        rest += 1;
    }
    all
};

struct AddState {
    existing: Vec<Source>,
    /// The source 참고 문헌 편집하기 changes.
    initial: Option<Source>,
    result: RefCell<Option<Source>>,
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// Shows 참고 문헌 추가하기; returns the new source when 설정 is chosen.
pub(crate) fn add_source(owner: HWND, existing: Vec<Source>) -> Option<Source> {
    source_dialog(owner, "참고 문헌 추가하기", existing, None)
}

/// Shows 참고 문헌 편집하기 on `source`; `existing` are the others.
fn edit_source(owner: HWND, existing: Vec<Source>, source: Source) -> Option<Source> {
    source_dialog(owner, "참고 문헌 편집하기", existing, Some(source))
}

fn source_dialog(owner: HWND, title: &str, existing: Vec<Source>, initial: Option<Source>) -> Option<Source> {
    let state = AddState { existing, initial, result: RefCell::new(None) };
    let template = hd::template(title, &ADD_LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(add_proc), LPARAM((&state as *const AddState) as isize),
        )
    };
    state.result.into_inner()
}

unsafe extern "system" fn add_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &ADD_LAYOUT);
        hd::fill_combo(window, KIND, &KINDS, 0);
        hd::fill_combo(window, LANGUAGE, &["한국어", "영어"], 0);
        // Field labels are set here; the template's rows share one shape.
        for (index, name) in FIELDS.iter().enumerate() {
            let label = unsafe { GetDlgItem(Some(window), i32::from(0x7400_u16 + 7 + index as u16 * 2)) };
            if let Ok(label) = label {
                let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(label, PCWSTR(wide.as_ptr())) };
            }
        }
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const AddState).as_ref() } {
            match &state.initial {
                Some(source) => {
                    set_text(window, TAG, &source.tag);
                    for (index, value) in source.fields.iter().enumerate() {
                        set_text(window, FIELD_FIRST + index as u16, value);
                    }
                    const CB_SETCURSEL: u32 = 0x014E;
                    if let Ok(kind) = unsafe { GetDlgItem(Some(window), i32::from(KIND)) } {
                        unsafe { SendMessageW(kind, CB_SETCURSEL, Some(WPARAM(source.kind)), None) };
                    }
                    // The document's citations go by the tag, so it stays.
                    if let Ok(tag) = unsafe { GetDlgItem(Some(window), i32::from(TAG)) } {
                        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(tag, false) };
                    }
                }
                None => set_text(window, TAG, &citations::next_tag(&state.existing, 0)),
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const AddState).as_ref() }) else { return 0 };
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
        // CBN_SELCHANGE: a new kind suggests its own tag.
        (KIND, 1) if state.initial.is_none() => {
            let kind = hd::combo_selection(window, KIND).unwrap_or(0);
            set_text(window, TAG, &citations::next_tag(&state.existing, kind));
        }
        (OK, 0) => {
            let tag = text(window, TAG).trim().to_owned();
            let mut source = Source { tag: tag.clone(), kind: hd::combo_selection(window, KIND).unwrap_or(0), ..Default::default() };
            for (index, value) in source.fields.iter_mut().enumerate() {
                *value = text(window, FIELD_FIRST + index as u16).trim().to_owned();
            }
            if tag.is_empty() || state.existing.iter().any(|other| other.tag == tag) {
                set_text(window, STATUS, "태그는 비워 두거나 중복하여 설정할 수 없습니다.");
            } else if source.fields[0].is_empty() && source.fields[2].is_empty() {
                set_text(window, STATUS, "저자나 제목을 적으세요.");
            } else {
                *state.result.borrow_mut() = Some(source);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        _ => return 0,
    }
    1
}

static MANAGE_LAYOUT: Layout = Layout { width: 470, height: 330, controls: &MANAGE_CONTROLS, decor: &[] };

static MANAGE_CONTROLS: [Control; 7] = [
    c(OK, Kind::DefaultButton, [380, 14, 80, 26], "넣기(&D)"),
    c(EDIT, Kind::Button, [380, 46, 80, 26], "편집(&E)"),
    c(REMOVE, Kind::Button, [380, 78, 80, 26], "지우기(&R)"),
    c(CANCEL, Kind::Button, [380, 110, 80, 26], "닫기"),
    c(0, Kind::Section, [16, 14, 350, 16], "참고 문헌 목록"),
    c(LIST, Kind::List, [18, 38, 346, 250], ""),
    c(STATUS, Kind::Status, [18, 296, 440, 20], "목록에서 고른 참고 문헌을 커서 위치에 인용합니다."),
];

struct ManageState {
    /// The saved sources, then those only this document keeps.
    sources: RefCell<Vec<Source>>,
    /// The tags of the sources this document cites.
    used: Vec<String>,
    /// The tags of the sources that are not saved on this PC.
    unsaved: RefCell<Vec<String>>,
    chosen: RefCell<Option<Source>>,
}

/// Shows 참고 문헌 관리; returns the source to cite at the caret when 넣기 is chosen.
pub(crate) fn manage_sources(owner: HWND, used: Vec<Source>) -> Option<Source> {
    let mut sources = citations::load();
    let tags = used.iter().map(|source| source.tag.clone()).collect();
    let own: Vec<Source> = used.into_iter().filter(|source| sources.iter().all(|known| known.tag != source.tag)).collect();
    let unsaved = own.iter().map(|source| source.tag.clone()).collect();
    sources.extend(own);
    let state = ManageState { sources: RefCell::new(sources), used: tags, unsaved: RefCell::new(unsaved), chosen: RefCell::new(None) };
    let template = hd::template("참고 문헌 관리", &MANAGE_LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(manage_proc), LPARAM((&state as *const ManageState) as isize),
        )
    };
    state.chosen.into_inner()
}

impl ManageState {
    /// Saves every source but those only the document keeps.
    fn keep(&self) -> bool {
        let unsaved = self.unsaved.borrow();
        let saved: Vec<Source> = self.sources.borrow().iter().filter(|source| !unsaved.contains(&source.tag)).cloned().collect();
        citations::save(&saved)
    }

    fn fill(&self, window: HWND, select: usize) {
        fill_list(window, &self.sources.borrow(), &self.used, select);
    }
}

fn fill_list(window: HWND, sources: &[Source], used: &[String], select: usize) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for source in sources {
        let cited = if used.contains(&source.tag) { " [사용 중]" } else { "" };
        let row = format!("{}\t{} ({}){cited}", source.tag, if source.fields[0].is_empty() { &source.fields[2] } else { &source.fields[0] }, source.fields[1]);
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if !sources.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(select.min(sources.len() - 1))), None) };
    }
}

fn selected(window: HWND) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

unsafe extern "system" fn manage_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &MANAGE_LAYOUT);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const ManageState).as_ref() } {
            state.fill(window, 0);
            if state.sources.borrow().is_empty() {
                set_text(window, STATUS, "저장된 참고 문헌이 없습니다. 참고 문헌 추가하기로 먼저 등록하세요.");
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const ManageState).as_ref() }) else { return 0 };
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
        (OK, 0) | (LIST, 2) => {
            let chosen = selected(window).and_then(|index| state.sources.borrow().get(index).cloned());
            if let Some(source) = chosen {
                *state.chosen.borrow_mut() = Some(source);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (EDIT, 0) => {
            let chosen = selected(window).and_then(|index| state.sources.borrow().get(index).cloned().map(|source| (index, source)));
            if let Some((index, source)) = chosen {
                let others = state.sources.borrow().iter().filter(|other| other.tag != source.tag).cloned().collect();
                if let Some(changed) = edit_source(window, others, source) {
                    // An edited source is kept on this PC from now on.
                    state.unsaved.borrow_mut().retain(|tag| *tag != changed.tag);
                    state.sources.borrow_mut()[index] = changed;
                    let saved = state.keep();
                    state.fill(window, index);
                    set_text(window, STATUS, if saved { "참고 문헌을 고쳤습니다. 창을 닫으면 문서의 인용에 반영합니다." } else { "목록을 저장하지 못했습니다." });
                }
            }
        }
        (REMOVE, 0) => {
            if let Some(index) = selected(window).filter(|index| *index < state.sources.borrow().len()) {
                let tag = state.sources.borrow()[index].tag.clone();
                if state.unsaved.borrow().contains(&tag) {
                    set_text(window, STATUS, "문서에서만 쓰는 참고 문헌입니다. 문서의 인용을 지우면 목록에서도 빠집니다.");
                    return 1;
                }
                state.sources.borrow_mut().remove(index);
                let saved = state.keep();
                state.fill(window, index.saturating_sub(1));
                set_text(window, STATUS, if saved { "참고 문헌을 지웠습니다." } else { "목록을 저장하지 못했습니다." });
            }
        }
        _ => return 0,
    }
    1
}
