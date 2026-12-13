//! Hangul 2024's 프레젠테이션 설정 (도구 > 프레젠테이션 > 프레젠테이션 설정, and the dialog Ctrl+K,P
//! opens after 만듦), laid out as Hangul measures it (589 x 560 with its title bar): 배경 화면 (색,
//! 그러데이션, 그림 over them) and 화면 전환 (effect list with an animated 미리 보기, 효과음, 검은색 글자를
//! 흰색으로, 자동 시연 with 전환 시간), 적용 범위 on both tabs, and 설정, 취소 and 실행. The question
//! before it, 현재 문서에 설정된 프레젠테이션 구역이 없습니다, is [`ask_create`].

use std::cell::{Cell, RefCell};

use jueony_editor_native::{
    PRESENTATION_EFFECTS, Presentation, PresentationColor, PresentationFill, PresentationGradation, PresentationImage,
};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, HGDIOBJ, InvalidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked, ODS_DISABLED};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IDCANCEL,
    IDOK, KillTimer, LB_ADDSTRING, LB_GETCURSEL, LB_SETCURSEL, SW_HIDE, SW_SHOW, SendMessageW, SetTimer, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
    WM_TIMER,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::hangul_chrome::icons::Icon;

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const RUN: u16 = 3100;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const PREVIEW_TIMER: usize = 7;
/// CBN_SELCHANGE and LBN_SELCHANGE.
const SELECTION_CHANGED: u16 = 1;
/// BN_CLICKED.
const CLICKED: u16 = 0;

/// Each tab owns 200 control IDs from here: 3200 배경 화면, 3400 화면 전환.
const FIRST_TAB: u16 = 3200;
const TABS: [&str; 2] = ["배경 화면", "화면 전환"];

// 배경 화면
const COLOUR_ON: u16 = 3200;
const COLOUR: u16 = 3201;
const GRADIENT_ON: u16 = 3202;
const GRAD_START: u16 = 3204;
const GRAD_END: u16 = 3206;
const GRAD_PRESET: u16 = 3208;
/// 줄무늬, 원형, 사각형 and 원뿔, as Hangul lays them out; each holds the stored 형태 number.
const GRAD_SHAPES: [(u16, u8); 4] = [(3209, 1), (3210, 2), (3211, 4), (3212, 3)];
const GRAD_CENTER_X: u16 = 3214;
const GRAD_CENTER_Y: u16 = 3216;
const GRAD_ANGLE: u16 = 3218;
const GRAD_STEP: u16 = 3220;
const GRAD_STEP_CENTER: u16 = 3222;
const PICTURE_ON: u16 = 3230;
const PICTURE_FILE: u16 = 3232;
const PICTURE_PICK: u16 = 3233;
const PICTURE_EMBED: u16 = 3234;
const PICTURE_MODE: u16 = 3236;
const PICTURE_BRIGHT: u16 = 3238;
const PICTURE_EFFECT: u16 = 3240;
const PICTURE_CONTRAST: u16 = 3242;
const WATERMARK: u16 = 3243;
const BACKGROUND_SCOPE: u16 = 3245;
// 화면 전환
const EFFECT: u16 = 3402;
const PREVIEW: u16 = 3404;
const SOUND_ON: u16 = 3405;
const SOUND_FILE: u16 = 3407;
const SOUND_PICK: u16 = 3408;
const SOUND_EMBED: u16 = 3409;
const INVERT: u16 = 3411;
const AUTOSHOW: u16 = 3412;
const SHOW_TIME: u16 = 3414;
const TRANSITION_SCOPE: u16 = 3417;

/// A 유형 preset: 형태 (1 줄무늬, 2 원형, 4 사각형), 기울임, 가로 중심, 세로 중심, 시작 색 and 끝 색.
type Preset = (u8, i32, i32, i32, [u8; 3], [u8; 3]);

/// 유형, as Hangul 2024's 프레젠테이션 설정 lists it, with the values it stores for each (12-13: a
/// private Hangul applied every preset through the dialog and saved; all keep 번짐 정도 255 and
/// 번짐 중심 50). The last entry, 사용자 정의, keeps the fields.
const GRAD_PRESETS: [(&str, Option<Preset>); 18] = [
    ("클래식", Some((1, 0, 50, 0, [0x00, 0x00, 0xE1], [0x00, 0x00, 0x00]))),
    ("나르시스", Some((2, 0, 50, 0, [0xD7, 0xE6, 0x1A], [0x26, 0x26, 0x26]))),
    ("열광", Some((1, 0, 80, 40, [0xFE, 0xD1, 0x01], [0xFF, 0x00, 0x00]))),
    ("캐츠아이", Some((1, 325, 50, 50, [0xC0, 0xC0, 0xC0], [0x23, 0x23, 0x23]))),
    ("하늬바람", Some((2, 0, 0, 0, [0x00, 0xFF, 0xE1], [0x00, 0x00, 0x6C]))),
    ("노을 선", Some((1, 0, 0, 80, [0xE4, 0x85, 0x1B], [0x00, 0x00, 0x6C]))),
    ("카오스", Some((2, 0, 0, 50, [0x98, 0x62, 0x07], [0xFF, 0xFF, 0xCA]))),
    ("추락", Some((1, 125, 20, 50, [0x00, 0x00, 0xA0], [0xE1, 0xE1, 0xE1]))),
    ("천국과 지옥", Some((1, 90, 0, 0, [0xFF, 0x00, 0x00], [0x00, 0x00, 0xFF]))),
    ("물안개", Some((1, 0, 50, 50, [0x00, 0x7C, 0xF9], [0xFF, 0xFF, 0xFF]))),
    ("그리움", Some((4, 20, 50, 20, [0xE1, 0xE1, 0x00], [0x7B, 0x00, 0x3E]))),
    ("아마겟돈", Some((4, 30, 40, 20, [0x00, 0xFF, 0xE1], [0xC4, 0x00, 0x62]))),
    ("일출", Some((2, 0, 50, 90, [0xFF, 0xFF, 0x00], [0xFF, 0x00, 0x00]))),
    ("블랙홀", Some((2, 0, 50, 50, [0x00, 0x00, 0x00], [0xFF, 0xFF, 0xFF]))),
    ("새봄", Some((1, 15, 50, 50, [0x00, 0xFF, 0x00], [0xFF, 0x00, 0x80]))),
    ("가을 햇살", Some((2, 0, 85, 15, [0xFF, 0xFF, 0x00], [0x00, 0x00, 0xFF]))),
    ("사막의 빛", Some((4, 35, 80, 20, [0xFF, 0xFF, 0xE1], [0x95, 0x5B, 0x15]))),
    ("사용자 정의", None),
];
/// 번짐 정도 and 번짐 중심 every preset stores.
const PRESET_STEP: (i32, u8) = (255, 50);

