//! Hangul 2024's 차례 만들기 dialog: what the list gathers (개요, 스타일, 차례 코드, 표·그림·수식),
//! whether it goes in as a field or as text, its tabs, where it goes and whether its lines lead to
//! what they name.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::contents_field::Contents;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};
use crate::quick_dialog::{self as quick, After, QuickDialog};

const MAKE: u16 = IDOK.0 as u16;
const CANCEL: u16 = 2;
const AS_FIELD: u16 = 2400;
const AS_TEXT: u16 = 2401;
const TITLES: u16 = 2402;
const BY_OUTLINE: u16 = 2403;
const LEVEL: u16 = 2404;
/// 표 차례, 그림 차례, 수식 차례.
const OBJECTS: u16 = 2405;
const CODES: u16 = 2408;
const STYLES: u16 = 2409;
const RIGHT_EDGE: u16 = 2410;
const RIGHT_TAB: u16 = 2411;
const WHERE: u16 = 2412;
const LEADER: u16 = 2413;
const BY_STYLE: u16 = 2414;
const LINK: u16 = 2415;

// Positions follow Hangul 2024's 차례 만들기 (500 x 654 with its title bar), read from its
// accessibility tree: 차례 형식, 만들 차례, 탭 모양 and 기타 inside one frame, buttons to the right.
static LAYOUT: Layout = Layout { width: 498, height: 623, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 381, 602])] };

static CONTROLS: [Control; 26] = [
    c(MAKE, Kind::DefaultButton, [407, 10, 80, 28], "만들기(&D)"),
    c(CANCEL, Kind::Button, [407, 44, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 350, 16], "차례 형식"),
    c(AS_FIELD, Kind::Radio, [42, 44, 160, 20], "필드로 넣기(&F)"),
    c(AS_TEXT, Kind::Radio, [208, 44, 160, 20], "문자열로 넣기(&N)"),
    c(0, Kind::Section, [32, 73, 350, 16], "만들 차례"),
    c(TITLES, Kind::Check, [42, 93, 120, 20], "제목 차례(&S)"),
    c(BY_OUTLINE, Kind::Check, [62, 114, 300, 20], "개요 문단으로 모으기(&O)"),
    c(0, Kind::Label, [66, 141, 50, 20], "개요 수준"),
    c(LEVEL, Kind::Combo, [119, 139, 91, 23], ""),
    c(0, Kind::Label, [216, 141, 30, 20], "까지"),
    c(BY_STYLE, Kind::Check, [62, 168, 300, 20], "스타일로 모으기(&Y)"),
    c(STYLES, Kind::MultiList, [63, 190, 306, 128], ""),
    c(CODES, Kind::Check, [62, 320, 300, 20], "차례 코드로 모으기(&C)"),
    c(OBJECTS, Kind::Check, [42, 347, 320, 20], "표 차례(&T)"),
    c(OBJECTS + 1, Kind::Check, [42, 371, 320, 20], "그림 차례(&G)"),
    c(OBJECTS + 2, Kind::Check, [42, 395, 320, 20], "수식 차례(&M)"),
    c(0, Kind::Section, [32, 424, 350, 16], "탭 모양"),
    c(RIGHT_EDGE, Kind::Radio, [42, 444, 220, 20], "문단 오른쪽 끝 자동 탭(&I)"),
    c(RIGHT_TAB, Kind::Radio, [42, 468, 120, 20], "오른쪽 탭(&R)"),
    c(0, Kind::Label, [62, 495, 56, 20], "채울 모양"),
    c(LEADER, Kind::Combo, [121, 493, 110, 23], ""),
    c(0, Kind::Section, [32, 527, 350, 16], "기타"),
    c(0, Kind::Label, [42, 550, 50, 20], "만들 위치"),
    c(WHERE, Kind::Combo, [95, 548, 190, 23], ""),
    c(LINK, Kind::Check, [42, 577, 200, 20], "하이퍼링크 만들기(&H)"),
];

/// Where the list goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Caret,
    /// A new 구역 of this document, begun at the caret.
    NewSection,
    /// A new document in a tab of its own.
    NewDocument,
}

/// What 만들기 was pressed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) contents: Contents,
    pub(crate) as_field: bool,
    pub(crate) place: Place,
}

