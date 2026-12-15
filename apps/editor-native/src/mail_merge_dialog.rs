//! Hangul 2024's 메일 머지 필드 넣기 (Ctrl+K,M) and 메일 머지 만들기 (Alt+M) dialogs, laid out
//! from Hangul's own. Jueony puts in a field from the 주소록 list or by name (Hangul's two tabs) and merges from the
//! Windows address book, a Hangul data file, a CSV file or a DBF table onto the printer, the
//! screen, a file or mail. 인쇄 설정 opens Jueony's 인쇄 dialog and keeps its choice for 프린터.
//! Outlook 주소록 reads classic Outlook's 연락처 where it is installed; 필드 위치에 반영 is
//! offered but changes nothing, as in Hangul for a plain document (see `MAKE_CONTROLS`).

use std::cell::RefCell;
use std::path::PathBuf;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
pub(crate) const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// EN_CHANGE, LBN_SELCHANGE and LBN_DBLCLK.
const EDIT_CHANGED: u16 = 0x0300;
const LIST_CHANGED: u16 = 1;
const LIST_DOUBLE: u16 = 2;

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 1024];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length]).trim().to_owned()
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

pub(crate) fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

pub(crate) fn run<T>(owner: HWND, title: &str, layout: &'static Layout, state: &T, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize) {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(proc), LPARAM((state as *const T) as isize),
        )
    };
}

// 메일 머지 필드 넣기

const NAME: u16 = 2301;
const NAMES: u16 = 2302;
const ADDRESS: u16 = 2303;

/// Hangul 2024's two tabs (12-15): 주소록 필드 선택하기 lists the address book's fields, 필드 만들기
/// takes a name or number. Controls by tab, as `show_tab` shows them (labels included).
const TAB_LABELS: [&str; 2] = ["주소록 필드 선택하기", "필드 만들기"];
const ADDRESS_HINT: u16 = 2304;
const NAME_HINT: u16 = 2305;
const TAB_CONTROLS: [&[u16]; 2] = [&[ADDRESS_HINT, ADDRESS], &[NAME_HINT, NAME, NAMES]];

// Hangul's window is 449 x 382 with its title bar; these are client pixels.
static FIELD_LAYOUT: Layout = Layout {
    width: 447,
    height: 351,
    controls: &FIELD_CONTROLS,
    decor: &[hd::Decor::Tabs { x: 25, y: 19, labels: &TAB_LABELS }, hd::Decor::Frame([15, 40, 328, 295])],
};

