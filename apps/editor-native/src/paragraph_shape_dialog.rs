//! Hangul 2024's 문단 모양 (paragraph shape) dialog, 기본 tab.

use std::cell::{Cell, RefCell};

use jueony_editor_native::{ParagraphAlignment, ParagraphBreaking, ParagraphOptions};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DEFAULT_CHARSET, DT_LEFT, DT_RIGHT, DT_CENTER, DT_WORDBREAK, DeleteObject, DrawTextW, FillRect,
    GetStockObject, HBRUSH, HGDIOBJ, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, DRAWITEMSTRUCT};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent,
    GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, MB_ICONWARNING, MessageBoxW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, GetDlgCtrlID, GetWindow, GW_CHILD, GW_HWNDNEXT, SW_HIDE, SW_SHOW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::{PCWSTR, w};

use crate::hangul_chrome::icons::Icon;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::preview::{ParagraphShape, ParagraphShapeTarget};

const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const ALIGN_FIRST: u16 = 950;
const LEFT: u16 = 960;
const RIGHT: u16 = 961;
const NORMAL: u16 = 962;
const INDENT: u16 = 963;
const HANGING: u16 = 964;
const FIRST_LINE: u16 = 965;
const LINE_MODE: u16 = 966;
const LINE: u16 = 967;
const GRID: u16 = 968;
const BEFORE: u16 = 969;
const AFTER: u16 = 970;
const KOREAN_BREAK: u16 = 971;
const ENGLISH_BREAK: u16 = 972;
const MIN_SPACE: u16 = 973;
const PREVIEW: u16 = 974;
/// The 확장 tab's controls (and the notice shown on tabs Jueony cannot edit yet) use 1100–1139.
const EXTENDED: u16 = 1100;
const KIND_FIRST: u16 = 1110;
const LEVEL: u16 = 1114;
const WIDOW_ORPHAN: u16 = 1120;
const KEEP_WITH_NEXT: u16 = 1121;
const KEEP_LINES: u16 = 1122;
const PAGE_BREAK_BEFORE: u16 = 1123;
const SINGLE_LINE: u16 = 1124;
const AUTO_SPACE_ENGLISH: u16 = 1125;
const AUTO_SPACE_NUMBER: u16 = 1126;
const FONT_LINE_HEIGHT: u16 = 1127;
const VERTICAL_ALIGN: u16 = 1128;
const UNAVAILABLE: u16 = 1139;
const VERTICAL_ALIGNMENTS: [&str; 4] = ["글꼴 기준", "위쪽", "가운데", "아래"];
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// 한글 단위 choices; index 0 is 어절 (`korean_by_word`). HWP stores 글자 as attr1 bit 7.
const KOREAN_UNITS: [&str; 2] = ["어절", "글자"];
/// 영어 단위 choices in the engine's order.
const ENGLISH_UNITS: [&str; 3] = ["단어", "하이픈", "글자"];

/// Hangul's alignment buttons, in order: 양쪽, 왼쪽, 가운데, 오른쪽, 배분, 나눔.
const ALIGNMENTS: [(ParagraphAlignment, Icon); 6] = [
    (ParagraphAlignment::Justify, Icon::AlignJustify),
    (ParagraphAlignment::Left, Icon::AlignLeft),
    (ParagraphAlignment::Center, Icon::AlignCenter),
    (ParagraphAlignment::Right, Icon::AlignRight),
    (ParagraphAlignment::Distribute, Icon::AlignDistribute),
    (ParagraphAlignment::Split, Icon::AlignSplit),
];

static LAYOUT: Layout = Layout { width: 551, height: 606, controls: &CONTROLS, decor: &[
    Decor::Tabs { x: 26, y: 11, labels: &["기본", "확장", "탭 설정", "테두리/배경"] },
    Decor::Frame([16, 40, 432, 516]),
    Decor::Frame([33, 421, 399, 118]),
] };

