//! Hangul 2024's 메일 머지 필드 넣기 (Ctrl+K,M) and 메일 머지 만들기 (Alt+M) dialogs, laid out
//! from Hangul's own. Jueony makes a field by name (Hangul's 필드 만들기 tab) and merges from a
//! Hangul data file or a CSV file onto the screen or into a file; the address books, DBF files,
//! printer and mail are left greyed.

use std::cell::RefCell;
use std::path::PathBuf;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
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

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn run<T>(owner: HWND, title: &str, layout: &'static Layout, state: &T, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> isize) {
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

static FIELD_LAYOUT: Layout = Layout { width: 447, height: 351, controls: &FIELD_CONTROLS, decor: &[] };

static FIELD_CONTROLS: [Control; 5] = [
    c(OK, Kind::DefaultButton, [355, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [355, 45, 80, 28], "취소"),
    c(0, Kind::Label, [32, 60, 200, 24], "필드 번호나 이름을 입력하세요."),
    field(NAME, [37, 93, 285, 18], ""),
    c(NAMES, Kind::List, [29, 117, 300, 198], ""),
];

struct FieldState {
    existing: Vec<String>,
    chosen: RefCell<Option<String>>,
}

/// 메일 머지 필드 넣기: a field name, typed or picked from the fields the document already has.
pub(crate) fn field_name(owner: HWND, existing: Vec<String>) -> Option<String> {
    let state = FieldState { existing, chosen: RefCell::new(None) };
    run(owner, "메일 머지 필드 넣기", &FIELD_LAYOUT, &state, field_proc);
    state.chosen.take()
}

fn list_text(window: HWND, index: usize) -> Option<String> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(NAMES)) }.ok()?;
    let length = usize::try_from(unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(index)), None) }.0).ok()?;
    let mut buffer = vec![0_u16; length + 1];
    unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(index)), Some(LPARAM(buffer.as_mut_ptr() as isize))) };
    Some(String::from_utf16_lossy(&buffer[..length]))
}