static FIELD_CONTROLS: [Control; 7] = [
    c(OK, Kind::DefaultButton, [355, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [355, 45, 80, 28], "취소"),
    c(ADDRESS_HINT, Kind::Label, [32, 60, 200, 24], "필드 이름을 선택하세요."),
    c(ADDRESS, Kind::List, [29, 87, 300, 228], ""),
    c(NAME_HINT, Kind::Label, [32, 60, 200, 24], "필드 번호나 이름을 입력하세요."),
    field(NAME, [37, 93, 285, 18], ""),
    c(NAMES, Kind::List, [29, 117, 300, 198], ""),
];

/// The tab Hangul last used; the window opens on it (주소록 필드 선택하기 at first).
static LAST_TAB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct FieldState {
    existing: Vec<String>,
    /// The list starts with a name made before: Hangul opens with the latest one chosen.
    made: bool,
    /// 주소록 필드 선택하기: each label and the command Hangul stores for it.
    address: Vec<(&'static str, String)>,
    tab: std::cell::Cell<usize>,
    /// The 주소록 row first chosen.
    row: usize,
    /// 고치기 on a 필드 만들기 field: its name, filled in at the start.
    initial: String,
    chosen: RefCell<Option<String>>,
}

/// Where 메일 머지 필드 넣기 opens: (tab, 주소록 row, name for 필드 만들기). Hangul 2024 opens on the tab
/// last used, for 고치기 too (12-15); 고치기 fills 필드 만들기 with the field's name (an 주소록 field's
/// label) and chooses an 주소록 field's own row (12-14).
pub(crate) fn field_start(address: &[(&str, String)], command: Option<&str>, last_tab: usize) -> (usize, usize, String) {
    let tab = last_tab.min(1);
    match command {
        None => (tab, 0, String::new()),
        Some(command) => {
            let row = address.iter().position(|(_, stored)| stored.lines().eq(command.lines())).unwrap_or(0);
            (tab, row, command.lines().next().unwrap_or("").trim().to_owned())
        }
    }
}

/// Names made on 필드 만들기, the latest first. Hangul 2024 lists the names made before there, in
/// another run too, with the latest one chosen (12-15; it keeps them in its registry, under
/// `MailMerge\FieldMRU`); Jueony keeps them with its other settings, in `mail_merge_fields.txt`.
/// `None` until the file has been read.
static MADE_NAMES: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

const MADE_NAMES_FILE: &str = "mail_merge_fields.txt";
/// The names kept; older ones drop off the end.
const MADE_NAMES_KEPT: usize = 100;

/// The names a `mail_merge_fields.txt` holds: one a line, the latest first, each once.
pub(crate) fn parse_made_names(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    // A file saved by another editor may start with a byte-order mark.
    for line in text.trim_start_matches('\u{feff}').lines() {
        let name = line.trim();
        if crate::mail_merge_data::valid_field_name(name) && !names.iter().any(|known| known == name) && names.len() < MADE_NAMES_KEPT {
            names.push(name.to_owned());
        }
    }
    names
}

pub(crate) fn format_made_names(names: &[String]) -> String {
    names.iter().map(|name| format!("{name}\n")).collect()
}

/// `name` becomes the latest made name.
pub(crate) fn remember_made_name(names: &mut Vec<String>, name: &str) {
    names.retain(|known| known != name);
    names.insert(0, name.to_owned());
    names.truncate(MADE_NAMES_KEPT);
}

pub(crate) fn load_made_names(file: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(file).map(|text| parse_made_names(&text)).unwrap_or_default()
}

pub(crate) fn save_made_names(file: &std::path::Path, names: &[String]) -> bool {
    std::fs::write(file, format_made_names(names)).is_ok()
}

/// The made names, read from the user's settings the first time. Tests never read the user's file.
fn made_names() -> Vec<String> {
    let Ok(mut kept) = MADE_NAMES.lock() else { return Vec::new() };
    kept.get_or_insert_with(|| {
        if cfg!(test) { Vec::new() } else { crate::phrases::named_file(MADE_NAMES_FILE).map(|file| load_made_names(&file)).unwrap_or_default() }
    }).clone()
}

/// Keeps `name` as the latest made name, in the user's settings too.
fn keep_made_name(name: &str) {
    let mut names = made_names();
    remember_made_name(&mut names, name);
    if !cfg!(test) {
        if let Some(file) = crate::phrases::named_file(MADE_NAMES_FILE) {
            save_made_names(&file, &names);
        }
    }
    if let Ok(mut kept) = MADE_NAMES.lock() {
        *kept = Some(names);
    }
}

/// The 필드 만들기 list: `made` (the latest first), then the document's field names, each once.
pub(crate) fn made_list(made: &[String], existing: &[String]) -> Vec<String> {
    let mut shown: Vec<String> = Vec::new();
    for name in made.iter().chain(existing) {
        if !shown.contains(name) {
            shown.push(name.clone());
        }
    }
    shown
}

fn open_field_dialog(owner: HWND, existing: Vec<String>, command: Option<&str>) -> Option<String> {
    let made = made_names();
    let existing = made_list(&made, &existing);
    let address = jueony_editor_native::mail_merge_address_fields();
    let (tab, row, initial) = field_start(&address, command, LAST_TAB.load(std::sync::atomic::Ordering::Relaxed));
    let state = FieldState { existing, made: !made.is_empty(), address, tab: std::cell::Cell::new(tab), row, initial, chosen: RefCell::new(None) };
    run(owner, "메일 머지 필드 넣기", &FIELD_LAYOUT, &state, field_proc);
    state.chosen.take()
}

/// 메일 머지 필드 넣기: the command of the field to put in: an 주소록 field's (its label, a line
/// break and its address book property) or a name typed or picked on 필드 만들기.
pub(crate) fn field_name(owner: HWND, existing: Vec<String>) -> Option<String> {
    open_field_dialog(owner, existing, None)
}

/// 고치기 on a 메일 머지 표시: Hangul 2024 (12-14) opens the same 메일 머지 필드 넣기 window with 넣기,
/// on the field's own tab and entry.
pub(crate) fn edit_field_name(owner: HWND, existing: Vec<String>, current: &str) -> Option<String> {
    open_field_dialog(owner, existing, Some(current))
}

fn list_text(window: HWND, index: usize) -> Option<String> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(NAMES)) }.ok()?;
    let length = usize::try_from(unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(index)), None) }.0).ok()?;
    let mut buffer = vec![0_u16; length + 1];
    unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(index)), Some(LPARAM(buffer.as_mut_ptr() as isize))) };
    Some(String::from_utf16_lossy(&buffer[..length]))
}

