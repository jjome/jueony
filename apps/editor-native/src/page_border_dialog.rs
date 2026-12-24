//! Hangul 2024's 쪽 테두리/배경 dialog (쪽 > 쪽 테두리/배경): the 테두리 and 배경 tabs, each with
//! 테두리/배경 종류 (양쪽, 홀수 쪽, 짝수 쪽), 적용 쪽 and 적용 범위. Positions follow Hangul's own
//! dialog (557 x 774 with its title bar), read from its accessibility tree and PrintWindow captures
//! on 12-16; defaults are what a new Hangul document shows (쪽 기준, 5 mm on every side).

use std::cell::{Cell, RefCell};

use jueony_editor_native::{PageBorderEntry, PageBorderLine, PageBorderSetting, PageFill, PageFillPicture, TableGradient};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, HGDIOBJ, InvalidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked, NMHDR, ODS_DISABLED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, MB_ICONWARNING, MessageBoxW, SW_HIDE, SW_SHOW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
    WM_LBUTTONDOWN,
};
use windows::core::{PCWSTR, w};

use crate::dialog_presets as presets;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::table_property_dialog::{FIRST_GRADIENT, GRAD_PRESETS, PICTURE_MODES, apply_preset, preset_of};

const WM_NOTIFY: u32 = 0x004E;
const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// HWPUNIT per millimetre.
const UNITS_PER_MM: f64 = 7200.0 / 25.4;
/// The name 대화 상자 설정 keeps this dialog's saved sets under.
const PRESETS: &str = "page-border";

pub(crate) const TABS: [&str; 2] = ["테두리", "배경"];
// 테두리 tab: 4400–4599.
const BORDER_TAB: u16 = 4400;
/// 테두리/배경 종류 on the 테두리 tab: 양쪽, 홀수 쪽, 짝수 쪽.
const B_PARITY: u16 = 4401;
const KIND: u16 = 4406;
const WIDTH: u16 = 4408;
const COLOUR: u16 = 4410;
const AT_ONCE: u16 = 4411;
const NO_BORDER: u16 = 4412;
const SIDES: u16 = 4413;
const SIDE_TOP: u16 = 4414;
const SIDE_BOTTOM: u16 = 4415;
const SIDE_LEFT: u16 = 4416;
const SIDE_RIGHT: u16 = 4417;
const SIDE_ALL: u16 = 4418;
const PAPER: u16 = 4420;
const PAGE: u16 = 4421;
/// 여백: 왼쪽, 위쪽, 오른쪽, 아래쪽 fields as Hangul lays them out.
const OFFSET_LEFT: u16 = 4423;
const OFFSET_TOP: u16 = 4425;
const OFFSET_RIGHT: u16 = 4427;
const OFFSET_BOTTOM: u16 = 4429;
/// 모두: a spin button alone that steps the four 여백 fields together.
const OFFSET_ALL_SPIN: u16 = 4431 + SPIN;
const HEADER: u16 = 4432;
const FOOTER: u16 = 4433;
/// 적용 쪽 of the border: 모두, 첫 쪽 제외, 첫 쪽만.
const B_PAGES: u16 = 4435;
const B_SCOPE: u16 = 4440;
// 배경 tab: 4600–4799.
const FILL_TAB: u16 = 4600;
const F_PARITY: u16 = 4601;
const FILL_NONE: u16 = 4605;
const FILL_COLOUR: u16 = 4606;
const FACE: u16 = 4608;
const PATTERN: u16 = 4610;
const PATTERN_KIND: u16 = 4612;
const FILL_GRADIENT: u16 = 4613;
const GRAD_START: u16 = 4615;
const GRAD_END: u16 = 4617;
const GRAD_PRESET: u16 = 4619;
/// 줄무늬, 원형, 사각형 and 원뿔, as Hangul lays them out; each holds the engine's 형태 number.
const GRAD_SHAPES: [(u16, u8); 4] = [(4620, 1), (4621, 2), (4622, 4), (4623, 3)];
const GRAD_CENTER_X: u16 = 4625;
const GRAD_CENTER_Y: u16 = 4627;
const GRAD_ANGLE: u16 = 4629;
const GRAD_BLUR: u16 = 4631;
const GRAD_BLUR_CENTER: u16 = 4633;
const PICTURE_ON: u16 = 4634;
const PICTURE_FILE: u16 = 4636;
const PICTURE_PICK: u16 = 4637;
const PICTURE_MODE: u16 = 4640;
const PICTURE_BRIGHT: u16 = 4642;
const PICTURE_EFFECT: u16 = 4644;
const PICTURE_CONTRAST: u16 = 4646;
const WATERMARK: u16 = 4647;
const F_PAGES: u16 = 4649;
const F_SCOPE: u16 = 4654;
const AREA: u16 = 4656;

/// 종류 and 굵기, as Hangul 2024's 쪽 테두리/배경 lists them (12-16).
pub(crate) const LINE_KINDS: [&str; 12] = [
    "없음", "실선", "파선", "점선", "일점쇄선", "이점쇄선", "긴 파선", "원형 점선", "이중 실선", "얇고 굵은 이중선", "굵고 얇은 이중선",
    "얇고 굵고 얇은 삼중선",
];
pub(crate) const LINE_WIDTHS: [&str; 16] = [
    "0.1mm", "0.12mm", "0.15mm", "0.2mm", "0.25mm", "0.3mm", "0.4mm", "0.5mm", "0.6mm", "0.7mm", "1mm", "1.5mm", "2mm", "3mm", "4mm",
    "5mm",
];
const PATTERNS: [&str; 7] = ["없음", "가로줄", "세로줄", "역대각선", "대각선", "십자", "격자"];
/// 그림 효과, in stored order (HWPX REAL_PIC, GRAY_SCALE, BLACK_WHITE).
pub(crate) const PICTURE_EFFECTS: [&str; 3] = ["효과 없음", "회색조", "흑백"];
/// What 워터마크 효과 sets 밝기 and 대비 to; Hangul 2024 drew a picture stored with these exactly
/// as its watermark (12-17).
pub(crate) const WATERMARK_LOOK: (i8, i8) = (70, -50);
/// 채울 영역, by its stored number.
pub(crate) const AREAS: [&str; 3] = ["종이", "쪽", "테두리"];

/// Where 설정 applies the setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Section,
    Document,
    NewSection,
}

/// The 적용 범위 entries: 문서 전체 and 새 구역으로, with 현재 구역 first when the document has
/// several sections (as 주석 모양 does).
pub(crate) fn scopes(sections: usize) -> Vec<(&'static str, Scope)> {
    let mut list = Vec::new();
    if sections > 1 {
        list.push(("현재 구역", Scope::Section));
    }
    list.push(("문서 전체", Scope::Document));
    list.push(("새 구역으로", Scope::NewSection));
    list
}

static LAYOUT: Layout = Layout {
    width: 555,
    height: 743,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 14, labels: &TABS }, Decor::Frame([16, 40, 436, 648])],
};

const fn spin(id: u16, x: i32, y: i32) -> Control {
    c(id + SPIN, Kind::Spin, [x, y, 15, 25], "")
}

