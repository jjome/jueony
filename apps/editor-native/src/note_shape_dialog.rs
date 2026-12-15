//! Hangul 2024's 주석 모양 dialog (입력 > 주석 > 각주/미주 모양): the 각주 모양 and 미주 모양 tabs
//! with 번호 서식, 구분선, 여백, 번호 매기기, 내용 번호 속성, 각주 위치 or 미주 위치 and 적용
//! 범위. Positions follow Hangul's own dialog (603 x 659 with its title bar), read from its
//! accessibility tree on 12-14; its values are the ones Hangul's FootnoteOption stores.

use std::cell::{Cell, RefCell};

use jueony_editor_native::NoteShape;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, HGDIOBJ, InvalidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DLG_BUTTON_CHECK_STATE, DRAWITEMSTRUCT, IsDlgButtonChecked, ODS_DISABLED};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IDCANCEL,
    IDOK, SW_HIDE, SW_SHOW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::dialog_presets as presets;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const CLICKED: u16 = 0;
const SELECTED: u16 = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// HWPUNIT per millimetre.
const UNITS_PER_MM: f64 = 7200.0 / 25.4;

/// The first control of each tab: 각주 모양, 미주 모양.
const FOOT: u16 = 4400;
const END: u16 = 4600;
// Offsets inside a tab.
const NUMBER: u16 = 0;
const SYMBOL: u16 = 1;
const SYMBOL_PICK: u16 = 2;
const PREFIX: u16 = 3;
const SUFFIX: u16 = 4;
const DIVIDER: u16 = 5;
const LINE_KIND: u16 = 6;
const LENGTH: u16 = 7;
const LENGTH_VALUE: u16 = 8;
const LINE_WIDTH: u16 = 9;
const COLOUR: u16 = 10;
const ABOVE: u16 = 11;
const BETWEEN: u16 = 12;
const BELOW: u16 = 13;
/// 앞 구역에 이어서, 현재 구역부터 새로 시작, 쪽마다 새로 시작.
const NUMBERING: u16 = 14;
const START: u16 = 17;
/// 보통, 작게.
const SIZE: u16 = 18;
/// 꼬리말 바로 위, 본문 아래.
const VERTICAL: u16 = 20;
/// 각 단 아래, 전단, 오른쪽 단 아래 (미주: 문서의 끝, 구역의 끝).
const PLACE: u16 = 22;
const SCOPE: u16 = 25;

const TABS: [&str; 2] = ["각주 모양", "미주 모양"];
/// The name 대화 상자 설정 keeps this dialog's saved sets under.
const PRESETS: &str = "note-shape";

/// Hangul's 번호 모양 list. The first 17 are table 134 codes 0..=16 (all 미주 offers).
pub(crate) const NUMBER_SHAPES: [&str; 22] = [
    "1,2,3", "①,②,③", "I,II,III", "i,ii,iii", "A,B,C", "a,b,c", "Ⓐ,Ⓑ,Ⓒ", "ⓐ,ⓑ,ⓒ", "가,나,다", "㉮,㉯,㉰", "ㄱ,ㄴ,ㄷ",
    "㉠,㉡,㉢", "일,이,삼", "一,二,三", "㊀,㊁,㊂", "갑,을,병", "甲,乙,丙", "*, †, ‡, §", "*, **, ***", "#, ##, ###",
    "+, ++, +++", "기호",
];
/// 종류, Hangul's order; the stored code is the index + 1.
const LINE_KINDS: [&str; 11] = [
    "실선", "파선", "점선", "일점쇄선", "이점쇄선", "긴 파선", "원형 점선", "이중 실선", "얇고 굵은 이중선", "굵고 얇은 이중선",
    "얇고 굵고 얇은 삼중선",
];
/// 굵기, codes 0..=15.
const LINE_WIDTHS: [&str; 16] = [
    "0.1mm", "0.12mm", "0.15mm", "0.2mm", "0.25mm", "0.3mm", "0.4mm", "0.5mm", "0.6mm", "0.7mm", "1mm", "1.5mm", "2mm", "3mm",
    "4mm", "5mm",
];
/// 길이: 5 cm (-1), 2 cm (-2), 단 너비의 1/3 (-3), 단 너비 (-4) and 사용자 (a length).
const LENGTHS: [&str; 5] = ["5 cm", "2 cm", "단 너비의 1/3", "단 너비", "사용자"];
/// The symbol 기호 starts with, as Hangul's help gives it.
const DEFAULT_SYMBOL: char = '★';

static LAYOUT: Layout = Layout {
    width: 601,
    height: 628,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 14, labels: &TABS }, Decor::Frame([16, 40, 482, 533])],
};

/// A 각주-only radio, kept as a never-shown radio on the 미주 tab.
const fn hide(control: Control, foot: bool) -> Control {
    if foot { control } else { Control { kind: Kind::HiddenRadio, ..control } }
}

