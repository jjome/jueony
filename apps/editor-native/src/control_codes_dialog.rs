//! Hangul 2024's 조판 부호 지우기: the list of 조판 부호 with how many the area holds, 모두 선택,
//! 하나씩 확인하고 지우기, and 지우기, which stays off until something is chosen. 필드 지우기 is the
//! same kind of question for fields.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::hangul_dialog::{Control, Decor, Kind, Layout, c, off};
use crate::quick_dialog::{self as quick, After, QuickDialog};

const REMOVE: u16 = IDOK.0 as u16;
const CANCEL: u16 = 2;
const LIST: u16 = 2000;
const ALL: u16 = 2001;
const ONE_BY_ONE: u16 = 2002;
const PRESENT: u16 = 2003;

static LAYOUT: Layout = Layout { width: 380, height: 420, controls: &CONTROLS, decor: &[Decor::Frame([12, 14, 274, 394])] };

static CONTROLS: [Control; 7] = [
    off(REMOVE, Kind::DefaultButton, [294, 14, 76, 28], "지우기(&D)"),
    c(CANCEL, Kind::Button, [294, 48, 76, 28], "취소"),
    c(0, Kind::Section, [22, 22, 256, 16], "조판 부호 목록"),
    c(LIST, Kind::MultiList, [26, 46, 246, 278], ""),
    c(ALL, Kind::Button, [26, 332, 76, 26], "모두 선택"),
    c(PRESENT, Kind::Check, [112, 335, 160, 20], "있는 것만 보기(&V)"),
    c(ONE_BY_ONE, Kind::Check, [26, 372, 246, 20], "하나씩 확인하고 지우기(&C)"),
];

/// What 지우기 was pressed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) labels: Vec<String>,
    pub(crate) one_by_one: bool,
}

struct Codes {
    /// Each name and how many the area holds.
    kinds: Vec<(String, usize)>,
    /// The rows shown, as places in `kinds`.
    shown: RefCell<Vec<usize>>,
    all: Cell<bool>,
    choice: RefCell<Option<Choice>>,
}

impl Codes {
    fn fill(&self, window: HWND) {
        let present = quick::checked(window, PRESENT);
        let shown: Vec<usize> = (0..self.kinds.len()).filter(|index| !present || self.kinds[*index].1 > 0).collect();
        let rows: Vec<String> = shown.iter().map(|index| {
            let (label, count) = &self.kinds[*index];
            if *count > 0 { format!("{label} ({count})") } else { label.clone() }
        }).collect();
        quick::fill_list(window, LIST, &rows, None);
        *self.shown.borrow_mut() = shown;
        self.all.set(false);
        self.refresh(window);
    }

    fn refresh(&self, window: HWND) {
        quick::enable(window, REMOVE, !quick::chosen_rows(window, LIST).is_empty());
        quick::set_text(window, ALL, if self.all.get() { "모두 해제" } else { "모두 선택" });
    }
}

impl QuickDialog for Codes {
    fn open(&self, window: HWND) {
        quick::set_checked(window, PRESENT, self.kinds.iter().any(|(_, count)| *count > 0));
        self.fill(window);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        match (id, code) {
            (REMOVE, 0) => {
                let shown = self.shown.borrow();
                let labels = quick::chosen_rows(window, LIST).into_iter()
                    .filter_map(|row| shown.get(row).map(|index| self.kinds[*index].0.clone())).collect::<Vec<_>>();
                if labels.is_empty() {
                    return After::Stay;
                }
                *self.choice.borrow_mut() = Some(Choice { labels, one_by_one: quick::checked(window, ONE_BY_ONE) });
                return After::Close;
            }
            (ALL, 0) => {
                self.all.set(!self.all.get());
                quick::choose_all(window, LIST, self.all.get());
                self.refresh(window);
            }
            (PRESENT, 0) => self.fill(window),
            // LBN_SELCHANGE
            (LIST, 1) => self.refresh(window),
            _ => {}
        }
        After::Stay
    }
}

/// Shows 조판 부호 지우기 over every name and how many the area holds.
pub(crate) fn choose_control_codes(owner: HWND, kinds: Vec<(String, usize)>) -> Option<Choice> {
    let dialog = Codes { kinds, shown: RefCell::new(Vec::new()), all: Cell::new(false), choice: RefCell::new(None) };
    quick::run(owner, "조판 부호 지우기", &LAYOUT, &dialog);
    dialog.choice.into_inner()
}

const HERE: u16 = 2020;
const BLOCK: u16 = 2021;
const WHOLE: u16 = 2022;
const KEEP: u16 = 2023;
const DROP: u16 = 2024;

static FIELD_LAYOUT: Layout = Layout { width: 380, height: 210, controls: &FIELD_CONTROLS, decor: &[Decor::Frame([12, 14, 274, 184])] };

static FIELD_CONTROLS: [Control; 9] = [
    c(REMOVE, Kind::DefaultButton, [294, 14, 76, 28], "지우기(&D)"),
    c(CANCEL, Kind::Button, [294, 48, 76, 28], "취소"),
    c(0, Kind::Section, [22, 22, 256, 16], "지울 필드"),
    c(HERE, Kind::Radio, [34, 44, 236, 20], "현재 필드(&F)"),
    c(BLOCK, Kind::Radio, [34, 66, 236, 20], "블록 안의 필드(&B)"),
    c(WHOLE, Kind::Radio, [34, 88, 236, 20], "문서 전체의 필드(&A)"),
    c(0, Kind::Section, [22, 120, 256, 16], "필드의 글"),
    c(KEEP, Kind::Radio, [34, 142, 236, 20], "글은 남기고 필드만 지우기(&K)"),
    c(DROP, Kind::Radio, [34, 164, 236, 20], "글까지 지우기(&T)"),
];

/// Which fields 필드 지우기 takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldScope {
    Here,
    Block,
    Document,
}

struct Fields {
    here: bool,
    block: bool,
    choice: Cell<Option<(FieldScope, bool)>>,
}

impl QuickDialog for Fields {
    fn open(&self, window: HWND) {
        quick::enable(window, HERE, self.here);
        quick::enable(window, BLOCK, self.block);
        quick::set_checked(window, if self.block { BLOCK } else if self.here { HERE } else { WHOLE }, true);
        quick::set_checked(window, KEEP, true);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        if (id, code) != (REMOVE, 0) {
            return After::Stay;
        }
        let scope = if quick::checked(window, BLOCK) {
            FieldScope::Block
        } else if quick::checked(window, WHOLE) {
            FieldScope::Document
        } else {
            FieldScope::Here
        };
        self.choice.set(Some((scope, quick::checked(window, KEEP))));
        After::Close
    }
}

/// Shows 필드 지우기; returns which fields go and whether their text stays.
pub(crate) fn choose_fields(owner: HWND, here: bool, block: bool) -> Option<(FieldScope, bool)> {
    let dialog = Fields { here, block, choice: Cell::new(None) };
    quick::run(owner, "필드 지우기", &FIELD_LAYOUT, &dialog);
    dialog.choice.get()
}