fn list_selection(window: HWND, id: u16) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn add_rows(window: HWND, id: u16, rows: impl Iterator<Item = String>) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return };
    for row in rows {
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
}

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in TAB_CONTROLS.iter().enumerate() {
        for id in *ids {
            show(window, *id, index == tab);
        }
    }
}

/// 넣기 is on while the tab has something to put in.
fn refresh_field(window: HWND, state: &FieldState) {
    let ready = match state.tab.get() {
        0 => list_selection(window, ADDRESS).is_some_and(|row| row < state.address.len()),
        _ => crate::mail_merge_data::valid_field_name(&text(window, NAME)),
    };
    enable(window, OK, ready);
}

/// The command 넣기 puts in from the shown tab.
fn field_choice(window: HWND, state: &FieldState) -> Option<String> {
    match state.tab.get() {
        0 => list_selection(window, ADDRESS).and_then(|row| state.address.get(row)).map(|(_, command)| command.clone()),
        _ => Some(text(window, NAME)).filter(|name| crate::mail_merge_data::valid_field_name(name)),
    }
}

unsafe extern "system" fn field_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &FIELD_LAYOUT);
        if let Some(state) = field_state(window) {
            let mut shown: Vec<&String> = Vec::new();
            for name in &state.existing {
                if !shown.contains(&name) {
                    shown.push(name);
                }
            }
            add_rows(window, NAMES, shown.into_iter().cloned());
            if state.made {
                // The latest made name is chosen, the name box left as it is (Hangul 2024, 12-15).
                if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(NAMES)) } {
                    unsafe { SendMessageW(list, windows::Win32::UI::WindowsAndMessaging::LB_SETCURSEL, Some(WPARAM(0)), None) };
                }
            }
            add_rows(window, ADDRESS, state.address.iter().map(|(label, _)| (*label).to_owned()));
            if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(ADDRESS)) } {
                unsafe { SendMessageW(list, windows::Win32::UI::WindowsAndMessaging::LB_SETCURSEL, Some(WPARAM(state.row)), None) };
            }
            set_text(window, NAME, &state.initial);
            hd::set_active_tab(window, state.tab.get());
            show_tab(window, state.tab.get());
            refresh_field(window, state);
        }
        return 0;
    }
    let Some(state) = field_state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDOWN {
        let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
        if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
            state.tab.set(tab);
            hd::set_active_tab(window, tab);
            show_tab(window, tab);
            refresh_field(window, state);
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (OK, 0) | (NAMES | ADDRESS, LIST_DOUBLE) => {
            if let Some(command) = field_choice(window, state) {
                LAST_TAB.store(state.tab.get(), std::sync::atomic::Ordering::Relaxed);
                if state.tab.get() == 1 {
                    keep_made_name(&command);
                }
                *state.chosen.borrow_mut() = Some(command);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (NAMES, LIST_CHANGED) => {
            if let Some(name) = list_selection(window, NAMES).and_then(|index| list_text(window, index)) {
                set_text(window, NAME, &name);
            }
        }
        (ADDRESS, LIST_CHANGED) | (NAME, EDIT_CHANGED) => refresh_field(window, state),
        _ => return 0,
    }
    1
}

fn field_state(window: HWND) -> Option<&'static FieldState> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const FieldState).as_ref() }
}

// 메일 머지 만들기