/// One tab's controls; `foot` adds 기호 모양, 쪽마다 새로 시작 and 각주 세로 위치, and the 미주 tab
/// moves its lower rows up as Hangul does.
const fn tab(base: u16, foot: bool) -> [Control; 63] {
    let between = if foot { "각주 사이" } else { "미주 사이" };
    let size = if foot { "각주 내용 번호 속성" } else { "미주 내용 번호 속성" };
    let number_width = if foot { 199 } else { 211 };
    // The 미주 tab has no 쪽마다 새로 시작 or 각주 세로 위치: its lower rows sit 12 and 66 higher.
    let low = if foot { 0 } else { 12 };
    let lower = if foot { 0 } else { 66 };
    [
        c(base + 30, Kind::Section, [32, 56, 452, 16], "번호 서식"),
        c(base + 31, Kind::Label, [45, 81, 50, 20], "번호 모양"),
        c(base + NUMBER, Kind::Combo, [98, 79, number_width, 23], ""),
        c(base + 32, Kind::Label, [303, 81, 50, 20], if foot { "기호 모양" } else { "" }),
        Control { enabled: false, ..field(base + SYMBOL, [356, 82, 44, 18], "") },
        off(base + SYMBOL_PICK, Kind::Button, [412, 79, 57, 24], if foot { "문자표(&O)..." } else { "" }),
        c(base + 33, Kind::Label, [45, 111, 64, 20], "앞 장식 문자"),
        field(base + PREFIX, [112, 112, 44, 18], ""),
        c(base + 34, Kind::Label, [168, 111, 64, 20], "뒷 장식 문자"),
        field(base + SUFFIX, [235, 112, 44, 18], ""),
        c(base + DIVIDER, Kind::Check, [45, 139, 110, 18], "구분선 넣기(&F)"),
        c(base + 35, Kind::Label, [65, 162, 24, 20], "종류"),
        c(base + LINE_KIND, Kind::Combo, [93, 160, 137, 23], ""),
        c(base + 36, Kind::Label, [250, 162, 24, 20], "길이"),
        c(base + LENGTH, Kind::Combo, [278, 160, 91, 23], ""),
        Control { enabled: false, ..field(base + LENGTH_VALUE, [375, 163, 44, 18], "mm") },
        off(base + LENGTH_VALUE + SPIN, Kind::Spin, [450, 159, 15, 25], ""),
        c(base + 37, Kind::Label, [65, 192, 24, 20], "굵기"),
        c(base + LINE_WIDTH, Kind::Combo, [93, 190, 137, 23], ""),
        c(base + 38, Kind::Label, [250, 192, 14, 20], "색"),
        c(base + COLOUR, Kind::OwnerButton, [278, 190, 91, 24], "색(&V)"),
        c(base + 39, Kind::Section, [30, 225, 220, 16], "여백"),
        c(base + 40, Kind::Label, [45, 250, 60, 20], "구분선 위"),
        field(base + ABOVE, [109, 251, 40, 18], "mm"),
        c(base + ABOVE + SPIN, Kind::Spin, [176, 247, 15, 25], ""),
        c(base + 41, Kind::Label, [45, 280, 60, 20], between),
        field(base + BETWEEN, [109, 281, 40, 18], "mm"),
        c(base + BETWEEN + SPIN, Kind::Spin, [176, 277, 15, 25], ""),
        c(base + 42, Kind::Label, [45, 310, 62, 20], "구분선 아래"),
        field(base + BELOW, [109, 311, 40, 18], "mm"),
        c(base + BELOW + SPIN, Kind::Spin, [176, 307, 15, 25], ""),
        c(base + 43, Kind::Section, [264, 225, 220, 16], "번호 매기기"),
        c(base + NUMBERING, Kind::Radio, [279, 248, 150, 18], "앞 구역에 이어서(&C)"),
        c(base + NUMBERING + 1, Kind::Radio, [279, 272, 190, 18], "현재 구역부터 새로 시작(&S)"),
        hide(c(base + NUMBERING + 2, Kind::Radio, [279, 326, 150, 18], "쪽마다 새로 시작(&G)"), foot),
        c(base + 44, Kind::Label, [299, 298, 52, 20], "시작 번호"),
        Control { enabled: false, ..field(base + START, [353, 299, 60, 18], "") },
        off(base + START + SPIN, Kind::Spin, [420, 295, 15, 25], ""),
        c(base + 45, Kind::Section, [33, 357 - low, 448, 16], size),
        c(base + SIZE, Kind::Radio, [42, 383 - low, 60, 18], "보통(&J)"),
        c(base + SIZE + 1, Kind::Radio, [108, 383 - low, 60, 18], "작게(&K)"),
        c(base + 46, Kind::Section, [33, 411 - low, 448, 16], if foot { "각주 세로 위치" } else { "미주 위치" }),
        hide(c(base + VERTICAL, Kind::Radio, [42, 437, 125, 18], "꼬리말 바로 위(&P)"), foot),
        hide(c(base + VERTICAL + 1, Kind::Radio, [173, 437, 100, 18], "본문 아래(&B)"), foot),
        c(base + 47, Kind::Section, [33, 465, 448, 16], if foot { "단 각주 위치" } else { "" }),
        c(base + PLACE, Kind::Radio, [42, 491 - lower, 100, 18], if foot { "각 단 아래(&E)" } else { "문서의 끝(&B)" }),
        c(base + PLACE + 1, Kind::Radio, [148 - 26 * (!foot as i32), 491 - lower, 90, 18], if foot { "전단(&Q)" } else { "구역의 끝(&P)" }),
        hide(c(base + PLACE + 2, Kind::Radio, [244, 491, 125, 18], "오른쪽 단 아래(&R)"), foot),
        c(base + 48, Kind::Label, [33, 534 - lower, 50, 20], "적용 범위"),
        c(base + SCOPE, Kind::Combo, [86, 532 - lower, 150, 23], ""),
        // Spare slots keep both tabs the same length.
        c(base + 49, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 50, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 51, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 52, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 53, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 54, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 55, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 56, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 57, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 58, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 59, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 60, Kind::Label, [0, 0, 0, 0], ""),
        c(base + 61, Kind::Label, [0, 0, 0, 0], ""),
    ]
}

