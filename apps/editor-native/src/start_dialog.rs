//! 문서 시작 도우미: a new document, the recent documents, Jueony's own templates and opening a
//! file, with 시작할 때 보이기.

use std::cell::Cell;
use std::path::PathBuf;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};

use crate::form_dialog::{self as form, Form, Reply};
use crate::hangul_dialog::{Control, Decor, Kind, Layout, c};
use crate::own_templates::OWN_TEMPLATES;

const START: u16 = IDOK.0 as u16;
const CLOSE: u16 = IDCANCEL.0 as u16;
const TEMPLATES: u16 = 4301;
const RECENT: u16 = 4302;
const OPEN: u16 = 4303;
const MADANG: u16 = 4304;
const BLANK: u16 = 4305;
const DETAIL: u16 = 4306;
const AT_START: u16 = 4307;

/// Whether the start screen opens with the program.
pub(crate) const SHOW_KEY: &str = "start.show";

static LAYOUT: Layout = Layout {
    width: 700, height: 430, controls: &CONTROLS, decor: &[Decor::Frame([12, 12, 264, 366]), Decor::Frame([288, 12, 400, 366])],
};

static CONTROLS: [Control; 11] = [
    c(4300, Kind::Section, [24, 24, 240, 16], "새 문서"),
    c(BLANK, Kind::Button, [24, 46, 240, 30], "빈 문서(&N)"),
    c(TEMPLATES, Kind::List, [24, 84, 240, 206], ""),
    c(DETAIL, Kind::Status, [24, 298, 240, 70], ""),
    c(4308, Kind::Section, [300, 24, 376, 16], "최근 문서"),
    c(RECENT, Kind::List, [300, 46, 376, 284], ""),
    c(OPEN, Kind::Button, [300, 340, 130, 28], "불러오기(&O)..."),
    c(MADANG, Kind::Button, [438, 340, 130, 28], "문서마당(&T)..."),
    c(AT_START, Kind::Check, [16, 394, 260, 22], "프로그램을 시작할 때 이 창 보이기"),
    c(START, Kind::DefaultButton, [512, 390, 84, 28], "시작(&D)"),
    c(CLOSE, Kind::Button, [604, 390, 84, 28], "닫기"),
];

/// What the start screen was left with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartChoice {
    Blank,
    /// An index into [`OWN_TEMPLATES`].
    Template(usize),
    /// An index into the recent documents shown.
    Recent(usize),
    Open,
    Madang,
}

/// A recent document's row: its name and the folder it is in.
pub(crate) fn recent_row(path: &PathBuf) -> String {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = path.parent().and_then(|folder| folder.file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{}\t{}", name.replace('\t', " "), folder.replace('\t', " "))
}

pub(crate) fn show(owner: HWND, recent: &[PathBuf]) -> Option<StartChoice> {
    let chosen: Cell<Option<StartChoice>> = Cell::new(None);
    // The list last clicked is what 시작 opens.
    let from_recent = Cell::new(false);
    let close = |choice| {
        chosen.set(Some(choice));
        Reply::Close(1)
    };
    let start = |window| {
        if from_recent.get() {
            form::selected_row(window, RECENT).filter(|row| *row < recent.len()).map(StartChoice::Recent)
        } else {
            form::selected_row(window, TEMPLATES).filter(|row| *row < OWN_TEMPLATES.len()).map(StartChoice::Template)
        }
    };
    form::run(owner, &Form {
        title: "문서 시작 도우미",
        layout: &LAYOUT,
        tabs: &[],
        start: &|window| {
            form::fill_list(window, TEMPLATES, &OWN_TEMPLATES.iter().map(|template| template.name.to_owned()).collect::<Vec<_>>());
            form::set_text(window, DETAIL, OWN_TEMPLATES[0].detail);
            form::fill_list(window, RECENT, &recent.iter().map(recent_row).collect::<Vec<_>>());
            form::tick(window, AT_START, crate::own_settings::switch(SHOW_KEY, false));
        },
        command: &|window, id, code| match (id, code) {
            (AT_START, 0) => {
                crate::own_settings::save(&[(SHOW_KEY, u8::from(form::ticked(window, AT_START)).to_string())]);
                Reply::Done
            }
            (BLANK, 0) => close(StartChoice::Blank),
            (OPEN, 0) => close(StartChoice::Open),
            (MADANG, 0) => close(StartChoice::Madang),
            // LBN_SELCHANGE, then LBN_DBLCLK.
            (TEMPLATES | RECENT, 1) => {
                from_recent.set(id == RECENT);
                if let Some(StartChoice::Template(row)) = start(window) {
                    form::set_text(window, DETAIL, OWN_TEMPLATES[row].detail);
                }
                Reply::Done
            }
            (TEMPLATES | RECENT, 2) | (START, 0) => {
                if id != START {
                    from_recent.set(id == RECENT);
                }
                start(window).map_or(Reply::Done, &close)
            }
            _ => Reply::Pass,
        },
    });
    chosen.get()
}
