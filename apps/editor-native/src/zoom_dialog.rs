//! 확대/축소 (보기 > 확대/축소, the status bar's zoom): the zoom, 쪽 배열 and 화면 잠금.

use std::cell::Cell;

use windows::Win32::Foundation::HWND;

use crate::hangul_dialog::{Control, Decor, Kind, Layout, SPIN, c, field};
use crate::page_arrangement::{Arrangement, MAX_COLUMNS, MAX_ROWS};
use crate::simple_dialog::{self as sd, Answer, CANCEL, Dialog, SET};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zoom {
    Page,
    Width,
    Percent(u16),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Choice {
    pub(crate) zoom: Zoom,
    /// The zoom on the screen, for 사용자 정의's field.
    pub(crate) shown: u16,
    pub(crate) arrangement: Arrangement,
    pub(crate) locked: bool,
}

/// 배율's radio buttons: their percentages, then 쪽 맞춤, 폭 맞춤 and 사용자 정의.
const PERCENTS: [u16; 7] = [300, 200, 150, 125, 100, 75, 50];
const ZOOMS: [u16; 10] = [4100, 4101, 4102, 4103, 4104, 4105, 4106, PAGE, WIDTH, OWN];
const PAGE: u16 = 4107;
const WIDTH: u16 = 4108;
const OWN: u16 = 4109;
const PERCENT: u16 = 4110;
/// 쪽 배열: 자동, 한 쪽, 두 쪽, 맞쪽, 여러 쪽.
const PAGES: [u16; 5] = [4120, 4121, 4122, 4123, 4124];
const COLUMNS: u16 = 4125;
const ROWS: u16 = 4126;
const LOCK: u16 = 4130;

static LAYOUT: Layout = Layout { width: 430, height: 330, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 310, 306])] };

static CONTROLS: [Control; 29] = [
    c(SET, Kind::DefaultButton, [337, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [337, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 24, 130, 16], "배율"),
    c(4100, Kind::Radio, [38, 46, 70, 20], "300%"),
    c(4101, Kind::Radio, [38, 70, 70, 20], "200%"),
    c(4102, Kind::Radio, [38, 94, 70, 20], "150%"),
    c(4103, Kind::Radio, [38, 118, 70, 20], "125%"),
    c(4104, Kind::Radio, [38, 142, 70, 20], "100%"),
    c(4105, Kind::Radio, [38, 166, 70, 20], "75%"),
    c(4106, Kind::Radio, [38, 190, 70, 20], "50%"),
    c(PAGE, Kind::Radio, [38, 214, 100, 20], "쪽 맞춤(&P)"),
    c(WIDTH, Kind::Radio, [38, 238, 100, 20], "폭 맞춤(&W)"),
    c(OWN, Kind::Radio, [38, 262, 96, 20], "사용자 정의(&U)"),
    field(PERCENT, [58, 288, 40, 18], "%"),
    c(PERCENT + SPIN, Kind::Spin, [126, 285, 15, 24], ""),
    c(0, Kind::Section, [176, 24, 136, 16], "쪽 배열"),
    c(4120, Kind::Radio, [184, 46, 110, 20], "자동(&A)"),
    c(4121, Kind::Radio, [184, 70, 110, 20], "한 쪽(&1)"),
    c(4122, Kind::Radio, [184, 94, 110, 20], "두 쪽(&2)"),
    c(4123, Kind::Radio, [184, 118, 110, 20], "맞쪽(&F)"),
    c(4124, Kind::Radio, [184, 142, 110, 20], "여러 쪽(&M)"),
    c(0, Kind::Label, [200, 168, 32, 20], "가로"),
    field(COLUMNS, [240, 169, 24, 18], ""),
    c(COLUMNS + SPIN, Kind::Spin, [268, 166, 15, 24], ""),
    c(0, Kind::Label, [200, 198, 32, 20], "세로"),
    field(ROWS, [240, 199, 24, 18], ""),
    c(ROWS + SPIN, Kind::Spin, [268, 196, 15, 24], ""),
    c(0, Kind::Section, [176, 232, 136, 16], "화면"),
    c(LOCK, Kind::Check, [184, 254, 130, 20], "화면 잠금(&L)"),
];

struct ZoomDialog {
    start: Choice,
    chosen: Cell<Option<Choice>>,
    /// Set once the fields hold their starting values, so that filling them chooses nothing.
    ready: Cell<bool>,
}

impl ZoomDialog {
    fn read(&self, window: HWND) -> Result<Choice, &'static str> {
        let zoom = if sd::checked(window, PAGE) {
            Zoom::Page
        } else if sd::checked(window, WIDTH) {
            Zoom::Width
        } else if let Some(index) = (0..PERCENTS.len()).find(|index| sd::checked(window, ZOOMS[*index])) {
            Zoom::Percent(PERCENTS[index])
        } else {
            Zoom::Percent(sd::text(window, PERCENT).trim().trim_end_matches('%').parse::<u16>().ok()
                .filter(|percent| (15..=300).contains(percent)).ok_or("확대율은 15~300 사이의 정수로 입력하세요.")?)
        };
        let arrangement = match PAGES.iter().position(|id| sd::checked(window, *id)) {
            Some(0) => Arrangement::Auto,
            Some(2) => Arrangement::Two,
            Some(3) => Arrangement::Facing,
            Some(4) => {
                let count = |id: u16, most: u8| sd::text(window, id).trim().parse::<u8>().ok().filter(|count| (1..=most).contains(count));
                match (count(COLUMNS, MAX_COLUMNS), count(ROWS, MAX_ROWS)) {
                    (Some(1), Some(1)) => Arrangement::Single,
                    (Some(columns), Some(rows)) => Arrangement::Grid { columns, rows },
                    _ => return Err("여러 쪽은 가로 1~8쪽, 세로 1~4쪽으로 입력하세요."),
                }
            }
            _ => Arrangement::Single,
        };
        Ok(Choice { zoom, shown: self.start.shown, arrangement, locked: sd::checked(window, LOCK) })
    }
}

