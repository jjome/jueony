//! Hangul 2024's 한자로 바꾸기 dialog: the Hanja read as the chosen syllable, filtered by
//! 한자 분류 목록, with the 입력 형식 to write it in.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};
use crate::hanja::{self, Candidate, Category};

const CHANGE: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const ALL: u16 = 2100;
const EDUCATION: u16 = 2103;
const LIST: u16 = 2110;
const FORM: u16 = 2120;
const FORM_LAST: u16 = 2122;
const PREVIEW: u16 = 2130;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 470,
    height: 318,
    controls: &CONTROLS,
    decor: &[Decor::Frame([12, 8, 352, 214])],
};

static CONTROLS: [Control; 15] = [
    c(CHANGE, Kind::DefaultButton, [374, 12, 84, 26], "바꾸기(&D)"),
    c(CLOSE, Kind::Button, [374, 44, 84, 26], "닫기"),
    c(0, Kind::Section, [22, 16, 110, 16], "한자 분류 목록"),
    c(ALL, Kind::Radio, [26, 40, 110, 20], "모든 한자"),
    c(ALL + 1, Kind::Radio, [26, 64, 110, 20], "KS 한자"),
    c(ALL + 2, Kind::Radio, [26, 88, 110, 20], "인명용"),
    c(EDUCATION, Kind::Radio, [26, 112, 110, 20], "교육용"),
    c(0, Kind::Section, [150, 16, 204, 16], "한자 목록"),
    c(LIST, Kind::List, [152, 40, 202, 172], ""),
    c(0, Kind::Section, [16, 232, 346, 16], "입력 형식"),
    c(FORM, Kind::Radio, [26, 256, 90, 20], "漢字"),
    c(FORM + 1, Kind::Radio, [120, 256, 110, 20], "漢字(한글)"),
    c(FORM_LAST, Kind::Radio, [234, 256, 110, 20], "한글(漢字)"),
    c(0, Kind::Label, [16, 288, 60, 20], "바꿀 글자"),
    c(PREVIEW, Kind::Label, [80, 288, 280, 20], ""),
];

struct State {
    syllable: char,
    /// For a registered word: the Hangul word and the Hanja words it was registered as.
    word: Option<(String, Vec<String>)>,
    word_choice: std::cell::RefCell<Option<(String, usize)>>,
    category: Cell<Category>,
    shown: std::cell::RefCell<Vec<Candidate>>,
    choice: Cell<Option<(char, usize)>>,
}

/// Shows 한자로 바꾸기 for `syllable`; returns the chosen Hanja and 입력 형식 (0 漢字,
/// 1 漢字(한글), 2 한글(漢字)).
pub(crate) fn choose_hanja(owner: HWND, syllable: char) -> Option<(char, usize)> {
    let state = State {
        syllable, word: None, word_choice: Default::default(), category: Cell::new(Category::All), shown: Default::default(), choice: Cell::new(None),
    };
    let template = hd::template("한자로 바꾸기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.choice.get()
}

/// Shows 한자로 바꾸기 for a registered word: its Hanja words, and the 입력 형식.
pub(crate) fn choose_hanja_word(owner: HWND, hangul: &str, written: Vec<String>) -> Option<(String, usize)> {
    let state = State {
        syllable: hangul.chars().next()?, word: Some((hangul.to_owned(), written)), word_choice: Default::default(),
        category: Cell::new(Category::All), shown: Default::default(), choice: Cell::new(None),
    };
    let template = hd::template("한자로 바꾸기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.word_choice.take()
}

fn selected_index(window: HWND) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn form(window: HWND) -> usize {
    (FORM..=FORM_LAST).position(|id| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0).unwrap_or(0)
}

fn selected(window: HWND, state: &State) -> Option<char> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    let index = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
    usize::try_from(index).ok().and_then(|index| state.shown.borrow().get(index).map(|candidate| candidate.hanja))
}

/// Shows what the syllable becomes, e.g. 한 → 韓(한).
fn show_preview(window: HWND, state: &State) {
    let text = if let Some((hangul, written)) = &state.word {
        match selected_index(window).and_then(|index| written.get(index)) {
            Some(hanja) => format!("{hangul} → {}", crate::hanja_words::formatted_word(hanja, hangul, form(window))),
            None => format!("'{hangul}'의 한자가 없습니다."),
        }
    } else {
        match selected(window, state) {
            Some(hanja) => format!("{} → {}", state.syllable, hanja::formatted(hanja, state.syllable, form(window))),
            None => format!("'{}'의 한자가 없습니다.", state.syllable),
        }
    };
    if let Ok(label) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(label, PCWSTR(wide.as_ptr())) };
    }
}

fn fill(window: HWND, state: &State) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    if let Some((_, written)) = &state.word {
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for hanja in written {
            let wide: Vec<u16> = format!("{hanja}\t등록 단어").encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        return show_preview(window, state);
    }
    let shown: Vec<Candidate> = hanja::candidates(state.syllable).iter().copied()
        .filter(|candidate| candidate.in_category(state.category.get()))
        .collect();
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for candidate in &shown {
        let mut sets = Vec::new();
        if candidate.education { sets.push("교육용"); }
        if candidate.ks { sets.push("KS"); }
        if candidate.name { sets.push("인명용"); }
        let row = format!("{}\t{}", candidate.hanja, sets.join("·"));
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    if !shown.is_empty() {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
    }
    *state.shown.borrow_mut() = shown;
    show_preview(window, state);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let _ = unsafe { CheckRadioButton(window, i32::from(ALL), i32::from(EDUCATION), i32::from(ALL)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(FORM), i32::from(FORM_LAST), i32::from(FORM)) };
        if let Some(state) = state(window) {
            fill(window, state);
        }
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(list)) };
        }
        return 0;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        // 바꾸기, or a double click on a Hanja (LBN_DBLCLK).
        (CHANGE, 0) | (LIST, 2) => {
            if let Some((_, written)) = &state.word {
                if let Some(hanja) = selected_index(window).and_then(|index| written.get(index)) {
                    *state.word_choice.borrow_mut() = Some((hanja.clone(), form(window)));
                    let _ = unsafe { EndDialog(window, CHANGE as isize) };
                }
            } else if let Some(hanja) = selected(window, state) {
                state.choice.set(Some((hanja, form(window))));
                let _ = unsafe { EndDialog(window, CHANGE as isize) };
            }
        }
        // LBN_SELCHANGE
        (LIST, 1) => show_preview(window, state),
        (id, 0) if (ALL..=EDUCATION).contains(&id) => {
            state.category.set([Category::All, Category::Ks, Category::Name, Category::Education][usize::from(id - ALL)]);
            fill(window, state);
        }
        (id, 0) if (FORM..=FORM_LAST).contains(&id) => show_preview(window, state),
        _ => return 0,
    }
    1
}
