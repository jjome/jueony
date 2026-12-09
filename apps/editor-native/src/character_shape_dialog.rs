//! Hangul 2024's 글자 모양 (character shape) dialog, 기본 tab.

use std::cell::RefCell;

use jueony_editor_native::BodyScript;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_BOTTOM, DT_LEFT, DT_SINGLELINE, DeleteObject,
    DrawTextW, FillRect, FrameRect, GetStockObject, HGDIOBJ, LOGFONTW, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::Controls::Dialogs::{CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_chrome::icons::Icon;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::preview::{CharacterShape, CharacterShapeTarget};

const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SIZE: u16 = 900;
const LANGUAGE: u16 = 902;
const FONT: u16 = 903;
const RELATIVE: u16 = 904;
const WIDTH: u16 = 905;
const POSITION: u16 = 906;
const SPACING: u16 = 907;
const BOLD: u16 = 910;
const ITALIC: u16 = 911;
const UNDERLINE: u16 = 912;
const STRIKE: u16 = 913;
const OUTLINE: u16 = 914;
const SHADOW: u16 = 915;
const EMBOSS: u16 = 916;
const ENGRAVE: u16 = 917;
const SUPER: u16 = 918;
const SUB: u16 = 919;
const PLAIN: u16 = 920;
const COLOR: u16 = 921;
const SHADE: u16 = 922;
const PREVIEW: u16 = 923;
/// The 확장 tab's controls use 1010–1048 (and its fields' spins at +SPIN); 1000–1007 are 기본 spins.
const EXT: u16 = 1030;
const SHADOW_KIND: u16 = 1010;
const SHADOW_X: u16 = 1013;
const SHADOW_Y: u16 = 1014;
const SHADOW_COLOUR: u16 = 1015;
const UNDER_POSITION: u16 = 1016;
const UNDER_SHAPE: u16 = 1017;
const UNDER_COLOUR: u16 = 1018;
const STRIKE_SHAPE: u16 = 1019;
const STRIKE_COLOUR: u16 = 1021;
const OUTLINE_KIND: u16 = 1024;
const EMPHASIS: u16 = 1026;
const KERNING: u16 = 1027;
const EXT_LAST: u16 = 1048;
/// The 테두리/배경 tab's controls use 1050–1069.
const DECO: u16 = 1050;
const BORDER_KIND: u16 = 1060;
const BORDER_COLOUR: u16 = 1061;
const FILL_KIND: u16 = 1062;
const FILL_COLOUR: u16 = 1063;
const DECO_LAST: u16 = 1069;
/// 테두리/배경: 굵기, the side box and buttons, 무늬 색 and 무늬 모양.
const BORDER_WIDTH: u16 = 1401;
const SIDES: u16 = 1402;
const SIDE_TOP: u16 = 1403;
const SIDE_BOTTOM: u16 = 1404;
const SIDE_LEFT: u16 = 1405;
const SIDE_RIGHT: u16 = 1406;
const SIDE_ALL: u16 = 1407;
const PATTERN_COLOUR: u16 = 1408;
const PATTERN_KIND: u16 = 1410;
/// 밑줄 and 취소선 모양 in their stored order.
const LINE_SHAPES: [&str; 11] = [
    "실선", "파선", "점선", "일점쇄선", "이점쇄선", "긴 파선", "원형 점선", "이중 실선", "얇고 굵은 이중선",
    "굵고 얇은 이중선", "얇고 굵고 얇은 삼중선",
];
const OUTLINES: [&str; 7] = ["없음", "실선", "점선", "굵은 실선", "파선", "일점쇄선", "이점쇄선"];
const EMPHASES: [&str; 7] = ["없음", "●", "○", "ˇ", "˜", "･", "˸"];
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const LANGUAGES: [&str; 8] = ["대표", "한글", "영문", "한자", "일어", "외국어", "기호", "사용자"];

static LAYOUT: Layout = Layout { width: 693, height: 528, controls: &CONTROLS, decor: &[
    Decor::Tabs { x: 26, y: 11, labels: &["기본", "확장", "테두리/배경"] },
    Decor::Frame([16, 40, 574, 444]),
    Decor::Frame([33, 333, 540, 134]),
] };

static CONTROLS: [Control; 94] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(494, 598);
    [
        c(APPLY, Kind::DefaultButton, [602, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [602, 46, 80, 28], "취소"),
        c(0, Kind::Label, [32, 58, 52, 23], "기준 크기"),
        field(SIZE, [91, 61, 44, 18], "pt"),
        c(SIZE + SPIN, Kind::Spin, [174, 57, 15, 25], ""),
        c(0, Kind::Section, [32, 88, 541, 16], "언어별 설정"),
        c(0, Kind::Label, [44, 109, 40, 23], "언어"),
        c(LANGUAGE, Kind::Combo, [97, 109, 92, 23], ""),
        c(0, Kind::Label, [208, 109, 28, 23], "글꼴"),
        c(FONT, Kind::Combo, [237, 109, 324, 23], ""),
        c(0, Kind::Label, [44, 140, 52, 23], "상대크기"),
        field(RELATIVE, [102, 143, 46, 18], "%"),
        c(RELATIVE + SPIN, Kind::Spin, [173, 139, 15, 25], ""),
        c(0, Kind::Label, [208, 140, 28, 23], "장평"),
        field(WIDTH, [242, 143, 46, 18], "%"),
        c(WIDTH + SPIN, Kind::Spin, [313, 139, 15, 25], ""),
        c(0, Kind::Label, [44, 170, 52, 23], "글자 위치"),
        field(POSITION, [102, 173, 46, 18], "%"),
        c(POSITION + SPIN, Kind::Spin, [173, 169, 15, 25], ""),
        c(0, Kind::Label, [208, 170, 28, 23], "자간"),
        field(SPACING, [242, 173, 46, 18], "%"),
        c(SPACING + SPIN, Kind::Spin, [313, 169, 15, 25], ""),
        c(0, Kind::Section, [32, 202, 541, 16], "속성"),
        c(BOLD, Kind::IconButton(Icon::Bold), [46, 225, 39, 39], "진하게"),
        c(ITALIC, Kind::IconButton(Icon::Italic), [91, 225, 39, 39], "기울임"),
        c(UNDERLINE, Kind::IconButton(Icon::Underline), [137, 225, 39, 39], "밑줄"),
        c(STRIKE, Kind::IconButton(Icon::Strike), [183, 225, 39, 39], "취소선"),
        c(OUTLINE, Kind::IconButton(Icon::OutlineGlyph), [229, 225, 39, 39], "외곽선"),
        c(SHADOW, Kind::IconButton(Icon::ShadowGlyph), [275, 225, 39, 39], "그림자"),
        c(EMBOSS, Kind::IconButton(Icon::EmbossGlyph), [321, 225, 39, 39], "양각"),
        c(ENGRAVE, Kind::IconButton(Icon::EngraveGlyph), [367, 225, 39, 39], "음각"),
        c(SUPER, Kind::IconButton(Icon::SuperBox), [417, 225, 39, 39], "위 첨자"),
        c(SUB, Kind::IconButton(Icon::SubBox), [463, 225, 39, 39], "아래 첨자"),
        c(PLAIN, Kind::IconButton(Icon::PlainGlyph), [513, 225, 39, 39], "보통 모양"),
        c(0, Kind::Label, [32, 270, 52, 23], "글자 색"),
        c(COLOR, Kind::OwnerButton, [89, 270, 88, 23], "글자 색"),
        c(0, Kind::Label, [32, 302, 52, 23], "음영 색"),
        c(SHADE, Kind::OwnerButton, [89, 302, 88, 23], "음영 색"),
        c(EXT, Kind::Section, [32, 58, 541, 16], "그림자"),
        c(SHADOW_KIND, Kind::Radio, [44, 80, 60, 20], "없음"),
        c(SHADOW_KIND + 1, Kind::Radio, [113, 80, 70, 20], "비연속"),
        c(SHADOW_KIND + 2, Kind::Radio, [193, 80, 60, 20], "연속"),
        c(EXT + 1, Kind::Label, [44, 108, 40, 23], "X 방향"),
        field(SHADOW_X, [88, 111, 44, 18], "%"),
        c(SHADOW_X + SPIN, Kind::Spin, [161, 107, 15, 25], ""),
        c(EXT + 3, Kind::Label, [193, 108, 14, 23], "색"),
        c(SHADOW_COLOUR, Kind::OwnerButton, [210, 108, 91, 23], "그림자 색"),
        c(EXT + 2, Kind::Label, [44, 138, 40, 23], "Y 방향"),
        field(SHADOW_Y, [88, 141, 44, 18], "%"),
        c(SHADOW_Y + SPIN, Kind::Spin, [161, 137, 15, 25], ""),
        c(EXT + 4, Kind::Section, [32, 167, 261, 16], "밑줄"),
        c(EXT + 5, Kind::Label, [44, 193, 26, 23], "위치"),
        c(UNDER_POSITION, Kind::Combo, [72, 193, 91, 23], ""),
        c(EXT + 6, Kind::Label, [44, 223, 26, 23], "모양"),
        c(UNDER_SHAPE, Kind::Combo, [72, 223, 91, 23], ""),
        c(EXT + 7, Kind::Label, [44, 253, 26, 23], "색"),
        c(UNDER_COLOUR, Kind::OwnerButton, [72, 253, 91, 23], "밑줄 색"),
        c(EXT + 8, Kind::Section, [312, 167, 261, 16], "취소선"),
        c(EXT + 9, Kind::Label, [324, 193, 26, 23], "모양"),
        c(STRIKE_SHAPE, Kind::Combo, [352, 193, 91, 23], ""),
        c(1020, Kind::Label, [324, 223, 26, 23], "색"),
        c(STRIKE_COLOUR, Kind::OwnerButton, [352, 223, 91, 23], "취소선 색"),
        c(1022, Kind::Section, [32, 282, 541, 16], "기타"),
        c(1023, Kind::Label, [44, 308, 38, 23], "외곽선"),
        c(OUTLINE_KIND, Kind::Combo, [83, 308, 91, 23], ""),
        c(1025, Kind::Label, [44, 338, 38, 23], "강조점"),
        c(EMPHASIS, Kind::Combo, [83, 338, 91, 23], ""),
        off(1028, Kind::Check, [312, 304, 170, 20], "글꼴에 어울리는 빈칸"),
        c(KERNING, Kind::Check, [312, 328, 100, 20], "커닝"),
        c(DECO, Kind::Section, [32, 58, 541, 16], "테두리"),
        c(DECO + 1, Kind::Label, [44, 81, 26, 20], "종류"),
        c(BORDER_KIND, Kind::Combo, [73, 79, 127, 23], ""),
        c(1400, Kind::Label, [44, 111, 26, 20], "굵기"),
        c(BORDER_WIDTH, Kind::Combo, [73, 109, 127, 23], ""),
        c(DECO + 2, Kind::Label, [44, 141, 26, 20], "색"),
        c(BORDER_COLOUR, Kind::OwnerButton, [73, 139, 127, 23], "테두리 색"),
        c(SIDES, Kind::OwnerStatic, [369, 79, 162, 134], ""),
        c(SIDE_TOP, Kind::Button, [537, 79, 24, 24], "▔"),
        c(SIDE_BOTTOM, Kind::Button, [537, 189, 24, 24], "▁"),
        c(SIDE_LEFT, Kind::Button, [369, 219, 24, 24], "▏"),
        c(SIDE_RIGHT, Kind::Button, [507, 219, 24, 24], "▕"),
        c(SIDE_ALL, Kind::Button, [537, 219, 24, 24], "□"),
        c(DECO + 3, Kind::Section, [32, 253, 541, 16], "배경"),
        c(DECO + 4, Kind::Label, [44, 276, 50, 20], "면 색"),
        c(FILL_KIND, Kind::Combo, [98, 274, 91, 23], ""),
        c(FILL_COLOUR, Kind::OwnerButton, [195, 274, 40, 23], "면 색"),
        c(DECO + 5, Kind::Label, [44, 306, 50, 20], "무늬 색"),
        c(PATTERN_COLOUR, Kind::OwnerButton, [98, 304, 91, 23], "무늬 색"),
        c(1409, Kind::Label, [44, 336, 52, 20], "무늬 모양"),
        c(PATTERN_KIND, Kind::Combo, [98, 334, 91, 23], ""),
        c(PREVIEW, Kind::OwnerStatic, [34, 334, 538, 132], ""),
        settings_label,
        settings_combo,
        settings_button,
    ]
};

struct State {
    target: CharacterShapeTarget,
    shape: RefCell<CharacterShape>,
    result: RefCell<Option<CharacterShape>>,
    /// The 언어 entry whose metrics the four fields show.
    shown: std::cell::Cell<usize>,
    tab: std::cell::Cell<usize>,
    /// The 테두리, 면 and 무늬 colours last chosen, kept while they are not used.
    border_colour: std::cell::Cell<[u8; 3]>,
    fill_colour: std::cell::Cell<[u8; 3]>,
    pattern_colour: std::cell::Cell<[u8; 3]>,
    /// 왼쪽, 오른쪽, 위, 아래 as the side buttons left them.
    sides: std::cell::Cell<[(u8, u8, [u8; 3]); 4]>,
}

/// Shows the dialog and returns the edited shape on 설정, or None on 취소.
pub(crate) fn edit_character_shape(owner: HWND, target: CharacterShapeTarget) -> Option<CharacterShape> {
    let frame = target.shape.decoration;
    let state = State {
        shape: RefCell::new(target.shape.clone()), target, result: RefCell::new(None),
        shown: std::cell::Cell::new(0), tab: std::cell::Cell::new(0),
        border_colour: std::cell::Cell::new(frame.and_then(|frame| frame.sides.iter().find(|side| side.0 != 0).map(|side| side.2)).unwrap_or([0, 0, 0])),
        fill_colour: std::cell::Cell::new(frame.and_then(|frame| frame.fill).unwrap_or([255, 255, 0])),
        pattern_colour: std::cell::Cell::new(frame.filter(|frame| frame.pattern.0 != 0).map_or([0, 0, 0], |frame| frame.pattern.1)),
        sides: std::cell::Cell::new(frame.map_or([NO_SIDE; 4], |frame| frame.sides)),
    };
    let template = hd::template("글자 모양", &LAYOUT);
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

fn get_text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn font_names(target: &CharacterShapeTarget, language: usize) -> Vec<String> {
    target.fonts.get(language).map(|fonts| fonts.iter().map(|(_, name)| name.clone()).collect()).unwrap_or_default()
}

/// Shows the 상대크기, 장평, 글자 위치 and 자간 of the 언어 entry; 대표 shows the Hangul slot.
fn show_metrics(window: HWND, state: &State, entry: usize) {
    let metrics = state.shape.borrow().metrics;
    let language = slot(entry);
    set_text(window, RELATIVE, &metrics.relative_sizes[language].to_string());
    set_text(window, WIDTH, &metrics.ratios[language].to_string());
    set_text(window, POSITION, &metrics.offsets[language].to_string());
    set_text(window, SPACING, &metrics.spacings[language].to_string());
    state.shown.set(entry);
}

/// Stores the four fields into the shown 언어 entry; 대표 sets every language, as in Hangul.
fn store_metrics(window: HWND, state: &State) -> Result<(), &'static str> {
    let read = |id: u16, range: std::ops::RangeInclusive<i32>, message: &'static str| {
        get_text(window, id).trim().parse::<i32>().ok().filter(|value| range.contains(value)).ok_or(message)
    };
    let relative = read(RELATIVE, 10..=250, "상대크기에 10~250 사이의 수를 입력하세요.")?;
    let width = read(WIDTH, 50..=200, "장평에 50~200 사이의 수를 입력하세요.")?;
    let position = read(POSITION, -100..=100, "글자 위치에 -100~100 사이의 수를 입력하세요.")?;
    let spacing = read(SPACING, -50..=50, "자간에 -50~50 사이의 수를 입력하세요.")?;
    let entry = state.shown.get();
    let mut shape = state.shape.borrow_mut();
    let shown = slot(entry);
    let unchanged = i32::from(shape.metrics.relative_sizes[shown]) == relative && i32::from(shape.metrics.ratios[shown]) == width
        && i32::from(shape.metrics.offsets[shown]) == position && i32::from(shape.metrics.spacings[shown]) == spacing;
    if unchanged {
        // Fields left as shown change nothing, so other languages keep their own values under 대표.
        return Ok(());
    }
    let slots: Vec<usize> = if entry == 0 { (0..7).collect() } else { vec![slot(entry)] };
    for language in slots {
        shape.metrics.relative_sizes[language] = relative as u8;
        shape.metrics.ratios[language] = width as u8;
        shape.metrics.offsets[language] = position as i8;
        shape.metrics.spacings[language] = spacing as i8;
    }
    Ok(())
}

