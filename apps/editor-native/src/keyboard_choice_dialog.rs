//! 글자판 바꾸기 (Alt+F2): a Windows input method, or Jueony's own layouts for Hangul and for Latin
//! letters and signs.

use std::cell::Cell;

use windows::Win32::Foundation::HWND;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};
use crate::own_keyboard::{self as own, Choice, HANGUL_LAYOUTS, LATIN_LAYOUTS};
use crate::simple_dialog::{self as sd, Answer, CANCEL, Dialog, SET};

const WINDOWS: u16 = 4640;
const WINDOWS_LIST: u16 = 4641;
const OWN: u16 = 4642;
const HANGUL: u16 = 4643;
const LATIN: u16 = 4644;

const CONTROLS: &[Control] = &[
    c(SET, Kind::DefaultButton, [364, 12, 84, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [364, 44, 84, 26], "취소"),
    c(WINDOWS, Kind::SectionRadio, [16, 14, 334, 20], "Windows 입력기(&W)"),
    c(0, Kind::LabelRight, [16, 44, 72, 23], "입력기"),
    c(WINDOWS_LIST, Kind::Combo, [96, 44, 254, 23], ""),
    c(OWN, Kind::SectionRadio, [16, 84, 334, 20], "Jueony 글자판(&J)"),
    c(0, Kind::LabelRight, [16, 114, 72, 23], "한글"),
    c(HANGUL, Kind::Combo, [96, 114, 160, 23], ""),
    c(0, Kind::LabelRight, [16, 144, 72, 23], "영문·기호"),
    c(LATIN, Kind::Combo, [96, 144, 160, 23], ""),
    c(0, Kind::Status, [16, 182, 432, 54],
        "Jueony에만 적용하며 Windows 설정은 바꾸지 않습니다. Jueony 글자판에서는 한/영 키나 왼쪽 Shift+Space로 한글과 영문·기호를 바꿉니다."),
];

static LAYOUT: Layout = Layout { width: 462, height: 248, controls: CONTROLS, decor: &[] };

struct ChoiceDialog {
    installed: Vec<String>,
    current: usize,
    chosen: Cell<Option<(usize, Choice)>>,
}

impl Dialog for ChoiceDialog {
    fn start(&self, window: HWND) {
        let names: Vec<&str> = self.installed.iter().map(String::as_str).collect();
        hd::fill_combo(window, WINDOWS_LIST, &names, self.current);
        let choice = own::choice();
        hd::fill_combo(window, HANGUL, &HANGUL_LAYOUTS.map(|(_, name)| name), choice.hangul);
        hd::fill_combo(window, LATIN, &LATIN_LAYOUTS.map(|(_, name)| name), choice.latin);
        sd::choose(window, &[WINDOWS, OWN], if choice.on { OWN } else { WINDOWS });
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> Answer {
        match (id, code) {
            (SET, 0) => {
                let at = |id| hd::combo_selection(window, id).unwrap_or(0);
                let choice = Choice { on: sd::checked(window, OWN), hangul: at(HANGUL), latin: at(LATIN) };
                self.chosen.set(Some((at(WINDOWS_LIST), choice)));
                return Answer::Close(true);
            }
            (WINDOWS | OWN, 0) => sd::choose(window, &[WINDOWS, OWN], id),
            // CBN_SELCHANGE: a list that is used chooses its side.
            (WINDOWS_LIST, 1) => sd::choose(window, &[WINDOWS, OWN], WINDOWS),
            (HANGUL | LATIN, 1) => sd::choose(window, &[WINDOWS, OWN], OWN),
            _ => {}
        }
        Answer::Stay
    }
}

/// Shows the dialog on the `installed` input methods; the one chosen among them and Jueony's own
/// layouts, when 설정 was chosen.
pub(crate) fn show(owner: HWND, installed: Vec<String>, current: usize) -> Option<(usize, Choice)> {
    let dialog = ChoiceDialog { installed, current, chosen: Cell::new(None) };
    sd::run(owner, "글자판 바꾸기", &LAYOUT, &dialog);
    dialog.chosen.get()
}
