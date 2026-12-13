//! Hangul 2024's 한자로 바꾸기 dialog (F9): the Hangul word or syllable before the caret, then its
//! Hanja in 한자 목록, filtered by 한자 분류 목록 for one syllable, with the 입력 형식 to write it in
//! and the 새김 of the chosen Hanja. Positions follow Hangul's dialog (580 x 681 with its title
//! bar), read through UI Automation on 2026-12-12.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DLGTEMPLATE, DestroyMenu, DialogBoxIndirectParamW, EndDialog, GetDlgItem,
    GetWindowLongPtrW, GetWindowRect, IDCANCEL, IDOK, IDYES, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL,
    MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MF_GRAYED, MF_STRING, MessageBoxW, SW_HIDE, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, TPM_RETURNCMD, TrackPopupMenu, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_INITDIALOG,
};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};
use crate::hanja::{self, Candidate, Category};

const CHANGE: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const CODE: u16 = 2101;
const ALL: u16 = 2102;
const KS: u16 = 2103;
const NAME: u16 = 2104;
const LIST: u16 = 2110;
const ADD: u16 = 2111;
const DELETE: u16 = 2112;
const FORM: u16 = 2120;
/// The last 입력 형식 Jueony writes; the four 덧말 forms after it stay greyed.
const FORM_LAST: u16 = 2122;
const MEANING: u16 = 2130;
const COPY: u16 = 2131;
const MENU_REGISTER: usize = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout {
    width: 578,
    height: 650,
    controls: &CONTROLS,
    decor: &[Decor::Frame([13, 11, 464, 627]), Decor::Frame([29, 54, 91, 129]), Decor::Frame([29, 217, 431, 61])],
};

static CONTROLS: [Control; 31] = [
    c(CHANGE, Kind::DefaultButton, [486, 11, 80, 28], "바꾸기(&D)"),
    c(CLOSE, Kind::Button, [486, 45, 80, 28], "닫기"),
    c(0, Kind::Label, [29, 24, 90, 24], "한자 분류 목록"),
    c(0, Kind::Label, [125, 24, 60, 24], "한자 목록"),
    field(CODE, [373, 27, 83, 18], ""),
    c(ALL, Kind::Check, [35, 57, 82, 20], "모든 한자"),
    c(KS, Kind::Check, [35, 81, 82, 20], "KS 한자"),
    c(NAME, Kind::Check, [35, 105, 82, 20], "인명용"),
    // Jueony's Unihan table marks the basic education characters as one set, without the
    // middle and high school split.
    off(2105, Kind::Check, [35, 129, 82, 20], "중등교육용"),
    off(2106, Kind::Check, [35, 153, 82, 20], "고등교육용"),
    c(LIST, Kind::List, [126, 55, 333, 127], ""),
    // Jueony has no name or signature Hanja lists; Hangul greys these tabs for ordinary words too.
    off(0, Kind::Caption, [29, 189, 93, 26], "인명 한자 목록"),
    off(0, Kind::Caption, [122, 189, 92, 26], "서명 한자 목록"),
    off(0, Kind::Caption, [31, 218, 427, 59], "검색된 한자가 없습니다."),
    c(ADD, Kind::Button, [29, 289, 39, 24], "+"),
    c(DELETE, Kind::Button, [74, 289, 24, 24], "×"),
    off(2113, Kind::Button, [104, 289, 24, 24], "←"),
    off(2114, Kind::Button, [134, 289, 24, 24], "→"),
    off(2115, Kind::IconButton(crate::hangul_chrome::icons::Icon::Open), [164, 289, 24, 24], "사용자 한자 사전 불러오기"),
    off(2116, Kind::IconButton(crate::hangul_chrome::icons::Icon::Save), [194, 289, 24, 24], "사용자 한자 사전 저장하기"),
    off(2117, Kind::Button, [224, 289, 63, 24], "더 보기"),
    c(0, Kind::Section, [26, 322, 437, 16], "입력 형식"),
    c(FORM, Kind::Radio, [41, 347, 55, 18], "漢字"),
    c(FORM + 1, Kind::Radio, [98, 347, 87, 18], "漢字(한글)"),
    c(FORM_LAST, Kind::Radio, [187, 347, 87, 18], "한글(漢字)"),
    // 덧말 forms: 덧말 넣기 makes 덧말 (ruby_dialog.rs), but 한자 바꾸기 does not put its result
    // in one yet.
    off(2123, Kind::Radio, [41, 371, 76, 20], "한글 위"),
    off(2124, Kind::Radio, [121, 371, 76, 20], "한글 아래"),
    off(2125, Kind::Radio, [201, 371, 76, 20], "漢字 위"),
    off(2126, Kind::Radio, [281, 371, 76, 20], "漢字 아래"),
    c(MEANING, Kind::TextArea, [30, 453, 429, 144], ""),
    c(COPY, Kind::Button, [404, 603, 56, 24], "복사하기"),
];