/// The gradation Hangul fills in when 그러데이션 is first chosen (12-13): 줄무늬, 기울임 0, 가로 중심 50,
/// 세로 중심 0, from a pale blue to white, shown as 사용자 정의.
pub(crate) fn first_gradation() -> PresentationGradation {
    PresentationGradation {
        kind: 1, angle: 0, center_x: 50, center_y: 0, step: PRESET_STEP.0, step_center: PRESET_STEP.1,
        colors: vec![[0xD4, 0xE6, 0xF1], [0xFF, 0xFF, 0xFF]], alpha: 0,
    }
}
/// 채우기 유형, in stored order (0 바둑판식으로-모두 … 14 오른쪽 아래로).
const PICTURE_MODES: [&str; 15] = ["바둑판식으로-모두", "바둑판식으로-가로/위", "바둑판식으로-가로/아래", "바둑판식으로-세로/왼쪽",
    "바둑판식으로-세로/오른쪽", "크기에 맞추어", "가운데로", "가운데 위로", "가운데 아래로", "왼쪽 가운데로", "왼쪽 위로", "왼쪽 아래로",
    "오른쪽 가운데로", "오른쪽 위로", "오른쪽 아래로"];
/// 그림 효과, in stored order.
const PICTURE_EFFECTS: [&str; 3] = ["효과 없음", "회색조", "흑백"];
/// Hangul's 워터마크 효과 sets 밝기 and 대비 to these.
const WATERMARK_LOOK: (i8, i8) = (70, -50);

/// Where 설정 writes the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Document,
    /// 현재 구역: offered when the document has two or more sections.
    Section,
    /// 새 구역으로: split at the caret and write into the new section.
    NewSection,
}

impl Scope {
    fn name(self) -> &'static str {
        match self {
            Scope::Document => "문서 전체",
            Scope::Section => "현재 구역",
            Scope::NewSection => "새 구역으로",
        }
    }
}

/// The 적용 범위 list Hangul 2024 shows: 문서 전체 and 새 구역으로, with 현재 구역 between them once
/// the document has two or more sections. The first is the one shown.
pub(crate) fn offered_scopes(sections: usize, can_split: bool) -> Vec<Scope> {
    let mut offered = vec![Scope::Document];
    if sections > 1 {
        offered.push(Scope::Section);
    }
    if can_split {
        offered.push(Scope::NewSection);
    }
    offered
}

/// What the dialog opens with.
pub(crate) struct Start {
    pub(crate) value: Presentation,
    /// The name shown for a picture or sound already in the document.
    pub(crate) picture_name: Option<String>,
    pub(crate) sound_name: Option<String>,
    pub(crate) offered: Vec<Scope>,
}

/// What 설정 or 실행 returns.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) value: Presentation,
    pub(crate) scope: Scope,
    /// A newly chosen picture file's bytes and extension ("png", "jpg").
    pub(crate) picture: Option<(Vec<u8>, String)>,
    /// A newly chosen WAV file's bytes.
    pub(crate) sound: Option<Vec<u8>>,
    /// 실행 rather than 설정.
    pub(crate) run: bool,
}

static LAYOUT: Layout = Layout {
    width: 587,
    height: 529,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 14, labels: &TABS },
        Decor::Frame([16, 40, 468, 434]),
        // 배경 화면 only: the rule after 그림.
        Decor::Rule([88, 276, 380]),
    ],
};

const fn off_field(id: u16, rect: [i32; 4], unit: &'static str) -> Control {
    Control { id, kind: Kind::Field, rect, text: "", enabled: false, unit }
}