/// The language slot shown for a 언어 entry: 대표 shows the Hangul slot.
fn slot(language_entry: usize) -> usize {
    language_entry.saturating_sub(1)
}

fn fill_fonts(window: HWND, state: &State) {
    const CB_RESETCONTENT: u32 = 0x014B;
    let entry = hd::combo_selection(window, LANGUAGE).unwrap_or(0);
    let language = slot(entry);
    let names = font_names(&state.target, language);
    let current = state.shape.borrow().fonts[language];
    let selected = state.target.fonts.get(language)
        .and_then(|fonts| fonts.iter().position(|(id, _)| *id == current)).unwrap_or(0);
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(FONT)) } {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    hd::fill_combo(window, FONT, &names, selected);
}

fn show_toggles(window: HWND, shape: &CharacterShape) {
    hd::set_pressed(window, BOLD, shape.bold);
    hd::set_pressed(window, ITALIC, shape.italic);
    hd::set_pressed(window, UNDERLINE, shape.underline);
    hd::set_pressed(window, STRIKE, shape.strike);
    select(window, UNDER_POSITION, usize::from(shape.underline));
    hd::set_pressed(window, SUPER, shape.script == BodyScript::Superscript);
    hd::set_pressed(window, SUB, shape.script == BodyScript::Subscript);
    for id in [COLOR, SHADE, PREVIEW] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
        }
    }
}