/// What F9 found before the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Syllable(char),
    /// A Hangul word and the Hanja words the user registered or the dictionary lists for it.
    Word { hangul: String, written: Vec<String> },
}

impl Target {
    fn hangul(&self) -> String {
        match self {
            Target::Syllable(syllable) => syllable.to_string(),
            Target::Word { hangul, .. } => hangul.clone(),
        }
    }
}

/// One line of 한자 목록. The first line is the Hangul itself, as in Hangul; choosing it keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) hanja: Option<String>,
    pub(crate) label: String,
}

/// The 한자 분류 목록 boxes that are ticked (모든 한자 alone means no filter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Filter {
    pub(crate) ks: bool,
    pub(crate) name: bool,
}

impl Filter {
    const ALL: Filter = Filter { ks: false, name: false };

    fn keeps(self, candidate: &Candidate) -> bool {
        self == Filter::ALL || (self.ks && candidate.in_category(Category::Ks)) || (self.name && candidate.in_category(Category::Name))
    }
}

/// 한자 목록 for `target`: the Hangul first, then its Hanja (user words marked 등록 단어).
pub(crate) fn rows(target: &Target, filter: Filter, user_words: &[(String, String)]) -> Vec<Row> {
    let hangul = target.hangul();
    let mut rows = vec![Row { hanja: None, label: format!("{hangul}\t한글") }];
    match target {
        Target::Syllable(syllable) => {
            for candidate in hanja::candidates(*syllable).iter().filter(|candidate| filter.keeps(candidate)) {
                let mut sets = Vec::new();
                if candidate.education { sets.push("교육용"); }
                if candidate.ks { sets.push("KS"); }
                if candidate.name { sets.push("인명용"); }
                rows.push(Row { hanja: Some(candidate.hanja.to_string()), label: format!("{}\t{}", candidate.hanja, sets.join("·")) });
            }
        }
        Target::Word { written, .. } => {
            for hanja in written {
                let user = user_words.iter().any(|(word, saved)| *word == hangul && saved == hanja);
                rows.push(Row { hanja: Some(hanja.clone()), label: format!("{hanja}\t{}", if user { "등록 단어" } else { "사전" }) });
            }
        }
    }
    rows
}

/// The word F9 offers: the user's registered word, followed by the dictionary's Hanja for the same
/// word; the dictionary's word when the user registered none there.
pub(crate) fn merged_word_target<R: PartialEq>(
    user: Option<(R, String, Vec<String>)>, dictionary: Option<(R, String, Vec<String>)>,
) -> Option<(R, String, Vec<String>)> {
    match (user, dictionary) {
        (Some((range, hangul, mut written)), Some((other, word, more))) if range == other && hangul == word => {
            for hanja in more {
                if !written.contains(&hanja) {
                    written.push(hanja);
                }
            }
            Some((range, hangul, written))
        }
        (Some(user), _) => Some(user),
        (None, dictionary) => dictionary,
    }
}

/// The code box: the chosen character's code point, such as U+97D3.
pub(crate) fn code_text(text: &str) -> String {
    text.chars().next().map(|ch| format!("U+{:04X}", u32::from(ch))).unwrap_or_default()
}