static CONTROLS: [Control; 67] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(576, 457);
    [
        c(APPLY, Kind::DefaultButton, [460, 11, 81, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [460, 46, 81, 28], "취소"),
        c(0, Kind::Section, [32, 58, 400, 16], "일반"),
        c(0, Kind::Label, [44, 84, 30, 23], "정렬"),
        c(ALIGN_FIRST, Kind::IconButton(Icon::AlignJustify), [87, 76, 40, 38], "양쪽 정렬"),
        c(ALIGN_FIRST + 1, Kind::IconButton(Icon::AlignLeft), [133, 76, 40, 38], "왼쪽 정렬"),
        c(ALIGN_FIRST + 2, Kind::IconButton(Icon::AlignCenter), [179, 76, 40, 38], "가운데 정렬"),
        c(ALIGN_FIRST + 3, Kind::IconButton(Icon::AlignRight), [225, 76, 40, 38], "오른쪽 정렬"),
        c(ALIGN_FIRST + 4, Kind::IconButton(Icon::AlignDistribute), [271, 76, 40, 38], "배분 정렬"),
        c(ALIGN_FIRST + 5, Kind::IconButton(Icon::AlignSplit), [317, 76, 40, 38], "나눔 정렬"),
        c(0, Kind::Section, [32, 126, 158, 16], "여백"),
        c(0, Kind::Section, [206, 126, 226, 16], "첫 줄"),
        c(0, Kind::Label, [44, 150, 38, 23], "왼쪽"),
        field(LEFT, [88, 153, 46, 18], "pt"),
        c(LEFT + SPIN, Kind::Spin, [161, 149, 15, 25], ""),
        c(0, Kind::Label, [44, 180, 38, 23], "오른쪽"),
        field(RIGHT, [88, 183, 46, 18], "pt"),
        c(RIGHT + SPIN, Kind::Spin, [161, 179, 15, 25], ""),
        c(NORMAL, Kind::Radio, [219, 148, 70, 20], "보통"),
        c(INDENT, Kind::Radio, [219, 173, 74, 20], "들여쓰기"),
        c(HANGING, Kind::Radio, [219, 198, 74, 20], "내어쓰기"),
        field(FIRST_LINE, [301, 187, 46, 18], "pt"),
        c(FIRST_LINE + SPIN, Kind::Spin, [374, 183, 15, 25], ""),
        c(0, Kind::Section, [32, 226, 400, 16], "간격"),
        c(0, Kind::Label, [44, 249, 42, 23], "줄 간격"),
        c(LINE_MODE, Kind::Combo, [87, 249, 134, 23], ""),
        field(LINE, [91, 282, 46, 18], "%"),
        c(LINE + SPIN, Kind::Spin, [164, 278, 15, 25], ""),
        c(GRID, Kind::Check, [46, 307, 180, 20], "편집 용지의 줄 격자 사용"),
        c(0, Kind::Label, [243, 249, 48, 23], "문단 위"),
        field(BEFORE, [300, 252, 46, 18], "pt"),
        c(BEFORE + SPIN, Kind::Spin, [373, 248, 15, 25], ""),
        c(0, Kind::Label, [243, 279, 52, 23], "문단 아래"),
        field(AFTER, [300, 282, 46, 18], "pt"),
        c(AFTER + SPIN, Kind::Spin, [373, 278, 15, 25], ""),
        c(0, Kind::Section, [32, 336, 400, 16], "줄 나눔 기준"),
        c(0, Kind::Label, [44, 356, 50, 23], "한글 단위"),
        c(KOREAN_BREAK, Kind::Combo, [97, 356, 124, 23], ""),
        c(0, Kind::Label, [44, 387, 50, 23], "영어 단위"),
        c(ENGLISH_BREAK, Kind::Combo, [97, 387, 124, 23], ""),
        c(0, Kind::Label, [243, 356, 52, 23], "최소 공백"),
        field(MIN_SPACE, [300, 359, 46, 18], "%"),
        c(MIN_SPACE + SPIN, Kind::Spin, [373, 355, 15, 25], ""),
        c(EXTENDED, Kind::Section, [32, 58, 400, 16], "문단 종류"),
        off(KIND_FIRST, Kind::Radio, [44, 80, 60, 20], "없음"),
        off(KIND_FIRST + 1, Kind::Radio, [110, 80, 82, 20], "개요 문단"),
        off(KIND_FIRST + 2, Kind::Radio, [198, 80, 82, 20], "번호 문단"),
        off(KIND_FIRST + 3, Kind::Radio, [286, 80, 100, 20], "글머리표 문단"),
        c(EXTENDED + 1, Kind::Label, [44, 108, 30, 23], "수준"),
        off(LEVEL, Kind::Combo, [87, 108, 134, 23], ""),
        c(EXTENDED + 2, Kind::Section, [32, 146, 400, 16], "기타"),
        c(WIDOW_ORPHAN, Kind::Check, [44, 170, 186, 20], "외톨이줄 보호"),
        c(KEEP_WITH_NEXT, Kind::Check, [44, 194, 186, 20], "다음 문단과 함께"),
        c(KEEP_LINES, Kind::Check, [44, 218, 186, 20], "문단 보호"),
        c(PAGE_BREAK_BEFORE, Kind::Check, [44, 242, 186, 20], "문단 앞에서 항상 쪽 나눔"),
        c(SINGLE_LINE, Kind::Check, [236, 170, 196, 20], "한 줄로 입력"),
        c(AUTO_SPACE_ENGLISH, Kind::Check, [236, 194, 196, 20], "한글과 영어 간격을 자동 조절"),
        c(AUTO_SPACE_NUMBER, Kind::Check, [236, 218, 196, 20], "한글과 숫자 간격을 자동 조절"),
        c(FONT_LINE_HEIGHT, Kind::Check, [236, 242, 196, 20], "글꼴에 어울리는 줄 높이"),
        c(EXTENDED + 3, Kind::Section, [32, 280, 400, 16], "세로 정렬"),
        c(EXTENDED + 4, Kind::Label, [44, 304, 30, 23], "정렬"),
        c(VERTICAL_ALIGN, Kind::Combo, [87, 304, 134, 23], ""),
        c(UNAVAILABLE, Kind::Label, [44, 200, 380, 23], "이 탭의 설정은 아직 Jueony에서 바꿀 수 없습니다."),
        c(PREVIEW, Kind::OwnerStatic, [34, 422, 397, 116], ""),
        settings_label,
        settings_combo,
        settings_button,
    ]
};