fn dialog_item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn select(window: HWND, id: u16, index: usize) {
    if let Some(combo) = dialog_item(window, id) {
        // CB_SETCURSEL
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, 0x014E, Some(WPARAM(index)), None) };
    }
}

/// Shows the 확장 values: the shadow radios, the list choices and the two 기본 tab toggles.
fn show_effects(window: HWND, shape: &CharacterShape) {
    let Some(effects) = shape.effects else { return };
    let kind = SHADOW_KIND + u16::from(effects.shadow.min(2));
    let _ = unsafe {
        windows::Win32::UI::Controls::CheckRadioButton(window, i32::from(SHADOW_KIND), i32::from(SHADOW_KIND + 2), i32::from(kind))
    };
    select(window, UNDER_POSITION, usize::from(shape.underline));
    select(window, UNDER_SHAPE, usize::from(effects.underline_shape.min(10)));
    select(window, STRIKE_SHAPE, usize::from(effects.strike_shape.min(10)));
    select(window, OUTLINE_KIND, usize::from(effects.outline.min(6)));
    select(window, EMPHASIS, usize::from(effects.emphasis.min(6)));
    hd::set_pressed(window, OUTLINE, effects.outline != 0);
    hd::set_pressed(window, SHADOW, effects.shadow != 0);
    hd::set_pressed(window, EMBOSS, effects.emboss);
    hd::set_pressed(window, ENGRAVE, effects.engrave);
    for id in [SHADOW_COLOUR, UNDER_COLOUR, STRIKE_COLOUR] {
        if let Some(control) = dialog_item(window, id) {
            let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
        }
    }
}