/// The 새김 panel for a line: the word with its Hanja, then each Hanja's 새김 (meaning and reading).
pub(crate) fn meaning_text(hangul: &str, row: &Row) -> String {
    let Some(hanja) = &row.hanja else { return hangul.to_owned() };
    let mut lines = vec![format!("{hangul} ({hanja})")];
    for ch in hanja.chars() {
        if let Some(meaning) = crate::hanja_dictionary::meaning(ch) {
            lines.push(format!("{ch}  {meaning}  {}", code_text(&ch.to_string())));
        }
    }
    lines.join("\r\n")
}

struct State {
    target: RefCell<Target>,
    filter: Cell<Filter>,
    shown: RefCell<Vec<Row>>,
    choice: RefCell<Option<(String, usize)>>,
}

/// Shows 한자로 바꾸기 for `syllable`; returns the chosen Hanja and 입력 형식 (0 漢字,
/// 1 漢字(한글), 2 한글(漢字)).
pub(crate) fn choose_hanja(owner: HWND, syllable: char) -> Option<(char, usize)> {
    let (hanja, form) = choose(owner, Target::Syllable(syllable))?;
    Some((hanja.chars().next()?, form))
}

/// Shows 한자로 바꾸기 for a Hangul word and its Hanja words.
pub(crate) fn choose_hanja_word(owner: HWND, hangul: &str, written: Vec<String>) -> Option<(String, usize)> {
    choose(owner, Target::Word { hangul: hangul.to_owned(), written })
}

fn choose(owner: HWND, target: Target) -> Option<(String, usize)> {
    let state = State { target: RefCell::new(target), filter: Cell::new(Filter::ALL), shown: Default::default(), choice: RefCell::new(None) };
    let template = hd::template("한자로 바꾸기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.choice.take()
}

/// F9 with nothing to convert: Hangul says so in an error box.
pub(crate) fn report_nothing_to_convert(owner: HWND) {
    unsafe {
        MessageBoxW(Some(owner), w!("한자로 바꿀 수 있는 내용이 없습니다."), w!("Jueony"),
            MB_OK | windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR)
    };
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn set_check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn form(window: HWND) -> usize {
    (FORM..=FORM_LAST).position(|id| checked(window, id)).unwrap_or(0)
}

fn selected(window: HWND, state: &State) -> Option<Row> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(LIST)) }.ok()?;
    let index = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()?;
    state.shown.borrow().get(index).cloned()
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// Shows the chosen line's code and 새김.
fn show_selection(window: HWND, state: &State) {
    let hangul = state.target.borrow().hangul();
    let row = selected(window, state).unwrap_or(Row { hanja: None, label: String::new() });
    if matches!(*state.target.borrow(), Target::Syllable(_)) {
        set_text(window, CODE, &code_text(row.hanja.as_deref().unwrap_or(&hangul)));
    }
    set_text(window, MEANING, &meaning_text(&hangul, &row));
}

fn fill(window: HWND, state: &State) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return };
    let previous = selected(window, state).and_then(|row| row.hanja);
    let shown = rows(&state.target.borrow(), state.filter.get(), &crate::hanja_words::load().words);
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for row in &shown {
        let wide: Vec<u16> = row.label.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    // Hangul selects the first Hanja; a refreshed list keeps the line that was chosen.
    let index = previous.and_then(|hanja| shown.iter().position(|row| row.hanja.as_deref() == Some(hanja.as_str())))
        .unwrap_or(usize::from(shown.len() > 1));
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
    *state.shown.borrow_mut() = shown;
    show_selection(window, state);
}

/// 한자 분류 목록: 모든 한자 clears the other boxes, another box clears 모든 한자, and with
/// nothing ticked 모든 한자 comes back.
fn change_filter(window: HWND, state: &State, id: u16) {
    if id == ALL || !(checked(window, KS) || checked(window, NAME)) {
        set_check(window, ALL, true);
        set_check(window, KS, false);
        set_check(window, NAME, false);
    } else {
        set_check(window, ALL, false);
    }
    state.filter.set(Filter { ks: checked(window, KS), name: checked(window, NAME) });
    fill(window, state);
}

