//! Hangul 2024's 하이퍼링크 dialog: the text to show, a description, and what it links to on
//! three tabs. Web addresses are stored; the file, document and e-mail targets are shown as in
//! Hangul but cannot be saved by the engine yet, so they say so instead of failing silently.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::CheckRadioButton;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SW_HIDE, SW_SHOW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const DISPLAY: u16 = 1800;
const DESCRIPTION: u16 = 1801;
const WEB: u16 = 1802;
const ADDRESS: u16 = 1803;
const FILE: u16 = 1804;
const NEW_DOCUMENT: u16 = 1807;
const STATUS: u16 = 1811;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// Controls shown on each tab, by ID range.
const WEB_TAB: std::ops::RangeInclusive<u16> = 1802..=1810;
const DOCUMENT_TAB: std::ops::RangeInclusive<u16> = 1820..=1829;
const MAIL_TAB: std::ops::RangeInclusive<u16> = 1830..=1839;

// Positions follow Hangul 2024's 하이퍼링크 (446 x 573 with its title bar), read from its
// accessibility tree.
static LAYOUT: Layout = Layout {
    width: 444,
    height: 542,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 113, labels: &["웹 주소/파일", "HWP 문서", "전자 우편"] },
        Decor::Frame([16, 129, 325, 387]),
    ],
};

