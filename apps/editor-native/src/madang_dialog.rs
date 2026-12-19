//! Hangul 2024's 문서마당 dialog (Ctrl+Alt+N), laid out from Hangul's own (measured through UI
//! Automation), filled with Jueony's own templates: a blank document, Jueony's practice official
//! letter, and the active 업무's 기관 양식. No Hancom template is listed or copied. 열기 opens the
//! chosen template as a new untitled document, as Hangul opens a 서식 파일.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};

const OPEN: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// 문서마당 꾸러미's list, then 서식 파일 찾기's query, button and list.
const PACKAGE_LIST: u16 = 3301;
const QUERY: u16 = 3321;
const FIND: u16 = 3322;
const FOUND_LIST: u16 = 3323;
const PREVIEW: u16 = 3340;
const OPEN_FILE: u16 = 3341;
const MANAGE: u16 = 3342;
const FOLDER: u16 = 3343;
/// The tab that searches; the others show one list, filled for each.
const FIND_INDEX: usize = 3;
/// Where 내 서식's folder is kept.
pub(crate) const FOLDER_KEY: &str = "madang.folder";
const PACKAGE_TAB: std::ops::RangeInclusive<u16> = 3300..=3319;
const FIND_TAB: std::ops::RangeInclusive<u16> = 3320..=3339;
/// LBN_SELCHANGE and LBN_DBLCLK.
const CHANGED: u16 = 1;
const DOUBLE: u16 = 2;

// Hangul 2024's 문서마당 is 798 x 480 with its title bar.
static LAYOUT: Layout = Layout {
    width: 796,
    height: 449,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 11, labels: &["문서마당 꾸러미", "최근", "내 서식", "서식 파일 찾기"] },
        Decor::Frame([15, 40, 654, 354]),
        Decor::Frame([452, 87, 200, 290]),
    ],
};

static CONTROLS: [Control; 14] = [
    c(OPEN, Kind::DefaultButton, [681, 11, 103, 28], "열기(&D)"),
    c(CANCEL, Kind::Button, [681, 45, 103, 28], "취소"),
    c(3300, Kind::Label, [40, 54, 150, 22], "서식 파일"),
    c(3302, Kind::Label, [302, 54, 120, 22], "꾸러미"),
    c(PACKAGE_LIST, Kind::List, [29, 78, 420, 302], ""),
    c(3320, Kind::Label, [32, 55, 86, 24], "찾을 서식 파일"),
    field(QUERY, [125, 58, 222, 18], ""),
    c(FIND, Kind::Button, [368, 54, 80, 26], "찾기(&F)"),
    c(FOUND_LIST, Kind::List, [29, 90, 420, 290], ""),
    c(0, Kind::Label, [452, 57, 60, 24], "미리 보기"),
    c(PREVIEW, Kind::Status, [460, 95, 184, 274], ""),
    c(OPEN_FILE, Kind::Button, [15, 403, 210, 26], "등록되지 않은 서식 파일 불러오기..."),
    c(MANAGE, Kind::Button, [233, 403, 130, 26], "업무 양식 관리..."),
    c(FOLDER, Kind::Button, [371, 403, 130, 26], "내 서식 폴더..."),
];

/// Where a listed template comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MadangSource {
    /// 빈 문서.
    Blank,
    /// Jueony's practice official letter with `{{항목}}` fields.
    PracticeLetter,
    /// The active 업무's template at this index.
    Business(usize),
    /// Jueony's own template at this index of `own_templates::OWN_TEMPLATES`.
    Own(usize),
    /// 최근: a recent document, used as a template.
    Recent(usize),
    /// 내 서식: a file of the user's own folder.
    Folder(usize),
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MadangRow {
    pub(crate) name: String,
    pub(crate) package: String,
    /// What 미리 보기 shows.
    pub(crate) detail: String,
    pub(crate) source: MadangSource,
}