static CONTROLS: [Control; 71] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(483, 493);
    [
        c(SET, Kind::DefaultButton, [496, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [496, 45, 80, 28], "취소"),
        c(RUN, Kind::Button, [496, 93, 80, 28], "실행(&R)"),
        // 배경 화면
        c(COLOUR_ON, Kind::Radio, [33, 57, 38, 24], "색"),
        c(GRADIENT_ON, Kind::Radio, [33, 87, 90, 18], "그러데이션"),
        c(COLOUR, Kind::OwnerButton, [75, 57, 87, 24], "색"),
        c(3203, Kind::Label, [52, 110, 40, 24], "시작 색"),
        c(GRAD_START, Kind::OwnerButton, [96, 110, 89, 24], "시작 색"),
        c(3205, Kind::Label, [192, 110, 30, 24], "끝 색"),
        c(GRAD_END, Kind::OwnerButton, [224, 110, 89, 24], "끝 색"),
        c(3207, Kind::Label, [52, 140, 24, 24], "유형"),
        c(GRAD_PRESET, Kind::List, [82, 139, 160, 112], ""),
        c(3209, Kind::OwnerButton, [249, 162, 30, 30], "줄무늬"),
        c(3210, Kind::OwnerButton, [285, 162, 30, 30], "원형"),
        c(3211, Kind::OwnerButton, [249, 199, 30, 30], "사각형"),
        c(3212, Kind::OwnerButton, [285, 199, 30, 30], "원뿔"),
        c(3213, Kind::Label, [320, 110, 50, 24], "가로 중심"),
        field(GRAD_CENTER_X, [372, 113, 66, 18], "%"),
        c(GRAD_CENTER_X + SPIN, Kind::Spin, [445, 109, 15, 25], ""),
        c(3215, Kind::Label, [320, 140, 50, 24], "세로 중심"),
        field(GRAD_CENTER_Y, [372, 143, 66, 18], "%"),
        c(GRAD_CENTER_Y + SPIN, Kind::Spin, [445, 139, 15, 25], ""),
        c(3217, Kind::Label, [320, 170, 50, 24], "기울임"),
        field(GRAD_ANGLE, [372, 173, 66, 18], ""),
        c(GRAD_ANGLE + SPIN, Kind::Spin, [445, 169, 15, 25], ""),
        c(3219, Kind::Label, [320, 199, 50, 24], "번짐 정도"),
        field(GRAD_STEP, [372, 202, 66, 18], ""),
        c(GRAD_STEP + SPIN, Kind::Spin, [445, 198, 15, 25], ""),
        c(3221, Kind::Label, [320, 229, 50, 24], "번짐 중심"),
        field(GRAD_STEP_CENTER, [372, 232, 66, 18], ""),
        c(GRAD_STEP_CENTER + SPIN, Kind::Spin, [445, 228, 15, 25], ""),
        c(PICTURE_ON, Kind::Check, [33, 261, 52, 28], "그림"),
        c(3231, Kind::Label, [45, 292, 52, 24], "그림 파일"),
        c(PICTURE_FILE, Kind::Combo, [109, 292, 316, 24], ""),
        c(PICTURE_PICK, Kind::IconButton(Icon::Open), [431, 292, 24, 24], ""),
        off(PICTURE_EMBED, Kind::Check, [109, 322, 90, 18], "문서에 포함"),
        c(3235, Kind::Label, [45, 346, 60, 24], "채우기 유형"),
        c(PICTURE_MODE, Kind::Combo, [109, 346, 221, 24], ""),
        c(3237, Kind::Label, [336, 346, 24, 24], "밝기"),
        field(PICTURE_BRIGHT, [364, 349, 66, 18], "%"),
        c(PICTURE_BRIGHT + SPIN, Kind::Spin, [437, 345, 15, 25], ""),
        c(3239, Kind::Label, [45, 376, 52, 24], "그림 효과"),
        c(PICTURE_EFFECT, Kind::Combo, [109, 376, 221, 24], ""),
        c(3241, Kind::Label, [336, 376, 24, 24], "대비"),
        field(PICTURE_CONTRAST, [364, 379, 66, 18], "%"),
        c(PICTURE_CONTRAST + SPIN, Kind::Spin, [437, 375, 15, 25], ""),
        c(WATERMARK, Kind::Check, [109, 406, 110, 18], "워터마크 효과"),
        c(3244, Kind::Label, [33, 433, 50, 24], "적용 범위"),
        c(BACKGROUND_SCOPE, Kind::Combo, [86, 433, 100, 24], ""),
        // 화면 전환
        c(3400, Kind::Section, [33, 56, 435, 16], "화면 전환"),
        c(3401, Kind::Label, [45, 79, 24, 24], "효과"),
        c(EFFECT, Kind::List, [42, 106, 208, 140], ""),
        c(3403, Kind::Label, [253, 79, 50, 24], "미리 보기"),
        c(PREVIEW, Kind::OwnerStatic, [253, 109, 202, 134], ""),
        c(SOUND_ON, Kind::Check, [33, 252, 66, 18], "효과음"),
        c(3406, Kind::Label, [53, 273, 50, 24], "소리 파일"),
        c(SOUND_FILE, Kind::Combo, [106, 273, 328, 24], ""),
        c(SOUND_PICK, Kind::IconButton(Icon::Open), [440, 273, 24, 24], ""),
        off(SOUND_EMBED, Kind::Check, [106, 303, 90, 18], "문서에 포함"),
        c(3410, Kind::Section, [33, 329, 435, 16], "선택 사항"),
        c(INVERT, Kind::Check, [45, 352, 220, 18], "검은색 글자를 흰색으로"),
        c(AUTOSHOW, Kind::Check, [45, 376, 84, 18], "자동 시연"),
        c(3413, Kind::Label, [65, 397, 50, 24], "전환 시간"),
        off_field(SHOW_TIME, [118, 400, 66, 18], ""),
        Control { id: SHOW_TIME + SPIN, kind: Kind::Spin, rect: [191, 396, 15, 25], text: "", enabled: false, unit: "" },
        c(3415, Kind::Label, [215, 397, 14, 24], "초"),
        c(3416, Kind::Label, [45, 430, 50, 24], "적용 범위"),
        c(TRANSITION_SCOPE, Kind::Combo, [98, 430, 100, 24], ""),
        settings_label, settings_combo, settings_button,
    ]
};

fn tab_of(id: u16) -> Option<usize> {
    (FIRST_TAB..FIRST_TAB + 400).contains(&id).then(|| usize::from((id - FIRST_TAB) / 200))
}

struct State {
    start: Start,
    tab: Cell<usize>,
    colour: Cell<[u8; 3]>,
    gradient_start: Cell<[u8; 3]>,
    gradient_end: Cell<[u8; 3]>,
    gradient_kind: Cell<u8>,
    picture: RefCell<Option<(Vec<u8>, String)>>,
    sound: RefCell<Option<Vec<u8>>>,
    /// The effect the 미리 보기 animates and its progress in steps.
    preview_step: Cell<u32>,
    result: RefCell<Option<Choice>>,
}