static CONTROLS: [Control; 33] = [
    c(INSERT, Kind::DefaultButton, [353, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [353, 45, 80, 28], "취소"),
    c(0, Kind::Label, [16, 19, 74, 21], "표시할 문자열"),
    c(DISPLAY, Kind::Field, [98, 19, 243, 21], ""),
    c(0, Kind::Label, [16, 49, 74, 21], "설명할 문자열"),
    c(DESCRIPTION, Kind::Field, [98, 49, 243, 21], ""),
    c(0, Kind::Section, [16, 87, 325, 16], "연결 대상"),
    c(WEB, Kind::Radio, [33, 155, 90, 20], "웹 주소"),
    c(ADDRESS, Kind::Field, [54, 177, 260, 21], ""),
    c(FILE, Kind::Radio, [33, 209, 90, 20], "기존 파일"),
    off(1805, Kind::Field, [54, 231, 237, 21], ""),
    off(1806, Kind::Button, [54, 259, 120, 22], "절대 경로↔상대 경로"),
    c(NEW_DOCUMENT, Kind::Radio, [33, 293, 110, 20], "새 문서 만들기"),
    off(1808, Kind::Field, [54, 315, 237, 21], ""),
    off(1809, Kind::Check, [54, 343, 160, 20], "문서를 지금 편집"),
    off(1810, Kind::Button, [54, 369, 120, 22], "절대 경로↔상대 경로"),
    c(1820, Kind::Label, [33, 157, 60, 20], "파일 이름"),
    off(1823, Kind::Combo, [33, 186, 261, 23], ""),
    off(1824, Kind::Button, [300, 186, 24, 23], "..."),
    off(1821, Kind::List, [31, 214, 295, 218], ""),
    off(1825, Kind::Button, [33, 436, 124, 24], "절대 경로↔상대 경로"),
    c(1826, Kind::Section, [35, 466, 290, 16], "연결 문서 열기"),
    off(1827, Kind::Radio, [45, 487, 90, 20], "현재 탭으로"),
    off(1828, Kind::Radio, [136, 487, 78, 20], "새 탭으로"),
    off(1829, Kind::Radio, [216, 487, 78, 20], "새 창으로"),
    c(1830, Kind::Label, [33, 157, 120, 20], "전자 우편 주소"),
    c(1831, Kind::Field, [38, 189, 281, 18], ""),
    c(1832, Kind::Label, [33, 217, 120, 20], "제목"),
    c(1833, Kind::Field, [38, 249, 281, 18], ""),
    c(1834, Kind::Label, [33, 277, 200, 20], "최근 사용한 전자 우편 주소"),
    off(1835, Kind::List, [31, 304, 295, 177], ""),
    off(1836, Kind::Button, [33, 485, 24, 24], "×"),
    c(STATUS, Kind::Status, [16, 520, 420, 18], ""),
];

/// What 넣기 returns.
pub(crate) struct HyperlinkChoice {
    pub(crate) display: String,
    pub(crate) address: String,
}

struct State {
    display: String,
    tab: Cell<usize>,
    result: RefCell<Option<HyperlinkChoice>>,
}

/// Shows 하이퍼링크 with `display` prefilled (the selected text); returns what to link.
pub(crate) fn choose_hyperlink(owner: HWND, display: &str) -> Option<HyperlinkChoice> {
    let state = State { display: display.to_owned(), tab: Cell::new(0), result: RefCell::new(None) };
    let template = hd::template("하이퍼링크", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

/// A web address as Hangul accepts it: a bare host gets http:// in front.
pub(crate) fn normalized_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(text.to_owned())
    } else if text.contains("://") {
        None
    } else {
        Some(format!("http://{text}"))
    }
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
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

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in [WEB_TAB, DOCUMENT_TAB, MAIL_TAB].into_iter().enumerate() {
        for id in ids {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    set_text(window, STATUS, "");
}

fn accept(window: HWND, state: &State) {
    let display = text(window, DISPLAY);
    let status = match state.tab.get() {
        0 if unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(window, i32::from(WEB)) } != 1 =>
            Some("파일과 새 문서로의 연결은 아직 저장할 수 없습니다. 웹 주소를 고르세요."),
        0 => match normalized_address(&text(window, ADDRESS)) {
            Some(address) => {
                let display = if display.trim().is_empty() { address.clone() } else { display };
                *state.result.borrow_mut() = Some(HyperlinkChoice { display, address });
                None
            }
            None => Some("http:// 또는 https:// 웹 주소를 입력하세요."),
        },
        1 => Some("이 문서에 연결할 책갈피가 없습니다."),
        _ => Some("전자 우편 연결은 아직 저장할 수 없습니다. 웹 주소를 사용하세요."),
    };
    match status {
        Some(message) => set_text(window, STATUS, message),
        None => {
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
    }
}

fn enable_insert(window: HWND) {
    let typed = unsafe { GetDlgItem(Some(window), i32::from(ADDRESS)) }.is_ok_and(|field| unsafe { GetWindowTextLengthW(field) } > 0);
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(INSERT)) } {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, typed) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(WEB), i32::from(NEW_DOCUMENT), i32::from(WEB)) };
        if let Some(state) = state(window) {
            set_text(window, DISPLAY, &state.display);
        }
        hd::fill_combo(window, 1823, &["[현재 문서]"], 0);
        show_tab(window, 0);
        enable_insert(window);
        // Start where the address goes when the text is already chosen, as Hangul does.
        let first = if state(window).is_some_and(|state| !state.display.is_empty()) { ADDRESS } else { DISPLAY };
        if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(first)) } {
            let _ = unsafe { SetFocus(Some(field)) };
        }
        return 0;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    // EN_CHANGE in the address: 넣기 follows whether there is one.
    if message == WM_COMMAND && word.0 as u16 == ADDRESS && (word.0 >> 16) as u16 == 0x0300 {
        enable_insert(window);
        return 0;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
            }
            1
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            // The three targets sit apart, so their radios are grouped here.
            (id @ (WEB | FILE | NEW_DOCUMENT), 0) => {
                let _ = unsafe { CheckRadioButton(window, i32::from(WEB), i32::from(NEW_DOCUMENT), i32::from(id)) };
                1
            }
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
                1
            }
            (INSERT, 0) => {
                accept(window, state);
                1
            }
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::normalized_address;

    #[test]
    fn bare_hosts_get_http_and_other_schemes_are_refused() {
        assert_eq!(normalized_address(" www.example.com ").as_deref(), Some("http://www.example.com"));
        assert_eq!(normalized_address("HTTPS://a.b/c").as_deref(), Some("HTTPS://a.b/c"));
        assert_eq!(normalized_address("ftp://a.b"), None);
        assert_eq!(normalized_address("a b"), None);
        assert_eq!(normalized_address(""), None);
    }
}