/// What 문서마당 was closed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MadangChoice {
    Open(MadangSource),
    /// 등록되지 않은 서식 파일 불러오기.
    OpenFile,
    /// 업무 양식 관리: the 기관 양식 catalog.
    Manage,
    /// 내 서식 폴더: choose another folder, then show 문서마당 again.
    Folder,
}

/// The list: Jueony's two basic templates, then the active 업무's, each `(name, detail)`.
pub(crate) fn madang_rows(workspace: Option<&str>, business: &[(String, String)]) -> Vec<MadangRow> {
    let letter = jueony_editor_native::business_template::SYNTHETIC_OFFICIAL_LETTER_ROWS.join("\r\n");
    let mut rows = vec![
        MadangRow {
            name: "빈 문서".to_owned(), package: "기본".to_owned(),
            detail: "아무 내용 없는 새 문서를 엽니다.".to_owned(), source: MadangSource::Blank,
        },
        MadangRow {
            name: "공문 연습 양식".to_owned(), package: "기본".to_owned(),
            detail: format!("Jueony가 만든 연습용 공문입니다. {{{{항목}}}} 자리를 채워 씁니다.\r\n\r\n{letter}"),
            source: MadangSource::PracticeLetter,
        },
    ];
    if let Some(workspace) = workspace {
        let package = format!("업무: {workspace}");
        rows.extend(business.iter().enumerate().map(|(index, (name, detail))| MadangRow {
            name: name.clone(), package: package.clone(), detail: detail.clone(), source: MadangSource::Business(index),
        }));
    }
    rows
}

/// 내 서식's folder (empty when none is chosen) and the documents in it, by name.
pub(crate) fn folder_templates() -> (String, Vec<std::path::PathBuf>) {
    let folder = crate::own_settings::text(FOLDER_KEY);
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(folder.trim()).into_iter().flatten().flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && crate::file_dialog::document_format(path).is_some()
            && !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('~')))
        .take(500).collect();
    files.sort();
    (folder, files)
}

/// The rows after `madang_rows`: Jueony's own templates, the recent documents and the files of
/// the user's `folder`.
pub(crate) fn more_rows(recent: &[std::path::PathBuf], folder: &str, mine: &[std::path::PathBuf]) -> Vec<MadangRow> {
    let name = |path: &std::path::PathBuf| path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let own = crate::own_templates::OWN_TEMPLATES.iter().enumerate().map(|(index, template)| MadangRow {
        name: template.name.to_owned(), package: "Jueony 서식".to_owned(), detail: template.detail.to_owned(), source: MadangSource::Own(index),
    });
    let recent = recent.iter().enumerate().map(|(index, path)| MadangRow {
        name: name(path), package: "최근 문서".to_owned(),
        detail: format!("이 문서의 내용으로 새 문서를 엽니다.\r\n\r\n{}", path.display()), source: MadangSource::Recent(index),
    });
    let mine = mine.iter().enumerate().map(|(index, path)| MadangRow {
        name: name(path), package: "내 서식".to_owned(), detail: format!("내 서식 폴더: {folder}\r\n\r\n{}", path.display()), source: MadangSource::Folder(index),
    });
    own.chain(recent).chain(mine).collect()
}

/// The tab whose list shows a row.
fn tab_of(row: &MadangRow) -> usize {
    match row.source {
        MadangSource::Blank | MadangSource::PracticeLetter | MadangSource::Business(_) | MadangSource::Own(_) => 0,
        MadangSource::Recent(_) => 1,
        MadangSource::Folder(_) => 2,
    }
}

/// 서식 파일 찾기: the rows whose name, package or detail holds every word of `query`, ignoring case.
pub(crate) fn find_rows(rows: &[MadangRow], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    rows.iter().enumerate().filter(|(_, row)| {
        let haystack = format!("{}\n{}\n{}", row.name, row.package, row.detail).to_lowercase();
        words.iter().all(|word| haystack.contains(word.as_str()))
    }).map(|(index, _)| index).collect()
}

