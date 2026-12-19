//! 찾을 글자 모양, 찾을 문단 모양 and 찾을 스타일 (and 바꿀 …) of 찾기 and 찾아 바꾸기. Only what is
//! set here is looked for or given: every box starts at 지정 안 함 or empty, as the parts Hangul's
//! dialogs leave unset take no part in a search.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindowRect, IDOK};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use crate::quick_dialog::{self as quick, After, QuickDialog};
use jueony_editor_native::story_edits::{StoryCharacterFormat, StoryParagraphFormat};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = 2;
const CLEAR: u16 = 2100;
const FONT: u16 = 2101;
const SIZE: u16 = 2102;
const RATIO: u16 = 2103;
const SPACING: u16 = 2104;
const COLOUR: u16 = 2105;
const SHADE: u16 = 2106;
/// 진하게, 기울임, 밑줄, 취소선, 외곽선, 그림자, 양각, 음각, 위 첨자, 아래 첨자.
const MARKS: u16 = 2110;
const MARK_COUNT: u16 = 10;

static CHARACTER: Layout = Layout { width: 470, height: 376, controls: &CHARACTER_CONTROLS, decor: &[Decor::Frame([12, 12, 364, 352])] };

static CHARACTER_CONTROLS: [Control; 37] = [
    c(SET, Kind::DefaultButton, [384, 12, 76, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [384, 46, 76, 28], "취소"),
    c(CLEAR, Kind::Button, [384, 94, 76, 28], "모두 해제"),
    c(0, Kind::Section, [22, 20, 344, 16], "글꼴과 크기"),
    c(0, Kind::LabelRight, [22, 44, 60, 23], "글꼴"),
    c(FONT, Kind::EditCombo, [88, 44, 270, 23], ""),
    c(0, Kind::LabelRight, [22, 76, 60, 23], "기준 크기"),
    field(SIZE, [93, 79, 70, 18], "pt"),
    c(0, Kind::LabelRight, [180, 76, 40, 23], "장평"),
    field(RATIO, [231, 79, 46, 18], "%"),
    c(0, Kind::LabelRight, [276, 76, 34, 23], "자간"),
    field(SPACING, [320, 79, 36, 18], "%"),
    c(0, Kind::Section, [22, 112, 344, 16], "속성"),
    c(0, Kind::LabelRight, [22, 134, 60, 23], "진하게"),
    c(MARKS, Kind::Combo, [88, 134, 90, 23], ""),
    c(0, Kind::LabelRight, [196, 134, 66, 23], "기울임"),
    c(MARKS + 1, Kind::Combo, [268, 134, 90, 23], ""),
    c(0, Kind::LabelRight, [22, 164, 60, 23], "밑줄"),
    c(MARKS + 2, Kind::Combo, [88, 164, 90, 23], ""),
    c(0, Kind::LabelRight, [196, 164, 66, 23], "취소선"),
    c(MARKS + 3, Kind::Combo, [268, 164, 90, 23], ""),
    c(0, Kind::LabelRight, [22, 194, 60, 23], "외곽선"),
    c(MARKS + 4, Kind::Combo, [88, 194, 90, 23], ""),
    c(0, Kind::LabelRight, [196, 194, 66, 23], "그림자"),
    c(MARKS + 5, Kind::Combo, [268, 194, 90, 23], ""),
    c(0, Kind::LabelRight, [22, 224, 60, 23], "양각"),
    c(MARKS + 6, Kind::Combo, [88, 224, 90, 23], ""),
    c(0, Kind::LabelRight, [196, 224, 66, 23], "음각"),
    c(MARKS + 7, Kind::Combo, [268, 224, 90, 23], ""),
    c(0, Kind::LabelRight, [22, 254, 60, 23], "위 첨자"),
    c(MARKS + 8, Kind::Combo, [88, 254, 90, 23], ""),
    c(0, Kind::LabelRight, [196, 254, 66, 23], "아래 첨자"),
    c(MARKS + 9, Kind::Combo, [268, 254, 90, 23], ""),
    c(0, Kind::Section, [22, 290, 344, 16], "색"),
    c(COLOUR, Kind::Button, [34, 314, 156, 26], "글자 색: 지정 안 함"),
    c(SHADE, Kind::Button, [202, 314, 156, 26], "음영 색: 지정 안 함"),
    c(0, Kind::Label, [0, 0, 0, 0], ""),
];

struct Characters<'a> {
    fonts: &'a [String],
    start: &'a StoryCharacterFormat,
    colours: Cell<[Option<[u8; 3]>; 2]>,
    result: RefCell<Option<StoryCharacterFormat>>,
}