struct Dialog {
    /// The document's paragraph styles: number and name.
    styles: Vec<(u8, String)>,
    choice: RefCell<Option<Choice>>,
}

impl Dialog {
    fn read(&self, window: HWND) -> Choice {
        let titles = quick::checked(window, TITLES);
        let styles = if titles && quick::checked(window, BY_STYLE) {
            quick::chosen_rows(window, STYLES).into_iter().filter_map(|row| self.styles.get(row).map(|(id, _)| *id)).collect()
        } else {
            Vec::new()
        };
        Choice {
            contents: Contents {
                levels: (titles && quick::checked(window, BY_OUTLINE)).then(|| hd::combo_selection(window, LEVEL).unwrap_or(2).min(9) as u8 + 1),
                styles, style_names: Vec::new(), codes: titles && quick::checked(window, CODES),
                objects: [quick::checked(window, OBJECTS), quick::checked(window, OBJECTS + 1), quick::checked(window, OBJECTS + 2)],
                auto_tab: quick::checked(window, RIGHT_EDGE),
                leader: hd::combo_selection(window, LEADER).map_or(3, |index| index.min(3) as u8),
                link: quick::checked(window, LINK),
            },
            as_field: quick::checked(window, AS_FIELD),
            place: match hd::combo_selection(window, WHERE) {
                Some(1) => Place::NewSection,
                Some(2) => Place::NewDocument,
                _ => Place::Caret,
            },
        }
    }

    /// Greys what the choices above leave out, as Hangul does. A new document takes text without
    /// links alone.
    fn refresh(&self, window: HWND) {
        let titles = quick::checked(window, TITLES);
        for id in [BY_OUTLINE, BY_STYLE, CODES] {
            quick::enable(window, id, titles);
        }
        quick::enable(window, LEVEL, titles && quick::checked(window, BY_OUTLINE));
        quick::enable(window, STYLES, titles && quick::checked(window, BY_STYLE));
        quick::enable(window, LEADER, quick::checked(window, RIGHT_TAB));
        let here = hd::combo_selection(window, WHERE) != Some(2);
        if !here {
            quick::set_checked(window, AS_FIELD, false);
            quick::set_checked(window, AS_TEXT, true);
            quick::set_checked(window, LINK, false);
        }
        quick::enable(window, AS_FIELD, here);
        quick::enable(window, LINK, here);
        let contents = self.read(window).contents;
        quick::enable(window, MAKE, !contents.is_empty());
    }
}

impl QuickDialog for Dialog {
    fn open(&self, window: HWND) {
        hd::fill_combo(window, LEVEL, &["1 수준", "2 수준", "3 수준", "4 수준", "5 수준", "6 수준", "7 수준", "8 수준", "9 수준", "10 수준"], 2);
        hd::fill_combo(window, WHERE, &["현재 문서의 커서 위치", "현재 문서의 새 구역", "새 탭"], 0);
        hd::fill_combo(window, LEADER, &["없음", "실선", "파선", "점선"], 3);
        let rows: Vec<String> = self.styles.iter().map(|(_, name)| name.clone()).collect();
        quick::fill_list(window, STYLES, &rows, None);
        for id in [AS_FIELD, TITLES, BY_OUTLINE, RIGHT_TAB, LINK] {
            quick::set_checked(window, id, true);
        }
        self.refresh(window);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        if (id, code) == (MAKE, 0) {
            let choice = self.read(window);
            // Nothing ticked: there is nothing to make, so the dialog stays.
            if choice.contents.is_empty() {
                return After::Stay;
            }
            *self.choice.borrow_mut() = Some(choice);
            return After::Close;
        }
        // A pressed button, a list's or a dropdown's new choice.
        if code <= 1 {
            self.refresh(window);
        }
        After::Stay
    }
}

/// Shows 차례 만들기 over the document's styles; returns what to make when 만들기 is chosen.
pub(crate) fn choose_contents(owner: HWND, styles: Vec<(u8, String)>) -> Option<Choice> {
    let dialog = Dialog { styles, choice: RefCell::new(None) };
    quick::run(owner, "차례 만들기", &LAYOUT, &dialog);
    dialog.choice.into_inner()
}