/// Shows 프레젠테이션 설정 over `start`; returns the choice on 설정 or 실행.
pub(crate) fn show(owner: HWND, start: Start) -> Option<Choice> {
    let fill = &start.value.fill;
    let gradient = fill.gradation.clone().unwrap_or_else(first_gradation);
    let state = State {
        tab: Cell::new(0),
        colour: Cell::new(fill.color.map_or([255, 255, 255], |colour| colour.face)),
        gradient_start: Cell::new(gradient.colors.first().copied().unwrap_or([255, 255, 255])),
        gradient_end: Cell::new(gradient.colors.last().copied().unwrap_or([255, 255, 255])),
        gradient_kind: Cell::new(gradient.kind),
        picture: RefCell::new(None),
        sound: RefCell::new(None),
        preview_step: Cell::new(0),
        result: RefCell::new(None),
        start,
    };
    let template = hd::template("프레젠테이션 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn ticked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == 1 }
}

fn enable(window: HWND, ids: &[u16], on: bool) {
    for id in ids {
        for id in [*id, *id + SPIN] {
            if let Some(control) = item(window, id) {
                let _ = unsafe { EnableWindow(control, on) };
            }
        }
    }
}

fn repaint(window: HWND, ids: &[u16]) {
    for id in ids {
        if let Some(control) = item(window, *id) {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
}

fn fill_list(window: HWND, id: u16, entries: &[&str], selected: usize) {
    let Some(list) = item(window, id) else { return };
    for entry in entries {
        let wide: Vec<u16> = entry.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(selected)), None) };
}

fn list_selection(window: HWND, id: u16) -> Option<usize> {
    let list = item(window, id)?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn set_combo(window: HWND, id: u16, entries: &[&str], selected: usize) {
    const CB_RESETCONTENT: u32 = 0x014B;
    if let Some(combo) = item(window, id) {
        unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    hd::fill_combo(window, id, entries, selected);
}

fn show_tab(window: HWND, tab: usize) {
    for control in &CONTROLS {
        let Some(owner) = tab_of(control.id) else { continue };
        if let Some(child) = item(window, control.id) {
            let _ = unsafe { ShowWindow(child, if owner == tab { SW_SHOW } else { SW_HIDE }) };
        }
    }
    let _ = unsafe { InvalidateRect(Some(window), None, true) };
}

/// The 유형 entry matching a gradation, or 사용자 정의 (Hangul shows the preset again when the stored
/// values are its own).
pub(crate) fn preset_of(gradation: &PresentationGradation) -> usize {
    GRAD_PRESETS.iter().position(|(_, values)| {
        values.is_some_and(|(kind, angle, center_x, center_y, start, end)| {
            (kind, angle, center_x, center_y) == (gradation.kind, gradation.angle, gradation.center_x, gradation.center_y)
                && gradation.colors == [start, end] && (gradation.step, gradation.step_center) == PRESET_STEP
        })
    }).unwrap_or(GRAD_PRESETS.len() - 1)
}

/// The gradation a preset stores, keeping `alpha`; `None` for 사용자 정의.
pub(crate) fn preset_gradation(index: usize, alpha: u8) -> Option<PresentationGradation> {
    let (kind, angle, center_x, center_y, start, end) = GRAD_PRESETS.get(index)?.1?;
    Some(PresentationGradation {
        kind, angle, center_x, center_y, step: PRESET_STEP.0, step_center: PRESET_STEP.1, colors: vec![start, end], alpha,
    })
}

/// A whole number in `range` from a typed field (a trailing % is allowed).
pub(crate) fn parse_number(text: &str, range: std::ops::RangeInclusive<i32>) -> Option<i32> {
    text.trim().trim_end_matches('%').trim().parse::<i32>().ok().filter(|value| range.contains(value))
}

/// 전환 시간 as Hangul accepts it: 1 to 600 seconds.
pub(crate) fn parse_show_time(text: &str) -> Option<u32> {
    parse_number(text, 1..=600).map(|value| value as u32)
}

fn fill(window: HWND, state: &State) {
    let value = &state.start.value;
    let fill = &value.fill;
    let colour = if fill.gradation.is_some() { GRADIENT_ON } else { COLOUR_ON };
    let _ = unsafe { CheckRadioButton(window, i32::from(COLOUR_ON), i32::from(GRADIENT_ON), i32::from(colour)) };
    let gradation = fill.gradation.clone().unwrap_or_else(first_gradation);
    fill_list(window, GRAD_PRESET, &GRAD_PRESETS.map(|(name, _)| name), preset_of(&gradation));
    for (id, number) in [
        (GRAD_CENTER_X, gradation.center_x), (GRAD_CENTER_Y, gradation.center_y), (GRAD_ANGLE, gradation.angle),
        (GRAD_STEP, gradation.step), (GRAD_STEP_CENTER, i32::from(gradation.step_center)),
    ] {
        set_text(window, id, &number.to_string());
    }
    let image = fill.image;
    tick(window, PICTURE_ON, image.is_some());
    tick(window, PICTURE_EMBED, true);
    match &state.start.picture_name {
        Some(name) if image.is_some() => set_combo(window, PICTURE_FILE, &[name.as_str()], 0),
        _ => set_combo(window, PICTURE_FILE, &[], 0),
    }
    let image_shown = image.unwrap_or(PresentationImage { asset: 0, mode: 5, bright: 0, contrast: 0, effect: 0, alpha: 0 });
    hd::fill_combo(window, PICTURE_MODE, &PICTURE_MODES, usize::from(image_shown.mode).min(PICTURE_MODES.len() - 1));
    hd::fill_combo(window, PICTURE_EFFECT, &PICTURE_EFFECTS, usize::from(image_shown.effect).min(PICTURE_EFFECTS.len() - 1));
    set_text(window, PICTURE_BRIGHT, &image_shown.bright.to_string());
    set_text(window, PICTURE_CONTRAST, &image_shown.contrast.to_string());
    tick(window, WATERMARK, (image_shown.bright, image_shown.contrast) == WATERMARK_LOOK);

    fill_list(window, EFFECT, &PRESENTATION_EFFECTS, usize::from(value.effect).min(PRESENTATION_EFFECTS.len() - 1));
    tick(window, SOUND_ON, value.sound != 0);
    tick(window, SOUND_EMBED, true);
    match &state.start.sound_name {
        Some(name) if value.sound != 0 => set_combo(window, SOUND_FILE, &[name.as_str()], 0),
        _ => set_combo(window, SOUND_FILE, &[], 0),
    }
    tick(window, INVERT, value.invert_text);
    tick(window, AUTOSHOW, value.autoshow);
    let seconds = if value.autoshow && (1..=600).contains(&value.show_time) { value.show_time } else { 1 };
    set_text(window, SHOW_TIME, &seconds.to_string());
    let scopes: Vec<&str> = state.start.offered.iter().map(|scope| scope.name()).collect();
    hd::fill_combo(window, BACKGROUND_SCOPE, &scopes, 0);
    hd::fill_combo(window, TRANSITION_SCOPE, &scopes, 0);
    refresh(window);
}

/// Greys what the 색, 그러데이션, 그림, 효과음 and 자동 시연 choices leave unused.
fn refresh(window: HWND) {
    let gradient = ticked(window, GRADIENT_ON);
    enable(window, &[COLOUR], !gradient);
    enable(window, &[GRAD_START, GRAD_END, GRAD_PRESET, 3209, 3210, 3211, 3212, GRAD_CENTER_X, GRAD_CENTER_Y, GRAD_ANGLE,
        GRAD_STEP, GRAD_STEP_CENTER], gradient);
    let picture = ticked(window, PICTURE_ON);
    enable(window, &[PICTURE_FILE, PICTURE_PICK, PICTURE_MODE, PICTURE_EFFECT, WATERMARK], picture);
    let watermark = ticked(window, WATERMARK);
    enable(window, &[PICTURE_BRIGHT, PICTURE_CONTRAST], picture && !watermark);
    let sound = ticked(window, SOUND_ON);
    enable(window, &[SOUND_FILE, SOUND_PICK], sound);
    enable(window, &[SHOW_TIME], ticked(window, AUTOSHOW));
    repaint(window, &[COLOUR, GRAD_START, GRAD_END, 3209, 3210, 3211, 3212]);
}

fn colour_ref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

fn draw(item: &DRAWITEMSTRUCT, state: &State) {
    let id = item.CtlID as u16;
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    if id == PREVIEW {
        return draw_preview(item, state);
    }
    unsafe {
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(item.hDC, &item.rcItem, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
        let selected = GRAD_SHAPES.iter().any(|&(shape, kind)| shape == id && kind == state.gradient_kind.get());
        if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
            if selected && !disabled {
                let inner = RECT { left: item.rcItem.left + 1, top: item.rcItem.top + 1, right: item.rcItem.right - 1, bottom: item.rcItem.bottom - 1 };
                let tint = CreateSolidBrush(COLORREF(0x00FF_EFE0));
                FillRect(item.hDC, &inner, tint);
                let _ = DeleteObject(HGDIOBJ(tint.0));
            }
            crate::table_property_dialog::draw_gradient_shape(item.hDC, item.rcItem, kind, disabled);
        } else {
            // A colour swatch with the drop-down arrow Hangul draws at its right.
            let colour = match id {
                GRAD_START => state.gradient_start.get(),
                GRAD_END => state.gradient_end.get(),
                _ => state.colour.get(),
            };
            let swatch = RECT { left: item.rcItem.left + 3, top: item.rcItem.top + 3, right: item.rcItem.right - 18, bottom: item.rcItem.bottom - 3 };
            let fill = CreateSolidBrush(if disabled { COLORREF(0x00E1_E1E1) } else { colour_ref(colour) });
            FillRect(item.hDC, &swatch, fill);
            let _ = DeleteObject(HGDIOBJ(fill.0));
            let ink = CreateSolidBrush(if disabled { COLORREF(0x00C0_C0C0) } else { COLORREF(0x0040_4040) });
            let (x, y) = (item.rcItem.right - 13, (item.rcItem.top + item.rcItem.bottom) / 2 - 2);
            for row in 0..4 {
                FillRect(item.hDC, &RECT { left: x + row, top: y + row, right: x + 8 - row, bottom: y + row + 1 }, ink);
            }
            let _ = DeleteObject(HGDIOBJ(ink.0));
        }
        let edge = CreateSolidBrush(if selected && !disabled { COLORREF(0x00D7_7800) } else { COLORREF(0x00AD_ADAD) });
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

/// Steps of the 미리 보기 animation: the effect runs over `PREVIEW_RUN` steps, then the result holds.
const PREVIEW_RUN: u32 = 25;
const PREVIEW_HOLD: u32 = 20;

/// 미리 보기: the chosen effect bringing a blue page over a white one, drawn with the show's geometry.
fn draw_preview(item: &DRAWITEMSTRUCT, state: &State) {
    let dc = item.hDC;
    let area = item.rcItem;
    let window = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(item.hwndItem) }.ok();
    let effect = window.and_then(|window| list_selection(window, EFFECT)).unwrap_or(0) as u8;
    let step = state.preview_step.get() % (PREVIEW_RUN + PREVIEW_HOLD);
    let progress = f64::from(step.min(PREVIEW_RUN)) / f64::from(PREVIEW_RUN);
    unsafe {
        let old = CreateSolidBrush(COLORREF(0x00F2_F2F2));
        FillRect(dc, &area, old);
        let _ = DeleteObject(HGDIOBJ(old.0));
        let new = CreateSolidBrush(COLORREF(0x00DC_A48E));
        // 임의로 선택 previews 상자형으로 펼치기, as one of the effects it picks.
        let effect = if effect == 19 { 5 } else { effect };
        let frame = crate::presentation::transition_frame(effect, if effect == 0 { 1.0 } else { progress }, area);
        for clip in &frame.clips {
            let moved = RECT {
                left: (area.left + frame.offset.0).max(clip.left), top: (area.top + frame.offset.1).max(clip.top),
                right: (area.right + frame.offset.0).min(clip.right), bottom: (area.bottom + frame.offset.1).min(clip.bottom),
            };
            if moved.right > moved.left && moved.bottom > moved.top {
                FillRect(dc, &moved, new);
            }
        }
        let _ = DeleteObject(HGDIOBJ(new.0));
        let edge = CreateSolidBrush(COLORREF(0x00D9_D9D9));
        FrameRect(dc, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

fn pick_under(window: HWND, id: u16) -> Option<[u8; 3]> {
    let button = item(window, id)?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(button, &mut rect) }.ok()?;
    crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom })
}

/// 그림 선택: a PNG or JPEG file; it ticks 그림 and shows the file's name.
fn choose_picture(window: HWND, state: &State) {
    let Ok(Some(path)) = crate::file_dialog::open_fill_picture(window) else { return };
    let Ok(bytes) = std::fs::read(&path) else { return };
    let extension = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else {
        return set_combo(window, PICTURE_FILE, &["PNG나 JPEG 그림만 넣을 수 있습니다."], 0);
    };
    *state.picture.borrow_mut() = Some((bytes, extension.to_owned()));
    let name = path.display().to_string();
    set_combo(window, PICTURE_FILE, &[name.as_str()], 0);
    tick(window, PICTURE_ON, true);
    refresh(window);
}

/// 효과음 선택: a WAV file; it ticks 효과음.
fn choose_sound(window: HWND, state: &State) {
    let Ok(Some(path)) = crate::file_dialog::open_presentation_sound(window) else { return };
    let Ok(bytes) = std::fs::read(&path) else { return };
    if !is_wave(&bytes) {
        return set_combo(window, SOUND_FILE, &["WAV 소리 파일만 넣을 수 있습니다."], 0);
    }
    *state.sound.borrow_mut() = Some(bytes);
    let name = path.display().to_string();
    set_combo(window, SOUND_FILE, &[name.as_str()], 0);
    tick(window, SOUND_ON, true);
    refresh(window);
}

/// A RIFF WAVE file of at most 10 MiB, as the document can hold.
pub(crate) fn is_wave(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && bytes.len() <= 10 << 20 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

/// Reads the dialog into a choice; on a bad field, focuses it (showing its tab) and returns `None`.
fn collect(window: HWND, state: &State, run: bool) -> Option<Choice> {
    let fail = |id: u16| -> Option<Choice> {
        if let Some(tab) = tab_of(id) {
            state.tab.set(tab);
            hd::set_active_tab(window, tab);
            show_tab(window, tab);
        }
        if let Some(control) = item(window, id) {
            let _ = unsafe { SetFocus(Some(control)) };
        }
        None
    };
    let start = &state.start.value;
    let mut value = start.clone();
    let gradient = ticked(window, GRADIENT_ON);
    let mut fill = PresentationFill::default();
    if gradient {
        let number = |id: u16, range| parse_number(&text(window, id), range);
        let Some(center_x) = number(GRAD_CENTER_X, 0..=100) else { return fail(GRAD_CENTER_X) };
        let Some(center_y) = number(GRAD_CENTER_Y, 0..=100) else { return fail(GRAD_CENTER_Y) };
        let Some(angle) = number(GRAD_ANGLE, 0..=359) else { return fail(GRAD_ANGLE) };
        let Some(step) = number(GRAD_STEP, 0..=255) else { return fail(GRAD_STEP) };
        let Some(step_center) = number(GRAD_STEP_CENTER, 0..=100) else { return fail(GRAD_STEP_CENTER) };
        let alpha = start.fill.gradation.as_ref().map_or(0, |g| g.alpha);
        fill.gradation = Some(PresentationGradation {
            kind: state.gradient_kind.get(), angle, center_x, center_y, step, step_center: step_center as u8,
            colors: vec![state.gradient_start.get(), state.gradient_end.get()], alpha,
        });
    } else {
        let stored = start.fill.color.filter(|colour| colour.face == state.colour.get());
        fill.color = Some(stored.unwrap_or(PresentationColor { face: state.colour.get(), hatch: [0, 0, 0], hatch_style: -1, alpha: 0 }));
    }
    let new_picture = state.picture.borrow().clone();
    if ticked(window, PICTURE_ON) {
        let asset = start.fill.image.map_or(0, |image| image.asset);
        if asset == 0 && new_picture.is_none() {
            return fail(PICTURE_PICK);
        }
        let (bright, contrast) = if ticked(window, WATERMARK) {
            WATERMARK_LOOK
        } else {
            let Some(bright) = parse_number(&text(window, PICTURE_BRIGHT), -100..=100) else { return fail(PICTURE_BRIGHT) };
            let Some(contrast) = parse_number(&text(window, PICTURE_CONTRAST), -100..=100) else { return fail(PICTURE_CONTRAST) };
            (bright as i8, contrast as i8)
        };
        fill.image = Some(PresentationImage {
            asset: if new_picture.is_some() { 0 } else { asset },
            mode: hd::combo_selection(window, PICTURE_MODE).unwrap_or(5) as u8,
            bright, contrast,
            effect: hd::combo_selection(window, PICTURE_EFFECT).unwrap_or(0) as u8,
            alpha: start.fill.image.map_or(0, |image| image.alpha),
        });
    }
    value.fill = fill;
    value.effect = list_selection(window, EFFECT).unwrap_or(0).min(19) as u8;
    let new_sound = state.sound.borrow().clone();
    if ticked(window, SOUND_ON) {
        if start.sound == 0 && new_sound.is_none() {
            return fail(SOUND_PICK);
        }
        value.sound = if new_sound.is_some() { 0 } else { start.sound };
    } else {
        value.sound = 0;
    }
    value.invert_text = ticked(window, INVERT);
    value.autoshow = ticked(window, AUTOSHOW);
    value.show_time = if value.autoshow {
        let Some(seconds) = parse_show_time(&text(window, SHOW_TIME)) else { return fail(SHOW_TIME) };
        seconds
    } else {
        u32::MAX
    };
    let scope = hd::combo_selection(window, if state.tab.get() == 0 { BACKGROUND_SCOPE } else { TRANSITION_SCOPE })
        .and_then(|index| state.start.offered.get(index).copied()).unwrap_or(Scope::Document);
    value.apply_to = match scope {
        Scope::Document => Some(0),
        Scope::NewSection => Some(1),
        Scope::Section => start.apply_to.or(Some(0)),
    };
    Some(Choice {
        value, scope,
        picture: new_picture.filter(|_| ticked(window, PICTURE_ON)),
        sound: new_sound.filter(|_| ticked(window, SOUND_ON)),
        run,
    })
}

/// Applies a 유형 preset: its colours, 형태 and number fields, as Hangul fills them in.
fn apply_preset(window: HWND, state: &State) {
    let Some(index) = list_selection(window, GRAD_PRESET) else { return };
    let Some(gradation) = preset_gradation(index, 0) else { return };
    state.gradient_kind.set(gradation.kind);
    state.gradient_start.set(gradation.colors[0]);
    state.gradient_end.set(gradation.colors[1]);
    for (id, number) in [
        (GRAD_ANGLE, gradation.angle), (GRAD_CENTER_X, gradation.center_x), (GRAD_CENTER_Y, gradation.center_y),
        (GRAD_STEP, gradation.step), (GRAD_STEP_CENTER, i32::from(gradation.step_center)),
    ] {
        set_text(window, id, &number.to_string());
    }
    repaint(window, &[GRAD_START, GRAD_END, 3209, 3210, 3211, 3212]);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::set_first_page_decor(window, 2);
        hd::fill_settings_row(window);
        if let Some(state) = state(window) {
            fill(window, state);
        }
        show_tab(window, 0);
        unsafe { SetTimer(Some(window), PREVIEW_TIMER, 40, None) };
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let drawn = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        let id = drawn.CtlID as u16;
        if id == PREVIEW || id == COLOUR || id == GRAD_START || id == GRAD_END || GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) {
            draw(drawn, state);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    let finish = |code: u16| {
        let _ = unsafe { KillTimer(Some(window), PREVIEW_TIMER) };
        let _ = unsafe { EndDialog(window, code as isize) };
    };
    match message {
        WM_CLOSE => {
            finish(CANCEL);
            return 1;
        }
        WM_TIMER if word.0 == PREVIEW_TIMER => {
            if state.tab.get() == 1 {
                state.preview_step.set(state.preview_step.get().wrapping_add(1));
                repaint(window, &[PREVIEW]);
            }
            return 1;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
                return 1;
            }
            return 0;
        }
        WM_COMMAND => {}
        _ => return 0,
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    match (id, code) {
        (CANCEL, CLICKED) => finish(CANCEL),
        (SET | RUN, CLICKED) => {
            let Some(choice) = collect(window, state, id == RUN) else { return 1 };
            *state.result.borrow_mut() = Some(choice);
            finish(SET);
        }
        (COLOUR_ON | GRADIENT_ON | PICTURE_ON | SOUND_ON | AUTOSHOW, CLICKED) => refresh(window),
        (WATERMARK, CLICKED) => {
            if ticked(window, WATERMARK) {
                set_text(window, PICTURE_BRIGHT, &WATERMARK_LOOK.0.to_string());
                set_text(window, PICTURE_CONTRAST, &WATERMARK_LOOK.1.to_string());
            }
            refresh(window);
        }
        (COLOUR, CLICKED) => {
            if let Some(colour) = pick_under(window, COLOUR) {
                state.colour.set(colour);
                repaint(window, &[COLOUR]);
            }
        }
        (GRAD_START | GRAD_END, CLICKED) => {
            if let Some(colour) = pick_under(window, id) {
                if id == GRAD_START { state.gradient_start.set(colour) } else { state.gradient_end.set(colour) }
                // Other colours are no preset's: 사용자 정의.
                if let Some(list) = item(window, GRAD_PRESET) {
                    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(GRAD_PRESETS.len() - 1)), None) };
                }
                repaint(window, &[id]);
            }
        }
        (shape, CLICKED) if GRAD_SHAPES.iter().any(|(button, _)| *button == shape) => {
            if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(button, _)| *button == shape) {
                state.gradient_kind.set(kind);
                if let Some(list) = item(window, GRAD_PRESET) {
                    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(GRAD_PRESETS.len() - 1)), None) };
                }
                repaint(window, &[3209, 3210, 3211, 3212]);
            }
        }
        (GRAD_PRESET, SELECTION_CHANGED) => apply_preset(window, state),
        (EFFECT, SELECTION_CHANGED) => {
            state.preview_step.set(0);
            repaint(window, &[PREVIEW]);
        }
        (PICTURE_PICK, CLICKED) => choose_picture(window, state),
        (SOUND_PICK, CLICKED) => choose_sound(window, state),
        (BACKGROUND_SCOPE | TRANSITION_SCOPE, SELECTION_CHANGED) => {
            // The two 적용 범위 lists are one choice.
            let other = if id == BACKGROUND_SCOPE { TRANSITION_SCOPE } else { BACKGROUND_SCOPE };
            if let (Some(index), Some(combo)) = (hd::combo_selection(window, id), item(window, other)) {
                const CB_SETCURSEL: u32 = 0x014E;
                unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None) };
            }
        }
        _ => return 0,
    }
    1
}