static CONTROLS: [Control; 131] = {
    let foot = tab(FOOT, true);
    let end = tab(END, false);
    let [settings_label, settings_combo, settings_button] = hd::settings_row(582, 504);
    let mut all = [c(SET, Kind::DefaultButton, [510, 11, 80, 28], "설정(&D)"); 131];
    all[1] = c(CANCEL, Kind::Button, [510, 45, 80, 28], "취소");
    all[2] = settings_label;
    all[3] = settings_combo;
    all[4] = settings_button;
    let mut index = 0;
    while index < 63 {
        all[5 + index] = foot[index];
        all[68 + index] = end[index];
        index += 1;
    }
    all
};

fn tab_of(id: u16) -> Option<usize> {
    match id {
        FOOT..END => Some(0),
        END..4800 => Some(1),
        _ => None,
    }
}

/// What the dialog opens with.
pub(crate) struct Start {
    pub(crate) footnote: NoteShape,
    pub(crate) endnote: NoteShape,
    /// How many sections the document has: 현재 구역 is offered with more than one.
    pub(crate) sections: usize,
    /// Open on 미주 모양.
    pub(crate) endnote_tab: bool,
}

/// 적용 범위. Hangul 2024 keeps one for both tabs: choosing it on one tab shows it on the other
/// (12-14 measurement).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// 현재 구역.
    Section,
    /// 문서 전체.
    Document,
    /// 새 구역으로: split the section at the caret and give the new section both tabs.
    NewSection,
}

impl Scope {
    fn name(self) -> &'static str {
        match self {
            Scope::Section => "현재 구역",
            Scope::Document => "문서 전체",
            Scope::NewSection => "새 구역으로",
        }
    }
}

/// The 적용 범위 list: 문서 전체 and 새 구역으로 for one section (Hangul 2024, 12-14), with 현재
/// 구역 first once there are more. The first is the one shown.
pub(crate) fn offered_scopes(sections: usize) -> Vec<Scope> {
    if sections > 1 { vec![Scope::Section, Scope::Document, Scope::NewSection] } else { vec![Scope::Document, Scope::NewSection] }
}

/// What 설정 returns: both tabs and the 적용 범위.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) footnote: NoteShape,
    pub(crate) endnote: NoteShape,
    pub(crate) scope: Scope,
}

struct State {
    start: Start,
    /// The shapes the two tabs were last filled from: the document's, or a 대화 상자 설정 set's.
    shapes: RefCell<[NoteShape; 2]>,
    tab: Cell<usize>,
    colours: [Cell<u32>; 2],
    choice: RefCell<Option<Choice>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Shows 주석 모양; returns both tabs' shapes for 설정.
pub(crate) fn choose_note_shapes(owner: HWND, start: Start) -> Option<Choice> {
    let colours = [Cell::new(start.footnote.separator_color), Cell::new(start.endnote.separator_color)];
    let tab = Cell::new(usize::from(start.endnote_tab));
    let shapes = RefCell::new([start.footnote.clone(), start.endnote.clone()]);
    let state = State { start, shapes, tab, colours, choice: RefCell::new(None) };
    let template = hd::template("주석 모양", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.choice.take()
}

/// The shape settings 설정 makes for 현재 구역 or 문서 전체: each tab that changed, for the caret
/// `section` or the whole document (`None`). 문서 전체 also reaches the other sections of a
/// many-section document. 새 구역으로 is a section break instead and makes none here.
pub(crate) fn changes(
    choice: &Choice, footnote: &NoteShape, endnote: &NoteShape, section: usize, sections: usize,
) -> Vec<(Option<usize>, bool, NoteShape)> {
    if choice.scope == Scope::NewSection {
        return Vec::new();
    }
    let whole = choice.scope == Scope::Document || sections <= 1;
    let tabs = [(false, footnote, &choice.footnote), (true, endnote, &choice.endnote)];
    tabs.into_iter()
        .filter(|(_, before, after)| before != after || (whole && sections > 1))
        .map(|(endnote, _, after)| (if whole { None } else { Some(section) }, endnote, after.clone()))
        .collect()
}

/// The 번호 모양 entry for a stored number shape and symbol.
pub(crate) fn shape_index(format: u8, symbol: Option<char>) -> usize {
    match (format, symbol) {
        (0..=16, _) => usize::from(format),
        (0x80, _) => 17,
        (0x81, Some('*')) => 18,
        (0x81, Some('#')) => 19,
        (0x81, Some('+')) => 20,
        (0x81, _) => 21,
        _ => 0,
    }
}

/// The number shape and symbol for a 번호 모양 entry; 기호 keeps `symbol` (★ when none).
pub(crate) fn shape_of(index: usize, symbol: Option<char>) -> (u8, Option<char>) {
    match index {
        0..=16 => (index as u8, None),
        17 => (0x80, None),
        18 => (0x81, Some('*')),
        19 => (0x81, Some('#')),
        20 => (0x81, Some('+')),
        _ => (0x81, Some(symbol.filter(|ch| !matches!(ch, '*' | '#' | '+')).unwrap_or(DEFAULT_SYMBOL))),
    }
}

/// The 길이 entry for a stored separator length (lengths past 20 cm, like Hangul's full-width
/// 14692344, show as 단 너비).
pub(crate) fn length_index(length: i32) -> usize {
    match length {
        -1 => 0,
        -2 => 1,
        -3 => 2,
        -4 => 3,
        value if value > 56_693 => 3,
        value if value > 0 => 4,
        _ => 0,
    }
}

/// A HWPUNIT length as the dialog shows it, in millimetres to 0.1 mm.
pub(crate) fn mm_text(units: i32) -> String {
    format!("{:.1}", f64::from(units) / UNITS_PER_MM)
}

/// A millimetre field read as HWPUNIT within what the shape stores.
pub(crate) fn parse_mm(text: &str, max: i32) -> Option<i32> {
    let value = text.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|value| value.is_finite() && *value >= 0.0)?;
    let units = (value * UNITS_PER_MM).round();
    (units <= f64::from(max)).then_some(units as i32)
}

/// A decoration field: its single character, or none when empty.
pub(crate) fn parse_decoration(text: &str) -> Result<Option<char>, ()> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (None, _) => Ok(None),
        (Some(ch), None) if !ch.is_control() => Ok(Some(ch)),
        _ => Err(()),
    }
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn ticked(window: HWND, id: u16) -> bool {
    let state = unsafe { IsDlgButtonChecked(window, i32::from(id)) };
    state == BST_CHECKED.0
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), DLG_BUTTON_CHECK_STATE(u32::from(on))) };
}

