//! Hangul 2024's 문서 찾기: looks through the documents in a folder for ones whose body text
//! holds the words asked for and that fit the 제목, 지은이, 고친 날짜, 종류 and 크기 given, and opens
//! the one chosen. The search reads each file on this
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
const TITLE: u16 = 2757;
const AUTHOR: u16 = 2758;
const FROM: u16 = 2759;
const TO: u16 = 2760;
const KIND: u16 = 2761;
const LEAST: u16 = 2762;
const MOST: u16 = 2763;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// Files read in one search; a larger folder is reported as cut short.
const LIMIT: usize = 400;

static LAYOUT: Layout = Layout { width: 560, height: 500, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 27] = [
    c(FIND, Kind::DefaultButton, [466, 14, 82, 26], "찾기(&F)"),
    c(OPEN, Kind::Button, [466, 46, 82, 26], "열기(&O)"),
    c(CANCEL, Kind::Button, [466, 78, 82, 26], "닫기"),
    c(0, Kind::LabelRight, [16, 16, 70, 20], "찾을 내용"),
    field(WORDS, [94, 16, 356, 20], ""),
    c(0, Kind::LabelRight, [16, 46, 70, 20], "찾을 위치"),
    field(FOLDER, [94, 46, 356, 20], ""),
    c(INSIDE, Kind::Check, [94, 74, 200, 20], "하위 폴더 포함"),
    c(0, Kind::Section, [16, 104, 532, 16], "찾을 조건"),
    c(0, Kind::LabelRight, [16, 126, 70, 20], "제목"),
    field(TITLE, [94, 126, 180, 20], ""),
    c(0, Kind::LabelRight, [286, 126, 60, 20], "지은이"),
    field(AUTHOR, [354, 126, 186, 20], ""),
    c(0, Kind::LabelRight, [16, 156, 70, 20], "고친 날짜"),
    field(FROM, [94, 156, 80, 20], ""),
    c(0, Kind::Label, [178, 156, 16, 20], "~"),
    field(TO, [194, 156, 80, 20], ""),
    c(0, Kind::LabelRight, [286, 156, 60, 20], "종류"),
    c(KIND, Kind::Combo, [350, 154, 194, 23], ""),
    c(0, Kind::LabelRight, [16, 186, 70, 20], "크기"),
    field(LEAST, [94, 186, 60, 20], "KB"),
    c(0, Kind::Label, [178, 186, 16, 20], "~"),
    field(MOST, [194, 186, 60, 20], "KB"),
    c(0, Kind::Label, [286, 186, 260, 20], "날짜는 2026-12-20처럼 넣습니다."),
    c(0, Kind::Section, [16, 214, 532, 16], "찾은 문서"),
    c(LIST, Kind::List, [18, 238, 530, 218], ""),
    c(STATUS, Kind::Status, [18, 466, 530, 20], "찾을 내용이나 조건을 넣고 찾기를 누르세요."),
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

/// What a document must be besides holding the words.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Conditions {
    pub(crate) title: String,
    pub(crate) author: String,
    /// 고친 날짜, first and last day as year, month and day.
    pub(crate) from: Option<(u16, u16, u16)>,
    pub(crate) to: Option<(u16, u16, u16)>,
    /// `hwp` or `hwpx` alone.
    pub(crate) kind: Option<&'static str>,
    /// KB.
    pub(crate) least: Option<u64>,
    pub(crate) most: Option<u64>,
}

/// `2026-12-20`, `2026.12.20` or `20261220`.
fn day(text: &str) -> Result<Option<(u16, u16, u16)>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let parts: Vec<u16> = if text.len() == 8 && text.chars().all(|ch| ch.is_ascii_digit()) {
        [&text[..4], &text[4..6], &text[6..]].iter().filter_map(|part| part.parse().ok()).collect()
    } else {
        text.split(['-', '.', '/']).map(str::trim).filter(|part| !part.is_empty()).map(|part| part.parse::<u16>().map_err(|_| ())).collect::<Result<_, _>>()?
    };
    match parts[..] {
        [year, month, day] if year >= 1980 && (1..=12).contains(&month) && (1..=31).contains(&day) => Ok(Some((year, month, day))),
        _ => Err(()),
    }
}

fn size(text: &str) -> Result<Option<u64>, ()> {
    let text = text.trim();
    if text.is_empty() { Ok(None) } else { text.parse().map(Some).map_err(|_| ()) }
}