/// The + button: Hangul's menu of 한자 단어 등록 and 사용자 한자 텍스트 파일 등록하기.
fn register_word(window: HWND, state: &State) {
    let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(ADD)) }) else { return };
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(button, &mut rect) };
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
    unsafe {
        let _ = AppendMenuW(menu, MF_STRING, MENU_REGISTER, w!("한자 단어 등록..."));
        // Jueony reads no *.hju files.
        let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, MENU_REGISTER + 1, w!("사용자 한자 텍스트 파일 등록하기..."));
    }
    let picked = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD, rect.left, rect.bottom, None, window, None) };
    let _ = unsafe { DestroyMenu(menu) };
    if picked.0 as usize != MENU_REGISTER {
        return;
    }
    let mut words = crate::hanja_words::load();
    let Some((hangul, hanja, mode)) = crate::hanja_word_dialog::register(window, &state.target.borrow().hangul(), words.mode) else { return };
    words.mode = mode;
    words.add(&hangul, &hanja);
    if crate::hanja_words::save(&words).is_err() {
        unsafe { MessageBoxW(Some(window), w!("한자 단어를 저장하지 못했습니다."), w!("한자로 바꾸기"), MB_OK | MB_ICONWARNING) };
    }
    fill(window, state);
}

/// 한자 단어 지우기 (or Delete in the list): removes a word the user registered.
fn delete_word(window: HWND, state: &State) {
    let hangul = state.target.borrow().hangul();
    let Some(hanja) = selected(window, state).and_then(|row| row.hanja) else { return };
    let mut words = crate::hanja_words::load();
    if !words.words.iter().any(|(word, saved)| *word == hangul && *saved == hanja) {
        unsafe { MessageBoxW(Some(window), w!("사용자가 등록한 한자 단어만 지울 수 있습니다."), w!("한자로 바꾸기"), MB_OK | MB_ICONINFORMATION) };
        return;
    }
    let question: Vec<u16> = format!("등록한 한자 단어 '{hangul} → {hanja}'를 지울까요?").encode_utf16().chain([0]).collect();
    if unsafe { MessageBoxW(Some(window), PCWSTR(question.as_ptr()), w!("한자로 바꾸기"), MB_YESNO | MB_ICONINFORMATION) } != IDYES {
        return;
    }
    words.remove(&hangul, &hanja);
    if crate::hanja_words::save(&words).is_err() {
        unsafe { MessageBoxW(Some(window), w!("한자 단어를 저장하지 못했습니다."), w!("한자로 바꾸기"), MB_OK | MB_ICONWARNING) };
        return;
    }
    // A word that came only from the user's list leaves the list.
    if !crate::hanja_dictionary::words(&hangul).contains(&hanja.as_str()) {
        if let Target::Word { written, .. } = &mut *state.target.borrow_mut() {
            written.retain(|word| *word != hanja);
        }
    }
    fill(window, state);
}

fn copy_meaning(window: HWND) {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(MEANING)) }) else { return };
    let mut buffer = vec![0_u16; 4096];
    let length = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(control, &mut buffer) } as usize;
    let text = String::from_utf16_lossy(&buffer[..length]);
    if text.is_empty() {
        return;
    }
    use crate::clipboard::TextClipboard;
    if crate::clipboard::WindowsClipboard(window).write(&text).is_err() {
        unsafe { MessageBoxW(Some(window), w!("뜻풀이를 복사하지 못했습니다."), w!("한자로 바꾸기"), MB_OK | MB_ICONWARNING) };
    }
}