impl Dialog for ZoomDialog {
    fn start(&self, window: HWND) {
        let zoom = match self.start.zoom {
            Zoom::Page => PAGE,
            Zoom::Width => WIDTH,
            Zoom::Percent(percent) => PERCENTS.iter().position(|listed| *listed == percent).map_or(OWN, |index| ZOOMS[index]),
        };
        sd::choose(window, &ZOOMS, zoom);
        sd::set_text(window, PERCENT, &self.start.shown.to_string());
        let (pages, columns, rows) = match self.start.arrangement {
            Arrangement::Auto => (4120, 3, 2),
            Arrangement::Single => (4121, 3, 2),
            Arrangement::Two => (4122, 3, 2),
            Arrangement::Facing => (4123, 3, 2),
            Arrangement::Grid { columns, rows } => (4124, columns, rows),
        };
        sd::choose(window, &PAGES, pages);
        sd::set_text(window, COLUMNS, &columns.to_string());
        sd::set_text(window, ROWS, &rows.to_string());
        sd::check(window, LOCK, self.start.locked);
        self.ready.set(true);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> Answer {
        match (id, code) {
            (SET, 0) => match self.read(window) {
                Ok(choice) => {
                    self.chosen.set(Some(choice));
                    return Answer::Close(true);
                }
                Err(message) => sd::warn(window, message),
            },
            (id, 0) if ZOOMS.contains(&id) => sd::choose(window, &ZOOMS, id),
            (id, 0) if PAGES.contains(&id) => sd::choose(window, &PAGES, id),
            // EN_CHANGE: typing a value chooses what it belongs to.
            (PERCENT, 0x0300) if self.ready.get() => sd::choose(window, &ZOOMS, OWN),
            (COLUMNS | ROWS, 0x0300) if self.ready.get() => sd::choose(window, &PAGES, 4124),
            _ => {}
        }
        Answer::Stay
    }
}

/// Shows 확대/축소 on `start`; what 설정 chose.
pub(crate) fn show(owner: HWND, start: Choice) -> Option<Choice> {
    let dialog = ZoomDialog { start, chosen: Cell::new(None), ready: Cell::new(false) };
    sd::run(owner, "확대/축소", &LAYOUT, &dialog);
    dialog.chosen.get()
}