const ADDRESS_BOOK: u16 = 2400;
const OUTLOOK: u16 = 2401;
const HANGUL_FILE: u16 = 2402;
const SHEET_FILE: u16 = 2403;
const DBF_FILE: u16 = 2404;
const HANGUL_PATH: u16 = 2410;
const HANGUL_PICK: u16 = 2411;
const SHEET_PATH: u16 = 2412;
const SHEET_PICK: u16 = 2413;
const DBF_PATH: u16 = 2414;
const DBF_PICK: u16 = 2415;
const DBF_CODE: u16 = 2416;
const PRINTER: u16 = 2420;
const SCREEN: u16 = 2421;
const FILE: u16 = 2422;
const MAIL: u16 = 2423;
const PRINT_SETUP: u16 = 2424;
const CONTINUE: u16 = 2425;
const FIELD_PLACE: u16 = 2426;
const FILE_LABEL: u16 = 2430;
const FILE_PATH: u16 = 2431;
const FILE_PICK: u16 = 2432;
const SUBJECT_LABEL: u16 = 2433;
const SUBJECT: u16 = 2434;
const AS_BODY: u16 = 2435;
const AS_ATTACHMENT: u16 = 2436;
const ADDRESS_LABEL: u16 = 2437;
const ADDRESS_FIELD: u16 = 2438;

/// The controls each 출력 방향 shows under its radios, as Hangul swaps them.
const PRINT_PANEL: [u16; 3] = [PRINT_SETUP, CONTINUE, FIELD_PLACE];
const FILE_PANEL: [u16; 5] = [FILE_LABEL, FILE_PATH, FILE_PICK, CONTINUE, FIELD_PLACE];
const MAIL_PANEL: [u16; 6] = [SUBJECT_LABEL, SUBJECT, AS_BODY, AS_ATTACHMENT, ADDRESS_LABEL, ADDRESS_FIELD];

static MAKE_LAYOUT: Layout = Layout { width: 498, height: 441, controls: &MAKE_CONTROLS, decor: &[] };

static MAKE_CONTROLS: [Control; 32] = [
    c(OK, Kind::DefaultButton, [406, 11, 80, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [406, 45, 80, 28], "취소"),
    c(0, Kind::Section, [26, 21, 357, 16], "자료 종류"),
    off(ADDRESS_BOOK, Kind::Radio, [41, 46, 60, 18], "주소록"),
    off(OUTLOOK, Kind::Radio, [41, 70, 110, 18], "Outlook 주소록"),
    c(HANGUL_FILE, Kind::Radio, [41, 94, 80, 18], "한글 파일"),
    c(SHEET_FILE, Kind::Radio, [41, 148, 105, 18], "한셀/엑셀 파일"),
    c(DBF_FILE, Kind::Radio, [41, 202, 80, 18], "DBF 파일"),
    field(HANGUL_PATH, [67, 118, 262, 18], ""),
    c(HANGUL_PICK, Kind::Button, [343, 115, 24, 24], "..."),
    field(SHEET_PATH, [67, 172, 262, 18], ""),
    c(SHEET_PICK, Kind::Button, [343, 169, 24, 24], "..."),
    field(DBF_PATH, [67, 226, 262, 18], ""),
    c(DBF_PICK, Kind::Button, [343, 223, 24, 24], "..."),
    c(DBF_CODE, Kind::Combo, [62, 253, 110, 24], ""),
    c(0, Kind::Section, [26, 286, 357, 16], "출력 방향"),
    c(PRINTER, Kind::Radio, [41, 311, 60, 18], "프린터"),
    c(SCREEN, Kind::Radio, [107, 311, 52, 18], "화면"),
    c(FILE, Kind::Radio, [162, 311, 52, 18], "파일"),
    off(MAIL, Kind::Radio, [217, 311, 52, 18], "메일"),
    // Jueony's 인쇄 dialog; without it, 인쇄 opens on the merged pages once they are made.
    c(PRINT_SETUP, Kind::Button, [41, 335, 71, 24], "인쇄 설정..."),
    c(FILE_LABEL, Kind::Label, [41, 335, 54, 24], "파일 이름"),
    field(FILE_PATH, [99, 338, 236, 18], ""),
    c(FILE_PICK, Kind::Button, [344, 335, 24, 24], "..."),
    c(SUBJECT_LABEL, Kind::Label, [41, 335, 54, 24], "메일 제목"),
    field(SUBJECT, [99, 338, 266, 18], ""),
    c(AS_BODY, Kind::Radio, [41, 365, 71, 18], "본문으로"),
    c(AS_ATTACHMENT, Kind::Radio, [118, 365, 85, 18], "첨부 파일로"),
    c(ADDRESS_LABEL, Kind::Label, [41, 389, 54, 24], "주소 필드"),
    field(ADDRESS_FIELD, [99, 392, 266, 18], ""),
    c(CONTINUE, Kind::Check, [41, 365, 90, 18], "쪽 번호 잇기"),
    // Hangul's help says that, with this on, fields in a table are filled where they stand. Merged
    // by Hangul 2024 itself, a document with one field in the body and one in a table cell came
    // out the same with this off and on: each field filled in place, one copy per record. Jueony
    // fills every field in place too, so the check is offered, off by default as in Hangul, and
    // changes nothing.
    c(FIELD_PLACE, Kind::Check, [135, 365, 115, 18], "필드 위치에 반영"),
];

/// 자료 종류 and its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MergeSource {
    /// The Windows address book (the user's 연락처 folder).
    AddressBook,
    /// Classic Outlook's default 연락처 folder.
    Outlook,
    /// A Hangul data file: a document, or text in Hangul's layout or CSV.
    Hangul(PathBuf),
    /// A comma-separated file (Jueony's 한셀/엑셀 파일).
    Sheet(PathBuf),
    /// A dBASE table and the 코드 종류 (an index into `DBF_CODES`).
    Dbf { path: PathBuf, code: usize },
}

