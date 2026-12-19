//! 번역 (도구 > 번역): what is translated, from and to which language, and where the result goes.

use std::cell::Cell;

use windows::Win32::Foundation::HWND;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};
use crate::simple_dialog::{self as sd, Answer, CANCEL, Dialog, SET};
use crate::translation::{Choice, Destination, LANGUAGES, Unit};

const BLOCK: u16 = 4700;
const PARAGRAPH: u16 = 4701;
const DOCUMENT: u16 = 4702;
const FROM: u16 = 4703;
const TO: u16 = 4704;
const SWAP: u16 = 4705;
const REPLACE: u16 = 4706;
const AFTER: u16 = 4707;
const NEW: u16 = 4708;
const UNITS: [u16; 3] = [BLOCK, PARAGRAPH, DOCUMENT];
const PLACES: [u16; 3] = [REPLACE, AFTER, NEW];

const CONTROLS: &[Control] = &[
    c(SET, Kind::DefaultButton, [372, 11, 80, 28], "번역(&T)"),
    c(CANCEL, Kind::Button, [372, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 24, 312, 16], "번역 범위"),
    c(BLOCK, Kind::Radio, [42, 48, 90, 18], "블록(&B)"),
    c(PARAGRAPH, Kind::Radio, [140, 48, 90, 18], "문단(&P)"),
    c(DOCUMENT, Kind::Radio, [238, 48, 100, 18], "문서 전체(&D)"),
    c(0, Kind::Section, [30, 82, 312, 16], "언어"),
    c(0, Kind::Label, [42, 110, 70, 23], "원문(&F)"),
    c(FROM, Kind::Combo, [112, 108, 150, 23], ""),
    c(0, Kind::Label, [42, 140, 70, 23], "번역문(&O)"),
    c(TO, Kind::Combo, [112, 138, 150, 23], ""),
    c(SWAP, Kind::Button, [272, 122, 70, 26], "바꾸기(&S)"),
    c(0, Kind::Section, [30, 176, 312, 16], "번역 결과"),
    c(REPLACE, Kind::Radio, [42, 200, 290, 18], "원문 자리에 덮어쓰기(&R)"),
    c(AFTER, Kind::Radio, [42, 224, 290, 18], "원문 아래 문단에 넣기(&A)"),
    c(NEW, Kind::Radio, [42, 248, 290, 18], "새 문서로 열기(&N)"),
    c(0, Kind::Status, [30, 284, 420, 40], "연결한 AI 서비스로 번역합니다. 보낼 내용을 다음 창에서 확인한 뒤에만 보냅니다."),
];

static LAYOUT: Layout = Layout { width: 464, height: 334, controls: CONTROLS, decor: &[Decor::Frame([16, 11, 342, 264])] };

struct TranslationDialog {
    choice: Cell<Choice>,
    /// Whether there is a block, and whether the document can be changed.
    block: bool,
    editable: bool,
}

impl TranslationDialog {
    /// 문서 전체 always opens as a new document.
    fn refresh(&self, window: HWND) {
        let document = sd::checked(window, DOCUMENT);
        let here = self.editable && !document;
        sd::enable(window, REPLACE, here);
        sd::enable(window, AFTER, here);
        if !here {
            sd::choose(window, &PLACES, NEW);
        }
    }

    fn read(&self, window: HWND) -> Choice {
        let chosen = |ids: &[u16; 3]| ids.iter().position(|id| sd::checked(window, *id)).unwrap_or(0);
        let to = hd::combo_selection(window, TO).and_then(|at| LANGUAGES.get(at)).copied().unwrap_or(LANGUAGES[1]);
        let from = hd::combo_selection(window, FROM).and_then(|at| at.checked_sub(1)).and_then(|at| LANGUAGES.get(at)).copied();
        Choice {
            unit: [Unit::Block, Unit::Paragraph, Unit::Document][chosen(&UNITS)], from, to,
            destination: [Destination::Replace, Destination::After, Destination::NewDocument][chosen(&PLACES)],
        }
    }
}

/// Selects an entry of a filled dropdown.
fn select(window: HWND, id: u16, at: usize) {
    hd::fill_combo(window, id, &[], at);
}

impl Dialog for TranslationDialog {
    fn start(&self, window: HWND) {
        let choice = self.choice.get();
        let at = |name: &str| LANGUAGES.iter().position(|language| *language == name).unwrap_or(0);
        let from: Vec<&str> = std::iter::once("자동 감지").chain(LANGUAGES).collect();
        hd::fill_combo(window, FROM, &from, choice.from.map_or(0, |from| at(from) + 1));
        hd::fill_combo(window, TO, &LANGUAGES, at(choice.to));
        sd::choose(window, &UNITS, UNITS[choice.unit as usize]);
        sd::choose(window, &PLACES, PLACES[choice.destination as usize]);
        sd::enable(window, BLOCK, self.block);
        self.refresh(window);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> Answer {
        match (id, code) {
            (SET, 0) => {
                let choice = self.read(window);
                if choice.from == Some(choice.to) {
                    sd::warn(window, "원문과 번역문의 언어를 다르게 고르세요.");
                    return Answer::Stay;
                }
                self.choice.set(choice);
                return Answer::Close(true);
            }
            (BLOCK | PARAGRAPH | DOCUMENT, 0) => {
                sd::choose(window, &UNITS, id);
                self.refresh(window);
            }
            (REPLACE | AFTER | NEW, 0) => sd::choose(window, &PLACES, id),
            (SWAP, 0) => {
                if let (Some(from), Some(to)) = (hd::combo_selection(window, FROM), hd::combo_selection(window, TO)) {
                    // 자동 감지 has no place among the languages of the result.
                    select(window, TO, from.saturating_sub(1));
                    select(window, FROM, to + 1);
                }
            }
            _ => {}
        }
        Answer::Stay
    }
}

/// Shows the dialog over `start`; none when it was cancelled.
pub(crate) fn show(owner: HWND, start: Choice, block: bool, editable: bool) -> Option<Choice> {
    let dialog = TranslationDialog { choice: Cell::new(start), block, editable };
    sd::run(owner, "번역", &LAYOUT, &dialog).then(|| dialog.choice.get())
}