unsafe extern "system" fn field_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &FIELD_LAYOUT);
        if let (Some(state), Ok(list)) = (field_state(window), unsafe { GetDlgItem(Some(window), i32::from(NAMES)) }) {
            let mut shown: Vec<&String> = Vec::new();
            for name in &state.existing {
                if !shown.contains(&name) {
                    shown.push(name);
                    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
                    unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
                }
            }
        }
        enable(window, OK, false);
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
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (OK, 0) | (NAMES, LIST_DOUBLE) => {
            let name = text(window, NAME);
            if crate::mail_merge_data::valid_field_name(&name) {
                *state.chosen.borrow_mut() = Some(name);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (NAMES, LIST_CHANGED) => {
            let list = unsafe { GetDlgItem(Some(window), i32::from(NAMES)) };
            if let Some(index) = list.ok().and_then(|list| usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()) {
                if let Some(name) = list_text(window, index) {
                    set_text(window, NAME, &name);
                }
            }
        }
        (NAME, EDIT_CHANGED) => enable(window, OK, crate::mail_merge_data::valid_field_name(&text(window, NAME))),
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
const PRINTER: u16 = 2420;
const SCREEN: u16 = 2421;
const FILE: u16 = 2422;
const MAIL: u16 = 2423;

static MAKE_LAYOUT: Layout = Layout { width: 498, height: 441, controls: &MAKE_CONTROLS, decor: &[] };

static MAKE_CONTROLS: [Control; 22] = [
    c(OK, Kind::DefaultButton, [406, 11, 80, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [406, 45, 80, 28], "취소"),
    c(0, Kind::Section, [26, 21, 357, 16], "자료 종류"),
    off(ADDRESS_BOOK, Kind::Radio, [41, 46, 60, 18], "주소록"),
    off(OUTLOOK, Kind::Radio, [41, 70, 110, 18], "Outlook 주소록"),
    c(HANGUL_FILE, Kind::Radio, [41, 94, 80, 18], "한글 파일"),
    off(SHEET_FILE, Kind::Radio, [41, 148, 105, 18], "한셀/엑셀 파일"),
    off(DBF_FILE, Kind::Radio, [41, 202, 80, 18], "DBF 파일"),
    field(HANGUL_PATH, [67, 118, 262, 18], ""),
    c(HANGUL_PICK, Kind::Button, [343, 115, 24, 24], "..."),
    field(SHEET_PATH, [67, 172, 262, 18], ""),
    c(SHEET_PICK, Kind::Button, [343, 169, 24, 24], "..."),
    off(0, Kind::Combo, [62, 253, 90, 24], ""),
    c(0, Kind::Section, [26, 286, 357, 16], "출력 방향"),
    off(PRINTER, Kind::Radio, [41, 311, 60, 18], "프린터"),
    c(SCREEN, Kind::Radio, [107, 311, 52, 18], "화면"),
    c(FILE, Kind::Radio, [162, 311, 52, 18], "파일"),
    off(MAIL, Kind::Radio, [217, 311, 52, 18], "메일"),
    off(0, Kind::Button, [41, 335, 71, 24], "인쇄 설정..."),
    off(0, Kind::Check, [41, 365, 90, 18], "쪽 번호 잇기"),
    off(0, Kind::Check, [135, 365, 115, 18], "필드 위치에 반영"),
    c(0, Kind::Label, [41, 228, 330, 20], "한셀/엑셀 파일은 쉼표로 구분된 파일(CSV)만 읽습니다."),
];

/// What 메일 머지 만들기 chose: the data file, whether it is a Hangul data file (else CSV), and
/// whether the result goes into a file (else onto the screen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MergeChoice {
    pub(crate) source: PathBuf,
    pub(crate) hangul: bool,
    pub(crate) to_file: bool,
}

struct MakeState {
    chosen: RefCell<Option<MergeChoice>>,
}

pub(crate) fn make(owner: HWND) -> Option<MergeChoice> {
    let state = MakeState { chosen: RefCell::new(None) };
    run(owner, "메일 머지 만들기", &MAKE_LAYOUT, &state, make_proc);
    state.chosen.take()
}

fn make_state(window: HWND) -> Option<&'static MakeState> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const MakeState).as_ref() }
}

/// 만들기 turns on once the chosen kind of data has a file.
fn refresh_make(window: HWND) {
    let hangul = checked(window, HANGUL_FILE);
    enable(window, HANGUL_PATH, hangul);
    enable(window, HANGUL_PICK, hangul);
    enable(window, SHEET_PATH, !hangul);
    enable(window, SHEET_PICK, !hangul);
    let path = text(window, if hangul { HANGUL_PATH } else { SHEET_PATH });
    enable(window, OK, !path.is_empty());
}

unsafe extern "system" fn make_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &MAKE_LAYOUT);
        // Jueony reads CSV for 한셀/엑셀; its radio stays usable.
        enable(window, SHEET_FILE, true);
        let _ = unsafe { CheckRadioButton(window, i32::from(ADDRESS_BOOK), i32::from(DBF_FILE), i32::from(HANGUL_FILE)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(PRINTER), i32::from(MAIL), i32::from(SCREEN)) };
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
            let hangul = checked(window, HANGUL_FILE);
            let path = text(window, if hangul { HANGUL_PATH } else { SHEET_PATH });
            if !path.is_empty() {
                *state.chosen.borrow_mut() = Some(MergeChoice { source: PathBuf::from(path), hangul, to_file: checked(window, FILE) });
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        (id @ (HANGUL_PICK | SHEET_PICK), 0) => {
            let hangul = id == HANGUL_PICK;
            if let Ok(Some(path)) = crate::file_dialog::open_mail_merge_data(window, hangul) {
                set_text(window, if hangul { HANGUL_PATH } else { SHEET_PATH }, &path.to_string_lossy());
                let radio = if hangul { HANGUL_FILE } else { SHEET_FILE };
                let _ = unsafe { CheckRadioButton(window, i32::from(ADDRESS_BOOK), i32::from(DBF_FILE), i32::from(radio)) };
            }
            refresh_make(window);
        }
        (HANGUL_FILE | SHEET_FILE, 0) | (HANGUL_PATH | SHEET_PATH, EDIT_CHANGED) => refresh_make(window),
        _ => return 0,
    }
    1
}