/// 출력 방향.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MergeOutput {
    Printer,
    Screen,
    /// A new HWPX file; the dialog has already asked for its name.
    File(PathBuf),
    Mail(crate::mail_merge_mail::MailPlan),
}

/// 인쇄 설정's choice, kept for 프린터: what Jueony's 인쇄 dialog chose over the document, applied
/// to every page of the merged result.
#[derive(Clone)]
pub(crate) struct PrintSetup {
    pub(crate) settings: crate::print_dialog::PrintSettings,
    pub(crate) order: crate::print_workflow::PageOrder,
    pub(crate) mode: crate::n_up::NUpMode,
    pub(crate) extras: crate::print_extras::PrintExtras,
    /// 파일로 인쇄: the print job asks where the printer's output goes.
    pub(crate) to_file: bool,
    pub(crate) scale: crate::print_sink::PrintScale,
}

impl std::fmt::Debug for PrintSetup {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.debug_struct("PrintSetup").field("mode", &self.mode).field("to_file", &self.to_file).finish_non_exhaustive()
    }
}

impl PrintSetup {
    /// 인쇄's answer; 미리 보기 keeps nothing.
    pub(crate) fn from_choice(choice: crate::hangul_print_dialog::PrintChoice) -> Option<Self> {
        match choice {
            crate::hangul_print_dialog::PrintChoice::Print { settings, order, mode, extras, to_file, scale } => {
                Some(Self { settings, order, mode, extras, to_file, scale })
            }
            crate::hangul_print_dialog::PrintChoice::Preview => None,
        }
    }

    /// The job for a merged document of `pages` pages: every page goes (Hangul prints one copy
    /// per record), on the same printer and in the same way. 일부분's list and the blank pages
    /// named the document's own pages, so they are dropped.
    pub(crate) fn for_merged(&self, pages: u32) -> Self {
        let mut job = self.clone();
        job.settings = self.settings.with_pages(0..pages);
        job.extras.page_list = None;
        job.extras.blank_pages.clear();
        job
    }
}

/// What 메일 머지 만들기 chose.
#[derive(Clone, Debug)]
pub(crate) struct MergeChoice {
    pub(crate) source: MergeSource,
    pub(crate) output: MergeOutput,
    /// 쪽 번호 잇기: page numbers run on across records instead of restarting at each.
    pub(crate) continue_pages: bool,
    /// 인쇄 설정 for 프린터; `None` opens 인쇄 on the merged pages.
    pub(crate) print_setup: Option<PrintSetup>,
}