fn choose_radio(window: HWND, first: u16, count: u16, chosen: u16) {
    for index in 0..count {
        tick(window, first + index, index == chosen);
    }
}

fn radio(window: HWND, first: u16, count: u16) -> u8 {
    (0..count).find(|index| ticked(window, first + index)).unwrap_or(0) as u8
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn repaint(window: HWND, id: u16) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { InvalidateRect(Some(control), None, true) };
    }
}

fn shape_of_tab(state: &State, tab: usize) -> NoteShape {
    state.shapes.borrow()[tab.min(1)].clone()
}

/// Shows a tab's shape in its controls; used again when a 대화 상자 설정 set is chosen.
fn fill(window: HWND, state: &State, tab: usize) {
    let base = if tab == 0 { FOOT } else { END };
    let shape = &shape_of_tab(state, tab);
    let shapes: &[&str] = if tab == 0 { &NUMBER_SHAPES } else { &NUMBER_SHAPES[..17] };
    for id in [NUMBER, LINE_KIND, LENGTH, LINE_WIDTH] {
        presets::reset_combo(window, base + id);
    }
    hd::fill_combo(window, base + NUMBER, shapes, shape_index(shape.number_format, shape.user_char).min(shapes.len() - 1));
    set_text(window, base + SYMBOL, &shape.user_char.filter(|_| shape.number_format == 0x81).map(String::from).unwrap_or_default());
    set_text(window, base + PREFIX, &shape.prefix.map(String::from).unwrap_or_default());
    set_text(window, base + SUFFIX, &shape.suffix.map(String::from).unwrap_or_default());
    let divider = shape.separator_type != 0 && shape.separator_length != 0;
    tick(window, base + DIVIDER, divider);
    hd::fill_combo(window, base + LINE_KIND, &LINE_KINDS, usize::from(shape.separator_type.clamp(1, 11) - 1));
    let length = if shape.separator_length == 0 { if tab == 0 { -1 } else { -4 } } else { shape.separator_length };
    hd::fill_combo(window, base + LENGTH, &LENGTHS, length_index(length));
    set_text(window, base + LENGTH_VALUE, &mm_text(if length > 0 { length.min(56_693) } else { 14_173 }));
    hd::fill_combo(window, base + LINE_WIDTH, &LINE_WIDTHS, usize::from(shape.separator_width.min(15)));
    set_text(window, base + ABOVE, &mm_text(i32::from(shape.above)));
    set_text(window, base + BETWEEN, &mm_text(i32::from(shape.between)));
    set_text(window, base + BELOW, &mm_text(i32::from(shape.below)));
    choose_radio(window, base + NUMBERING, if tab == 0 { 3 } else { 2 }, u16::from(shape.numbering.min(if tab == 0 { 2 } else { 1 })));
    set_text(window, base + START, &shape.start_number.max(1).to_string());
    choose_radio(window, base + SIZE, 2, u16::from(shape.small_number));
    choose_radio(window, base + VERTICAL, 2, u16::from(shape.beneath_text));
    choose_radio(window, base + PLACE, if tab == 0 { 3 } else { 2 }, u16::from(shape.placement.min(if tab == 0 { 2 } else { 1 })));
    refresh(window, tab);
}

/// The 적용 범위 list, which a 대화 상자 설정 set leaves as it is.
fn fill_scope(window: HWND, state: &State, tab: usize) {
    let scopes: Vec<&str> = offered_scopes(state.start.sections).into_iter().map(Scope::name).collect();
    hd::fill_combo(window, if tab == 0 { FOOT } else { END } + SCOPE, &scopes, 0);
}