struct State {
    target: ParagraphShapeTarget,
    alignment: Cell<ParagraphAlignment>,
    tab: Cell<usize>,
    result: RefCell<Option<ParagraphShape>>,
}

pub(crate) fn edit_paragraph_shape(owner: HWND, target: ParagraphShapeTarget) -> Option<ParagraphShape> {
    let state = State { alignment: Cell::new(target.shape.alignment), tab: Cell::new(0), target, result: RefCell::new(None) };
    let template = hd::template("문단 모양", &LAYOUT);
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

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn get_number(window: HWND, id: u16) -> Option<f64> {
    let control = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    let mut buffer = [0_u16; 32];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length]).trim().parse().ok()
}

fn points(units: i32) -> String {
    format!("{:.1}", f64::from(units) / 200.0)
}

fn units(points: f64) -> i32 {
    (points * 200.0).round() as i32
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }
        .is_ok_and(|control| unsafe { SendMessageW(control, BM_GETCHECK, None, None) }.0 == BST_CHECKED.0 as isize)
}

fn show_alignment(window: HWND, alignment: ParagraphAlignment) {
    for (index, (candidate, _)) in ALIGNMENTS.iter().enumerate() {
        hd::set_pressed(window, ALIGN_FIRST + index as u16, *candidate == alignment);
    }
    refresh_preview(window);
}

fn refresh_preview(window: HWND) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
    }
}

fn first_line_mode(window: HWND) {
    let normal = checked(window, NORMAL);
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(FIRST_LINE)) } {
        let _ = unsafe { EnableWindow(control, !normal) };
    }
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(FIRST_LINE + SPIN)) } {
        let _ = unsafe { EnableWindow(control, !normal) };
    }
}

fn set_check(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        unsafe { SendMessageW(control, BM_SETCHECK, Some(WPARAM(usize::from(on))), None) };
    }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

/// The 확장 checkboxes, in the order of their `ParagraphOptions` fields.
const OPTION_CHECKS: [u16; 8] = [
    WIDOW_ORPHAN, KEEP_WITH_NEXT, KEEP_LINES, PAGE_BREAK_BEFORE, SINGLE_LINE, AUTO_SPACE_ENGLISH, AUTO_SPACE_NUMBER,
    FONT_LINE_HEIGHT,
];

fn option_flags(options: &ParagraphOptions) -> [bool; 8] {
    [
        options.widow_orphan, options.keep_with_next, options.keep_lines, options.page_break_before,
        options.single_line, options.auto_space_korean_english, options.auto_space_korean_number,
        options.font_line_height,
    ]
}

fn show_options(window: HWND, options: Option<ParagraphOptions>) {
    let shown = options.unwrap_or(ParagraphOptions {
        kind: 0, level: 0, widow_orphan: false, keep_with_next: false, keep_lines: false, page_break_before: false,
        vertical_align: 0, font_line_height: false, single_line: false, auto_space_korean_english: false,
        auto_space_korean_number: false,
    });
    let kind = u16::from(shown.kind.min(3));
    let _ = unsafe { CheckRadioButton(window, i32::from(KIND_FIRST), i32::from(KIND_FIRST + 3), i32::from(KIND_FIRST + kind)) };
    let levels: Vec<String> = (1..=7).map(|level| format!("{level} 수준")).collect();
    let levels: Vec<&str> = levels.iter().map(String::as_str).collect();
    hd::fill_combo(window, LEVEL, &levels, usize::from(shown.level.min(6)));
    hd::fill_combo(window, VERTICAL_ALIGN, &VERTICAL_ALIGNMENTS, usize::from(shown.vertical_align.min(3)));
    for (id, on) in OPTION_CHECKS.into_iter().zip(option_flags(&shown)) {
        set_check(window, id, on);
        enable(window, id, options.is_some());
    }
    enable(window, VERTICAL_ALIGN, options.is_some());
}