/// 현재 문서에 설정된 프레젠테이션 구역이 없습니다. 새로 구역을 만들까요? — 만듦 returns `true`.
pub(crate) fn ask_create(owner: HWND) -> bool {
    static ASK: Layout = Layout {
        width: 340,
        height: 120,
        controls: &[
            c(0x7480, Kind::Label, [24, 20, 300, 20], "현재 문서에 설정된 프레젠테이션 구역이 없습니다."),
            c(0x7481, Kind::Label, [24, 42, 300, 20], "새로 구역을 만들까요?"),
            c(IDOK.0 as u16, Kind::DefaultButton, [154, 80, 80, 28], "만듦"),
            c(IDCANCEL.0 as u16, Kind::Button, [242, 80, 80, 28], "취소"),
        ],
        decor: &[],
    };
    unsafe extern "system" fn ask_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
        if message == WM_INITDIALOG {
            let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
            hd::place(window, owner, &ASK);
            return 1;
        }
        if let Some(result) = hd::handle(window, message, word, parameter) {
            return result;
        }
        match message {
            WM_CLOSE => {
                let _ = unsafe { EndDialog(window, IDCANCEL.0 as isize) };
                1
            }
            WM_COMMAND if matches!(word.0 as u16 as i32, x if x == IDOK.0 || x == IDCANCEL.0) && (word.0 >> 16) as u16 == 0 => {
                let _ = unsafe { EndDialog(window, word.0 as u16 as isize) };
                1
            }
            _ => 0,
        }
    }
    let template = hd::template("프레젠테이션", &ASK);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return false };
    let chosen = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(ask_proc), LPARAM(0),
        )
    };
    chosen == IDOK.0 as isize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_follow_what_hangul_offers() {
        let names = |scopes: Vec<Scope>| scopes.into_iter().map(Scope::name).collect::<Vec<_>>();
        // Hangul 2024 on a one-section document (12-13 dump): 문서 전체, 새 구역으로.
        assert_eq!(names(offered_scopes(1, true)), ["문서 전체", "새 구역으로"]);
        assert_eq!(names(offered_scopes(3, true)), ["문서 전체", "현재 구역", "새 구역으로"]);
        assert_eq!(names(offered_scopes(1, false)), ["문서 전체"]);
    }

    #[test]
    fn the_effect_list_is_hangul_s_in_stored_order() {
        // 12-13 UI Automation dump of 화면 전환 > 효과, and the stored numbers Hangul read back.
        assert_eq!(PRESENTATION_EFFECTS.len(), 20);
        assert_eq!(PRESENTATION_EFFECTS[0], "(없음)");
        assert_eq!(PRESENTATION_EFFECTS[7], "왼쪽 블라인드");
        assert_eq!(PRESENTATION_EFFECTS[11], "수평 커튼 열기");
        assert_eq!(PRESENTATION_EFFECTS[19], "임의로 선택");
    }

    #[test]
    fn fields_take_hangul_s_ranges() {
        assert_eq!(parse_show_time("12"), Some(12));
        assert_eq!(parse_show_time("600"), Some(600));
        assert_eq!(parse_show_time("0"), None);
        assert_eq!(parse_show_time("601"), None);
        assert_eq!(parse_number("50 %", 0..=100), Some(50));
        assert_eq!(parse_number("-20", -100..=100), Some(-20));
        assert_eq!(parse_number("x", 0..=100), None);
    }

    #[test]
    fn presets_are_hangul_s_names_and_stored_values() {
        // 12-13: the list Hangul's dialog shows, in its order.
        let names: Vec<&str> = GRAD_PRESETS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["클래식", "나르시스", "열광", "캐츠아이", "하늬바람", "노을 선", "카오스", "추락", "천국과 지옥",
            "물안개", "그리움", "아마겟돈", "일출", "블랙홀", "새봄", "가을 햇살", "사막의 빛", "사용자 정의"]);
        // What Hangul saved for 새봄: <hc:gradation type="LINEAR" angle="15" centerX="50" centerY="50"
        // step="255" stepCenter="50"> from #00FF00 to #FF0080.
        let spring = preset_gradation(14, 0).unwrap();
        assert_eq!((spring.kind, spring.angle, spring.center_x, spring.center_y, spring.step, spring.step_center), (1, 15, 50, 50, 255, 50));
        assert_eq!(spring.colors, vec![[0x00, 0xFF, 0x00], [0xFF, 0x00, 0x80]]);
        // 나르시스 is RADIAL (원형), 사막의 빛 SQUARE (사각형).
        assert_eq!(preset_gradation(1, 0).unwrap().kind, 2);
        assert_eq!(preset_gradation(16, 0).unwrap().kind, 4);
        assert!(preset_gradation(17, 0).is_none(), "사용자 정의 keeps the fields");
        // Every preset is shown again for its own values; anything else is 사용자 정의.
        for index in 0..17 {
            assert_eq!(preset_of(&preset_gradation(index, 0).unwrap()), index);
        }
        let changed = PresentationGradation { colors: vec![[1, 2, 3], [0xFF, 0x00, 0x80]], ..spring };
        assert_eq!(GRAD_PRESETS[preset_of(&changed)].0, "사용자 정의");
        // Hangul's first gradation is no preset either.
        assert_eq!(GRAD_PRESETS[preset_of(&first_gradation())].0, "사용자 정의");
        assert_eq!(first_gradation().colors, vec![[0xD4, 0xE6, 0xF1], [0xFF, 0xFF, 0xFF]]);
    }

    #[test]
    fn only_riff_wave_files_are_sounds() {
        assert!(is_wave(b"RIFF\x04\x00\x00\x00WAVEfmt "));
        assert!(!is_wave(b"ID3\x03\x00\x00\x00\x00\x00\x00\x00\x00"));
    }

    #[test]
    fn spin_buttons_belong_to_their_field_s_tab() {
        assert_eq!(tab_of(GRAD_ANGLE + SPIN), Some(0));
        assert_eq!(tab_of(SHOW_TIME + SPIN), Some(1));
        assert_eq!(tab_of(EFFECT), Some(1));
        assert_eq!(tab_of(RUN), None);
    }
}
