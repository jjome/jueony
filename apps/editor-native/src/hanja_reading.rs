//! 한자 발음 표시 설정 (보기 > 한자 발음): where a Hanja's reading is drawn, how large and in what colour.

use std::cell::Cell;

use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};
use crate::simple_dialog::{self as sd, Answer, CANCEL, Dialog, SET};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    /// Under the Hanja instead of over it.
    pub(crate) below: bool,
    /// In points at 100%.
    pub(crate) size: u8,
    /// An index into [`COLOURS`].
    pub(crate) colour: u8,
}

const START: Look = Look { below: false, size: 7, colour: 0 };
pub(crate) const COLOURS: [(&str, [u8; 3]); 6] = [
    ("파랑", [40, 90, 200]), ("검정", [0, 0, 0]), ("빨강", [210, 40, 40]), ("초록", [30, 130, 60]), ("보라", [130, 50, 160]), ("회색", [120, 120, 120]),
];
const KEY: &str = "hanja-reading";

thread_local! {
    static LOOK: Cell<Option<Look>> = const { Cell::new(None) };
}

fn parse(text: &str) -> Option<Look> {
    let parts: Vec<u8> = text.split(',').map(|part| part.trim().parse().ok()).collect::<Option<_>>()?;
    let [below, size, colour] = parts.as_slice() else { return None };
    (*below <= 1 && (4..=20).contains(size) && usize::from(*colour) < COLOURS.len())
        .then_some(Look { below: *below == 1, size: *size, colour: *colour })
}

pub(crate) fn look() -> Look {
    LOOK.get().unwrap_or_else(|| {
        let look = crate::view_layout::value(KEY).as_deref().and_then(parse).unwrap_or(START);
        LOOK.set(Some(look));
        look
    })
}

fn keep(look: Look) {
    LOOK.set(Some(look));
    crate::view_layout::set_value(KEY, &format!("{},{},{}", u8::from(look.below), look.size, look.colour));
}

const ABOVE: u16 = 4620;
const BELOW: u16 = 4621;
const SIZE: u16 = 4622;
const COLOUR: u16 = 4623;
const RESET: u16 = 4624;

const CONTROLS: &[Control] = &[
    c(SET, Kind::DefaultButton, [262, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [262, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 24, 204, 16], "위치"),
    c(ABOVE, Kind::Radio, [40, 46, 90, 20], "한자 위(&A)"),
    c(BELOW, Kind::Radio, [136, 46, 96, 20], "한자 아래(&B)"),
    c(0, Kind::Section, [30, 78, 204, 16], "모양"),
    c(0, Kind::Label, [40, 102, 40, 20], "크기"),
    field(SIZE, [92, 103, 40, 18], "pt"),
    c(SIZE + SPIN, Kind::Spin, [160, 100, 15, 24], ""),
    c(0, Kind::Label, [40, 134, 40, 20], "색"),
    c(COLOUR, Kind::Combo, [88, 132, 110, 23], ""),
    c(RESET, Kind::Button, [262, 136, 80, 28], "처음 값으로"),
];

static LAYOUT: Layout = Layout { width: 354, height: 180, controls: CONTROLS, decor: &[Decor::Frame([16, 11, 234, 156])] };

struct ReadingDialog(Cell<Option<Look>>);

fn fill(window: HWND, look: Look) {
    sd::choose(window, &[ABOVE, BELOW], if look.below { BELOW } else { ABOVE });
    sd::set_text(window, SIZE, &look.size.to_string());
    if let Some(combo) = sd::control(window, COLOUR) {
        // CB_SETCURSEL
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(usize::from(look.colour))), None) };
    }
}

impl Dialog for ReadingDialog {
    fn start(&self, window: HWND) {
        hd::fill_combo(window, COLOUR, &COLOURS.map(|(name, _)| name), usize::from(look().colour));
        fill(window, look());
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> Answer {
        match (id, code) {
            (SET, 0) => {
                let size = sd::text(window, SIZE).trim().parse::<u8>().ok().filter(|size| (4..=20).contains(size));
                let Some(size) = size else {
                    sd::warn(window, "크기는 4~20 pt 사이의 정수로 입력하세요.");
                    return Answer::Stay;
                };
                let colour = hd::combo_selection(window, COLOUR).unwrap_or(0) as u8;
                self.0.set(Some(Look { below: sd::checked(window, BELOW), size, colour }));
                return Answer::Close(true);
            }
            (ABOVE | BELOW, 0) => sd::choose(window, &[ABOVE, BELOW], id),
            (RESET, 0) => fill(window, START),
            _ => {}
        }
        Answer::Stay
    }
}

/// Shows the dialog and keeps what 설정 chose; true when it was chosen.
pub(crate) fn show(owner: HWND) -> bool {
    let dialog = ReadingDialog(Cell::new(None));
    sd::run(owner, "한자 발음 표시 설정", &LAYOUT, &dialog);
    let Some(chosen) = dialog.0.get() else { return false };
    keep(chosen);
    true
}