struct MakeState {
    address_book: bool,
    /// Classic Outlook's automation is registered, so its 연락처 can be read.
    outlook: bool,
    mail: bool,
    /// The document's pages, for 인쇄 설정.
    pages: u32,
    print_setup: RefCell<Option<PrintSetup>>,
    chosen: RefCell<Option<MergeChoice>>,
}

/// 메일 머지 만들기 over a document of `pages` pages. 주소록 needs the user's 연락처 folder and 메일
/// a default mail program with Simple MAPI. Outlook 주소록 is on where classic Outlook's automation
/// is registered: its default 연락처 folder is read through Outlook itself when chosen. The new
/// Outlook offers no local interface, so without classic Outlook the choice stays greyed.
pub(crate) fn make(owner: HWND, pages: u32) -> Option<MergeChoice> {
    let address_book = crate::mail_merge_contacts::contacts_folder().is_some_and(|folder| folder.is_dir());
    let state = MakeState {
        address_book, outlook: crate::mail_merge_outlook::outlook_available(),
        mail: crate::mail_merge_mail::mail_available(), pages: pages.max(1),
        print_setup: RefCell::new(None), chosen: RefCell::new(None),
    };
    run(owner, "메일 머지 만들기", &MAKE_LAYOUT, &state, make_proc);
    state.chosen.take()
}

fn make_state(window: HWND) -> Option<&'static MakeState> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const MakeState).as_ref() }
}

fn show(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { ShowWindow(control, if on { SW_SHOW } else { SW_HIDE }) };
    }
}

/// The checked 자료 종류 radio.
fn source_radio(window: HWND) -> u16 {
    [ADDRESS_BOOK, OUTLOOK, HANGUL_FILE, SHEET_FILE, DBF_FILE].into_iter().find(|id| checked(window, *id)).unwrap_or(HANGUL_FILE)
}

/// The checked 출력 방향 radio.
fn output_radio(window: HWND) -> u16 {
    [PRINTER, SCREEN, FILE, MAIL].into_iter().find(|id| checked(window, *id)).unwrap_or(SCREEN)
}

/// The path field of a 자료 종류 that reads a file.
fn source_path(radio: u16) -> Option<u16> {
    match radio {
        HANGUL_FILE => Some(HANGUL_PATH),
        SHEET_FILE => Some(SHEET_PATH),
        DBF_FILE => Some(DBF_PATH),
        _ => None,
    }
}

/// Shows the chosen 출력 방향's controls; 만들기 turns on once the data has a file and 메일 has
/// its 주소 필드.
fn refresh_make(window: HWND) {
    let source = source_radio(window);
    for (radio, path, pick) in [(HANGUL_FILE, HANGUL_PATH, HANGUL_PICK), (SHEET_FILE, SHEET_PATH, SHEET_PICK), (DBF_FILE, DBF_PATH, DBF_PICK)] {
        enable(window, path, source == radio);
        enable(window, pick, source == radio);
    }
    enable(window, DBF_CODE, source == DBF_FILE);
    let output = output_radio(window);
    let panel: &[u16] = match output {
        FILE => &FILE_PANEL,
        MAIL => &MAIL_PANEL,
        _ => &PRINT_PANEL,
    };
    for id in PRINT_PANEL.iter().chain(&FILE_PANEL).chain(&MAIL_PANEL) {
        show(window, *id, panel.contains(id));
    }
    // 화면 opens a document tab, which prints through its own 인쇄.
    enable(window, PRINT_SETUP, output == PRINTER);
    // The painted field boxes follow the fields shown.
    let _ = unsafe { InvalidateRect(Some(window), None, true) };
    let data = source_path(source).is_none_or(|path| !text(window, path).is_empty());
    let mail = output != MAIL || !text(window, ADDRESS_FIELD).is_empty();
    enable(window, OK, data && mail);
}