/// A list line: name, then package in the second column.
pub(crate) fn list_line(row: &MadangRow) -> String {
    format!("{}\t{}", row.name.replace('\t', " "), row.package.replace('\t', " "))
}

struct State {
    rows: Vec<MadangRow>,
    /// Shown under 미리 보기 when no 업무 is chosen.
    note: Option<String>,
    tab: Cell<usize>,
    /// Row indices the first three tabs' list shows now.
    listed: RefCell<Vec<usize>>,
    /// Row indices 서식 파일 찾기 lists.
    found: RefCell<Vec<usize>>,
    chosen: Cell<Option<MadangChoice>>,
}

/// Shows 문서마당 over `rows`; `note` explains a missing 업무.
pub(crate) fn show(owner: HWND, rows: Vec<MadangRow>, note: Option<String>) -> Option<MadangChoice> {
    let state = State { rows, note, tab: Cell::new(0), listed: RefCell::new(Vec::new()), found: RefCell::new(Vec::new()), chosen: Cell::new(None) };
    let template = hd::template("문서마당", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.get()
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn fill_list(window: HWND, id: u16, rows: &[MadangRow], indices: &[usize]) {
    let Some(list) = item(window, id) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in indices.iter().filter_map(|index| rows.get(*index)) {
        let wide: Vec<u16> = list_line(row).encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if !indices.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
    }
}

/// The row the visible list has selected.
fn selected(window: HWND, state: &State) -> Option<usize> {
    let searching = state.tab.get() == FIND_INDEX;
    let id = if searching { FOUND_LIST } else { PACKAGE_LIST };
    let index = usize::try_from(unsafe { SendMessageW(item(window, id)?, LB_GETCURSEL, None, None) }.0).ok()?;
    if searching { state.found.borrow().get(index).copied() } else { state.listed.borrow().get(index).copied() }
}

fn show_selected(window: HWND, state: &State) {
    let row = selected(window, state).and_then(|index| state.rows.get(index));
    let mut detail = row.map(|row| row.detail.clone()).unwrap_or_default();
    if let Some(note) = state.note.as_deref().filter(|_| state.tab.get() == 0) {
        detail = if detail.is_empty() { note.to_owned() } else { format!("{detail}\r\n\r\n{note}") };
    }
    if row.is_none() {
        match state.tab.get() {
            1 => detail = "최근에 연 문서가 없습니다.".to_owned(),
            2 => detail = "서식으로 쓸 HWP·HWPX 파일이 없습니다. 아래의 내 서식 폴더... 단추로 폴더를 고르세요.".to_owned(),
            _ => {}
        }
    }
    set_text(window, PREVIEW, &detail);
    if let Some(button) = item(window, OPEN) {
        let _ = unsafe { EnableWindow(button, row.is_some()) };
    }
}

fn show_tab(window: HWND, state: &State, tab: usize) {
    state.tab.set(tab);
    for (index, ids) in [PACKAGE_TAB, FIND_TAB].into_iter().enumerate() {
        for id in ids {
            if let Some(control) = item(window, id) {
                let _ = unsafe { ShowWindow(control, if index == usize::from(tab == FIND_INDEX) { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    if tab != FIND_INDEX {
        let listed: Vec<usize> = (0..state.rows.len()).filter(|index| tab_of(&state.rows[*index]) == tab).collect();
        fill_list(window, PACKAGE_LIST, &state.rows, &listed);
        *state.listed.borrow_mut() = listed;
    }
    hd::set_active_tab(window, tab);
    show_selected(window, state);
}

fn search(window: HWND, state: &State) {
    let mut buffer = [0_u16; 256];
    let length = item(window, QUERY).map_or(0, |field| unsafe { GetWindowTextW(field, &mut buffer) } as usize);
    let found = find_rows(&state.rows, &String::from_utf16_lossy(&buffer[..length]));
    fill_list(window, FOUND_LIST, &state.rows, &found);
    *state.found.borrow_mut() = found;
    show_selected(window, state);
}

fn finish(window: HWND, state: &State, choice: MadangChoice) {
    state.chosen.set(Some(choice));
    let _ = unsafe { EndDialog(window, OPEN as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 0 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        show_tab(window, state, 0);
        // `place` queues focus for the first field, which sits on the hidden 서식 파일 찾기 page;
        // this later WM_NEXTDLGCTL gives it to the list instead.
        if let Some(list) = item(window, PACKAGE_LIST) {
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), 0x0028, WPARAM(list.0 as usize), LPARAM(1))
            };
        }
        return 0;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                show_tab(window, state, tab);
            }
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
            }
            (OPEN, 0) | (PACKAGE_LIST | FOUND_LIST, DOUBLE) => {
                // Enter in the 찾을 서식 파일 box searches, as Hangul's does.
                let focus = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() };
                if word.0 as u16 == OPEN && state.tab.get() == FIND_INDEX && item(window, QUERY) == Some(focus) {
                    search(window, state);
                } else if let Some(row) = selected(window, state).and_then(|index| state.rows.get(index)) {
                    finish(window, state, MadangChoice::Open(row.source));
                }
            }
            (FIND, 0) => search(window, state),
            (PACKAGE_LIST | FOUND_LIST, CHANGED) => show_selected(window, state),
            (OPEN_FILE, 0) => finish(window, state, MadangChoice::OpenFile),
            (MANAGE, 0) => finish(window, state, MadangChoice::Manage),
            (FOLDER, 0) => finish(window, state, MadangChoice::Folder),
            _ => return 0,
        },
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn business() -> Vec<(String, String)> {
        vec![("출장 신청서".to_owned(), "기관: 가나시청".to_owned()), ("결과 보고".to_owned(), "문서 종류: 결과 보고".to_owned())]
    }

    #[test]
    fn the_list_starts_with_jueonys_own_templates_then_the_workspace() {
        let rows = madang_rows(None, &business());
        assert_eq!(rows.iter().map(|row| row.source).collect::<Vec<_>>(), [MadangSource::Blank, MadangSource::PracticeLetter]);
        assert!(rows[1].detail.contains("{{제목}}"), "the practice letter shows its fields");
        assert!(rows[1].detail.contains(jueony_editor_native::business_template::SYNTHETIC_FORM_NOTICE));
        let rows = madang_rows(Some("예산"), &business());
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2].source, MadangSource::Business(0));
        assert_eq!(rows[3].package, "업무: 예산");
        assert_eq!(list_line(&rows[2]), "출장 신청서\t업무: 예산");
    }

    #[test]
    fn finding_matches_every_word_in_name_package_or_detail() {
        let rows = madang_rows(Some("예산"), &business());
        assert_eq!(find_rows(&rows, ""), Vec::<usize>::new());
        assert_eq!(find_rows(&rows, "공문"), vec![1]);
        assert_eq!(find_rows(&rows, "예산 보고"), vec![3]);
        assert_eq!(find_rows(&rows, "가나시청"), vec![2]);
        assert_eq!(find_rows(&rows, "없는말"), Vec::<usize>::new());
    }

    #[test]
    fn every_control_fits_and_tab_pages_do_not_overlap() {
        for control in CONTROLS.iter() {
            assert!(control.rect[0] + control.rect[2] <= LAYOUT.width && control.rect[1] + control.rect[3] <= LAYOUT.height);
            assert!(!(PACKAGE_TAB.contains(&control.id) && FIND_TAB.contains(&control.id)));
        }
        assert!(PACKAGE_TAB.contains(&PACKAGE_LIST) && FIND_TAB.contains(&FOUND_LIST) && FIND_TAB.contains(&QUERY));
    }
}