fn number<T: std::str::FromStr>(window: HWND, id: u16) -> Result<Option<T>, ()> {
    let typed = quick::text(window, id);
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    typed.parse().map(Some).map_err(|_| ())
}

fn mark(window: HWND, index: u16) -> Option<bool> {
    match hd::combo_selection(window, MARKS + index) {
        Some(1) => Some(true),
        Some(2) => Some(false),
        _ => None,
    }
}

impl Characters<'_> {
    fn show_colours(&self, window: HWND) {
        for (id, name, colour) in [(COLOUR, "글자 색", self.colours.get()[0]), (SHADE, "음영 색", self.colours.get()[1])] {
            let shown = match colour {
                Some([255, 255, 255]) if id == SHADE => "없음".to_owned(),
                Some([red, green, blue]) => format!("#{red:02X}{green:02X}{blue:02X}"),
                None => "지정 안 함".to_owned(),
            };
            quick::set_text(window, id, &format!("{name}: {shown}"));
        }
    }

    fn show(&self, window: HWND, format: &StoryCharacterFormat) {
        quick::set_text(window, FONT, format.font.as_deref().unwrap_or(""));
        quick::set_text(window, SIZE, &format.size.map_or_else(String::new, |size| format!("{}", f64::from(size) / 100.0)));
        quick::set_text(window, RATIO, &format.ratio.map_or_else(String::new, |ratio| ratio.to_string()));
        quick::set_text(window, SPACING, &format.spacing.map_or_else(String::new, |spacing| spacing.to_string()));
        let marks = [
            format.bold, format.italic, format.underline, format.strike, format.outline, format.shadow, format.emboss, format.engrave,
            format.superscript, format.subscript,
        ];
        for (index, mark) in (0..MARK_COUNT).zip(marks) {
            select(window, MARKS + index, match mark { None => 0, Some(true) => 1, Some(false) => 2 });
        }
        self.colours.set([format.color, format.shade]);
        self.show_colours(window);
    }

    fn read(&self, window: HWND) -> Result<StoryCharacterFormat, &'static str> {
        let font = quick::text(window, FONT).trim().to_owned();
        let size = number::<f64>(window, SIZE).map_err(|()| "기준 크기는 1~4096 pt로 넣으세요.")?;
        if size.is_some_and(|size| !(1.0..=4096.0).contains(&size)) {
            return Err("기준 크기는 1~4096 pt로 넣으세요.");
        }
        let ratio = number::<u8>(window, RATIO).map_err(|()| "장평은 50~200%로 넣으세요.")?;
        if ratio.is_some_and(|ratio| !(50..=200).contains(&ratio)) {
            return Err("장평은 50~200%로 넣으세요.");
        }
        let spacing = number::<i8>(window, SPACING).map_err(|()| "자간은 -50~50%로 넣으세요.")?;
        if spacing.is_some_and(|spacing| !(-50..=50).contains(&spacing)) {
            return Err("자간은 -50~50%로 넣으세요.");
        }
        let [color, shade] = self.colours.get();
        Ok(StoryCharacterFormat {
            font: (!font.is_empty()).then_some(font), size: size.map(|size| (size * 100.0).round() as i32),
            bold: mark(window, 0), italic: mark(window, 1), underline: mark(window, 2), strike: mark(window, 3), outline: mark(window, 4),
            shadow: mark(window, 5), emboss: mark(window, 6), engrave: mark(window, 7), superscript: mark(window, 8), subscript: mark(window, 9),
            color, shade, ratio, spacing,
        })
    }
}

fn select(window: HWND, id: u16, row: usize) {
    const CB_SETCURSEL: u32 = 0x014E;
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_SETCURSEL, Some(windows::Win32::Foundation::WPARAM(row)), None) };
    }
}

/// The palette under the button `id`; it opens on 없음 for a colour already set, which unsets it.
fn pick(window: HWND, id: u16) -> Option<[u8; 3]> {
    let button = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    let mut area = RECT::default();
    unsafe { GetWindowRect(button, &mut area) }.ok()?;
    crate::color_palette::pick_colour(window, windows::Win32::Foundation::POINT { x: area.left, y: area.bottom })
}