static CONTROLS: [Control; 112] = [
    c(SET, Kind::DefaultButton, [463, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [463, 45, 80, 28], "취소"),
    // 테두리
    c(BORDER_TAB, Kind::Section, [29, 54, 407, 16], "테두리/배경 종류"),
    c(B_PARITY, Kind::Radio, [44, 79, 60, 18], "양쪽(&A)"),
    c(B_PARITY + 1, Kind::Radio, [113, 79, 75, 18], "홀수 쪽(&O)"),
    c(B_PARITY + 2, Kind::Radio, [196, 79, 75, 18], "짝수 쪽(&V)"),
    c(4404, Kind::Section, [29, 103, 407, 16], "테두리"),
    c(4405, Kind::Label, [44, 128, 22, 24], "종류"),
    c(KIND, Kind::Combo, [72, 128, 127, 24], ""),
    c(4407, Kind::Label, [44, 158, 22, 24], "굵기"),
    c(WIDTH, Kind::Combo, [72, 158, 127, 24], ""),
    c(4409, Kind::Label, [44, 188, 14, 24], "색"),
    c(COLOUR, Kind::OwnerButton, [72, 188, 127, 24], "색(&C)"),
    c(AT_ONCE, Kind::Check, [44, 218, 130, 18], "선 모양 바로 적용(&I)"),
    c(NO_BORDER, Kind::Check, [44, 242, 130, 18], "테두리 사용 안 함(&N)"),
    c(SIDES, Kind::OwnerStatic, [230, 128, 162, 134], ""),
    c(SIDE_TOP, Kind::Button, [398, 128, 24, 24], "▔"),
    c(SIDE_BOTTOM, Kind::Button, [398, 238, 24, 24], "▁"),
    c(SIDE_LEFT, Kind::Button, [230, 268, 24, 24], "▏"),
    c(SIDE_RIGHT, Kind::Button, [368, 268, 24, 24], "▕"),
    c(SIDE_ALL, Kind::Button, [398, 268, 24, 24], "□"),
    c(4419, Kind::Section, [29, 298, 407, 16], "위치"),
    c(PAPER, Kind::Radio, [44, 323, 90, 18], "종이 기준(&M)"),
    c(PAGE, Kind::Radio, [138, 323, 80, 18], "쪽 기준(&E)"),
    c(4422, Kind::Label, [44, 351, 30, 24], "왼쪽"),
    field(OFFSET_LEFT, [87, 354, 50, 18], "mm"),
    spin(OFFSET_LEFT, 164, 350),
    c(4424, Kind::Label, [194, 351, 30, 24], "위쪽"),
    field(OFFSET_TOP, [237, 354, 50, 18], "mm"),
    spin(OFFSET_TOP, 314, 350),
    c(4426, Kind::Label, [44, 381, 36, 24], "오른쪽"),
    field(OFFSET_RIGHT, [87, 384, 50, 18], "mm"),
    spin(OFFSET_RIGHT, 164, 380),
    c(4428, Kind::Label, [194, 381, 36, 24], "아래쪽"),
    field(OFFSET_BOTTOM, [237, 384, 50, 18], "mm"),
    spin(OFFSET_BOTTOM, 314, 380),
    c(4430, Kind::Label, [344, 366, 26, 24], "모두"),
    c(OFFSET_ALL_SPIN, Kind::Spin, [372, 363, 15, 30], ""),
    c(HEADER, Kind::Check, [44, 415, 100, 18], "머리말 포함(&H)"),
    c(FOOTER, Kind::Check, [44, 439, 100, 18], "꼬리말 포함(&F)"),
    c(4434, Kind::Section, [29, 463, 407, 16], "적용 쪽"),
    c(B_PAGES, Kind::Radio, [44, 488, 60, 18], "모두(&8)"),
    c(B_PAGES + 1, Kind::Radio, [113, 488, 90, 18], "첫 쪽 제외(&9)"),
    c(B_PAGES + 2, Kind::Radio, [210, 488, 75, 18], "첫 쪽만(&0)"),
    c(4438, Kind::Section, [29, 517, 407, 16], ""),
    c(4439, Kind::Label, [32, 532, 50, 24], "적용 범위"),
    c(B_SCOPE, Kind::Combo, [85, 532, 150, 24], ""),
    // 배경
    c(FILL_TAB, Kind::Section, [29, 54, 407, 16], "테두리/배경 종류"),
    c(F_PARITY, Kind::Radio, [44, 79, 60, 18], "양쪽(&5)"),
    c(F_PARITY + 1, Kind::Radio, [113, 79, 75, 18], "홀수 쪽(&6)"),
    c(F_PARITY + 2, Kind::Radio, [196, 79, 75, 18], "짝수 쪽(&7)"),
    c(4604, Kind::Section, [29, 103, 407, 16], "채우기"),
    c(FILL_NONE, Kind::Radio, [44, 128, 120, 18], "색 채우기 없음(&V)"),
    c(FILL_COLOUR, Kind::Radio, [44, 152, 50, 18], "색(&O)"),
    c(4607, Kind::Label, [64, 173, 40, 24], "면 색"),
    c(FACE, Kind::OwnerButton, [109, 173, 90, 24], "면 색"),
    c(4609, Kind::Label, [64, 203, 40, 24], "무늬 색"),
    c(PATTERN, Kind::OwnerButton, [109, 203, 90, 24], "무늬 색"),
    c(4611, Kind::Label, [220, 203, 50, 24], "무늬 모양"),
    c(PATTERN_KIND, Kind::Combo, [275, 203, 90, 24], ""),
    c(FILL_GRADIENT, Kind::Radio, [44, 236, 100, 18], "그러데이션(&R)"),
    c(4614, Kind::Label, [64, 257, 40, 24], "시작 색"),
    c(GRAD_START, Kind::OwnerButton, [109, 257, 90, 24], "시작 색"),
    c(4616, Kind::Label, [220, 257, 30, 24], "끝 색"),
    c(GRAD_END, Kind::OwnerButton, [255, 257, 90, 24], "끝 색"),
    c(4618, Kind::Label, [64, 287, 26, 24], "유형"),
    c(GRAD_PRESET, Kind::List, [93, 287, 105, 142], ""),
    c(4620, Kind::OwnerButton, [204, 329, 30, 30], "줄무늬"),
    c(4621, Kind::OwnerButton, [240, 329, 30, 30], "원형"),
    c(4622, Kind::OwnerButton, [204, 364, 30, 30], "사각형"),
    c(4623, Kind::OwnerButton, [240, 364, 30, 30], "원뿔"),
    c(4624, Kind::Label, [275, 287, 50, 24], "가로 중심"),
    field(GRAD_CENTER_X, [332, 290, 50, 18], "%"),
    spin(GRAD_CENTER_X, 409, 286),
    c(4626, Kind::Label, [275, 317, 50, 24], "세로 중심"),
    field(GRAD_CENTER_Y, [332, 320, 50, 18], "%"),
    spin(GRAD_CENTER_Y, 409, 316),
    c(4628, Kind::Label, [275, 347, 50, 24], "기울임"),
    field(GRAD_ANGLE, [332, 350, 50, 18], ""),
    spin(GRAD_ANGLE, 409, 346),
    c(4630, Kind::Label, [275, 377, 50, 24], "번짐 정도"),
    field(GRAD_BLUR, [332, 380, 50, 18], ""),
    spin(GRAD_BLUR, 409, 376),
    c(4632, Kind::Label, [275, 407, 50, 24], "번짐 중심"),
    field(GRAD_BLUR_CENTER, [332, 410, 50, 18], ""),
    spin(GRAD_BLUR_CENTER, 409, 406),
    c(PICTURE_ON, Kind::Check, [44, 440, 60, 18], "그림(&B)"),
    c(4635, Kind::Label, [64, 461, 50, 24], "그림 파일"),
    c(PICTURE_FILE, Kind::Label, [128, 464, 166, 20], ""),
    c(PICTURE_PICK, Kind::Button, [300, 461, 24, 24], "..."),
    off(4638, Kind::Check, [330, 464, 95, 18], "문서에 포함(&J)"),
    c(4639, Kind::Label, [64, 491, 60, 24], "채우기 유형"),
    c(PICTURE_MODE, Kind::Combo, [128, 491, 166, 24], ""),
    c(4641, Kind::Label, [300, 491, 26, 24], "밝기"),
    field(PICTURE_BRIGHT, [332, 494, 50, 18], "%"),
    c(4643, Kind::Label, [64, 521, 50, 24], "그림 효과"),
    c(PICTURE_EFFECT, Kind::Combo, [128, 521, 166, 24], ""),
    c(4645, Kind::Label, [300, 521, 26, 24], "대비"),
    field(PICTURE_CONTRAST, [332, 524, 50, 18], "%"),
    c(WATERMARK, Kind::Check, [128, 551, 110, 18], "워터마크 효과(&M)"),
    c(4648, Kind::Section, [29, 578, 407, 16], "적용 쪽"),
    c(F_PAGES, Kind::Radio, [44, 603, 60, 18], "모두(&8)"),
    c(F_PAGES + 1, Kind::Radio, [113, 603, 90, 18], "첫 쪽 제외(&9)"),
    c(F_PAGES + 2, Kind::Radio, [210, 603, 75, 18], "첫 쪽만(&0)"),
    c(4652, Kind::Section, [29, 632, 407, 16], ""),
    c(4653, Kind::Label, [32, 647, 50, 24], "적용 범위"),
    c(F_SCOPE, Kind::Combo, [85, 647, 150, 24], ""),
    c(4655, Kind::Label, [255, 647, 50, 24], "채울 영역"),
    c(AREA, Kind::Combo, [308, 647, 91, 24], ""),
    // 대화 상자 설정, where Hangul puts it in this dialog (16,728 / 94,728 306 wide / 406,728).
    c(0, Kind::Label, [16, 697, 76, 23], "대화 상자 설정"),
    c(presets::COMBO, Kind::Combo, [93, 697, 306, 23], ""),
    c(presets::CONFIGURE, Kind::Button, [405, 697, 46, 23], "구성..."),
];

/// The tab a control belongs to; `None` for controls both tabs show.
fn tab_of(id: u16) -> Option<usize> {
    match id {
        BORDER_TAB..FILL_TAB => Some(0),
        FILL_TAB..4800 => Some(1),
        _ => None,
    }
}

/// What 설정 chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) setting: PageBorderSetting,
    pub(crate) scope: Scope,
}

