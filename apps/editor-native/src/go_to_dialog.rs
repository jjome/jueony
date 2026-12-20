//! Hangul 2024's 찾아가기 (Alt+G), laid out as Hangul measures it (470 x 396 with its title bar):
//! 쪽, 구역, 줄, 스타일, 조판 부호 and 책갈피. A number with + or - counts from where the caret is.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::hangul_dialog::{Control, Kind, Layout, c, field};
use crate::quick_dialog::{self as quick, After, QuickDialog};

const GO: u16 = IDOK.0 as u16;
const CANCEL: u16 = 2;
const MODE: u16 = 3040;
const MODES: u16 = 6;
const VALUE: u16 = 3047;
const LIST: u16 = 3048;
/// Rows a list of numbers shows at most; the box takes any number.
const MOST_ROWS: usize = 5000;

static LAYOUT: Layout = Layout { width: 468, height: 365, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 10] = [
    c(GO, Kind::DefaultButton, [376, 11, 80, 28], "가기(&D)"),
    c(CANCEL, Kind::Button, [376, 45, 80, 28], "취소"),
    c(MODE, Kind::Radio, [18, 24, 88, 18], "쪽(&P)"),
    c(MODE + 1, Kind::Radio, [18, 48, 88, 18], "구역(&A)"),
    c(MODE + 2, Kind::Radio, [18, 72, 88, 18], "줄(&L)"),
    c(MODE + 3, Kind::Radio, [18, 96, 88, 18], "스타일(&S)"),
    c(MODE + 4, Kind::Radio, [18, 120, 88, 18], "조판 부호(&R)"),
    c(MODE + 5, Kind::Radio, [18, 144, 88, 18], "책갈피(&B)"),
    field(VALUE, [109, 24, 241, 22], ""),
    c(LIST, Kind::List, [106, 51, 247, 294], ""),
];

/// Where 찾아가기 should take the caret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A page, counted from 0.
    Page(u32),
    /// A section, counted from 0.
    Section(usize),
    /// A line of the body, counted from 0.
    Line(usize),
    /// A style's number.
    Style(u8),
    /// A 조판 부호 by name.
    Code(String),
    Bookmark(String),
}

/// What the document has to go to.
#[derive(Clone, Debug, Default)]
pub(crate) struct Places {
    pub(crate) pages: u32,
    pub(crate) current_page: u32,
    pub(crate) sections: usize,
    pub(crate) current_section: usize,
    pub(crate) lines: usize,
    pub(crate) current_line: usize,
    pub(crate) styles: Vec<(u8, String)>,
    /// Every 조판 부호 name and how many the document has.
    pub(crate) codes: Vec<(String, usize)>,
    pub(crate) bookmarks: Vec<String>,
    /// The radio chosen when the window opens (0 쪽 … 5 책갈피).
    pub(crate) mode: u16,
}

/// Rows the list shows for a mode: numbers, or names.
fn rows(places: &Places, mode: u16) -> Vec<String> {
    let numbers = |count: usize| (1..=count.min(MOST_ROWS)).map(|number| number.to_string()).collect();
    match mode {
        0 => numbers(places.pages as usize),
        1 => numbers(places.sections),
        2 => numbers(places.lines),
        3 => places.styles.iter().map(|(_, name)| name.clone()).collect(),
        4 => places.codes.iter().map(|(name, _)| name.clone()).collect(),
        _ => places.bookmarks.clone(),
    }
}

/// The row of where the caret is.
fn current(places: &Places, mode: u16) -> usize {
    match mode {
        0 => places.current_page as usize,
        1 => places.current_section,
        2 => places.current_line,
        // The first 조판 부호 the document has.
        4 => places.codes.iter().position(|(_, count)| *count > 0).unwrap_or(0),
        _ => 0,
    }
}

/// `3` is the third; `+3` and `-3` are three on from `current` and three back. From 0.
fn number(text: &str, current: usize, count: usize) -> Option<usize> {
    let index = if text.starts_with(['+', '-']) {
        usize::try_from(i64::try_from(current).ok()? + text.parse::<i64>().ok()?).ok()?
    } else {
        text.parse::<usize>().ok()?.checked_sub(1)?
    };
    (index < count).then_some(index)
}

/// Reads the box for a mode. Numbers count from 1 and must be in range.
pub(crate) fn target(places: &Places, mode: u16, text: &str) -> Option<Target> {
    let text = text.trim();
    match mode {
        0 => number(text, places.current_page as usize, places.pages as usize).map(|page| Target::Page(page as u32)),
        1 => number(text, places.current_section, places.sections).map(Target::Section),
        2 => number(text, places.current_line, places.lines).map(Target::Line),
        3 => places.styles.iter().find(|(_, name)| name == text).map(|(id, _)| Target::Style(*id)),
        4 => places.codes.iter().find(|(name, _)| name == text).map(|(name, _)| Target::Code(name.clone())),
        _ => places.bookmarks.iter().find(|name| name.as_str() == text).cloned().map(Target::Bookmark),
    }
}

