//! Hangul 2024's 로마자로 바꾸기 (변환 설정 with a look at the result), 로마자 등록 (the user's list
//! with 추가하기, 편집하기 and 지우기) and 외래어 표기's suggestions.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use crate::phrases::{self, Phrase};
use crate::quick_dialog::{self as quick, After, QuickDialog};
use crate::romanize::{self, Mode};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = 2;
const MODE: u16 = 2300;
const RESULT: u16 = 2305;
const MODES: [Mode; 4] = [Mode::General, Mode::Address, Mode::Name, Mode::Restore];

static CONVERT: Layout = Layout { width: 440, height: 300, controls: &CONVERT_CONTROLS, decor: &[Decor::Frame([12, 12, 334, 276])] };

static CONVERT_CONTROLS: [Control; 9] = [
    c(OK, Kind::DefaultButton, [354, 12, 76, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [354, 46, 76, 28], "취소"),
    c(0, Kind::Section, [22, 20, 314, 16], "변환 설정"),
    c(MODE, Kind::Radio, [34, 42, 130, 20], "일반(&G)"),
    c(MODE + 1, Kind::Radio, [180, 42, 130, 20], "주소(&A)"),
    c(MODE + 2, Kind::Radio, [34, 66, 130, 20], "사람 이름(&N)"),
    c(MODE + 3, Kind::Radio, [180, 66, 130, 20], "한글 복원(&R)"),
    c(0, Kind::Section, [22, 98, 314, 16], "바꿀 내용"),
    c(RESULT, Kind::TextArea, [34, 122, 296, 152], ""),
];

thread_local! {
    /// The 변환 설정 last used.
    static LAST: Cell<Mode> = const { Cell::new(Mode::General) };
}

struct Convert<'a> {
    text: &'a str,
    registered: Vec<Phrase>,
    result: RefCell<Option<String>>,
}

impl Convert<'_> {
    fn show(&self, window: HWND, mode: Mode) {
        LAST.set(mode);
        quick::set_text(window, RESULT, &romanize::convert(self.text, mode, &self.registered).replace('\n', "\r\n"));
    }
}

impl QuickDialog for Convert<'_> {
    fn open(&self, window: HWND) {
        let mode = LAST.get();
        let index = MODES.iter().position(|known| *known == mode).unwrap_or(0) as u16;
        quick::set_checked(window, MODE + index, true);
        self.show(window, mode);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        if code != 0 {
            return After::Stay;
        }
        if let Some(mode) = id.checked_sub(MODE).and_then(|index| MODES.get(usize::from(index))) {
            self.show(window, *mode);
        } else if id == OK {
            // The result can be put right by hand before it goes in.
            let typed = quick::text(window, RESULT).replace("\r\n", "\n");
            if !typed.trim().is_empty() {
                *self.result.borrow_mut() = Some(typed);
                return After::Close;
            }
        }
        After::Stay
    }
}

/// Shows 로마자로 바꾸기 for `text`; returns what it becomes.
pub(crate) fn convert(owner: HWND, text: &str) -> Option<String> {
    let dialog = Convert { text, registered: phrases::load_romans(), result: RefCell::new(None) };
    quick::run(owner, "로마자로 바꾸기", &CONVERT, &dialog);
    dialog.result.into_inner()
}

const LIST: u16 = 2320;
const ADD: u16 = 2321;
const EDIT: u16 = 2322;
const REMOVE: u16 = 2323;

static REGISTER: Layout = Layout { width: 450, height: 330, controls: &REGISTER_CONTROLS, decor: &[Decor::Frame([12, 12, 336, 306])] };

static REGISTER_CONTROLS: [Control; 6] = [
    c(CANCEL, Kind::DefaultButton, [358, 12, 82, 28], "닫기"),
    c(ADD, Kind::Button, [358, 62, 82, 28], "추가하기(&A)"),
    c(EDIT, Kind::Button, [358, 96, 82, 28], "편집하기(&E)"),
    c(REMOVE, Kind::Button, [358, 130, 82, 28], "지우기(&R)"),
    c(0, Kind::Section, [22, 20, 316, 16], "로마자 사용자 사전"),
    c(LIST, Kind::List, [26, 44, 308, 262], ""),
];

const MODE_NAMES: [&str; 5] = ["모든 속성", "일반", "주소", "사람 이름", "한글 복원"];

struct Register {
    entries: RefCell<Vec<Phrase>>,
    /// The block's word, offered when 추가하기 opens.
    word: String,
}