struct State {
    setting: RefCell<PageBorderSetting>,
    /// The entry the dialog shows: 0 양쪽, 1 홀수 쪽, 2 짝수 쪽.
    shown: Cell<usize>,
    tab: Cell<usize>,
    sections: usize,
    /// The pen the side buttons put on.
    colour: Cell<[u8; 3]>,
    face: Cell<[u8; 3]>,
    pattern: Cell<[u8; 3]>,
    gradient_start: Cell<[u8; 3]>,
    gradient_end: Cell<[u8; 3]>,
    gradient_kind: Cell<u8>,
    /// The picture of the entry shown, and its file name.
    picture: RefCell<Option<Vec<u8>>>,
    /// Set while the dialog fills its own controls, so their notices change nothing.
    filling: Cell<bool>,
    result: RefCell<Option<Choice>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Shows 쪽 테두리/배경 for the caret section's `setting` (the document has `sections`); returns
/// what 설정 chose, or `None` when cancelled.
pub(crate) fn choose_page_border(owner: HWND, setting: PageBorderSetting, sections: usize) -> Option<Choice> {
    let state = State {
        setting: RefCell::new(setting),
        shown: Cell::new(0),
        tab: Cell::new(0),
        sections,
        colour: Cell::new([0, 0, 0]),
        face: Cell::new([255, 255, 255]),
        pattern: Cell::new([0x99, 0x99, 0x99]), // Hangul 2024 starts 무늬 색 at this grey (12-24)
        gradient_start: Cell::new(FIRST_GRADIENT.start),
        gradient_end: Cell::new(FIRST_GRADIENT.end),
        gradient_kind: Cell::new(FIRST_GRADIENT.kind),
        picture: RefCell::new(None),
        filling: Cell::new(false),
        result: RefCell::new(None),
    };
    let template = hd::template("쪽 테두리/배경", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn repaint(window: HWND, ids: &[u16]) {
    for id in ids {
        if let Some(control) = item(window, *id) {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
}

fn warn(window: HWND, message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("쪽 테두리/배경"), MB_ICONWARNING) };
}

/// A length in HWPUNIT as Hangul shows it in this dialog: millimetres with two decimals.
pub(crate) fn mm_text(units: i16) -> String {
    format!("{:.2}", f64::from(units) / UNITS_PER_MM)
}

/// Millimetres typed in a 여백 field as HWPUNIT, truncated as Hangul stores them (10 mm is 2834).
pub(crate) fn parse_mm(text: &str) -> Option<i16> {
    let mm: f64 = text.trim().trim_end_matches("mm").trim().parse().ok()?;
    (0.0..=100.0).contains(&mm).then(|| (mm * UNITS_PER_MM + 1e-6).floor() as i16)
}

fn colour_ref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

/// The line the side buttons put on: 종류, 굵기 and 색 as chosen.
fn pen(window: HWND, state: &State) -> PageBorderLine {
    let kind = hd::combo_selection(window, KIND).map_or(1, |index| index.min(11) as u8);
    let width = hd::combo_selection(window, WIDTH).map_or(0, |index| index.min(15) as u8);
    // Hangul 2024 (12-23) draws 원형 점선 no thinner than 0.2 mm.
    let width = if kind == 7 { width.max(3) } else { width };
    PageBorderLine { kind, width, color: state.colour.get() }
}

fn with_entry<T>(state: &State, change: impl FnOnce(&mut PageBorderEntry) -> T) -> T {
    let index = state.shown.get();
    change(&mut state.setting.borrow_mut().entries[index])
}

/// A side button: puts the chosen line on those sides (왼쪽, 오른쪽, 위, 아래), or takes it off
/// when they all have it already.
fn toggle_sides(window: HWND, state: &State, which: &[usize]) {
    let pen = pen(window, state);
    if pen.kind == 0 {
        with_entry(state, |entry| which.iter().for_each(|side| entry.lines[*side] = PageBorderLine::default()));
    } else {
        with_entry(state, |entry| {
            let off = which.iter().all(|side| entry.lines[*side] == pen);
            for side in which {
                entry.lines[*side] = if off { PageBorderLine::default() } else { pen };
            }
        });
    }
    tick(window, NO_BORDER, false);
    repaint(window, &[SIDES]);
}

/// With 선 모양 바로 적용 ticked, a new 종류, 굵기 or 색 goes onto every side drawn already; 없음 takes
/// them all off. With no side drawn nothing is drawn, as in Hangul 2024 (12-23): the side buttons do that.
fn pen_changed(window: HWND, state: &State) {
    if state.filling.get() {
        return;
    }
    if checked(window, AT_ONCE) {
        let pen = pen(window, state);
        with_entry(state, |entry| {
            for line in &mut entry.lines {
                if pen.kind == 0 {
                    *line = PageBorderLine::default();
                } else if line.kind != 0 {
                    *line = pen;
                }
            }
        });
        tick(window, NO_BORDER, false);
    }
    repaint(window, &[SIDES, COLOUR]);
}

/// The four 여백 fields in the entry's order (왼쪽, 오른쪽, 위쪽, 아래쪽).
const OFFSETS: [u16; 4] = [OFFSET_LEFT, OFFSET_RIGHT, OFFSET_TOP, OFFSET_BOTTOM];

/// Shows the entry `state.shown` in both tabs' controls.
fn show_entry(window: HWND, state: &State) {
    state.filling.set(true);
    let shown = state.shown.get();
    let entry = state.setting.borrow().entries[shown].clone();
    for base in [B_PARITY, F_PARITY] {
        let _ = unsafe { CheckRadioButton(window, i32::from(base), i32::from(base + 2), i32::from(base + shown as u16)) };
    }
    // 테두리: the pen starts as the first drawn side, or 없음 0.1 mm black.
    let first = entry.lines.iter().copied().find(|line| line.kind != 0).unwrap_or_default();
    unsafe {
        let combo = item(window, KIND);
        if let Some(combo) = combo {
            SendMessageW(combo, 0x014E, Some(WPARAM(usize::from(first.kind.min(11)))), None);
        }
        if let Some(combo) = item(window, WIDTH) {
            SendMessageW(combo, 0x014E, Some(WPARAM(usize::from(first.width.min(15)))), None);
        }
    }
    state.colour.set(first.color);
    tick(window, NO_BORDER, false);
    let _ = unsafe { CheckRadioButton(window, i32::from(PAPER), i32::from(PAGE), i32::from(if entry.paper_based { PAPER } else { PAGE })) };
    for (id, value) in OFFSETS.iter().zip(entry.offsets) {
        set_text(window, *id, &mm_text(value));
    }
    tick(window, HEADER, entry.header_inside);
    tick(window, FOOTER, entry.footer_inside);
    enable_inclusion(window);
    // 배경: 색 or 그러데이션, and 그림 over it.
    let radio = match &entry.fill {
        PageFill::None => FILL_NONE,
        PageFill::Colour { face, pattern } => {
            state.face.set(*face);
            if let Some((_, colour)) = pattern {
                state.pattern.set(*colour);
            }
            FILL_COLOUR
        }
        PageFill::Gradient(_) => FILL_GRADIENT,
    };
    let picture = entry.picture.clone();
    let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(radio)) };
    let pattern = match &entry.fill {
        PageFill::Colour { pattern: Some((kind, _)), .. } => usize::from((*kind).min(6)),
        _ => 0,
    };
    if let Some(combo) = item(window, PATTERN_KIND) {
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(pattern)), None) };
    }
    let gradient = match &entry.fill {
        PageFill::Gradient(gradient) => *gradient,
        _ => FIRST_GRADIENT,
    };
    state.gradient_start.set(gradient.start);
    state.gradient_end.set(gradient.end);
    state.gradient_kind.set(gradient.kind);
    fill_types(window, preset_of(&gradient));
    show_gradient_fields(window, &gradient);
    tick(window, PICTURE_ON, picture.is_some());
    if let Some(combo) = item(window, PICTURE_MODE) {
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(picture.as_ref().map_or(5, |picture| usize::from(picture.mode)))), None) };
    }
    let (effect, bright, contrast) = picture.as_ref().map_or((0, 0, 0), |picture| (picture.effect, picture.bright, picture.contrast));
    if let Some(combo) = item(window, PICTURE_EFFECT) {
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(usize::from(effect.min(2)))), None) };
    }
    set_text(window, PICTURE_BRIGHT, &bright.to_string());
    set_text(window, PICTURE_CONTRAST, &contrast.to_string());
    tick(window, WATERMARK, (bright, contrast) == WATERMARK_LOOK);
    set_text(window, PICTURE_FILE, if picture.is_some() { "(문서에 포함된 그림)" } else { "" });
    *state.picture.borrow_mut() = picture.map(|picture| picture.bytes);
    if let Some(combo) = item(window, AREA) {
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(usize::from(entry.fill_area.min(2)))), None) };
    }
    enable_fill(window);
    state.filling.set(false);
    repaint(window, &[SIDES, COLOUR, FACE, PATTERN, GRAD_START, GRAD_END, 4620, 4621, 4622, 4623]);
}