const NO_SIDE: (u8, u8, [u8; 3]) = (0, 0, [0, 0, 0]);

/// Fills the 테두리/배경 lists; they stay disabled where the text's border cannot be read.
fn initialize_decoration(window: HWND, state: &State) {
    use crate::paragraph_shape_dialog::{LINE_KINDS, LINE_WIDTHS, PATTERNS};
    let decoration = state.shape.borrow().decoration;
    let frame = decoration.unwrap_or(jueony_editor_native::CharacterFrame { sides: [NO_SIDE; 4], fill: None, pattern: (0, [0, 0, 0]) });
    // The line the side buttons draw starts as the text's first drawn side, or a thin solid one.
    let (kind, width, _) = frame.sides.iter().copied().find(|side| side.0 != 0).unwrap_or((1, 1, [0, 0, 0]));
    hd::fill_combo(window, BORDER_KIND, &LINE_KINDS, usize::from(kind.clamp(1, 11) - 1));
    hd::fill_combo(window, BORDER_WIDTH, &LINE_WIDTHS, usize::from(width.min(15)));
    hd::fill_combo(window, FILL_KIND, &["색 없음", "색 채우기"], usize::from(frame.fill.is_some()));
    hd::fill_combo(window, PATTERN_KIND, &PATTERNS, usize::from(frame.pattern.0.min(6)));
    if decoration.is_none() {
        for id in [
            BORDER_KIND, BORDER_WIDTH, BORDER_COLOUR, FILL_KIND, FILL_COLOUR, SIDE_TOP, SIDE_BOTTOM, SIDE_LEFT, SIDE_RIGHT,
            SIDE_ALL, PATTERN_COLOUR, PATTERN_KIND,
        ] {
            if let Some(control) = dialog_item(window, id) {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
            }
        }
    }
}