impl Register {
    fn fill(&self, window: HWND, row: usize) {
        let entries = self.entries.borrow();
        let rows: Vec<String> = entries.iter().map(|entry| {
            let (spelling, mode) = romanize::registered_parts(&entry.text);
            format!("{} → {spelling} ({})", entry.short, MODE_NAMES[mode_row(mode)])
        }).collect();
        quick::fill_list(window, LIST, &rows, Some(row.min(rows.len().saturating_sub(1))));
        quick::enable(window, EDIT, !rows.is_empty());
        quick::enable(window, REMOVE, !rows.is_empty());
    }

    fn keep(&self, window: HWND) {
        if !phrases::save_romans(&self.entries.borrow()) {
            quick::warn(window, "로마자 등록을 저장하지 못했습니다.");
        }
    }
}

fn mode_row(mode: Option<Mode>) -> usize {
    mode.and_then(|mode| MODES.iter().position(|known| *known == mode)).map_or(0, |index| index + 1)
}

impl QuickDialog for Register {
    fn open(&self, window: HWND) {
        self.fill(window, 0);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        let row = quick::list_row(window, LIST);
        match (id, code) {
            (ADD, 0) => {
                let taken: Vec<String> = self.entries.borrow().iter().map(|entry| entry.short.clone()).collect();
                let word = if taken.contains(&self.word) { "" } else { self.word.as_str() };
                if let Some(entry) = edit_entry(window, "로마자 추가하기", word, "", None, &taken) {
                    self.entries.borrow_mut().push(entry);
                    self.keep(window);
                    self.fill(window, usize::MAX);
                }
            }
            // 편집하기, or a double click in the list.
            (EDIT, 0) | (LIST, 2) => {
                let chosen = row.and_then(|row| self.entries.borrow().get(row).cloned());
                let Some((row, entry)) = row.zip(chosen) else { return After::Stay };
                let (spelling, mode) = romanize::registered_parts(&entry.text);
                if let Some(changed) = edit_entry(window, "로마자 편집하기", &entry.short, spelling, mode, &[]) {
                    self.entries.borrow_mut()[row] = changed;
                    self.keep(window);
                    self.fill(window, row);
                }
            }
            (REMOVE, 0) => {
                if let Some(row) = row.filter(|row| *row < self.entries.borrow().len()) {
                    self.entries.borrow_mut().remove(row);
                    self.keep(window);
                    self.fill(window, row.saturating_sub(1));
                }
            }
            _ => {}
        }
        After::Stay
    }
}

/// Shows 로마자 등록; `word` is the block's word, offered for a new entry.
pub(crate) fn register(owner: HWND, word: &str) {
    let dialog = Register { entries: RefCell::new(phrases::load_romans()), word: word.to_owned() };
    quick::run(owner, "로마자 등록", &REGISTER, &dialog);
}

const WORD: u16 = 2340;
const SPELLING: u16 = 2341;
const KIND: u16 = 2342;

static ENTRY: Layout = Layout { width: 420, height: 130, controls: &ENTRY_CONTROLS, decor: &[Decor::Frame([12, 12, 306, 106])] };

static ENTRY_CONTROLS: [Control; 8] = [
    c(OK, Kind::DefaultButton, [328, 12, 82, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [328, 46, 82, 28], "취소"),
    c(0, Kind::LabelRight, [18, 22, 84, 23], "한글 낱말"),
    field(WORD, [113, 25, 190, 18], ""),
    c(0, Kind::LabelRight, [18, 52, 84, 23], "로마자 표기"),
    field(SPELLING, [113, 55, 190, 18], ""),
    c(0, Kind::LabelRight, [18, 82, 84, 23], "변환 속성"),
    c(KIND, Kind::Combo, [108, 82, 200, 23], ""),
];

struct Entry<'a> {
    word: &'a str,
    spelling: &'a str,
    mode: Option<Mode>,
    taken: &'a [String],
    result: RefCell<Option<Phrase>>,
}

impl QuickDialog for Entry<'_> {
    fn open(&self, window: HWND) {
        quick::set_text(window, WORD, self.word);
        quick::set_text(window, SPELLING, self.spelling);
        hd::fill_combo(window, KIND, &MODE_NAMES, mode_row(self.mode));
        // A registered word itself is not changed, as in Hangul.
        quick::enable(window, WORD, self.spelling.is_empty());
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        if (id, code) != (OK, 0) {
            return After::Stay;
        }
        let word = quick::text(window, WORD).trim().to_owned();
        let spelling = quick::text(window, SPELLING).trim().to_owned();
        if !romanize::has_hangul(&word) || word.contains(char::is_whitespace) || self.taken.contains(&word) {
            quick::warn(window, "이미 등록된 낱말이거나 등록할 수 없는 낱말입니다. 빈칸 없는 한글 낱말을 넣으세요.");
            return After::Stay;
        }
        if spelling.is_empty() || spelling.contains('|') {
            quick::warn(window, "로마자 표기를 넣으세요.");
            return After::Stay;
        }
        let mode = hd::combo_selection(window, KIND).and_then(|row| row.checked_sub(1)).and_then(|row| MODES.get(row).copied());
        *self.result.borrow_mut() = Some(Phrase { short: word, text: romanize::registered_text(&spelling, mode) });
        After::Close
    }
}