impl QuickDialog for Characters<'_> {
    fn open(&self, window: HWND) {
        let fonts: Vec<&str> = self.fonts.iter().map(String::as_str).collect();
        hd::fill_combo(window, FONT, &fonts, usize::MAX);
        for index in 0..MARK_COUNT {
            hd::fill_combo(window, MARKS + index, &["지정 안 함", "있음", "없음"], 0);
        }
        self.show(window, self.start);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        match (id, code) {
            (SET, 0) => match self.read(window) {
                Ok(format) => {
                    *self.result.borrow_mut() = Some(format);
                    return After::Close;
                }
                Err(message) => quick::warn(window, message),
            },
            (CLEAR, 0) => self.show(window, &StoryCharacterFormat::default()),
            (COLOUR | SHADE, 0) => {
                let index = usize::from(id - COLOUR);
                let mut colours = self.colours.get();
                // Pressed with a colour set, the button lets it go; pressed again it asks.
                colours[index] = if colours[index].is_some() { None } else { pick(window, id) };
                self.colours.set(colours);
                self.show_colours(window);
            }
            _ => {}
        }
        After::Stay
    }
}

/// Asks for 글자 모양 parts. An unset result (모두 해제) is returned as the default.
pub(crate) fn characters(owner: HWND, title: &str, fonts: &[String], start: &StoryCharacterFormat) -> Option<StoryCharacterFormat> {
    let dialog = Characters { fonts, start, colours: Cell::new([None; 2]), result: RefCell::new(None) };
    quick::run(owner, title, &CHARACTER, &dialog);
    dialog.result.into_inner()
}

const ALIGN: u16 = 2130;
/// 왼쪽, 오른쪽, 첫 줄, 문단 위, 문단 아래, 줄 간격.
const LENGTHS: u16 = 2131;

static PARAGRAPH: Layout = Layout { width: 470, height: 230, controls: &PARAGRAPH_CONTROLS, decor: &[Decor::Frame([12, 12, 364, 206])] };

static PARAGRAPH_CONTROLS: [Control; 20] = [
    c(SET, Kind::DefaultButton, [384, 12, 76, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [384, 46, 76, 28], "취소"),
    c(CLEAR, Kind::Button, [384, 94, 76, 28], "모두 해제"),
    c(0, Kind::Section, [22, 20, 344, 16], "정렬 방식과 여백"),
    c(0, Kind::LabelRight, [22, 44, 66, 23], "정렬 방식"),
    c(ALIGN, Kind::Combo, [94, 44, 130, 23], ""),
    c(0, Kind::LabelRight, [22, 78, 66, 23], "왼쪽"),
    field(LENGTHS, [99, 81, 70, 18], "pt"),
    c(0, Kind::LabelRight, [196, 78, 66, 23], "오른쪽"),
    field(LENGTHS + 1, [273, 81, 70, 18], "pt"),
    c(0, Kind::LabelRight, [22, 108, 66, 23], "첫 줄"),
    field(LENGTHS + 2, [99, 111, 70, 18], "pt"),
    c(0, Kind::Section, [22, 144, 344, 16], "간격"),
    c(0, Kind::LabelRight, [22, 168, 66, 23], "문단 위"),
    field(LENGTHS + 3, [99, 171, 50, 18], "pt"),
    c(0, Kind::LabelRight, [150, 168, 60, 23], "문단 아래"),
    field(LENGTHS + 4, [221, 171, 46, 18], "pt"),
    c(0, Kind::LabelRight, [266, 168, 48, 23], "줄 간격"),
    field(LENGTHS + 5, [324, 171, 40, 18], "%"),
    c(0, Kind::Label, [196, 108, 160, 23], "내어쓰기는 앞에 -"),
];

/// Paragraph lengths are kept at 200 to a point.
const UNITS: f64 = 200.0;

struct Paragraphs<'a> {
    start: &'a StoryParagraphFormat,
    result: RefCell<Option<StoryParagraphFormat>>,
}