/// The line the side buttons put on: 종류, 굵기 and 색 as chosen.
fn pen(window: HWND, state: &State) -> (u8, u8, [u8; 3]) {
    let kind = hd::combo_selection(window, BORDER_KIND).map_or(1, |index| index as u8 + 1);
    let width = hd::combo_selection(window, BORDER_WIDTH).map_or(1, |index| index as u8);
    (kind, width, state.border_colour.get())
}

/// A side button: puts the chosen line on those sides, or takes it off when they all have it.
fn toggle_sides(window: HWND, state: &State, which: &[usize]) {
    let pen = pen(window, state);
    let mut sides = state.sides.get();
    let off = which.iter().all(|side| sides[*side] == pen);
    for side in which {
        sides[*side] = if off { NO_SIDE } else { pen };
    }
    state.sides.set(sides);
    read_decoration(window, state);
}

/// A new 종류, 굵기 or 색 goes onto every side drawn already.
fn pen_changed(window: HWND, state: &State) {
    let pen = pen(window, state);
    state.sides.set(state.sides.get().map(|side| if side.0 == 0 { side } else { pen }));
    read_decoration(window, state);
}

/// Copies the 테두리/배경 choices into the edited shape and redraws them.
fn read_decoration(window: HWND, state: &State) {
    {
        let mut shape = state.shape.borrow_mut();
        if shape.decoration.is_some() {
            let pattern = hd::combo_selection(window, PATTERN_KIND).map_or(0, |index| index.min(6) as u8);
            shape.decoration = Some(jueony_editor_native::CharacterFrame {
                sides: state.sides.get(),
                fill: (hd::combo_selection(window, FILL_KIND) == Some(1)).then(|| state.fill_colour.get()),
                pattern: (pattern, if pattern == 0 { [0, 0, 0] } else { state.pattern_colour.get() }),
            });
        }
    }
    for id in [SIDES, BORDER_COLOUR, FILL_COLOUR, PATTERN_COLOUR] {
        if let Some(control) = dialog_item(window, id) {
            let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
        }
    }
}

/// The box beside the side buttons: the sides as chosen.
fn draw_sides(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, WHITE_BRUSH};
    let area = item.rcItem;
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    unsafe {
        FillRect(item.hDC, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00D0_D0D0));
        FrameRect(item.hDC, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let inset = (16.0 * scale) as i32;
    let (left, top, right, bottom) = (area.left + inset, area.top + inset, area.right - inset, area.bottom - inset);
    let [west, east, north, south] = state.sides.get();
    let draw = crate::paragraph_shape_dialog::draw_side;
    draw(item.hDC, (left, top), (right, top), north, scale);
    draw(item.hDC, (left, bottom), (right, bottom), south, scale);
    draw(item.hDC, (left, top), (left, bottom), west, scale);
    draw(item.hDC, (right, top), (right, bottom), east, scale);
}

/// Opens the palette under a 테두리/배경 colour button.
fn pick_decoration_colour(window: HWND, state: &State, id: u16) {
    let Some(button) = dialog_item(window, id) else { return };
    let mut rect = RECT::default();
    if unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(button, &mut rect) }.is_err() {
        return;
    }
    let anchor = windows::Win32::Foundation::POINT { x: rect.left, y: rect.bottom };
    let Some(colour) = crate::color_palette::pick_colour(window, anchor) else { return };
    match id {
        BORDER_COLOUR => {
            state.border_colour.set(colour);
            pen_changed(window, state);
        }
        PATTERN_COLOUR => {
            state.pattern_colour.set(colour);
            read_decoration(window, state);
        }
        _ => {
            state.fill_colour.set(colour);
            // A colour chosen for 면 색 turns 색 채우기 on.
            select(window, FILL_KIND, 1);
            read_decoration(window, state);
        }
    }
}

fn initialize_effects(window: HWND, state: &State) {
    hd::fill_combo(window, UNDER_POSITION, &["없음", "아래쪽"], 0);
    hd::fill_combo(window, UNDER_SHAPE, &LINE_SHAPES, 0);
    hd::fill_combo(window, STRIKE_SHAPE, &LINE_SHAPES, 0);
    hd::fill_combo(window, OUTLINE_KIND, &OUTLINES, 0);
    hd::fill_combo(window, EMPHASIS, &EMPHASES, 0);
    let shape = state.shape.borrow();
    if shape.shade.is_none() {
        if let Some(control) = dialog_item(window, SHADE) {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
        }
    }
    match shape.effects {
        Some(effects) => {
            set_text(window, SHADOW_X, &effects.shadow_x.to_string());
            set_text(window, SHADOW_Y, &effects.shadow_y.to_string());
            if let Some(check) = dialog_item(window, KERNING) {
                // BM_SETCHECK
                unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(check, 0x00F1, Some(WPARAM(usize::from(effects.kerning))), None) };
            }
            show_effects(window, &shape);
        }
        None => {
            for id in (SHADOW_KIND..=KERNING).chain([SHADOW_X + SPIN, SHADOW_Y + SPIN, OUTLINE, SHADOW, EMBOSS, ENGRAVE]) {
                if let Some(control) = dialog_item(window, id) {
                    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
                }
            }
        }
    }
}