impl Conditions {
    fn read(window: HWND) -> Result<Self, &'static str> {
        let date = "고친 날짜는 2026-12-20처럼 넣으세요.";
        let bytes = "크기는 KB 숫자로 넣으세요.";
        Ok(Self {
            title: text(window, TITLE).trim().to_lowercase(), author: text(window, AUTHOR).trim().to_lowercase(),
            from: day(&text(window, FROM)).map_err(|()| date)?, to: day(&text(window, TO)).map_err(|()| date)?,
            kind: match hd::combo_selection(window, KIND) { Some(1) => Some("hwp"), Some(2) => Some("hwpx"), _ => None },
            least: size(&text(window, LEAST)).map_err(|()| bytes)?, most: size(&text(window, MOST)).map_err(|()| bytes)?,
        })
    }

    /// Whether the file itself fits: its kind, size and 고친 날짜.
    pub(crate) fn fit_file(&self, path: &Path) -> bool {
        let kind = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
        if self.kind.is_some_and(|wanted| !wanted.eq_ignore_ascii_case(kind)) {
            return false;
        }
        if self.least.is_none() && self.most.is_none() && self.from.is_none() && self.to.is_none() {
            return true;
        }
        let Ok(metadata) = std::fs::metadata(path) else { return false };
        let length = metadata.len();
        let fits = self.least.is_none_or(|least| length >= least * 1024) && self.most.is_none_or(|most| length <= most * 1024);
        let changed = metadata.modified().ok().and_then(crate::document_info::local_day);
        fits && self.from.is_none_or(|from| changed.is_some_and(|changed| changed >= from)) && self.to.is_none_or(|to| changed.is_some_and(|changed| changed <= to))
    }

    /// Whether the document's 제목 and 지은이 fit, letter case aside.
    fn fit_summary(&self, values: &[String; 6]) -> bool {
        values[0].to_lowercase().contains(&self.title) && values[2].to_lowercase().contains(&self.author)
    }
}

/// Whether the document at `path` fits the conditions and holds `words` (any when empty).
fn fits(path: &Path, words: &str, conditions: &Conditions) -> bool {
    if !conditions.fit_file(path) {
        return false;
    }
    if !conditions.title.is_empty() || !conditions.author.is_empty() {
        let Ok(bytes) = std::fs::read(path) else { return false };
        let mut editor = jueony_editor_native::open();
        let summary = editor.open_read_only_document(&bytes).ok().and_then(|version| editor.document_summary(version).ok());
        if !summary.is_some_and(|(values, _)| conditions.fit_summary(&values)) {
            return false;
        }
    }
    words.is_empty() || holds(path, words)
}

fn search(window: HWND, state: &State) {
    let words = text(window, WORDS).trim().to_owned();
    let folder = PathBuf::from(text(window, FOLDER).trim());
    let conditions = match Conditions::read(window) {
        Ok(conditions) => conditions,
        Err(message) => return set_text(window, STATUS, message),
    };
    if words.is_empty() && conditions == Conditions::default() {
        return set_text(window, STATUS, "찾을 내용이나 조건을 넣으세요.");
    }
    if !folder.is_dir() {
        return set_text(window, STATUS, "찾을 위치에 있는 폴더 경로를 넣으세요.");
    }
    set_text(window, STATUS, "찾는 중입니다...");
    let inside = unsafe { IsDlgButtonChecked(window, i32::from(INSIDE)) } == BST_CHECKED.0;
    let place = folder.clone();
    let searched = crate::long_work::run(window, "문서 찾기", "문서를 찾는 중입니다.", move |progress| {
        let (candidates, cut) = documents(&place, inside);
        let mut found = Vec::new();
        for (index, path) in candidates.iter().enumerate() {
            if progress.stopped() {
                break;
            }
            progress.step(index as u32, candidates.len() as u32);
            progress.tell(path.file_name().unwrap_or_default().to_string_lossy());
            if fits(path, &words, &conditions) {
                found.push(path.clone());
            }
        }
        (candidates, cut, found)
    });
    let (candidates, cut, found) = match searched {
        Ok(searched) => searched,
        Err(stopped) => return set_text(window, STATUS, stopped.notice()),
    };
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
        hd::fill_combo(window, KIND, &["모든 문서", "한글 문서 (*.hwp)", "한글 표준 문서 (*.hwpx)"], 0);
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