struct GoTo {
    places: Places,
    mode: Cell<u16>,
    chosen: RefCell<Option<Target>>,
}

impl GoTo {
    /// Fills the list for the chosen mode and puts where the caret is in the box.
    fn show_mode(&self, window: HWND, mode: u16) {
        self.mode.set(mode);
        let rows = rows(&self.places, mode);
        let row = current(&self.places, mode).min(rows.len().saturating_sub(1));
        quick::fill_list(window, LIST, &rows, Some(row));
        let shown = match mode {
            0..=2 => (current(&self.places, mode) + 1).to_string(),
            _ => rows.get(row).cloned().unwrap_or_default(),
        };
        quick::set_text(window, VALUE, &shown);
        quick::enable(window, GO, !rows.is_empty());
    }

    /// 가기: closes with the place the box names; a value that names nothing keeps the window open.
    fn go(&self, window: HWND) -> After {
        match target(&self.places, self.mode.get(), &quick::text(window, VALUE)) {
            Some(target) => {
                *self.chosen.borrow_mut() = Some(target);
                After::Close
            }
            None => {
                quick::warn(window, "찾아갈 위치가 문서에 없습니다. 목록에서 고르거나 범위 안의 값을 넣으세요.");
                After::Stay
            }
        }
    }
}

impl QuickDialog for GoTo {
    fn open(&self, window: HWND) {
        quick::enable(window, MODE + 3, !self.places.styles.is_empty());
        quick::enable(window, MODE + 5, !self.places.bookmarks.is_empty());
        let mode = if self.places.mode == 5 && self.places.bookmarks.is_empty() { 0 } else { self.places.mode.min(MODES - 1) };
        quick::set_checked(window, MODE + mode, true);
        self.show_mode(window, mode);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        match (id, code) {
            (GO, 0) => return self.go(window),
            // LBN_SELCHANGE and LBN_DBLCLK.
            (LIST, 1 | 2) => {
                if let Some(text) = quick::list_row(window, LIST).and_then(|row| rows(&self.places, self.mode.get()).get(row).cloned()) {
                    quick::set_text(window, VALUE, &text);
                }
                if code == 2 {
                    return self.go(window);
                }
            }
            (id, 0) if (MODE..MODE + MODES).contains(&id) => self.show_mode(window, id - MODE),
            _ => {}
        }
        After::Stay
    }
}

/// Shows 찾아가기; returns where to go, or None when cancelled.
pub(crate) fn choose(owner: HWND, places: Places) -> Option<Target> {
    let dialog = GoTo { places, mode: Cell::new(0), chosen: RefCell::new(None) };
    quick::run(owner, "찾아가기", &LAYOUT, &dialog);
    dialog.chosen.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places {
            pages: 3, current_page: 1, sections: 2, lines: 40, current_line: 4, styles: vec![(0, "바탕글".to_owned()), (2, "개요 1".to_owned())],
            codes: vec![("각주".to_owned(), 0), ("표".to_owned(), 2)], bookmarks: vec!["결재".to_owned(), "부록".to_owned()], ..Places::default()
        }
    }

    #[test]
    fn the_box_names_numbers_counted_from_one_and_names() {
        let places = places();
        assert_eq!(target(&places, 0, " 3 "), Some(Target::Page(2)));
        assert_eq!(target(&places, 0, "4"), None);
        assert_eq!(target(&places, 0, "0"), None);
        assert_eq!(target(&places, 0, "+1"), Some(Target::Page(2)));
        assert_eq!(target(&places, 1, "2"), Some(Target::Section(1)));
        assert_eq!(target(&places, 1, "3"), None);
        assert_eq!(target(&places, 2, "+3"), Some(Target::Line(7)));
        assert_eq!(target(&places, 2, "-3"), Some(Target::Line(1)));
        assert_eq!(target(&places, 2, "-9"), None);
        assert_eq!(target(&places, 3, "개요 1"), Some(Target::Style(2)));
        assert_eq!(target(&places, 4, "표"), Some(Target::Code("표".to_owned())));
        assert_eq!(target(&places, 5, "부록"), Some(Target::Bookmark("부록".to_owned())));
        assert_eq!(target(&places, 5, "없음"), None);
        assert_eq!(rows(&places, 0), ["1", "2", "3"]);
        assert_eq!(rows(&places, 5), ["결재", "부록"]);
        assert_eq!(current(&places, 4), 1, "the first mark the document has");
    }
}