/// Reads the 확장 fields and the 커닝 box into the edited shape.
fn read_effects(window: HWND, state: &State) -> Result<(), &'static str> {
    let mut shape = state.shape.borrow_mut();
    let Some(effects) = shape.effects.as_mut() else { return Ok(()) };
    let read = |id: u16| get_text(window, id).trim().parse::<i8>().ok().filter(|value| (-100..=100).contains(value))
        .ok_or("그림자 방향에 -100~100 사이의 수를 입력하세요.");
    effects.shadow_x = read(SHADOW_X)?;
    effects.shadow_y = read(SHADOW_Y)?;
    // BM_GETCHECK
    effects.kerning = dialog_item(window, KERNING)
        .is_some_and(|check| unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(check, 0x00F0, None, None) }.0 == 1);
    Ok(())
}

/// Opens the palette under one of the 확장 colour buttons.
fn pick_effect_colour(window: HWND, state: &State, id: u16) {
    let Some(button) = dialog_item(window, id) else { return };
    let mut rect = RECT::default();
    if unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(button, &mut rect) }.is_err() {
        return;
    }
    let anchor = windows::Win32::Foundation::POINT { x: rect.left, y: rect.bottom };
    let Some(colour) = crate::color_palette::pick_colour(window, anchor) else { return };
    if id == SHADE {
        state.shape.borrow_mut().shade = Some(colour);
    } else if let Some(effects) = state.shape.borrow_mut().effects.as_mut() {
        match id {
            SHADOW_COLOUR => effects.shadow_color = colour,
            UNDER_COLOUR => effects.underline_color = colour,
            _ => effects.strike_color = colour,
        }
    }
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(button), None, true) };
}