/// The choice the dialog shows, or `None` while it is incomplete.
fn read_choice(window: HWND, print_setup: Option<PrintSetup>) -> Option<MergeChoice> {
    let source = source_radio(window);
    let path = |id: u16| Some(PathBuf::from(Some(text(window, id)).filter(|path| !path.is_empty())?));
    let source = match source {
        ADDRESS_BOOK => MergeSource::AddressBook,
        OUTLOOK => MergeSource::Outlook,
        HANGUL_FILE => MergeSource::Hangul(path(HANGUL_PATH)?),
        SHEET_FILE => MergeSource::Sheet(path(SHEET_PATH)?),
        DBF_FILE => MergeSource::Dbf { path: path(DBF_PATH)?, code: hd::combo_selection(window, DBF_CODE).unwrap_or(0) },
        _ => return None,
    };
    let printer = output_radio(window) == PRINTER;
    let output = match output_radio(window) {
        PRINTER => MergeOutput::Printer,
        FILE => MergeOutput::File(path(FILE_PATH)?),
        MAIL => {
            let address_field = text(window, ADDRESS_FIELD);
            if address_field.is_empty() {
                return None;
            }
            MergeOutput::Mail(crate::mail_merge_mail::MailPlan { subject: text(window, SUBJECT), attach: checked(window, AS_ATTACHMENT), address_field })
        }
        _ => MergeOutput::Screen,
    };
    Some(MergeChoice { source, output, continue_pages: checked(window, CONTINUE), print_setup: print_setup.filter(|_| printer) })
}