fn edit_entry(owner: HWND, title: &str, word: &str, spelling: &str, mode: Option<Mode>, taken: &[String]) -> Option<Phrase> {
    let dialog = Entry { word, spelling, mode, taken, result: RefCell::new(None) };
    quick::run(owner, title, &ENTRY, &dialog);
    dialog.result.into_inner()
}

const CHOICES: u16 = 2350;
const TYPED: u16 = 2351;
const KEEP: u16 = 2352;

static LOANWORD: Layout = Layout { width: 420, height: 270, controls: &LOANWORD_CONTROLS, decor: &[Decor::Frame([12, 12, 306, 246])] };

static LOANWORD_CONTROLS: [Control; 8] = [
    c(OK, Kind::DefaultButton, [328, 12, 82, 28], "바꾸기(&D)"),
    c(CANCEL, Kind::Button, [328, 46, 82, 28], "취소"),
    c(0, Kind::Section, [22, 20, 286, 16], "표기 제안"),
    c(CHOICES, Kind::List, [26, 44, 278, 112], ""),
    c(0, Kind::LabelRight, [18, 172, 70, 23], "한글 표기"),
    field(TYPED, [99, 175, 200, 18], ""),
    c(KEEP, Kind::Check, [34, 208, 270, 20], "이 표기를 기억하기(&K)"),
    c(0, Kind::Label, [34, 230, 276, 20], "외래어 표기법에 따라 철자로 짐작한 표기입니다."),
];

struct Loanword {
    choices: Vec<String>,
    result: RefCell<Option<(String, bool)>>,
}

impl QuickDialog for Loanword {
    fn open(&self, window: HWND) {
        quick::fill_list(window, CHOICES, &self.choices, Some(0));
        quick::set_text(window, TYPED, self.choices.first().map_or("", String::as_str));
        quick::set_checked(window, KEEP, true);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        match (id, code) {
            (CHOICES, 1 | 2) => {
                if let Some(choice) = quick::list_row(window, CHOICES).and_then(|row| self.choices.get(row)) {
                    quick::set_text(window, TYPED, choice);
                }
                if code == 2 {
                    return self.command(window, OK, 0);
                }
            }
            (OK, 0) => {
                let typed = quick::text(window, TYPED).trim().to_owned();
                if !typed.is_empty() {
                    *self.result.borrow_mut() = Some((typed, quick::checked(window, KEEP)));
                    return After::Close;
                }
            }
            _ => {}
        }
        After::Stay
    }
}

/// Shows 외래어 표기 for `word`: the spelling kept for it first, then those the rules give. Returns
/// the spelling and whether to remember it.
pub(crate) fn loanword(owner: HWND, word: &str, known: Option<&str>) -> Option<(String, bool)> {
    let mut choices: Vec<String> = known.map(str::to_owned).into_iter().collect();
    for suggestion in crate::loanword::suggestions(word) {
        if !choices.contains(&suggestion) {
            choices.push(suggestion);
        }
    }
    let dialog = Loanword { choices, result: RefCell::new(None) };
    quick::run(owner, &format!("외래어 표기 - {word}"), &LOANWORD, &dialog);
    dialog.result.into_inner()
}

const ITEMS: u16 = 2360;

static ITEM_LIST: Layout = Layout { width: 440, height: 360, controls: &ITEM_CONTROLS, decor: &[Decor::Frame([12, 12, 334, 336])] };

static ITEM_CONTROLS: [Control; 4] = [
    c(OK, Kind::DefaultButton, [354, 12, 76, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [354, 46, 76, 28], "취소"),
    c(0, Kind::Section, [22, 20, 314, 16], "항목"),
    c(ITEMS, Kind::List, [26, 44, 306, 292], ""),
];

struct Items<'a> {
    rows: &'a [String],
    chosen: Cell<Option<usize>>,
}

impl QuickDialog for Items<'_> {
    fn open(&self, window: HWND) {
        quick::fill_list(window, ITEMS, self.rows, Some(0));
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        if (id, code) == (OK, 0) || (id, code) == (ITEMS, 2) {
            self.chosen.set(quick::list_row(window, ITEMS));
            if self.chosen.get().is_some() {
                return After::Close;
            }
        }
        After::Stay
    }
}

/// A list to put one item in from; returns its row.
pub(crate) fn choose_item(owner: HWND, title: &str, rows: &[String]) -> Option<usize> {
    let dialog = Items { rows, chosen: Cell::new(None) };
    quick::run(owner, title, &ITEM_LIST, &dialog);
    dialog.chosen.get()
}