/// Shows the controls of tab `tab`: 0 기본, 1 확장, 2 테두리/배경.
fn show_tab(window: HWND, tab: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetDlgCtrlID, GetWindow, SW_HIDE, SW_SHOW, ShowWindow};
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        let mut buffer = [0_u16; 16];
        let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
        let shared = matches!(id, APPLY | CANCEL | 0x73F0 | 0x73F1)
            || String::from_utf16_lossy(&buffer[..length]) == "대화 상자 설정";
        if !shared {
            let page = match id {
                DECO..=DECO_LAST | 1400..=1439 => 2,
                SHADOW_KIND..=EXT_LAST => 1,
                id if id == SHADOW_X + SPIN || id == SHADOW_Y + SPIN => 1,
                _ => 0,
            };
            let _ = unsafe { ShowWindow(control, if page == tab { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    // The preview is full height on 기본, shorter under 확장, and absent from 테두리/배경, as in Hangul.
    if let Ok(preview) = unsafe { GetDlgItem(Some(window), i32::from(PREVIEW)) } {
        let dpi = unsafe { GetDpiForWindow(window) } as i32;
        let (top, height) = if tab == 0 { (334, 132) } else { (367, 99) };
        let px = |value: i32| value * dpi.max(96) / 96;
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::MoveWindow(preview, px(34), px(top), px(538), px(height), true) };
        let _ = unsafe { ShowWindow(preview, if tab == 2 { SW_HIDE } else { SW_SHOW }) };
    }
    hd::set_active_tab(window, tab);
}

fn initialize(window: HWND, state: &State) {
    let owner = unsafe { GetParent(window) }.ok();
    hd::place(window, owner, &LAYOUT);
    hd::set_first_page_decor(window, 2);
    hd::fill_settings_row(window);
    hd::fill_combo(window, LANGUAGE, &LANGUAGES, 0);
    let shape = state.shape.borrow().clone();
    set_text(window, SIZE, &format!("{:.1}", f64::from(shape.size) / 100.0));
    show_metrics(window, state, 0);
    fill_fonts(window, state);
    show_toggles(window, &shape);
    initialize_effects(window, state);
    initialize_decoration(window, state);
    show_tab(window, 0);
}

/// Reads the size and font fields into the edited shape. Returns an error message when invalid.
fn read_fields(window: HWND, state: &State) -> Result<(), &'static str> {
    let size = get_text(window, SIZE).trim().parse::<f64>().map_err(|_| "기준 크기에 1~200 사이의 수를 입력하세요.")?;
    if !(1.0..=200.0).contains(&size) {
        return Err("기준 크기에 1~200 사이의 수를 입력하세요.");
    }
    store_metrics(window, state)?;
    read_effects(window, state)?;
    let mut shape = state.shape.borrow_mut();
    shape.size = (size * 100.0).round() as i32;
    let entry = hd::combo_selection(window, LANGUAGE).unwrap_or(0);
    if let Some(index) = hd::combo_selection(window, FONT) {
        let language = slot(entry);
        if let Some((_, name)) = state.target.fonts.get(language).and_then(|fonts| fonts.get(index)) {
            if entry == 0 {
                // 대표 applies the font to every language slot that declares the same name.
                for (slot, fonts) in state.target.fonts.iter().enumerate().take(7) {
                    if let Some((id, _)) = fonts.iter().find(|(_, candidate)| candidate == name) {
                        shape.fonts[slot] = *id;
                    }
                }
            } else if let Some((id, _)) = state.target.fonts[language].get(index) {
                shape.fonts[language] = *id;
            }
        }
    }
    Ok(())
}

fn pick_color(window: HWND, state: &State) {
    let [r, g, b] = state.shape.borrow().color;
    let mut custom = [COLORREF(0x00FF_FFFF); 16];
    let mut choose = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: window,
        rgbResult: COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    if unsafe { ChooseColorW(&mut choose) }.as_bool() {
        let value = choose.rgbResult.0;
        state.shape.borrow_mut().color = [value as u8, (value >> 8) as u8, (value >> 16) as u8];
        show_toggles(window, &state.shape.borrow());
    }
}

fn draw_owner(window: HWND, item: &DRAWITEMSTRUCT, state: &State) -> bool {
    let id = item.CtlID as u16;
    let rect = item.rcItem;
    let hdc = item.hDC;
    let shape = state.shape.borrow();
    let [r, g, b] = shape.color;
    let colour = COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16));
    if id == SIDES {
        draw_sides(window, item, state);
        return true;
    }
    if matches!(id, SHADOW_COLOUR | UNDER_COLOUR | STRIKE_COLOUR | BORDER_COLOUR | FILL_COLOUR | PATTERN_COLOUR) {
        let [r, g, b] = match id {
            BORDER_COLOUR => state.border_colour.get(),
            FILL_COLOUR => state.fill_colour.get(),
            PATTERN_COLOUR => state.pattern_colour.get(),
            _ => shape.effects.map_or([0, 0, 0], |effects| match id {
                SHADOW_COLOUR => effects.shadow_color,
                UNDER_COLOUR => effects.underline_color,
                _ => effects.strike_color,
            }),
        };
        unsafe {
            FillRect(hdc, &rect, windows::Win32::Graphics::Gdi::HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let swatch = CreateSolidBrush(COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)));
            let inner = RECT { left: rect.left + 3, top: rect.top + 3, right: rect.right - 3, bottom: rect.bottom - 3 };
            FillRect(hdc, &inner, swatch);
            let _ = DeleteObject(HGDIOBJ(swatch.0));
            let edge = CreateSolidBrush(COLORREF(0x00C9_C9C9));
            FrameRect(hdc, &rect, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
        }
        return true;
    }
    match id {
        COLOR | SHADE => unsafe {
            FillRect(hdc, &rect, windows::Win32::Graphics::Gdi::HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let edge = CreateSolidBrush(COLORREF(0x00C9_C9C9));
            FrameRect(hdc, &rect, edge);
            let shade = shape.shade.filter(|shade| *shade != [255, 255, 255]);
            if id == COLOR || shade.is_some() {
                let [r, g, b] = if id == COLOR { shape.color } else { shade.unwrap_or([255, 255, 255]) };
                let swatch = CreateSolidBrush(COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)));
                let inner = RECT { left: rect.left + 3, top: rect.top + 3, right: rect.right - 20, bottom: rect.bottom - 3 };
                FillRect(hdc, &inner, swatch);
                let _ = DeleteObject(HGDIOBJ(swatch.0));
            } else {
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLORREF(0x00AA_AAAA));
                let mut text: Vec<u16> = "음영 색".encode_utf16().collect();
                let mut inner = RECT { left: rect.left + 18, ..rect };
                DrawTextW(hdc, &mut text, &mut inner, DT_LEFT | DT_SINGLELINE | windows::Win32::Graphics::Gdi::DT_VCENTER);
            }
            let _ = DeleteObject(HGDIOBJ(edge.0));
            true
        },
        PREVIEW => unsafe {
            FillRect(hdc, &rect, windows::Win32::Graphics::Gdi::HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let dpi = GetDpiForWindow(window).max(96);
            let points = f64::from(shape.size) / 100.0;
            let mut font = LOGFONTW {
                lfHeight: -((points * f64::from(dpi) / 72.0).round() as i32).clamp(6, 60),
                lfWeight: if shape.bold { 700 } else { 400 },
                lfItalic: u8::from(shape.italic),
                lfUnderline: u8::from(shape.underline),
                lfStrikeOut: u8::from(shape.strike),
                lfCharSet: DEFAULT_CHARSET,
                ..Default::default()
            };
            let name = state.target.fonts.first()
                .and_then(|fonts| fonts.iter().find(|(id, _)| *id == shape.fonts[0]))
                .map_or("함초롬바탕".to_owned(), |(_, name)| name.clone());
            for (out, unit) in font.lfFaceName.iter_mut().zip(name.encode_utf16().take(31)) {
                *out = unit;
            }
            let handle = CreateFontIndirectW(&font);
            let old = SelectObject(hdc, HGDIOBJ(handle.0));
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, colour);
            let mut text: Vec<u16> = "한글Eng123漢字あいう※⊙".encode_utf16().collect();
            let mut inner = RECT { left: rect.left + 2, top: rect.top + 2, right: rect.right - 2, bottom: rect.bottom - 6 };
            DrawTextW(hdc, &mut text, &mut inner, DT_LEFT | DT_SINGLELINE | DT_BOTTOM);
            SelectObject(hdc, old);
            let _ = DeleteObject(HGDIOBJ(handle.0));
            true
        },
        _ => false,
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
        if draw_owner(window, item, state) {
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
    // WM_LBUTTONDOWN on the tab strip
    if message == 0x0201 {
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
    let code = (word.0 >> 16) as u16;
    match id {
        CANCEL => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        APPLY => match read_fields(window, state) {
            Ok(()) => {
                *state.result.borrow_mut() = Some(state.shape.borrow().clone());
                let _ = unsafe { EndDialog(window, APPLY as isize) };
            }
            Err(message) => {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        Some(window), PCWSTR(wide.as_ptr()), windows::core::w!("글자 모양"),
                        windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
                    )
                };
            }
        },
        LANGUAGE if code == 1 => {
            // Keep what was typed for the language shown, then show the chosen one.
            if store_metrics(window, state).is_ok() {
                show_metrics(window, state, hd::combo_selection(window, LANGUAGE).unwrap_or(0));
            }
            fill_fonts(window, state);
        }
        SIZE if code == 0x0300 => {
            // EN_CHANGE: follow the typed size in the preview.
            if let Ok(size) = get_text(window, SIZE).trim().parse::<f64>() {
                if (1.0..=200.0).contains(&size) {
                    state.shape.borrow_mut().size = (size * 100.0).round() as i32;
                    show_toggles(window, &state.shape.borrow());
                }
            }
        }
        BOLD | ITALIC | UNDERLINE | STRIKE | SUPER | SUB | PLAIN => {
            {
                let mut shape = state.shape.borrow_mut();
                match id {
                    BOLD => shape.bold = !shape.bold,
                    ITALIC => shape.italic = !shape.italic,
                    UNDERLINE => shape.underline = !shape.underline,
                    STRIKE => shape.strike = !shape.strike,
                    SUPER => shape.script = if shape.script == BodyScript::Superscript { BodyScript::Normal } else { BodyScript::Superscript },
                    SUB => shape.script = if shape.script == BodyScript::Subscript { BodyScript::Normal } else { BodyScript::Subscript },
                    _ => {
                        shape.bold = false;
                        shape.italic = false;
                        shape.underline = false;
                        shape.strike = false;
                        shape.script = BodyScript::Normal;
                        if let Some(effects) = shape.effects.as_mut() {
                            effects.outline = 0;
                            effects.shadow = 0;
                            effects.emboss = false;
                            effects.engrave = false;
                        }
                    }
                }
            }
            show_toggles(window, &state.shape.borrow());
            show_effects(window, &state.shape.borrow());
        }
        COLOR => pick_color(window, state),
        SHADE => pick_effect_colour(window, state, id),
        SHADOW_COLOUR | UNDER_COLOUR | STRIKE_COLOUR => pick_effect_colour(window, state, id),
        OUTLINE | SHADOW | EMBOSS | ENGRAVE => {
            if let Some(effects) = state.shape.borrow_mut().effects.as_mut() {
                if id == EMBOSS {
                    effects.emboss = !effects.emboss;
                    effects.engrave = false;
                } else if id == ENGRAVE {
                    effects.engrave = !effects.engrave;
                    effects.emboss = false;
                } else if id == OUTLINE {
                    effects.outline = u8::from(effects.outline == 0);
                } else {
                    effects.shadow = u8::from(effects.shadow == 0);
                }
            }
            show_effects(window, &state.shape.borrow());
        }
        id if (SHADOW_KIND..=SHADOW_KIND + 2).contains(&id) => {
            if let Some(effects) = state.shape.borrow_mut().effects.as_mut() {
                effects.shadow = (id - SHADOW_KIND) as u8;
            }
            show_effects(window, &state.shape.borrow());
        }
        BORDER_COLOUR | FILL_COLOUR | PATTERN_COLOUR => pick_decoration_colour(window, state, id),
        BORDER_KIND | BORDER_WIDTH if code == 1 => pen_changed(window, state),
        FILL_KIND | PATTERN_KIND if code == 1 => read_decoration(window, state),
        SIDE_TOP => toggle_sides(window, state, &[2]),
        SIDE_BOTTOM => toggle_sides(window, state, &[3]),
        SIDE_LEFT => toggle_sides(window, state, &[0]),
        SIDE_RIGHT => toggle_sides(window, state, &[1]),
        SIDE_ALL => toggle_sides(window, state, &[0, 1, 2, 3]),
        UNDER_POSITION | UNDER_SHAPE | STRIKE_SHAPE | OUTLINE_KIND | EMPHASIS if code == 1 => {
            let chosen = hd::combo_selection(window, id).unwrap_or(0);
            {
                let mut shape = state.shape.borrow_mut();
                if id == UNDER_POSITION {
                    shape.underline = chosen == 1;
                } else if let Some(effects) = shape.effects.as_mut() {
                    match id {
                        UNDER_SHAPE => effects.underline_shape = chosen.min(10) as u8,
                        STRIKE_SHAPE => effects.strike_shape = chosen.min(10) as u8,
                        OUTLINE_KIND => effects.outline = chosen.min(6) as u8,
                        _ => effects.emphasis = chosen.min(6) as u8,
                    }
                }
            }
            show_toggles(window, &state.shape.borrow());
            show_effects(window, &state.shape.borrow());
        }
        _ => return 0,
    }
    1
}