fn accept(window: HWND, state: &State) {
    let Some(row) = selected(window, state) else { return };
    // The Hangul line keeps the text as it is.
    *state.choice.borrow_mut() = row.hanja.map(|hanja| (hanja, form(window)));
    let _ = unsafe { EndDialog(window, CHANGE as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        set_check(window, ALL, true);
        let _ = unsafe { CheckRadioButton(window, i32::from(FORM), i32::from(2126), i32::from(FORM)) };
        if let Ok(code) = unsafe { GetDlgItem(Some(window), i32::from(CODE)) } {
            // EM_SETREADONLY
            unsafe { SendMessageW(code, 0x00CF, Some(WPARAM(1)), None) };
        }
        if let Ok(meaning) = unsafe { GetDlgItem(Some(window), i32::from(MEANING)) } {
            unsafe { SendMessageW(meaning, 0x00CF, Some(WPARAM(1)), None) };
        }
        if let Some(state) = state(window) {
            // 한자 분류 목록 and the code box only apply to one syllable.
            if matches!(*state.target.borrow(), Target::Word { .. }) {
                for id in [ALL, KS, NAME] {
                    if let Ok(check) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                        let _ = unsafe { EnableWindow(check, false) };
                    }
                }
                if let Ok(code) = unsafe { GetDlgItem(Some(window), i32::from(CODE)) } {
                    let _ = unsafe { ShowWindow(code, SW_HIDE) };
                }
            }
            fill(window, state);
        }
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(LIST)) } {
            // After `place` queued its own focus move, so the list keeps the focus as in Hangul.
            const WM_NEXTDLGCTL: u32 = 0x0028;
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(list.0 as usize), LPARAM(1))
            };
            let _ = unsafe { SetFocus(Some(list)) };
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
        // 바꾸기, or a double click on a line (LBN_DBLCLK).
        (CHANGE, 0) | (LIST, 2) => accept(window, state),
        // LBN_SELCHANGE
        (LIST, 1) => show_selection(window, state),
        (ALL | KS | NAME, 0) => change_filter(window, state, word.0 as u16),
        (ADD, 0) => register_word(window, state),
        (DELETE, 0) => delete_word(window, state),
        (COPY, 0) => copy_meaning(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{Filter, Row, Target, code_text, meaning_text, merged_word_target, rows};

    #[test]
    fn f9_offers_the_users_word_then_the_dictionarys() {
        let word = |range: std::ops::Range<usize>, hangul: &str, written: &[&str]| {
            Some((range, hangul.to_owned(), written.iter().map(|hanja| (*hanja).to_owned()).collect::<Vec<_>>()))
        };
        assert_eq!(merged_word_target(word(0..6, "국가", &["國歌"]), word(0..6, "국가", &["國家", "國歌"])),
            word(0..6, "국가", &["國歌", "國家"]));
        assert_eq!(merged_word_target(None, word(0..6, "국가", &["國家"])), word(0..6, "국가", &["國家"]));
        // A longer registered word wins over the dictionary's shorter one.
        assert_eq!(merged_word_target(word(0..9, "대한국", &["大韓國"]), word(3..9, "한국", &["韓國"])),
            word(0..9, "대한국", &["大韓國"]));
        assert_eq!(merged_word_target::<std::ops::Range<usize>>(None, None), None);
    }

    #[test]
    fn rows_put_the_hangul_first_then_its_hanja() {
        let all = rows(&Target::Syllable('한'), Filter::ALL, &[]);
        assert_eq!(all[0], Row { hanja: None, label: "한\t한글".to_owned() });
        assert!(all.iter().any(|row| row.hanja.as_deref() == Some("韓")));
        let ks = rows(&Target::Syllable('한'), Filter { ks: true, name: false }, &[]);
        assert!(ks.len() < all.len() && ks.len() > 1, "KS 한자 narrows the list");
        let word = Target::Word { hangul: "국가".to_owned(), written: vec!["國家".to_owned(), "國歌".to_owned()] };
        let user = [("국가".to_owned(), "國歌".to_owned())];
        let listed = rows(&word, Filter::ALL, &user);
        assert_eq!(listed.iter().map(|row| row.label.as_str()).collect::<Vec<_>>(), ["국가\t한글", "國家\t사전", "國歌\t등록 단어"]);
        // No Hanja: only the Hangul line.
        assert_eq!(rows(&Target::Syllable('ㄱ'), Filter::ALL, &[]).len(), 1);
    }

    #[test]
    fn code_and_meaning_describe_the_chosen_line() {
        assert_eq!(code_text("韓"), "U+97D3");
        assert_eq!(code_text(""), "");
        let row = Row { hanja: Some("韓".to_owned()), label: String::new() };
        let text = meaning_text("한", &row);
        assert!(text.starts_with("한 (韓)\r\n韓  나라 이름 한"), "{text}");
        assert!(text.ends_with("U+97D3"));
        assert_eq!(meaning_text("한", &Row { hanja: None, label: String::new() }), "한");
    }
}
