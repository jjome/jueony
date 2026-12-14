//! 색인: Hangul's 색인 표시 dialog (a word and an optional group word), the marks made in this
//! session, and how an index line reads.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FIRST: u16 = 2700;
const SECOND: u16 = 2701;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

thread_local! {
    /// 색인 표시 made in this session: (첫 번째 낱말, 두 번째 낱말).
    static MARKS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn add_mark(first: String, second: String) {
    MARKS.with_borrow_mut(|marks| {
        if !marks.iter().any(|(word, group)| *word == first && *group == second) {
            marks.push((first, second));
        }
    });
}

pub(crate) fn marks() -> Vec<(String, String)> {
    MARKS.with_borrow(Clone::clone)
}

/// Index lines, sorted by group then word: "word  1, 3" or "group: word  2".
pub(crate) fn lines(marks: &[(String, String)], pages_of: impl Fn(&str) -> Vec<u32>) -> Vec<String> {
    let mut sorted = marks.to_vec();
    sorted.sort_by(|a, b| (a.1.is_empty(), &a.1, &a.0).cmp(&(b.1.is_empty(), &b.1, &b.0)));
    sorted.iter().map(|(word, group)| {
        let pages = pages_of(word).iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let name = if group.is_empty() { word.clone() } else { format!("{group}: {word}") };
        if pages.is_empty() { name } else { format!("{name}  {pages}") }
    }).collect()
}

static LAYOUT: Layout = Layout { width: 497, height: 225, controls: &CONTROLS, decor: &[hd::Decor::Frame([27, 21, 356, 184])] };

static CONTROLS: [Control; 7] = [
    c(INSERT, Kind::DefaultButton, [406, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [406, 45, 80, 28], "취소"),
    c(0, Kind::Label, [34, 29, 200, 20], "첫 번째 낱말"),
    field(FIRST, [38, 60, 334, 18], ""),
    c(0, Kind::Label, [34, 89, 200, 20], "두 번째 낱말"),
    field(SECOND, [38, 120, 334, 18], ""),
    c(0, Kind::Status, [34, 160, 342, 36],
        "첫 번째 낱말만 입력하면 일반적인 색인이 만들어지고, 두 번째 낱말까지 입력하면 첫 번째 낱말이 분류로 이용됩니다."),
];

struct State {
    word: String,
    /// 고치기 on a 색인 표시 in the document: its second word; the words come back as typed.
    edit: Option<String>,
    result: RefCell<Option<(String, String)>>,
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

/// Shows 색인 표시 with `word` prefilled; returns (word, group) for 넣기. As Hangul explains, with
/// two words the first is the group.
pub(crate) fn choose_mark(owner: HWND, word: &str) -> Option<(String, String)> {
    show(owner, State { word: word.to_owned(), edit: None, result: RefCell::new(None) })
}

/// 고치기 on a 색인 표시 (12-14, Hangul 2024 reopens 색인 표시 with both words and 넣기): returns
/// (첫 번째 낱말, 두 번째 낱말) as typed.
pub(crate) fn edit_mark(owner: HWND, first: &str, second: &str) -> Option<(String, String)> {
    show(owner, State { word: first.to_owned(), edit: Some(second.to_owned()), result: RefCell::new(None) })
}

fn show(owner: HWND, state: State) -> Option<(String, String)> {
    let template = hd::template("색인 표시", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            if let Ok(first) = unsafe { GetDlgItem(Some(window), i32::from(FIRST)) } {
                let wide: Vec<u16> = state.word.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(first, PCWSTR(wide.as_ptr())) };
            }
            if let (Some(second), Ok(field)) = (&state.edit, unsafe { GetDlgItem(Some(window), i32::from(SECOND)) }) {
                let wide: Vec<u16> = second.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(field, PCWSTR(wide.as_ptr())) };
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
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
        (INSERT, 0) => {
            let (first, second) = (text(window, FIRST).trim().to_owned(), text(window, SECOND).trim().to_owned());
            if !first.is_empty() {
                // With a second word, the first one names the group.
                let mark = if state.edit.is_some() || second.is_empty() { (first, second) } else { (second, first) };
                *state.result.borrow_mut() = Some(mark);
                let _ = unsafe { EndDialog(window, INSERT as isize) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn index_lines_sort_groups_and_list_pages() {
        let marks = vec![("나무".to_owned(), String::new()), ("소나무".to_owned(), "식물".to_owned()), ("가지".to_owned(), String::new())];
        let lines = super::lines(&marks, |word| if word == "나무" { vec![1, 3] } else { vec![2] });
        assert_eq!(lines, ["식물: 소나무  2", "가지  2", "나무  1, 3"]);
    }
}