/// 머리말 포함 and 꼬리말 포함 only go with 쪽 기준 (Hangul greys them for 종이 기준).
fn enable_inclusion(window: HWND) {
    let page = checked(window, PAGE);
    enable(window, HEADER, page);
    enable(window, FOOTER, page);
}

/// Greys what the chosen 채우기 and 그림 do not use.
fn enable_fill(window: HWND) {
    let colour = checked(window, FILL_COLOUR);
    let gradient = checked(window, FILL_GRADIENT);
    for id in [4607, FACE, 4609, PATTERN, 4611, PATTERN_KIND] {
        enable(window, id, colour);
    }
    for id in [4614, GRAD_START, 4616, GRAD_END, 4618, GRAD_PRESET, 4620, 4621, 4622, 4623, 4624, 4626, 4628, 4630, 4632] {
        enable(window, id, gradient);
    }
    for id in [GRAD_CENTER_X, GRAD_CENTER_Y, GRAD_ANGLE, GRAD_BLUR, GRAD_BLUR_CENTER] {
        enable(window, id, gradient);
        enable(window, id + SPIN, gradient);
    }
    let picture = checked(window, PICTURE_ON);
    for id in [4635, PICTURE_FILE, PICTURE_PICK, 4639, PICTURE_MODE, 4643, PICTURE_EFFECT, WATERMARK] {
        enable(window, id, picture);
    }
    // 워터마크 효과 holds 밝기 and 대비 at its own values.
    let free = picture && !checked(window, WATERMARK);
    for id in [4641, PICTURE_BRIGHT, 4645, PICTURE_CONTRAST] {
        enable(window, id, free);
    }
}

/// Fills the 유형 list box with Hangul's entries and selects entry `selected`.
fn fill_types(window: HWND, selected: usize) {
    let Some(list) = item(window, GRAD_PRESET) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (name, _) in GRAD_PRESETS {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(selected)), None) };
}

fn show_gradient_fields(window: HWND, shown: &TableGradient) {
    for (id, value) in [(GRAD_CENTER_X, shown.center_x), (GRAD_CENTER_Y, shown.center_y), (GRAD_ANGLE, shown.angle), (GRAD_BLUR, shown.blur),
        (GRAD_BLUR_CENTER, i16::from(shown.blur_center))]
    {
        set_text(window, id, &value.to_string());
    }
}

fn number(window: HWND, id: u16, range: std::ops::RangeInclusive<i16>) -> Option<i16> {
    text(window, id).trim().trim_end_matches('%').trim().parse::<i16>().ok().filter(|value| range.contains(value))
}