unsafe extern "system" fn make_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &MAKE_LAYOUT);
        if let Some(state) = make_state(window) {
            enable(window, ADDRESS_BOOK, state.address_book);
            enable(window, OUTLOOK, state.outlook);
            enable(window, MAIL, state.mail);
        }
        hd::fill_combo(window, DBF_CODE, &crate::mail_merge_dbf::DBF_CODES, 0);
        let _ = unsafe { CheckRadioButton(window, i32::from(ADDRESS_BOOK), i32::from(DBF_FILE), i32::from(HANGUL_FILE)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(PRINTER), i32::from(MAIL), i32::from(SCREEN)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(AS_BODY), i32::from(AS_ATTACHMENT), i32::from(AS_BODY)) };
        refresh_make(window);
        return 0;
    }
    let Some(state) = make_state(window) else { return 0 };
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
        (OK, 0) => {
            // 파일 without a name asks for one, as the 저장 button does.
            if output_radio(window) == FILE && text(window, FILE_PATH).is_empty() {
                if let Ok(Some(path)) = crate::file_dialog::save_mail_merge(window) {
                    set_text(window, FILE_PATH, &path.to_string_lossy());
                }
            }
            if let Some(choice) = read_choice(window, state.print_setup.borrow().clone()) {
                *state.chosen.borrow_mut() = Some(choice);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (id @ (HANGUL_PICK | SHEET_PICK | DBF_PICK), 0) => {
            let (radio, path_field, kind) = match id {
                HANGUL_PICK => (HANGUL_FILE, HANGUL_PATH, crate::file_dialog::MailMergeData::Hangul),
                SHEET_PICK => (SHEET_FILE, SHEET_PATH, crate::file_dialog::MailMergeData::Sheet),
                _ => (DBF_FILE, DBF_PATH, crate::file_dialog::MailMergeData::Dbf),
            };
            if let Ok(Some(path)) = crate::file_dialog::open_mail_merge_data(window, kind) {
                set_text(window, path_field, &path.to_string_lossy());
                let _ = unsafe { CheckRadioButton(window, i32::from(ADDRESS_BOOK), i32::from(DBF_FILE), i32::from(radio)) };
            }
            refresh_make(window);
        }
        (PRINT_SETUP, 0) => {
            // The document's own pages; 프린터 later prints every merged page this way.
            crate::hangul_print_dialog::offer_printed_numbers(None);
            crate::hangul_print_dialog::offer_selected_pages(None);
            crate::hangul_print_dialog::offer_linked_documents(0);
            if let Ok(Some(choice)) = crate::hangul_print_dialog::hangul_print(window, state.pages, 0, None) {
                if let Some(setup) = PrintSetup::from_choice(choice) {
                    *state.print_setup.borrow_mut() = Some(setup);
                }
            }
        }
        (FILE_PICK, 0) => {
            if let Ok(Some(path)) = crate::file_dialog::save_mail_merge(window) {
                set_text(window, FILE_PATH, &path.to_string_lossy());
            }
            refresh_make(window);
        }
        (ADDRESS_BOOK | OUTLOOK | HANGUL_FILE | SHEET_FILE | DBF_FILE | PRINTER | SCREEN | FILE | MAIL, 0)
        | (HANGUL_PATH | SHEET_PATH | DBF_PATH | ADDRESS_FIELD, EDIT_CHANGED) => refresh_make(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hangul 2024's 주소록 필드 선택하기 list with no data chosen (12-15): 25 address book fields.
    #[test]
    fn the_address_tab_lists_hanguls_fields() {
        let address = jueony_editor_native::mail_merge_address_fields();
        assert_eq!(address.len(), 25);
        assert_eq!(address[0].0, "표시");
        assert_eq!(address[2], ("이름", "이름\nGIVEN_NAME".to_owned()));
        assert_eq!(address[24].0, "회사_우편 번호");
        assert!(address.iter().all(|(label, command)| command.lines().next() == Some(*label)));
    }

    /// The window opens on the tab last used, 고치기 too (Hangul 2024, 12-15: an 주소록 field `이름`
    /// opened on 필드 만들기 with 이름 typed after that tab was used); 고치기 chooses an 주소록 field's
    /// row (Hangul's HWP may keep `\r\n`) and fills 필드 만들기 with the field's name.
    #[test]
    fn the_window_opens_on_the_last_tab_with_the_fields_name_and_row() {
        let address = jueony_editor_native::mail_merge_address_fields();
        assert_eq!(field_start(&address, Some("이름\nGIVEN_NAME"), 0), (0, 2, "이름".to_owned()));
        assert_eq!(field_start(&address, Some("이름\r\nGIVEN_NAME"), 1), (1, 2, "이름".to_owned()));
        assert_eq!(field_start(&address, Some("성명"), 1), (1, 0, "성명".to_owned()));
        assert_eq!(field_start(&address, Some("이름\nNOT_A_FIELD"), 0), (0, 0, "이름".to_owned()));
        assert_eq!(field_start(&address, None, 0), (0, 0, String::new()));
        assert_eq!(field_start(&address, None, 1), (1, 0, String::new()));
        assert_eq!(FIELD_LAYOUT.decor.len(), 2);
        assert!(matches!(FIELD_LAYOUT.decor[0], hd::Decor::Tabs { labels: ["주소록 필드 선택하기", "필드 만들기"], .. }));
    }

    /// Hangul's 필드 만들기 list showed the names made before, the latest first (12-15).
    #[test]
    fn the_made_names_come_first_and_once() {
        let made = vec!["abc".to_owned(), "city".to_owned()];
        let existing = vec!["이름".to_owned(), "abc".to_owned(), "이름".to_owned()];
        assert_eq!(made_list(&made, &existing), ["abc", "city", "이름"]);
        assert!(made_list(&[], &[]).is_empty());
    }

    /// Hangul 2024 keeps the made names from one run to the next, the latest first (12-15, its
    /// `MailMerge\FieldMRU`); Jueony's settings file does the same.
    #[test]
    fn the_made_names_are_kept_in_the_settings_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(MADE_NAMES_FILE);
        assert!(load_made_names(&file).is_empty(), "no file yet");
        let mut names = Vec::new();
        for name in ["city", "abc", "성명", "abc"] {
            remember_made_name(&mut names, name);
        }
        assert_eq!(names, ["abc", "성명", "city"]);
        assert!(save_made_names(&file, &names));
        assert_eq!(load_made_names(&file), names, "another run reads the same names");
        // Lines that are not names, and repeats, are left out.
        assert_eq!(parse_made_names("\u{feff}abc\r\n\r\n{x}\r\n abc \r\n이름\n"), ["abc", "이름"]);
        let many: Vec<String> = (0..150).map(|index| format!("n{index}")).collect();
        assert_eq!(parse_made_names(&format_made_names(&many)).len(), MADE_NAMES_KEPT);
        let mut kept = many[..MADE_NAMES_KEPT].to_vec();
        remember_made_name(&mut kept, "새 이름");
        assert_eq!((kept.len(), kept[0].as_str(), kept[1].as_str()), (MADE_NAMES_KEPT, "새 이름", "n0"));
    }
}
