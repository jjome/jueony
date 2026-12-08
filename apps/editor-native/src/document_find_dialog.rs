//! Hangul 2024's 문서 찾기: looks through the documents in a folder for ones whose body text
//! holds the words asked for, and opens the one chosen. The search reads each file on this
//! computer only.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const CANCEL: u16 = IDCANCEL.0 as u16;
const FIND: u16 = 2750;
const OPEN: u16 = 2751;
const WORDS: u16 = 2752;
const FOLDER: u16 = 2753;
const INSIDE: u16 = 2754;
const LIST: u16 = 2755;
const STATUS: u16 = 2756;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// Files read in one search; a larger folder is reported as cut short.
const LIMIT: usize = 400;

static LAYOUT: Layout = Layout { width: 560, height: 400, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 11] = [
    c(FIND, Kind::DefaultButton, [466, 14, 82, 26], "찾기(&F)"),
    c(OPEN, Kind::Button, [466, 46, 82, 26], "열기(&O)"),
    c(CANCEL, Kind::Button, [466, 78, 82, 26], "닫기"),
    c(0, Kind::LabelRight, [16, 16, 70, 20], "찾을 내용"),
    field(WORDS, [94, 16, 356, 20], ""),
    c(0, Kind::LabelRight, [16, 46, 70, 20], "찾을 위치"),
    field(FOLDER, [94, 46, 356, 20], ""),
    c(INSIDE, Kind::Check, [94, 74, 200, 20], "하위 폴더 포함"),
    c(0, Kind::Section, [16, 106, 532, 16], "찾은 문서"),
    c(LIST, Kind::List, [18, 130, 530, 226], ""),
    c(STATUS, Kind::Status, [18, 366, 530, 20], "찾을 내용을 넣고 찾기를 누르세요."),
];

struct State {
    start: PathBuf,
    found: RefCell<Vec<PathBuf>>,
    chosen: RefCell<Option<PathBuf>>,
}

/// Shows 문서 찾기 starting in `start`; returns the document to open.
pub(crate) fn find_document(owner: HWND, start: PathBuf) -> Option<PathBuf> {
    let state = State { start, found: RefCell::new(Vec::new()), chosen: RefCell::new(None) };
    let template = hd::template("문서 찾기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.into_inner()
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
        let _ = unsafe { windows::Win32::Graphics::Gdi::UpdateWindow(control) };
    }
}

/// The documents under `folder`, at most `LIMIT`; the flag tells whether more were left out.
fn documents(folder: &Path, inside: bool) -> (Vec<PathBuf>, bool) {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(next) = waiting.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if inside {
                    waiting.push(path);
                }
            } else if path.extension().and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx"))
            {
                if found.len() == LIMIT {
                    return (found, true);
                }
                found.push(path);
            }
        }
    }
    found.sort();
    (found, false)
}

/// Whether the document at `path` holds `words` in a body paragraph, letter case aside.
pub(crate) fn holds(path: &Path, words: &str) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false };
    let mut editor = jueony_editor_native::open();
    let Ok(version) = editor.open_read_only_document(&bytes) else { return false };
    let words = words.to_lowercase();
    for section in 0.. {
        if editor.paragraph(version, jueony_editor_native::Paragraph { section, index: 0 }).is_err() {
            break;
        }
        for index in 0.. {
            let Ok(line) = editor.paragraph(version, jueony_editor_native::Paragraph { section, index }) else { break };
            if line.to_lowercase().contains(&words) {
                return true;
            }
        }
    }
    false
}

fn search(window: HWND, state: &State) {
    let words = text(window, WORDS).trim().to_owned();
    let folder = PathBuf::from(text(window, FOLDER).trim());
    if words.is_empty() {
        return set_text(window, STATUS, "찾을 내용을 넣으세요.");
    }
    if !folder.is_dir() {
        return set_text(window, STATUS, "찾을 위치에 있는 폴더 경로를 넣으세요.");
    }
    set_text(window, STATUS, "찾는 중입니다...");
    let inside = unsafe { IsDlgButtonChecked(window, i32::from(INSIDE)) } == BST_CHECKED.0;
    let (candidates, cut) = documents(&folder, inside);
    let found: Vec<PathBuf> = candidates.iter().filter(|path| holds(path, &words)).cloned().collect();
    if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for path in &found {
            let row = path.strip_prefix(&folder).unwrap_or(path).display().to_string();
            let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
        if !found.is_empty() {
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
    }
    let note = if cut { format!(" 문서가 많아 처음 {LIMIT}개만 살폈습니다.") } else { String::new() };
    set_text(window, STATUS, &format!("문서 {}개 가운데 {}개에서 찾았습니다.{note}", candidates.len(), found.len()));
    *state.found.borrow_mut() = found;
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckDlgButton(window, i32::from(INSIDE), BST_CHECKED) };
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            set_text(window, FOLDER, &state.start.display().to_string());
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
        (FIND, 0) => search(window, state),
        // 열기, or a double click in the list.
        (OPEN, 0) | (LIST, 2) => {
            let row = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()
                .and_then(|list| usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok());
            match row.and_then(|row| state.found.borrow().get(row).cloned()) {
                Some(path) => {
                    *state.chosen.borrow_mut() = Some(path);
                    let _ = unsafe { EndDialog(window, OPEN as isize) };
                }
                None => set_text(window, STATUS, "열 문서를 목록에서 고르세요."),
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_fixture_is_found_by_its_text_only() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/a021-two-section.hwpx");
        let mut editor = jueony_editor_native::open();
        let version = editor.open_read_only_document(&std::fs::read(&fixture).unwrap()).unwrap();
        let first = editor.paragraph(version, jueony_editor_native::Paragraph { section: 0, index: 0 }).unwrap().to_owned();
        let word: String = first.chars().filter(|ch| !ch.is_control()).take(3).collect();
        assert!(!word.trim().is_empty(), "the fixture starts with text");
        assert!(super::holds(&fixture, &word.to_uppercase()), "found whatever the letter case");
        assert!(!super::holds(&fixture, "이 문서에는 없는 아주 긴 낱말 뭉치"));
        let (found, cut) = super::documents(fixture.parent().unwrap(), false);
        assert!(found.contains(&fixture) && !cut);
    }
}