/// The gradient the 그러데이션 fields show; a field that does not read is `Err` with its id.
fn gradient_in_fields(window: HWND, state: &State) -> Result<TableGradient, u16> {
    let read = |id: u16, range: std::ops::RangeInclusive<i16>| number(window, id, range).ok_or(id);
    Ok(TableGradient {
        start: state.gradient_start.get(),
        end: state.gradient_end.get(),
        kind: state.gradient_kind.get(),
        center_x: read(GRAD_CENTER_X, 0..=100)?,
        center_y: read(GRAD_CENTER_Y, 0..=100)?,
        angle: read(GRAD_ANGLE, 0..=359)?,
        blur: read(GRAD_BLUR, 0..=255)?,
        blur_center: read(GRAD_BLUR_CENTER, 0..=100)? as u8,
    })
}

/// Reads the controls of the entry shown back into the setting; an error names what to fix.
fn store_entry(window: HWND, state: &State) -> Result<(), &'static str> {
    let mut offsets = [0_i16; 4];
    for (value, id) in offsets.iter_mut().zip(OFFSETS) {
        *value = parse_mm(&text(window, id)).ok_or("여백에 0~100 mm 사이의 수를 입력하세요.")?;
    }
    let picture = if checked(window, PICTURE_ON) {
        let bytes = state.picture.borrow().clone().ok_or("그림 파일을 고르세요.")?;
        let (bright, contrast) = if checked(window, WATERMARK) {
            WATERMARK_LOOK
        } else {
            let read = |id| number(window, id, -100..=100).map(|value| value as i8).ok_or("밝기와 대비에 -100~100 사이의 수를 입력하세요.");
            (read(PICTURE_BRIGHT)?, read(PICTURE_CONTRAST)?)
        };
        Some(PageFillPicture {
            mode: hd::combo_selection(window, PICTURE_MODE).map_or(5, |mode| mode.min(14) as u8), bytes,
            effect: hd::combo_selection(window, PICTURE_EFFECT).map_or(0, |effect| effect.min(2) as u8), bright, contrast,
        })
    } else {
        None
    };
    // 색 or 그러데이션 stays under a picture, as Hangul keeps both.
    let fill = if checked(window, FILL_COLOUR) {
        let kind = hd::combo_selection(window, PATTERN_KIND).map_or(0, |kind| kind.min(6) as u8);
        PageFill::Colour { face: state.face.get(), pattern: (kind != 0).then(|| (kind, state.pattern.get())) }
    } else if checked(window, FILL_GRADIENT) {
        PageFill::Gradient(gradient_in_fields(window, state).map_err(|_| "그러데이션의 중심·기울임·번짐 값을 확인하세요.")?)
    } else {
        PageFill::None
    };
    let paper_based = checked(window, PAPER);
    let (header, footer) = (checked(window, HEADER) && !paper_based, checked(window, FOOTER) && !paper_based);
    let area = hd::combo_selection(window, AREA).map_or(0, |area| area.min(2) as u8);
    with_entry(state, |entry| {
        entry.paper_based = paper_based;
        entry.offsets = offsets;
        entry.header_inside = header;
        entry.footer_inside = footer;
        entry.fill = fill;
        entry.picture = picture;
        entry.fill_area = area;
    });
    Ok(())
}

fn pages(window: HWND, base: u16) -> u8 {
    (0..3).find(|&index| checked(window, base + index)).unwrap_or(0) as u8
}

/// Moves to another 테두리/배경 종류 after keeping what the shown entry holds.
fn switch_entry(window: HWND, state: &State, index: usize) {
    if index == state.shown.get() {
        return;
    }
    if let Err(message) = store_entry(window, state) {
        warn(window, message);
        let _ = unsafe { CheckRadioButton(window, i32::from(B_PARITY), i32::from(B_PARITY + 2), i32::from(B_PARITY + state.shown.get() as u16)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(F_PARITY), i32::from(F_PARITY + 2), i32::from(F_PARITY + state.shown.get() as u16)) };
        return;
    }
    state.shown.set(index);
    show_entry(window, state);
}

fn show_tab(window: HWND, tab: usize) {
    for control in CONTROLS.iter() {
        let Some(page) = tab_of(control.id) else { continue };
        if let Some(handle) = item(window, control.id) {
            let _ = unsafe { ShowWindow(handle, if page == tab { SW_SHOW } else { SW_HIDE }) };
        }
    }
    hd::set_active_tab(window, tab);
}

/// 적용 범위 is one choice shown on both tabs.
fn sync_scope(window: HWND, from: u16) {
    let to = if from == B_SCOPE { F_SCOPE } else { B_SCOPE };
    if let (Some(index), Some(combo)) = (hd::combo_selection(window, from), item(window, to)) {
        unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(index)), None) };
    }
}

fn accept(window: HWND, state: &State) {
    if let Err(message) = store_entry(window, state) {
        return warn(window, message);
    }
    let mut setting = state.setting.borrow().clone();
    setting.border_pages = pages(window, B_PAGES);
    setting.fill_pages = pages(window, F_PAGES);
    let scope = hd::combo_selection(window, B_SCOPE).and_then(|index| scopes(state.sections).get(index).map(|(_, scope)| *scope))
        .unwrap_or(Scope::Document);
    *state.result.borrow_mut() = Some(Choice { setting, scope });
    let _ = unsafe { EndDialog(window, SET as isize) };
}

/// The palette under a colour button; `None` when nothing was picked.
fn pick_under(window: HWND, id: u16) -> Option<[u8; 3]> {
    let button = item(window, id)?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(button, &mut rect) }.ok()?;
    crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom })
}

/// 그림 선택: a PNG or JPEG file; it ticks 그림 and shows the file's name.
fn choose_picture(window: HWND, state: &State) {
    let Ok(Some(path)) = crate::file_dialog::open_fill_picture(window) else { return };
    let picture = std::fs::read(&path).ok().filter(|bytes| {
        bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
    });
    let Some(bytes) = picture else {
        return set_text(window, PICTURE_FILE, "PNG나 JPEG 그림만 넣을 수 있습니다.");
    };
    *state.picture.borrow_mut() = Some(bytes);
    set_text(window, PICTURE_FILE, &path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()));
    tick(window, PICTURE_ON, true);
    enable_fill(window);
}