/// Enables what the current choices allow, as Hangul greys them.
fn refresh(window: HWND, tab: usize) {
    let base = if tab == 0 { FOOT } else { END };
    let symbol = tab == 0 && hd::combo_selection(window, base + NUMBER) == Some(21);
    enable(window, base + SYMBOL, symbol);
    enable(window, base + SYMBOL_PICK, symbol);
    let divider = ticked(window, base + DIVIDER);
    for id in [LINE_KIND, LENGTH, LINE_WIDTH, COLOUR] {
        enable(window, base + id, divider);
    }
    let custom = divider && hd::combo_selection(window, base + LENGTH) == Some(4);
    enable(window, base + LENGTH_VALUE, custom);
    enable(window, base + LENGTH_VALUE + SPIN, custom);
    let restart = ticked(window, base + NUMBERING + 1);
    enable(window, base + START, restart);
    enable(window, base + START + SPIN, restart);
    repaint(window, base + COLOUR);
}

fn show_tab(window: HWND, state: &State, tab: usize) {
    state.tab.set(tab);
    hd::set_active_tab(window, tab);
    for control in CONTROLS.iter() {
        let Some(owner) = tab_of(control.id) else { continue };
        let visible = owner == tab && !matches!(control.kind, Kind::HiddenRadio) && control.rect[2] > 0
            && !(matches!(control.kind, Kind::Label | Kind::Button | Kind::Section) && control.text.is_empty())
            && !(owner == 1 && [SYMBOL].contains(&(control.id - END)));
        if let Some(child) = item(window, control.id) {
            let _ = unsafe { ShowWindow(child, if visible { SW_SHOW } else { SW_HIDE }) };
        }
    }
    let _ = unsafe { InvalidateRect(Some(window), None, true) };
}

/// One tab read into a shape; on a bad field, its id.
fn read(window: HWND, state: &State, tab: usize) -> Result<NoteShape, u16> {
    let base = if tab == 0 { FOOT } else { END };
    let initial = &shape_of_tab(state, tab);
    let index = hd::combo_selection(window, base + NUMBER).unwrap_or(0);
    let typed_symbol = parse_decoration(&text(window, base + SYMBOL)).map_err(|()| base + SYMBOL)?;
    let (number_format, user_char) = shape_of(index, typed_symbol.or(initial.user_char));
    let prefix = parse_decoration(&text(window, base + PREFIX)).map_err(|()| base + PREFIX)?;
    let suffix = parse_decoration(&text(window, base + SUFFIX)).map_err(|()| base + SUFFIX)?;
    let (separator_type, separator_length) = if ticked(window, base + DIVIDER) {
        let kind = hd::combo_selection(window, base + LINE_KIND).unwrap_or(0) as u8 + 1;
        let chosen = hd::combo_selection(window, base + LENGTH).unwrap_or(0);
        let length = match chosen {
            // A length left as it was keeps its exact stored value.
            _ if chosen == length_index(initial.separator_length) && initial.separator_length != 0 && chosen != 4 => initial.separator_length,
            0..=3 => -(chosen as i32) - 1,
            _ => {
                let typed = text(window, base + LENGTH_VALUE);
                if initial.separator_length > 0 && typed == mm_text(initial.separator_length.min(56_693)) {
                    initial.separator_length
                } else {
                    parse_mm(&typed, 56_693).filter(|units| *units > 0).ok_or(base + LENGTH_VALUE)?
                }
            }
        };
        (kind, length)
    } else {
        (0, 0)
    };
    let spacing = |id: u16, stored: i32| -> Result<i32, u16> {
        let typed = text(window, base + id);
        if typed == mm_text(stored) { Ok(stored) } else { parse_mm(&typed, i32::from(i16::MAX)).ok_or(base + id) }
    };
    let numbering = radio(window, base + NUMBERING, if tab == 0 { 3 } else { 2 });
    let start_number = if numbering == 1 {
        text(window, base + START).trim().parse::<u16>().ok().filter(|n| *n >= 1).ok_or(base + START)?
    } else {
        initial.start_number
    };
    let shape = NoteShape {
        number_format,
        user_char: if number_format == 0x81 { user_char } else { initial.user_char },
        prefix,
        suffix,
        start_number,
        numbering,
        placement: radio(window, base + PLACE, if tab == 0 { 3 } else { 2 }),
        beneath_text: tab == 0 && radio(window, base + VERTICAL, 2) == 1,
        small_number: radio(window, base + SIZE, 2) == 1,
        separator_length,
        separator_type,
        separator_width: hd::combo_selection(window, base + LINE_WIDTH).unwrap_or(1) as u8,
        separator_color: state.colours[tab].get(),
        above: spacing(ABOVE, i32::from(initial.above))? as i16,
        below: spacing(BELOW, i32::from(initial.below))? as i16,
        between: spacing(BETWEEN, i32::from(initial.between))? as u16,
    };
    Ok(shape)
}

/// Both tabs read into shapes; a bad field shows its tab, takes the focus and gives `None`.
fn read_both(window: HWND, state: &State) -> Option<[NoteShape; 2]> {
    let mut read_tabs = Vec::new();
    for tab in 0..2 {
        match read(window, state, tab) {
            Ok(shape) => read_tabs.push(shape),
            Err(id) => {
                show_tab(window, state, tab);
                if let Some(control) = item(window, id) {
                    let _ = unsafe { SetFocus(Some(control)) };
                }
                return None;
            }
        }
    }
    let endnote = read_tabs.pop()?;
    Some([read_tabs.pop()?, endnote])
}