impl Paragraphs<'_> {
    fn show(&self, window: HWND, format: &StoryParagraphFormat) {
        select(window, ALIGN, format.alignment.map_or(0, |code| usize::from(code) + 1));
        for (index, value) in (0..5).zip([format.left, format.right, format.first_line, format.before, format.after]) {
            quick::set_text(window, LENGTHS + index, &value.map_or_else(String::new, |value| format!("{}", f64::from(value) / UNITS)));
        }
        quick::set_text(window, LENGTHS + 5, &format.line_spacing.map_or_else(String::new, |percent| percent.to_string()));
    }

    fn read(&self, window: HWND) -> Result<StoryParagraphFormat, &'static str> {
        let length = |index: u16| -> Result<Option<i32>, &'static str> {
            let typed = number::<f64>(window, LENGTHS + index).map_err(|()| "여백과 간격은 pt 숫자로 넣으세요.")?;
            if typed.is_some_and(|typed| !(-1000.0..=1000.0).contains(&typed)) {
                return Err("여백과 간격은 1000 pt까지 넣을 수 있습니다.");
            }
            Ok(typed.map(|typed| (typed * UNITS).round() as i32))
        };
        let line_spacing = number::<i32>(window, LENGTHS + 5).map_err(|()| "줄 간격은 0~500%로 넣으세요.")?;
        if line_spacing.is_some_and(|percent| !(0..=500).contains(&percent)) {
            return Err("줄 간격은 0~500%로 넣으세요.");
        }
        Ok(StoryParagraphFormat {
            alignment: hd::combo_selection(window, ALIGN).filter(|row| *row > 0).map(|row| row as u8 - 1),
            left: length(0)?, right: length(1)?, first_line: length(2)?, before: length(3)?, after: length(4)?, line_spacing,
        })
    }
}

impl QuickDialog for Paragraphs<'_> {
    fn open(&self, window: HWND) {
        hd::fill_combo(window, ALIGN, &["지정 안 함", "양쪽 정렬", "왼쪽 정렬", "오른쪽 정렬", "가운데 정렬", "배분 정렬", "나눔 정렬"], 0);
        self.show(window, self.start);
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        match (id, code) {
            (SET, 0) => match self.read(window) {
                Ok(format) => {
                    *self.result.borrow_mut() = Some(format);
                    return After::Close;
                }
                Err(message) => quick::warn(window, message),
            },
            (CLEAR, 0) => self.show(window, &StoryParagraphFormat::default()),
            _ => {}
        }
        After::Stay
    }
}

/// Asks for 문단 모양 parts.
pub(crate) fn paragraphs(owner: HWND, title: &str, start: &StoryParagraphFormat) -> Option<StoryParagraphFormat> {
    let dialog = Paragraphs { start, result: RefCell::new(None) };
    quick::run(owner, title, &PARAGRAPH, &dialog);
    dialog.result.into_inner()
}

const STYLES: u16 = 2150;

static STYLE: Layout = Layout { width: 330, height: 336, controls: &STYLE_CONTROLS, decor: &[Decor::Frame([12, 12, 224, 312])] };

static STYLE_CONTROLS: [Control; 4] = [
    c(SET, Kind::DefaultButton, [244, 12, 76, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [244, 46, 76, 28], "취소"),
    c(0, Kind::Section, [22, 20, 204, 16], "스타일 목록"),
    c(STYLES, Kind::List, [26, 44, 196, 268], ""),
];

struct Styles<'a> {
    styles: &'a [(u8, String, bool)],
    start: Option<u8>,
    result: Cell<Option<Option<u8>>>,
}

impl QuickDialog for Styles<'_> {
    fn open(&self, window: HWND) {
        let mut rows = vec!["지정 안 함".to_owned()];
        rows.extend(self.styles.iter().map(|(_, name, character)| if *character { format!("{name} (글자)") } else { name.clone() }));
        let selected = self.styles.iter().position(|(id, _, _)| Some(*id) == self.start).map_or(0, |row| row + 1);
        quick::fill_list(window, STYLES, &rows, Some(selected));
    }

    fn command(&self, window: HWND, id: u16, code: u16) -> After {
        // LBN_DBLCLK chooses a row as 설정 does.
        if (id, code) == (SET, 0) || (id, code) == (STYLES, 2) {
            let row = quick::list_row(window, STYLES).unwrap_or(0);
            self.result.set(Some(row.checked_sub(1).and_then(|row| self.styles.get(row)).map(|(id, _, _)| *id)));
            return After::Close;
        }
        After::Stay
    }
}

/// Asks for a style; `Some(None)` is 지정 안 함.
pub(crate) fn style(owner: HWND, title: &str, styles: &[(u8, String, bool)], start: Option<u8>) -> Option<Option<u8>> {
    let dialog = Styles { styles, start, result: Cell::new(None) };
    quick::run(owner, title, &STYLE, &dialog);
    dialog.result.get()
}