fn read_options(window: HWND, options: Option<ParagraphOptions>) -> Option<ParagraphOptions> {
    let mut options = options?;
    let flags: Vec<bool> = OPTION_CHECKS.into_iter().map(|id| checked(window, id)).collect();
    options.widow_orphan = flags[0];
    options.keep_with_next = flags[1];
    options.keep_lines = flags[2];
    options.page_break_before = flags[3];
    options.single_line = flags[4];
    options.auto_space_korean_english = flags[5];
    options.auto_space_korean_number = flags[6];
    options.font_line_height = flags[7];
    options.vertical_align = hd::combo_selection(window, VERTICAL_ALIGN).map_or(options.vertical_align, |index| index.min(3) as u8);
    Some(options)
}

/// Shows the controls of tab `tab`: 0 기본, 1 확장; 탭 설정 and 테두리/배경 show a notice.
fn show_tab(window: HWND, tab: usize) {
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        let shared = matches!(id, APPLY | CANCEL | PREVIEW | 0x73F0 | 0x73F1) || (!(EXTENDED..=UNAVAILABLE).contains(&id) && {
            let mut buffer = [0_u16; 16];
            let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
            String::from_utf16_lossy(&buffer[..length]) == "대화 상자 설정"
        });
        if !shared {
            let page = match id {
                UNAVAILABLE => 2,
                EXTENDED..UNAVAILABLE => 1,
                _ => 0,
            };
            let visible = page == tab.min(2);
            let _ = unsafe { ShowWindow(control, if visible { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    hd::set_active_tab(window, tab);
}

fn initialize(window: HWND, state: &State) {
    let owner = unsafe { GetParent(window) }.ok();
    hd::place(window, owner, &LAYOUT);
    hd::fill_settings_row(window);
    hd::fill_combo(window, LINE_MODE, &["글자에 따라"], 0);
    let shape = state.target.shape;
    let breaking = shape.breaking.unwrap_or(ParagraphBreaking { korean_by_word: false, english: 0, minimum_space: 100, grid: true });
    hd::fill_combo(window, KOREAN_BREAK, &KOREAN_UNITS, usize::from(!breaking.korean_by_word));
    hd::fill_combo(window, ENGLISH_BREAK, &ENGLISH_UNITS, usize::from(breaking.english.min(2)));
    if shape.breaking.is_none() {
        for id in [GRID, KOREAN_BREAK, ENGLISH_BREAK, MIN_SPACE, MIN_SPACE + SPIN] {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { EnableWindow(control, false) };
            }
        }
    }
    let geometry = shape.geometry;
    set_text(window, LEFT, &points(geometry.margin_left));
    set_text(window, RIGHT, &points(geometry.margin_right));
    set_text(window, FIRST_LINE, &points(geometry.indent.abs()));
    let mode = match geometry.indent {
        0 => NORMAL,
        indent if indent > 0 => INDENT,
        _ => HANGING,
    };
    let _ = unsafe { CheckRadioButton(window, i32::from(NORMAL), i32::from(HANGING), i32::from(mode)) };
    set_text(window, LINE, &shape.line_spacing.to_string());
    set_text(window, BEFORE, &points(geometry.spacing_before));
    set_text(window, AFTER, &points(geometry.spacing_after));
    set_text(window, MIN_SPACE, &breaking.minimum_space.to_string());
    if let Ok(grid) = unsafe { GetDlgItem(Some(window), i32::from(GRID)) } {
        unsafe { SendMessageW(grid, BM_SETCHECK, Some(WPARAM(usize::from(breaking.grid))), None) };
    }
    show_options(window, shape.options);
    first_line_mode(window);
    show_alignment(window, shape.alignment);
    show_tab(window, 0);
}

fn read(window: HWND, state: &State) -> Result<ParagraphShape, &'static str> {
    let field = |id: u16, message: &'static str| get_number(window, id).filter(|value| (0.0..=1000.0).contains(value)).ok_or(message);
    let left = field(LEFT, "왼쪽 여백에 0 이상의 수를 입력하세요.")?;
    let right = field(RIGHT, "오른쪽 여백에 0 이상의 수를 입력하세요.")?;
    let first = field(FIRST_LINE, "첫 줄 값에 0 이상의 수를 입력하세요.")?;
    let before = field(BEFORE, "문단 위 간격에 0 이상의 수를 입력하세요.")?;
    let after = field(AFTER, "문단 아래 간격에 0 이상의 수를 입력하세요.")?;
    let line = get_number(window, LINE).filter(|value| (50.0..=500.0).contains(value))
        .ok_or("줄 간격에 50~500 사이의 수를 입력하세요.")?;
    let mut geometry = state.target.shape.geometry;
    geometry.margin_left = units(left);
    geometry.margin_right = units(right);
    geometry.indent = if checked(window, INDENT) { units(first) } else if checked(window, HANGING) { -units(first) } else { 0 };
    geometry.spacing_before = units(before);
    geometry.spacing_after = units(after);
    let breaking = match state.target.shape.breaking {
        Some(_) => {
            let minimum = get_number(window, MIN_SPACE).filter(|value| (25.0..=100.0).contains(value))
                .ok_or("최소 공백에 25~100 사이의 수를 입력하세요.")?;
            Some(ParagraphBreaking {
                korean_by_word: hd::combo_selection(window, KOREAN_BREAK) == Some(0),
                english: hd::combo_selection(window, ENGLISH_BREAK).map_or(0, |index| index.min(2) as u8),
                minimum_space: minimum.round() as u8,
                grid: checked(window, GRID),
            })
        }
        None => None,
    };
    Ok(ParagraphShape { alignment: state.alignment.get(), geometry, line_spacing: line.round() as i32, breaking,
        options: read_options(window, state.target.shape.options) })
}

fn draw_preview(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    let rect = item.rcItem;
    let hdc = item.hDC;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96);
    unsafe { FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0)) };
    let mut font = LOGFONTW { lfHeight: -((9 * dpi as i32) / 96), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
    for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    let handle = unsafe { CreateFontIndirectW(&font) };
    let old = unsafe { SelectObject(hdc, HGDIOBJ(handle.0)) };
    unsafe { SetBkMode(hdc, TRANSPARENT) };
    let scale = |value: i32| value * dpi as i32 / 96;
    let line = scale(11);
    let mut y = rect.top + scale(4);
    let width = rect.right - rect.left;
    let mut paragraph = |text: &str, colour: u32, align, indent: i32, y: &mut i32| unsafe {
        SetTextColor(hdc, COLORREF(colour));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut area = RECT { left: rect.left + scale(30) + indent, top: *y, right: rect.left + width - scale(4), bottom: *y + line * 3 };
        DrawTextW(hdc, &mut wide, &mut area, align | DT_WORDBREAK);
        *y += line * 2 + scale(2);
    };
    let previous = "이전 문단 이전 문단 이전 문단 이전 문단 이전 문단 이전 문단 이전 문단 이전 문단 이전 문단 이전 문단 이전 문단";
    paragraph(previous, 0x00B4_B4B4, DT_LEFT, 0, &mut y);
    let align = match state.alignment.get() {
        ParagraphAlignment::Center => DT_CENTER,
        ParagraphAlignment::Right => DT_RIGHT,
        _ => DT_LEFT,
    };
    let sample = "가나다라AaBbCc12345 가나다라AaBbCc12345 가나다라AaBbCc12345 가나다라AaBbCc12345 가나다라AaBbCc12345";
    paragraph(sample, 0x0022_2222, align, 0, &mut y);
    paragraph(sample, 0x0022_2222, align, 0, &mut y);
    let next = "이후 문단 이후 문단 이후 문단 이후 문단 이후 문단 이후 문단 이후 문단 이후 문단 이후 문단 이후 문단 이후 문단";
    paragraph(next, 0x00B4_B4B4, DT_LEFT, 0, &mut y);
    unsafe {
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        if let Some(state) = state(window) {
            initialize(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            draw_preview(window, item, state);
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
    let id = word.0 as u16;
    match id {
        CANCEL => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        APPLY => match read(window, state) {
            Ok(shape) => {
                *state.result.borrow_mut() = Some(shape);
                let _ = unsafe { EndDialog(window, APPLY as isize) };
            }
            Err(message) => {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("문단 모양"), MB_ICONWARNING) };
            }
        },
        NORMAL | INDENT | HANGING => first_line_mode(window),
        id if (ALIGN_FIRST..ALIGN_FIRST + 6).contains(&id) => {
            let alignment = ALIGNMENTS[usize::from(id - ALIGN_FIRST)].0;
            state.alignment.set(alignment);
            show_alignment(window, alignment);
        }
        _ => return 0,
    }
    1
}