/// What 대화 상자 설정 saves of the dialog: both tabs' shapes. 적용 범위 belongs to the document
/// and is not saved.
pub(crate) fn preset_values(footnote: &NoteShape, endnote: &NoteShape) -> presets::Values {
    let mut values = presets::Values::new();
    for (tab, shape) in [("foot", footnote), ("end", endnote)] {
        let text = |ch: Option<char>| ch.map(String::from).unwrap_or_default();
        presets::put(&mut values, &format!("{tab}.number_format"), shape.number_format);
        presets::put(&mut values, &format!("{tab}.user_char"), text(shape.user_char));
        presets::put(&mut values, &format!("{tab}.prefix"), text(shape.prefix));
        presets::put(&mut values, &format!("{tab}.suffix"), text(shape.suffix));
        presets::put(&mut values, &format!("{tab}.start_number"), shape.start_number);
        presets::put(&mut values, &format!("{tab}.numbering"), shape.numbering);
        presets::put(&mut values, &format!("{tab}.placement"), shape.placement);
        presets::put(&mut values, &format!("{tab}.beneath_text"), shape.beneath_text);
        presets::put(&mut values, &format!("{tab}.small_number"), shape.small_number);
        presets::put(&mut values, &format!("{tab}.separator_length"), shape.separator_length);
        presets::put(&mut values, &format!("{tab}.separator_type"), shape.separator_type);
        presets::put(&mut values, &format!("{tab}.separator_width"), shape.separator_width);
        presets::put(&mut values, &format!("{tab}.separator_color"), shape.separator_color);
        presets::put(&mut values, &format!("{tab}.above"), shape.above);
        presets::put(&mut values, &format!("{tab}.below"), shape.below);
        presets::put(&mut values, &format!("{tab}.between"), shape.between);
    }
    values
}

/// The shapes a saved set gives the two tabs. A value the set lacks, or one a tab cannot show
/// (a hand-edited file, a 각주-only choice on 미주), keeps what the tab has now.
pub(crate) fn preset_shapes(values: &presets::Values, footnote: &NoteShape, endnote: &NoteShape) -> [NoteShape; 2] {
    let shape = |tab: &str, now: &NoteShape, foot: bool| {
        let key = |name: &str| format!("{tab}.{name}");
        let number = |name: &str, max: u8, now: u8| presets::parsed::<u8>(values, &key(name)).filter(|value| *value <= max).unwrap_or(now);
        let flag = |name: &str, now: bool| presets::parsed::<bool>(values, &key(name)).unwrap_or(now);
        let letter = |name: &str, now: Option<char>| match presets::value(values, &key(name)) {
            Some(text) => parse_decoration(text).unwrap_or(now),
            None => now,
        };
        let length = |name: &str, now: i16| presets::parsed::<i16>(values, &key(name)).filter(|value| *value >= 0).unwrap_or(now);
        NoteShape {
            number_format: presets::parsed::<u8>(values, &key("number_format"))
                .filter(|format| *format <= 16 || (foot && matches!(format, 0x80 | 0x81))).unwrap_or(now.number_format),
            user_char: letter("user_char", now.user_char),
            prefix: letter("prefix", now.prefix),
            suffix: letter("suffix", now.suffix),
            start_number: presets::parsed::<u16>(values, &key("start_number")).unwrap_or(now.start_number),
            numbering: number("numbering", if foot { 2 } else { 1 }, now.numbering),
            placement: number("placement", if foot { 2 } else { 1 }, now.placement),
            beneath_text: foot && flag("beneath_text", now.beneath_text),
            small_number: flag("small_number", now.small_number),
            separator_length: presets::parsed::<i32>(values, &key("separator_length")).filter(|length| *length >= -4).unwrap_or(now.separator_length),
            separator_type: number("separator_type", 11, now.separator_type),
            separator_width: number("separator_width", 15, now.separator_width),
            separator_color: presets::parsed::<u32>(values, &key("separator_color")).map_or(now.separator_color, |colour| colour & 0x00FF_FFFF),
            above: length("above", now.above),
            below: length("below", now.below),
            between: presets::parsed::<u16>(values, &key("between")).unwrap_or(now.between),
        }
    };
    [shape("foot", footnote, true), shape("end", endnote, false)]
}

/// Fills both tabs from the set the 대화 상자 설정 list shows; 사용자 지정 changes nothing.
fn apply_preset(window: HWND, state: &State) {
    let Some(values) = presets::chosen(window, PRESETS) else { return };
    let chosen = {
        let now = state.shapes.borrow();
        preset_shapes(&values, &now[0], &now[1])
    };
    for (colour, shape) in state.colours.iter().zip(&chosen) {
        colour.set(shape.separator_color);
    }
    *state.shapes.borrow_mut() = chosen;
    fill(window, state, 0);
    fill(window, state, 1);
}

fn accept(window: HWND, state: &State) {
    let Some([footnote, endnote]) = read_both(window, state) else { return };
    let offered = offered_scopes(state.start.sections);
    let scope = hd::combo_selection(window, FOOT + SCOPE).and_then(|index| offered.get(index).copied()).unwrap_or(offered[0]);
    *state.choice.borrow_mut() = Some(Choice { footnote, endnote, scope });
    let _ = unsafe { EndDialog(window, SET as isize) };
}