fn draw(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    let id = item.CtlID as u16;
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    if id == SIDES {
        return draw_sides(window, item, state);
    }
    unsafe {
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(item.hDC, &item.rcItem, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
    }
    if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
        let chosen = state.gradient_kind.get() == kind;
        unsafe {
            if chosen && !disabled {
                let inner = RECT { left: item.rcItem.left + 1, top: item.rcItem.top + 1, right: item.rcItem.right - 1, bottom: item.rcItem.bottom - 1 };
                let tint = CreateSolidBrush(COLORREF(0x00FF_EFE0));
                FillRect(item.hDC, &inner, tint);
                let _ = DeleteObject(HGDIOBJ(tint.0));
            }
            let edge = CreateSolidBrush(if chosen && !disabled { COLORREF(0x00D7_7800) } else { COLORREF(0x00AD_ADAD) });
            FrameRect(item.hDC, &item.rcItem, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
        }
        return crate::table_property_dialog::draw_gradient_shape(item.hDC, item.rcItem, kind, disabled);
    }
    let colour = match id {
        COLOUR => state.colour.get(),
        FACE => state.face.get(),
        PATTERN => state.pattern.get(),
        GRAD_START => state.gradient_start.get(),
        _ => state.gradient_end.get(),
    };
    unsafe {
        let inner = RECT { left: item.rcItem.left + 3, top: item.rcItem.top + 3, right: item.rcItem.right - 3, bottom: item.rcItem.bottom - 3 };
        let fill = CreateSolidBrush(colour_ref(if disabled { [225, 225, 225] } else { colour }));
        FillRect(item.hDC, &inner, fill);
        let _ = DeleteObject(HGDIOBJ(fill.0));
        let edge = CreateSolidBrush(COLORREF(0x00AD_ADAD));
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

/// The preview box: the entry's four lines around a page.
fn draw_sides(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    let area = item.rcItem;
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    unsafe {
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(item.hDC, &area, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
        let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
        FrameRect(item.hDC, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let inset = (8.0 * scale) as i32;
    let (left, top, right, bottom) = (area.left + inset, area.top + inset, area.right - inset, area.bottom - inset);
    let lines = state.setting.borrow().entries[state.shown.get()].lines;
    let side = |line: PageBorderLine| (line.kind, line.width, line.color);
    let draw = crate::paragraph_shape_dialog::draw_side;
    draw(item.hDC, (left, top), (right, top), side(lines[2]), scale);
    draw(item.hDC, (left, bottom), (right, bottom), side(lines[3]), scale);
    draw(item.hDC, (left, top), (left, bottom), side(lines[0]), scale);
    draw(item.hDC, (right, top), (right, bottom), side(lines[1]), scale);
}

/// Steps the four 여백 fields together (모두).
fn step_all_offsets(window: HWND, delta: i32) {
    for id in OFFSETS {
        let value = text(window, id).trim().trim_end_matches("mm").trim().parse::<f64>().unwrap_or(0.0);
        let next = (value + f64::from(delta.signum()) * 0.5).max(0.0);
        set_text(window, id, &format!("{next:.2}"));
    }
}

/// 대화 상자 설정's values for a setting: each entry's lines, 위치, 여백, 머리말·꼬리말 포함, 채우기
/// (a picture belongs to the document and is left out) and 채울 영역, and 적용 쪽. 적용 범위 belongs
/// to the document too.
pub(crate) fn preset_values(setting: &PageBorderSetting) -> presets::Values {
    use crate::table_property_dialog::colour_text;
    let mut values = presets::Values::new();
    for (prefix, entry) in ["both", "odd", "even"].iter().zip(&setting.entries) {
        for (side, line) in ["left", "right", "top", "bottom"].iter().zip(&entry.lines) {
            presets::put(&mut values, &format!("{prefix}.line.{side}"), format!("{},{},{}", line.kind, line.width, colour_text(line.color)));
        }
        presets::put(&mut values, &format!("{prefix}.paper"), entry.paper_based);
        let [l, r, t, b] = entry.offsets;
        presets::put(&mut values, &format!("{prefix}.offsets"), format!("{l},{r},{t},{b}"));
        presets::put(&mut values, &format!("{prefix}.header"), entry.header_inside);
        presets::put(&mut values, &format!("{prefix}.footer"), entry.footer_inside);
        let fill = match &entry.fill {
            PageFill::None => "none".to_owned(),
            PageFill::Colour { face, pattern } => match pattern {
                Some((kind, colour)) => format!("colour,{},{kind},{}", colour_text(*face), colour_text(*colour)),
                None => format!("colour,{}", colour_text(*face)),
            },
            PageFill::Gradient(g) => format!(
                "gradient,{},{},{},{},{},{},{},{}", colour_text(g.start), colour_text(g.end), g.kind, g.angle, g.center_x, g.center_y,
                g.blur, g.blur_center,
            ),
        };
        presets::put(&mut values, &format!("{prefix}.fill"), fill);
        presets::put(&mut values, &format!("{prefix}.area"), entry.fill_area);
    }
    presets::put(&mut values, "border_pages", setting.border_pages);
    presets::put(&mut values, "fill_pages", setting.fill_pages);
    values
}

/// `current` with a saved set's values; values that are missing or do not read keep what it has.
pub(crate) fn apply_preset_values(current: &PageBorderSetting, values: &presets::Values) -> PageBorderSetting {
    use crate::table_property_dialog::parse_colour;
    let mut setting = current.clone();
    for (prefix, entry) in ["both", "odd", "even"].iter().zip(setting.entries.iter_mut()) {
        for (side, line) in ["left", "right", "top", "bottom"].iter().zip(entry.lines.iter_mut()) {
            let Some(text) = presets::value(values, &format!("{prefix}.line.{side}")) else { continue };
            let parts: Vec<&str> = text.split(',').collect();
            if let [kind, width, colour] = parts.as_slice() {
                if let (Ok(kind), Ok(width), Some(color)) = (kind.parse::<u8>(), width.parse::<u8>(), parse_colour(colour)) {
                    if kind <= 11 && width <= 15 {
                        *line = if kind == 0 { PageBorderLine::default() } else { PageBorderLine { kind, width, color } };
                    }
                }
            }
        }
        if let Some(paper) = presets::parsed::<bool>(values, &format!("{prefix}.paper")) {
            entry.paper_based = paper;
        }
        if let Some(text) = presets::value(values, &format!("{prefix}.offsets")) {
            let parsed: Option<Vec<i16>> = text.split(',').map(|part| part.parse::<i16>().ok().filter(|value| *value >= 0)).collect();
            if let Some([l, r, t, b]) = parsed.as_deref().and_then(|parts| <[i16; 4]>::try_from(parts).ok()) {
                entry.offsets = [l, r, t, b];
            }
        }
        if let Some(on) = presets::parsed::<bool>(values, &format!("{prefix}.header")) {
            entry.header_inside = on;
        }
        if let Some(on) = presets::parsed::<bool>(values, &format!("{prefix}.footer")) {
            entry.footer_inside = on;
        }
        if let Some(fill) = presets::value(values, &format!("{prefix}.fill")).and_then(parse_fill) {
            entry.fill = fill;
        }
        if let Some(area) = presets::parsed::<u8>(values, &format!("{prefix}.area")).filter(|area| *area <= 2) {
            entry.fill_area = area;
        }
    }
    if let Some(pages) = presets::parsed::<u8>(values, "border_pages").filter(|pages| *pages <= 2) {
        setting.border_pages = pages;
    }
    if let Some(pages) = presets::parsed::<u8>(values, "fill_pages").filter(|pages| *pages <= 2) {
        setting.fill_pages = pages;
    }
    setting
}

fn parse_fill(text: &str) -> Option<PageFill> {
    use crate::table_property_dialog::parse_colour;
    let parts: Vec<&str> = text.split(',').collect();
    match parts.as_slice() {
        ["none"] => Some(PageFill::None),
        ["colour", face] => Some(PageFill::Colour { face: parse_colour(face)?, pattern: None }),
        ["colour", face, kind, colour] => {
            let kind = kind.parse::<u8>().ok().filter(|kind| (1..=6).contains(kind))?;
            Some(PageFill::Colour { face: parse_colour(face)?, pattern: Some((kind, parse_colour(colour)?)) })
        }
        ["gradient", start, end, kind, angle, x, y, blur, centre] => {
            let gradient = TableGradient {
                start: parse_colour(start)?, end: parse_colour(end)?, kind: kind.parse().ok()?, angle: angle.parse().ok()?,
                center_x: x.parse().ok()?, center_y: y.parse().ok()?, blur: blur.parse().ok()?, blur_center: centre.parse().ok()?,
            };
            ((1..=4).contains(&gradient.kind) && (0..360).contains(&gradient.angle) && (0..=100).contains(&gradient.center_x)
                && (0..=100).contains(&gradient.center_y) && (0..=255).contains(&gradient.blur) && gradient.blur_center <= 100)
                .then_some(PageFill::Gradient(gradient))
        }
        _ => None,
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        hd::fill_combo(window, KIND, &LINE_KINDS, 0);
        hd::fill_combo(window, WIDTH, &LINE_WIDTHS, 0);
        hd::fill_combo(window, PATTERN_KIND, &PATTERNS, 0);
        hd::fill_combo(window, PICTURE_MODE, &PICTURE_MODES, 5);
        hd::fill_combo(window, PICTURE_EFFECT, &PICTURE_EFFECTS, 0);
        hd::fill_combo(window, AREA, &AREAS, 0);
        let names: Vec<&str> = scopes(state.sections).iter().map(|(name, _)| *name).collect();
        // Hangul 2024 starts at the first entry: 현재 구역 in a document of several sections, else 문서 전체 (12-24).
        let document = 0;
        hd::fill_combo(window, B_SCOPE, &names, document);
        hd::fill_combo(window, F_SCOPE, &names, document);
        tick(window, AT_ONCE, true);
        tick(window, 4638, true);
        let (border, fill) = {
            let setting = state.setting.borrow();
            (setting.border_pages, setting.fill_pages)
        };
        let _ = unsafe { CheckRadioButton(window, i32::from(B_PAGES), i32::from(B_PAGES + 2), i32::from(B_PAGES + u16::from(border.min(2)))) };
        let _ = unsafe { CheckRadioButton(window, i32::from(F_PAGES), i32::from(F_PAGES + 2), i32::from(F_PAGES + u16::from(fill.min(2)))) };
        show_entry(window, state);
        presets::attach(window, PRESETS);
        show_tab(window, 0);
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let drawn = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        let id = drawn.CtlID as u16;
        if matches!(id, SIDES | COLOUR | FACE | PATTERN | GRAD_START | GRAD_END) || GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) {
            draw(window, drawn, state);
            return 1;
        }
    }
    if message == WM_NOTIFY {
        let header = unsafe { &*(parameter.0 as *const NMHDR) };
        // UDN_DELTAPOS on 모두.
        if header.code == 0xFFFF_FD2E && header.idFrom as u16 == OFFSET_ALL_SPIN {
            #[repr(C)]
            struct NmUpDown { hdr: NMHDR, pos: i32, delta: i32 }
            let notice = unsafe { &*(parameter.0 as *const NmUpDown) };
            step_all_offsets(window, notice.delta);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_LBUTTONDOWN {
        let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
        if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
            state.tab.set(tab);
            show_tab(window, tab);
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    match (id, code) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (SET, 0) => accept(window, state),
        (presets::COMBO, 1) => {
            if let Some(values) = presets::chosen(window, PRESETS) {
                if store_entry(window, state).is_ok() {
                    let mut setting = state.setting.borrow().clone();
                    setting.border_pages = pages(window, B_PAGES);
                    setting.fill_pages = pages(window, F_PAGES);
                    let restored = apply_preset_values(&setting, &values);
                    let _ = unsafe { CheckRadioButton(window, i32::from(B_PAGES), i32::from(B_PAGES + 2), i32::from(B_PAGES + u16::from(restored.border_pages))) };
                    let _ = unsafe { CheckRadioButton(window, i32::from(F_PAGES), i32::from(F_PAGES + 2), i32::from(F_PAGES + u16::from(restored.fill_pages))) };
                    *state.setting.borrow_mut() = restored;
                    show_entry(window, state);
                }
            }
        }
        (presets::CONFIGURE, 0) => match store_entry(window, state) {
            Ok(()) => {
                let mut setting = state.setting.borrow().clone();
                setting.border_pages = pages(window, B_PAGES);
                setting.fill_pages = pages(window, F_PAGES);
                presets::configure(window, PRESETS, &preset_values(&setting));
            }
            Err(message) => warn(window, message),
        },
        (id, 0) if (B_PARITY..B_PARITY + 3).contains(&id) => switch_entry(window, state, usize::from(id - B_PARITY)),
        (id, 0) if (F_PARITY..F_PARITY + 3).contains(&id) => switch_entry(window, state, usize::from(id - F_PARITY)),
        (KIND | WIDTH, 1) => pen_changed(window, state),
        (COLOUR, 0) => {
            if let Some(colour) = pick_under(window, COLOUR) {
                state.colour.set(colour);
                pen_changed(window, state);
            }
        }
        (NO_BORDER, 0) => {
            if checked(window, NO_BORDER) {
                with_entry(state, |entry| entry.lines = [PageBorderLine::default(); 4]);
                repaint(window, &[SIDES]);
            }
        }
        (SIDE_TOP, 0) => toggle_sides(window, state, &[2]),
        (SIDE_BOTTOM, 0) => toggle_sides(window, state, &[3]),
        (SIDE_LEFT, 0) => toggle_sides(window, state, &[0]),
        (SIDE_RIGHT, 0) => toggle_sides(window, state, &[1]),
        (SIDE_ALL, 0) => toggle_sides(window, state, &[0, 1, 2, 3]),
        (PAPER | PAGE, 0) => enable_inclusion(window),
        (FILL_NONE | FILL_COLOUR | FILL_GRADIENT, 0) => enable_fill(window),
        (PICTURE_ON, 0) => {
            // Hangul 2024 opens 그림 넣기 as soon as 그림 is ticked with no picture chosen yet (12-24).
            if checked(window, PICTURE_ON) && state.picture.borrow().is_none() {
                choose_picture(window, state);
                tick(window, PICTURE_ON, state.picture.borrow().is_some());
            }
            enable_fill(window);
        }
        (WATERMARK, 0) => {
            // 워터마크 효과 shows its 밝기 and 대비 and holds them.
            if checked(window, WATERMARK) {
                set_text(window, PICTURE_BRIGHT, &WATERMARK_LOOK.0.to_string());
                set_text(window, PICTURE_CONTRAST, &WATERMARK_LOOK.1.to_string());
            }
            enable_fill(window);
        }
        (FACE | PATTERN, 0) => {
            if let Some(colour) = pick_under(window, id) {
                if id == FACE { state.face.set(colour) } else { state.pattern.set(colour) }
                // A colour chosen turns 색 on.
                let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_COLOUR)) };
                enable_fill(window);
                repaint(window, &[id]);
            }
        }
        (GRAD_START | GRAD_END, 0) => {
            if let Some(colour) = pick_under(window, id) {
                if id == GRAD_START { state.gradient_start.set(colour) } else { state.gradient_end.set(colour) }
                repaint(window, &[id]);
            }
        }
        (id, 0) if GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) => {
            if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
                state.gradient_kind.set(kind);
                // A 형태 of its own makes 유형 사용자 정의.
                if let Some(list) = item(window, GRAD_PRESET) {
                    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(GRAD_PRESETS.len() - 1)), None) };
                }
                repaint(window, &GRAD_SHAPES.map(|(shape, _)| shape));
            }
        }
        (GRAD_PRESET, 1) => {
            let Some(list) = item(window, GRAD_PRESET) else { return 0 };
            let Ok(index) = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0) else { return 0 };
            let base = gradient_in_fields(window, state).unwrap_or(FIRST_GRADIENT);
            if let Some(chosen) = apply_preset(index, TableGradient { start: state.gradient_start.get(), end: state.gradient_end.get(), ..base }) {
                state.gradient_kind.set(chosen.kind);
                state.gradient_start.set(chosen.start);
                state.gradient_end.set(chosen.end);
                show_gradient_fields(window, &chosen);
                repaint(window, &GRAD_SHAPES.map(|(shape, _)| shape));
                repaint(window, &[GRAD_START, GRAD_END]);
            }
        }
        (PICTURE_PICK, 0) => choose_picture(window, state),
        (B_SCOPE | F_SCOPE, 1) => sync_scope(window, id),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(id: u16) -> &'static Control {
        CONTROLS.iter().find(|control| control.id == id).unwrap()
    }

    /// Hangul 2024's dialog is 557 x 774 with its title bar; its controls sit where its
    /// accessibility tree put them (12-16), one pixel left and 31 up in the client area.
    #[test]
    fn the_dialog_is_hanguls_size_and_layout() {
        assert_eq!((LAYOUT.width + 2, LAYOUT.height + 31), (557, 774));
        let hangul = |x: i32, y: i32| [x - 1, y - 31];
        assert_eq!(control(SET).rect[..2], hangul(464, 42));
        assert_eq!(control(B_PARITY).rect[..2], hangul(45, 110));
        assert_eq!(control(KIND).rect, [72, 128, 127, 24]);
        assert_eq!(control(SIDES).rect, [230, 128, 162, 134]);
        assert_eq!(control(SIDE_ALL).rect[..2], hangul(399, 299));
        assert_eq!(control(PAPER).rect[..2], hangul(45, 354));
        assert_eq!(control(HEADER).rect[..2], hangul(45, 446));
        assert_eq!(control(B_PAGES + 1).rect[..2], hangul(114, 519));
        assert_eq!(control(B_SCOPE).rect, [85, 532, 150, 24]);
        assert_eq!(control(FILL_NONE).rect[..2], hangul(45, 159));
        assert_eq!(control(FILL_GRADIENT).rect[..2], hangul(45, 267));
        assert_eq!(control(PICTURE_ON).rect[..2], hangul(45, 471));
        assert_eq!(control(F_PAGES).rect[..2], hangul(45, 634));
        assert_eq!(control(AREA).rect, [308, 647, 91, 24]);
        assert_eq!(control(presets::COMBO).rect[..2], hangul(94, 728));
        assert_eq!(control(presets::CONFIGURE).rect[..2], hangul(406, 728));
        assert!(control(presets::CONFIGURE).enabled, "구성 works here, as Hangul's help lists this dialog");
        let mut ids: Vec<u16> = CONTROLS.iter().map(|control| control.id).filter(|id| *id != 0).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "control ids repeat");
        assert!(CONTROLS.iter().all(|control| control.id == 0 || tab_of(control.id).is_some()
            || matches!(control.id, SET | CANCEL | presets::COMBO | presets::CONFIGURE)));
    }

    /// The lists Hangul shows: 12 종류 from 없음, 16 굵기 from 0.1mm, 채울 영역 종이·쪽·테두리, and
    /// 적용 범위 문서 전체·새 구역으로 (현재 구역 first with several sections).
    #[test]
    fn lists_are_hanguls() {
        assert_eq!((LINE_KINDS[0], LINE_KINDS[1], LINE_KINDS[11]), ("없음", "실선", "얇고 굵고 얇은 삼중선"));
        assert_eq!((LINE_WIDTHS[0], LINE_WIDTHS[6], LINE_WIDTHS[15]), ("0.1mm", "0.4mm", "5mm"));
        assert_eq!(AREAS, ["종이", "쪽", "테두리"]);
        let names = |sections| scopes(sections).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names(1), ["문서 전체", "새 구역으로"]);
        assert_eq!(names(3), ["현재 구역", "문서 전체", "새 구역으로"]);
    }

    /// 그림 효과, 밝기, 대비 and 워터마크 효과 work beside 그림: 효과 없음·회색조·흑백 in stored order,
    /// and 워터마크 효과 is 밝기 70 and 대비 -50 (Hangul 2024 drew a picture stored so as its
    /// watermark on 12-17).
    #[test]
    fn picture_effects_are_live() {
        for id in [PICTURE_BRIGHT, PICTURE_EFFECT, PICTURE_CONTRAST, WATERMARK] {
            assert!(control(id).enabled, "{id} is greyed");
            assert_eq!(tab_of(id), Some(1));
        }
        assert_eq!(PICTURE_EFFECTS, ["효과 없음", "회색조", "흑백"]);
        assert_eq!(WATERMARK_LOOK, (70, -50));
    }

    /// 여백 shows 5.00 mm for Hangul's 1417 and keeps what Hangul stores for a typed 10 mm (2834).
    #[test]
    fn offsets_read_and_show_as_hanguls() {
        assert_eq!(mm_text(1417), "5.00");
        assert_eq!(parse_mm("10.00 mm"), Some(2834));
        assert_eq!(parse_mm("5.00"), Some(1417));
        assert_eq!(parse_mm("-1"), None);
        assert_eq!(parse_mm("abc"), None);
    }

    /// 대화 상자 설정: a saved set gives the setting back through the file text, without the
    /// document's picture; missing or wrong values keep what the dialog has.
    #[test]
    fn a_saved_set_gives_the_setting_back() {
        let mut setting = PageBorderSetting::default();
        setting.entries[0].lines = [PageBorderLine { kind: 8, width: 6, color: [0x12, 0x34, 0x56] }; 4];
        setting.entries[0].lines[3] = PageBorderLine::default();
        setting.entries[0].paper_based = true;
        setting.entries[0].offsets = [2834, 1417, 0, 100];
        setting.entries[0].fill = PageFill::Gradient(FIRST_GRADIENT);
        setting.entries[0].fill_area = 2;
        setting.entries[1].fill = PageFill::Colour { face: [255, 255, 0], pattern: Some((3, [0, 0, 255])) };
        setting.entries[1].header_inside = true;
        setting.entries[2].fill = PageFill::Colour { face: [0, 128, 0], pattern: None };
        setting.entries[2].picture = Some(PageFillPicture { mode: 5, bytes: vec![1, 2, 3], effect: 1, bright: 70, contrast: -50 });
        setting.border_pages = 1;
        setting.fill_pages = 2;
        let file = presets::format(&[(PRESETS.to_owned(), presets::Preset { name: "보고서".into(), values: preset_values(&setting) })]);
        let saved = &presets::parse(&file)[0].1.values;
        let start = PageBorderSetting::default();
        let restored = apply_preset_values(&start, saved);
        let mut wanted = setting.clone();
        wanted.entries[2].picture = None;
        assert_eq!(restored, wanted, "the picture stays the document's; the colour under it is kept");
        let mut broken = saved.clone();
        broken.retain(|(key, _)| !matches!(key.as_str(), "both.line.left" | "both.fill" | "border_pages"));
        presets::put(&mut broken, "both.line.left", "99,0,000000");
        presets::put(&mut broken, "both.fill", "gradient,FFFFFF");
        presets::put(&mut broken, "border_pages", 7);
        let kept = apply_preset_values(&start, &broken);
        assert_eq!(kept.entries[0].lines[0], PageBorderLine::default());
        assert_eq!(kept.entries[0].fill, PageFill::None);
        assert_eq!(kept.border_pages, 0);
    }
}