fn draw_colour(item: &DRAWITEMSTRUCT, colour: u32) {
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    unsafe {
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(item.hDC, &item.rcItem, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
        let swatch = RECT { left: item.rcItem.left + 3, top: item.rcItem.top + 3, right: item.rcItem.right - 18, bottom: item.rcItem.bottom - 3 };
        let fill = CreateSolidBrush(if disabled { COLORREF(0x00E1_E1E1) } else { COLORREF(colour & 0x00FF_FFFF) });
        FillRect(item.hDC, &swatch, fill);
        let _ = DeleteObject(HGDIOBJ(fill.0));
        let ink = CreateSolidBrush(if disabled { COLORREF(0x00C0_C0C0) } else { COLORREF(0x0040_4040) });
        let (x, y) = (item.rcItem.right - 13, (item.rcItem.top + item.rcItem.bottom) / 2 - 2);
        for row in 0..4 {
            FillRect(item.hDC, &RECT { left: x + row, top: y + row, right: x + 8 - row, bottom: y + row + 1 }, ink);
        }
        let _ = DeleteObject(HGDIOBJ(ink.0));
        let edge = CreateSolidBrush(COLORREF(0x00AD_ADAD));
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        presets::attach(window, PRESETS);
        if let Some(state) = state(window) {
            fill(window, state, 0);
            fill(window, state, 1);
            fill_scope(window, state, 0);
            fill_scope(window, state, 1);
            show_tab(window, state, state.tab.get());
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let drawn = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        let id = drawn.CtlID as u16;
        if id == FOOT + COLOUR || id == END + COLOUR {
            draw_colour(drawn, state.colours[usize::from(id == END + COLOUR)].get());
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            return 1;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y) {
                show_tab(window, state, tab);
                return 1;
            }
            return 0;
        }
        WM_COMMAND => {}
        _ => return 0,
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    let tab = tab_of(id);
    let base = match tab { Some(1) => END, _ => FOOT };
    match (id, code) {
        (CANCEL, CLICKED) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (SET, CLICKED) => accept(window, state),
        (presets::COMBO, SELECTED) => apply_preset(window, state),
        (presets::CONFIGURE, CLICKED) => {
            if let Some([footnote, endnote]) = read_both(window, state) {
                presets::configure(window, PRESETS, &preset_values(&footnote, &endnote));
            }
        }
        _ if tab.is_some() && id == base + COLOUR && code == CLICKED => {
            let mut rect = RECT::default();
            if let Some(button) = item(window, id) {
                if unsafe { GetWindowRect(button, &mut rect) }.is_ok() {
                    if let Some([r, g, b]) = crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom }) {
                        state.colours[usize::from(base == END)].set(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16));
                        repaint(window, id);
                    }
                }
            }
        }
        _ if tab.is_some() && id == base + SYMBOL_PICK && code == CLICKED => {
            if let Ok(Some(symbol)) = crate::symbol_dialog::choose_symbol(window) {
                set_text(window, base + SYMBOL, &symbol.to_string());
            }
        }
        _ if tab == Some(0) && id == base + NUMBER && code == SELECTED => {
            let index = hd::combo_selection(window, id).unwrap_or(0);
            if index >= 17 {
                // Symbols do not suit high numbers: Hangul switches to 쪽마다 새로 시작.
                choose_radio(window, base + NUMBERING, 3, 2);
            }
            if index == 21 && text(window, base + SYMBOL).is_empty() {
                set_text(window, base + SYMBOL, &DEFAULT_SYMBOL.to_string());
            }
            refresh(window, 0);
        }
        _ if tab.is_some() && id == base + SCOPE && code == SELECTED => {
            // Hangul keeps one 적용 범위: the other tab shows the same choice.
            const CB_SETCURSEL: u32 = 0x014E;
            let other = if base == END { FOOT } else { END };
            if let (Some(index), Some(combo)) = (hd::combo_selection(window, id), item(window, other + SCOPE)) {
                unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None) };
            }
        }
        _ if tab.is_some() && (code == SELECTED || code == CLICKED) => refresh(window, usize::from(base == END)),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_shapes_round_trip_through_the_list() {
        for index in 0..NUMBER_SHAPES.len() {
            let (format, symbol) = shape_of(index, Some('※'));
            assert_eq!(shape_index(format, symbol), index, "{}", NUMBER_SHAPES[index]);
        }
        // Hangul stores *, **, *** as the user symbol '*' (12-14 measurement: 129 + 42).
        assert_eq!(shape_of(18, None), (0x81, Some('*')));
        assert_eq!(shape_of(21, Some('*')), (0x81, Some(DEFAULT_SYMBOL)), "기호 does not reuse a list symbol");
        assert_eq!(shape_index(0x81, Some('%')), 21);
    }

    #[test]
    fn lengths_and_millimetres_follow_hangul_codes() {
        assert_eq!([-1, -2, -3, -4, 14_173, 14_692_344, 0].map(length_index), [0, 1, 2, 3, 4, 3, 0]);
        assert_eq!(mm_text(850), "3.0");
        assert_eq!(mm_text(425), "1.5");
        assert_eq!(parse_mm("2.5", i32::from(i16::MAX)), Some(709));
        assert_eq!(parse_mm(" 4 mm", i32::from(i16::MAX)), Some(1134));
        assert_eq!(parse_mm("-1", 100), None);
        assert_eq!(parse_mm("500", i32::from(i16::MAX)), None);
    }

    #[test]
    fn only_changed_tabs_apply_and_whole_document_reaches_other_sections() {
        let shape = NoteShape {
            number_format: 0, user_char: None, prefix: None, suffix: Some(')'), start_number: 1, numbering: 0, placement: 0,
            beneath_text: false, small_number: false, separator_length: -1, separator_type: 1, separator_width: 1,
            separator_color: 0, above: 850, below: 567, between: 283,
        };
        let mut changed = shape.clone();
        changed.number_format = 8;
        let choice = Choice { footnote: changed.clone(), endnote: shape.clone(), scope: Scope::Document };
        assert_eq!(changes(&choice, &shape, &shape, 0, 1), vec![(None, false, changed.clone())]);
        assert_eq!(changes(&choice, &shape, &shape, 1, 3).len(), 2, "문서 전체 copies the 미주 tab to the other sections");
        let current = Choice { scope: Scope::Section, ..choice.clone() };
        assert_eq!(changes(&current, &shape, &shape, 1, 3), vec![(Some(1), false, changed)]);
        let new_section = Choice { scope: Scope::NewSection, ..choice };
        assert!(changes(&new_section, &shape, &shape, 0, 1).is_empty(), "새 구역으로 splits the section instead");
    }

    /// Hangul 2024's 적용 범위 list (12-14, one section: 문서 전체, 새 구역으로) with 현재 구역 first
    /// once the document has more sections.
    #[test]
    fn scopes_offer_new_section_like_hangul() {
        let names = |scopes: Vec<Scope>| scopes.into_iter().map(Scope::name).collect::<Vec<_>>();
        assert_eq!(names(offered_scopes(1)), ["문서 전체", "새 구역으로"]);
        assert_eq!(names(offered_scopes(3)), ["현재 구역", "문서 전체", "새 구역으로"]);
    }

    fn sample() -> NoteShape {
        NoteShape {
            number_format: 0, user_char: None, prefix: None, suffix: Some(')'), start_number: 1, numbering: 0, placement: 0,
            beneath_text: false, small_number: false, separator_length: -1, separator_type: 1, separator_width: 1,
            separator_color: 0, above: 850, below: 567, between: 283,
        }
    }

    /// 대화 상자 설정: what 구성 saves of the two tabs comes back as the same shapes.
    #[test]
    fn a_saved_set_gives_both_tabs_their_shapes_back() {
        let footnote = NoteShape {
            number_format: 0x81, user_char: Some('※'), prefix: Some('('), suffix: None, start_number: 7, numbering: 2, placement: 2,
            beneath_text: true, small_number: true, separator_length: 14_173, separator_type: 8, separator_width: 15,
            separator_color: 0x00FF_8040, above: 1134, below: 0, between: 425,
        };
        let endnote = NoteShape { number_format: 2, numbering: 1, start_number: 3, placement: 1, separator_length: -4, between: 0, ..sample() };
        let values = preset_values(&footnote, &endnote);
        // Through the settings file and back.
        let saved = presets::format(&[(PRESETS.to_owned(), presets::Preset { name: "기호 각주".into(), values })]);
        let values = presets::parse(&saved).remove(0).1.values;
        assert_eq!(preset_shapes(&values, &sample(), &sample()), [footnote.clone(), endnote.clone()], "over a document with other shapes");
        assert_eq!(preset_shapes(&values, &footnote, &endnote), [footnote, endnote]);
    }

    #[test]
    fn a_set_keeps_what_it_lacks_or_a_tab_cannot_show() {
        let now = sample();
        let values: presets::Values = [
            ("foot.suffix", ""), ("foot.prefix", "[]"), ("foot.numbering", "9"), ("foot.separator_width", "abc"),
            ("foot.separator_color", "4294967295"), ("foot.above", "-5"),
            ("end.number_format", "129"), ("end.numbering", "2"), ("end.beneath_text", "true"), ("end.placement", "1"),
        ].iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect();
        let [footnote, endnote] = preset_shapes(&values, &now, &now);
        assert_eq!(footnote, NoteShape { suffix: None, separator_color: 0x00FF_FFFF, ..now.clone() }, "bad values keep the tab's own");
        assert_eq!(endnote, NoteShape { placement: 1, ..now.clone() }, "미주 has no 기호, 쪽마다 새로 시작 or 본문 아래");
        assert_eq!(preset_shapes(&presets::Values::new(), &now, &endnote), [now, endnote], "an empty set changes nothing");
    }

    #[test]
    fn decorations_take_one_character_or_none() {
        assert_eq!(parse_decoration(""), Ok(None));
        assert_eq!(parse_decoration(")"), Ok(Some(')')));
        assert_eq!(parse_decoration("()"), Err(()));
    }

    #[test]
    fn both_tabs_have_their_controls_inside_the_frame() {
        for control in CONTROLS.iter().filter(|control| tab_of(control.id).is_some() && control.rect[2] > 0) {
            let [x, y, w, h] = control.rect;
            assert!(x >= 16 && x + w <= 498 && y >= 40 && y + h <= 573, "{:?} {}", control.rect, control.text);
        }
        assert_eq!(CONTROLS.iter().filter(|control| tab_of(control.id) == Some(0)).count(), 63);
    }
}
