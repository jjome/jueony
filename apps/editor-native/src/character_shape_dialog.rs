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

use crate::dialog_presets as presets;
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
/// 밑줄·취소선 모양 in Hangul 2024's order; the last two are its 물결선 and 이중 물결선 (12-23).
const LINE_SHAPES: [&str; 13] = [
    "실선", "파선", "점선", "일점쇄선", "이점쇄선", "긴 파선", "원형 점선", "이중 실선", "얇고 굵은 이중선",
    "굵고 얇은 이중선", "얇고 굵고 얇은 삼중선", "물결선", "이중 물결선",
];
const OUTLINES: [&str; 7] = ["없음", "실선", "점선", "굵은 실선", "파선", "일점쇄선", "이점쇄선"];
const EMPHASES: [&str; 7] = ["없음", "●", "○", "ˇ", "˜", "･", "˸"];
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const LANGUAGES: [&str; 8] = ["대표", "한글", "영문", "한자", "일어", "외국어", "기호", "사용자"];
/// The name 대화 상자 설정 keeps this dialog's saved sets under.
const PRESETS: &str = "character-shape";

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
    /// The fonts came from a 대화 상자 설정 set and the 글꼴 list was not touched since: 설정 keeps
    /// each language's own font instead of spreading the one 대표 shows.
    preset_fonts: std::cell::Cell<bool>,
}

/// Shows the dialog and returns the edited shape on 설정, or None on 취소.
pub(crate) fn edit_character_shape(owner: HWND, target: CharacterShapeTarget) -> Option<CharacterShape> {
    let frame = target.shape.decoration;
    let state = State {
        shape: RefCell::new(target.shape.clone()), target, result: RefCell::new(None),
        shown: std::cell::Cell::new(0), tab: std::cell::Cell::new(0),
        border_colour: std::cell::Cell::new(frame.and_then(|frame| frame.sides.iter().find(|side| side.0 != 0).map(|side| side.2)).unwrap_or([0, 0, 0])),
        fill_colour: std::cell::Cell::new(frame.and_then(|frame| frame.fill).unwrap_or([255, 255, 0])),
        pattern_colour: std::cell::Cell::new(frame.filter(|frame| frame.pattern.0 != 0).map_or([0x99, 0x99, 0x99], |frame| frame.pattern.1)),
        sides: std::cell::Cell::new(frame.map_or([NO_SIDE; 4], |frame| frame.sides)),
        preset_fonts: std::cell::Cell::new(false),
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

/// The 밑줄 위치 entry of a shape: 없음, 아래쪽 or 위쪽.
fn under_position(shape: &CharacterShape) -> usize {
    match (shape.underline, shape.effects.is_some_and(|effects| effects.underline_top)) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    }
}

fn show_toggles(window: HWND, shape: &CharacterShape) {
    hd::set_pressed(window, BOLD, shape.bold);
    hd::set_pressed(window, ITALIC, shape.italic);
    hd::set_pressed(window, UNDERLINE, shape.underline);
    hd::set_pressed(window, STRIKE, shape.strike);
    select(window, UNDER_POSITION, under_position(shape));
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
    select(window, UNDER_POSITION, under_position(shape));
    select(window, UNDER_SHAPE, usize::from(effects.underline_shape.min(12)));
    select(window, STRIKE_SHAPE, usize::from(effects.strike_shape.min(12)));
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
    hd::fill_combo(window, UNDER_POSITION, &["없음", "아래쪽", "위쪽"], 0);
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
        Some(_) => show_effect_fields(window, &shape),
        None => {
            for id in (SHADOW_KIND..=KERNING).chain([SHADOW_X + SPIN, SHADOW_Y + SPIN, OUTLINE, SHADOW, EMBOSS, ENGRAVE]) {
                if let Some(control) = dialog_item(window, id) {
                    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
                }
            }
        }
    }
}

/// Shows the 확장 tab's typed fields, the 커닝 box and its other choices.
fn show_effect_fields(window: HWND, shape: &CharacterShape) {
    let Some(effects) = shape.effects else { return };
    set_text(window, SHADOW_X, &effects.shadow_x.to_string());
    set_text(window, SHADOW_Y, &effects.shadow_y.to_string());
    if let Some(check) = dialog_item(window, KERNING) {
        // BM_SETCHECK
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(check, 0x00F1, Some(WPARAM(usize::from(effects.kerning))), None) };
    }
    show_effects(window, shape);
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

fn colour_text([r, g, b]: [u8; 3]) -> String {
    format!("{r:02X}{g:02X}{b:02X}")
}

fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let value = u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6)?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

fn list_text<T: ToString>(items: &[T]) -> String {
    items.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}

/// Seven per-language numbers, each inside `range`.
fn parse_list<T: std::str::FromStr + Copy + PartialOrd>(text: &str, range: std::ops::RangeInclusive<T>) -> Option<[T; 7]> {
    let items: Vec<T> = text.split(',').map(|item| item.parse::<T>().ok().filter(|value| range.contains(value))).collect::<Option<_>>()?;
    items.try_into().ok()
}

/// What 대화 상자 설정 saves of the dialog: the whole shape, with each language's font by name
/// (font numbers belong to one document). `fonts` are the document's declarations per language.
pub(crate) fn preset_values(shape: &CharacterShape, fonts: &[Vec<(u16, String)>]) -> presets::Values {
    let mut values = presets::Values::new();
    presets::put(&mut values, "size", shape.size);
    for (slot, id) in shape.fonts.iter().enumerate() {
        if let Some((_, name)) = fonts.get(slot).and_then(|declared| declared.iter().find(|(declared, _)| declared == id)) {
            presets::put(&mut values, &format!("font.{slot}"), name);
        }
    }
    presets::put(&mut values, "bold", shape.bold);
    presets::put(&mut values, "italic", shape.italic);
    presets::put(&mut values, "underline", shape.underline);
    presets::put(&mut values, "strike", shape.strike);
    presets::put(&mut values, "script", match shape.script { BodyScript::Normal => 0, BodyScript::Superscript => 1, BodyScript::Subscript => 2 });
    presets::put(&mut values, "color", colour_text(shape.color));
    presets::put(&mut values, "ratios", list_text(&shape.metrics.ratios));
    presets::put(&mut values, "spacings", list_text(&shape.metrics.spacings));
    presets::put(&mut values, "relative_sizes", list_text(&shape.metrics.relative_sizes));
    presets::put(&mut values, "offsets", list_text(&shape.metrics.offsets));
    if let Some(effects) = shape.effects {
        presets::put(&mut values, "outline", effects.outline);
        presets::put(&mut values, "shadow", effects.shadow);
        presets::put(&mut values, "shadow_x", effects.shadow_x);
        presets::put(&mut values, "shadow_y", effects.shadow_y);
        presets::put(&mut values, "shadow_color", colour_text(effects.shadow_color));
        presets::put(&mut values, "underline_top", effects.underline_top);
        presets::put(&mut values, "underline_shape", effects.underline_shape);
        presets::put(&mut values, "underline_color", colour_text(effects.underline_color));
        presets::put(&mut values, "strike_shape", effects.strike_shape);
        presets::put(&mut values, "strike_color", colour_text(effects.strike_color));
        presets::put(&mut values, "emphasis", effects.emphasis);
        presets::put(&mut values, "kerning", effects.kerning);
        presets::put(&mut values, "emboss", effects.emboss);
        presets::put(&mut values, "engrave", effects.engrave);
    }
    if let Some(shade) = shape.shade {
        presets::put(&mut values, "shade", colour_text(shade));
    }
    if let Some(frame) = shape.decoration {
        for (side, (kind, width, colour)) in frame.sides.iter().enumerate() {
            presets::put(&mut values, &format!("side.{side}"), format!("{kind},{width},{}", colour_text(*colour)));
        }
        presets::put(&mut values, "fill", frame.fill.map(colour_text).unwrap_or_default());
        presets::put(&mut values, "pattern", frame.pattern.0);
        presets::put(&mut values, "pattern_color", colour_text(frame.pattern.1));
    }
    values
}

/// The shape a saved set gives the dialog, over the shape it shows `now`. A value the set
/// lacks or that is out of range, a font this document does not declare, and the 확장, 음영 and
/// 테두리/배경 parts where this text's cannot be read keep what the dialog has.
pub(crate) fn preset_shape(values: &presets::Values, now: &CharacterShape, fonts: &[Vec<(u16, String)>]) -> CharacterShape {
    let flag = |key: &str, now: bool| presets::parsed::<bool>(values, key).unwrap_or(now);
    let step = |key: &str, max: u8, now: u8| presets::parsed::<u8>(values, key).filter(|value| *value <= max).unwrap_or(now);
    let colour = |key: &str, now: [u8; 3]| presets::value(values, key).and_then(parse_colour).unwrap_or(now);
    let mut shape = now.clone();
    shape.size = presets::parsed::<i32>(values, "size").filter(|size| (100..=20_000).contains(size)).unwrap_or(now.size);
    for (slot, id) in shape.fonts.iter_mut().enumerate() {
        let saved = presets::value(values, &format!("font.{slot}"));
        if let Some((declared, _)) = saved.and_then(|name| fonts.get(slot)?.iter().find(|(_, declared)| declared == name)) {
            *id = *declared;
        }
    }
    shape.bold = flag("bold", now.bold);
    shape.italic = flag("italic", now.italic);
    shape.underline = flag("underline", now.underline);
    shape.strike = flag("strike", now.strike);
    shape.script = match presets::parsed::<u8>(values, "script") {
        Some(0) => BodyScript::Normal,
        Some(1) => BodyScript::Superscript,
        Some(2) => BodyScript::Subscript,
        _ => now.script,
    };
    shape.color = colour("color", now.color);
    let list = |key: &str| presets::value(values, key);
    shape.metrics.ratios = list("ratios").and_then(|text| parse_list(text, 50..=200)).unwrap_or(now.metrics.ratios);
    shape.metrics.spacings = list("spacings").and_then(|text| parse_list(text, -50..=50)).unwrap_or(now.metrics.spacings);
    shape.metrics.relative_sizes = list("relative_sizes").and_then(|text| parse_list(text, 10..=250)).unwrap_or(now.metrics.relative_sizes);
    shape.metrics.offsets = list("offsets").and_then(|text| parse_list(text, -100..=100)).unwrap_or(now.metrics.offsets);
    if let Some(effects) = shape.effects.as_mut() {
        let offset = |key: &str, now: i8| presets::parsed::<i8>(values, key).filter(|value| (-100..=100).contains(value)).unwrap_or(now);
        effects.outline = step("outline", 6, effects.outline);
        effects.shadow = step("shadow", 2, effects.shadow);
        effects.shadow_x = offset("shadow_x", effects.shadow_x);
        effects.shadow_y = offset("shadow_y", effects.shadow_y);
        effects.shadow_color = colour("shadow_color", effects.shadow_color);
        effects.underline_top = flag("underline_top", effects.underline_top);
        effects.underline_shape = step("underline_shape", 12, effects.underline_shape);
        effects.underline_color = colour("underline_color", effects.underline_color);
        effects.strike_shape = step("strike_shape", 12, effects.strike_shape);
        effects.strike_color = colour("strike_color", effects.strike_color);
        effects.emphasis = step("emphasis", 6, effects.emphasis);
        effects.kerning = flag("kerning", effects.kerning);
        effects.emboss = flag("emboss", effects.emboss);
        effects.engrave = flag("engrave", effects.engrave) && !effects.emboss;
    }
    if let Some(shade) = shape.shade.as_mut() {
        *shade = colour("shade", *shade);
    }
    if let Some(frame) = shape.decoration.as_mut() {
        for (side, drawn) in frame.sides.iter_mut().enumerate() {
            let saved = presets::value(values, &format!("side.{side}")).and_then(|text| {
                let mut parts = text.split(',');
                let (kind, width) = (parts.next()?.parse::<u8>().ok()?, parts.next()?.parse::<u8>().ok()?);
                (kind <= 11 && width <= 15).then_some((kind, width, parse_colour(parts.next()?)?))
            });
            *drawn = saved.unwrap_or(*drawn);
        }
        frame.fill = match presets::value(values, "fill") {
            Some("") => None,
            Some(text) => parse_colour(text).or(frame.fill),
            None => frame.fill,
        };
        let pattern = step("pattern", 6, frame.pattern.0);
        frame.pattern = (pattern, if pattern == 0 { [0, 0, 0] } else { colour("pattern_color", frame.pattern.1) });
    }
    shape
}

/// Shows the edited shape in every tab's controls again, after a 대화 상자 설정 set replaced it.
fn show_shape(window: HWND, state: &State) {
    let shape = state.shape.borrow().clone();
    set_text(window, SIZE, &format!("{:.1}", f64::from(shape.size) / 100.0));
    show_metrics(window, state, state.shown.get());
    fill_fonts(window, state);
    show_toggles(window, &shape);
    show_effect_fields(window, &shape);
    if let Some(frame) = shape.decoration {
        let (kind, width, _) = frame.sides.iter().copied().find(|side| side.0 != 0).unwrap_or((1, 1, [0, 0, 0]));
        select(window, BORDER_KIND, usize::from(kind.clamp(1, 11) - 1));
        select(window, BORDER_WIDTH, usize::from(width.min(15)));
        select(window, FILL_KIND, usize::from(frame.fill.is_some()));
        select(window, PATTERN_KIND, usize::from(frame.pattern.0.min(6)));
        for id in [SIDES, BORDER_COLOUR, FILL_COLOUR, PATTERN_COLOUR] {
            if let Some(control) = dialog_item(window, id) {
                let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
            }
        }
    }
}

/// Fills the dialog from the set the 대화 상자 설정 list shows; 사용자 지정 changes nothing.
fn apply_preset(window: HWND, state: &State) {
    let Some(values) = presets::chosen(window, PRESETS) else { return };
    // What is typed for the shown language is part of what the set is laid over.
    let _ = store_metrics(window, state);
    let shape = preset_shape(&values, &state.shape.borrow(), &state.target.fonts);
    if let Some(frame) = shape.decoration {
        state.sides.set(frame.sides);
        if let Some(side) = frame.sides.iter().find(|side| side.0 != 0) {
            state.border_colour.set(side.2);
        }
        if let Some(fill) = frame.fill {
            state.fill_colour.set(fill);
        }
        if frame.pattern.0 != 0 {
            state.pattern_colour.set(frame.pattern.1);
        }
    }
    *state.shape.borrow_mut() = shape;
    show_shape(window, state);
    state.preset_fonts.set(true);
}

fn warn(window: HWND, message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
            Some(window), PCWSTR(wide.as_ptr()), windows::core::w!("글자 모양"),
            windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
        )
    };
}

fn initialize(window: HWND, state: &State) {
    let owner = unsafe { GetParent(window) }.ok();
    hd::place(window, owner, &LAYOUT);
    hd::set_first_page_decor(window, 2);
    presets::attach(window, PRESETS);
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
            if entry == 0 && state.preset_fonts.get() {
                // A saved set's fonts stay as the set gave them.
            } else if entry == 0 {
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
        presets::COMBO if code == 1 => apply_preset(window, state),
        FONT if code == 1 => state.preset_fonts.set(false),
        presets::CONFIGURE => match read_fields(window, state) {
            Ok(()) => {
                let values = preset_values(&state.shape.borrow(), &state.target.fonts);
                presets::configure(window, PRESETS, &values);
            }
            Err(message) => warn(window, message),
        },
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
                    shape.underline = chosen != 0;
                    if let Some(effects) = shape.effects.as_mut() {
                        effects.underline_top = chosen == 2;
                    }
                } else if let Some(effects) = shape.effects.as_mut() {
                    match id {
                        UNDER_SHAPE => effects.underline_shape = chosen.min(12) as u8,
                        STRIKE_SHAPE => effects.strike_shape = chosen.min(12) as u8,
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

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{BodyCharacterEffects, BodyCharacterMetrics, CharacterFrame};

    fn fonts() -> Vec<Vec<(u16, String)>> {
        (0..7).map(|slot| vec![(0, "함초롬바탕".to_owned()), (1, "함초롬돋움".to_owned()), (2 + slot, format!("글꼴 {slot}"))]).collect()
    }

    fn plain() -> CharacterShape {
        CharacterShape {
            size: 1000, fonts: [0; 7], bold: false, italic: false, underline: false, strike: false, script: BodyScript::Normal,
            color: [0, 0, 0], metrics: BodyCharacterMetrics::default(),
            effects: Some(BodyCharacterEffects {
                outline: 0, shadow: 0, shadow_x: 10, shadow_y: 10, shadow_color: [178, 178, 178], underline_top: false, underline_shape: 0,
                underline_color: [0, 0, 0], strike_shape: 0, strike_color: [0, 0, 0], emphasis: 0, kerning: false, emboss: false,
                engrave: false,
            }),
            shade: Some([255, 255, 255]),
            decoration: Some(CharacterFrame { sides: [NO_SIDE; 4], fill: None, pattern: (0, [0, 0, 0]) }),
        }
    }

    fn rich() -> CharacterShape {
        CharacterShape {
            size: 1450, fonts: [1, 3, 4, 0, 1, 1, 8], bold: true, italic: true, underline: true, strike: false,
            script: BodyScript::Superscript, color: [200, 16, 46],
            metrics: BodyCharacterMetrics { ratios: [90, 100, 110, 50, 200, 100, 95], spacings: [-5, 0, 3, -50, 50, 0, 1], relative_sizes: [100, 90, 250, 10, 100, 100, 100], offsets: [0, -100, 100, 5, 0, 0, -3] },
            effects: Some(BodyCharacterEffects {
                outline: 3, shadow: 2, shadow_x: -20, shadow_y: 35, shadow_color: [10, 20, 30], underline_top: false, underline_shape: 7,
                underline_color: [0, 0, 255], strike_shape: 2, strike_color: [1, 2, 3], emphasis: 4, kerning: true, emboss: true,
                engrave: false,
            }),
            shade: Some([255, 255, 0]),
            decoration: Some(CharacterFrame {
                sides: [(1, 3, [255, 0, 0]), NO_SIDE, (8, 15, [0, 128, 0]), (1, 3, [255, 0, 0])], fill: Some([240, 240, 240]),
                pattern: (5, [0, 0, 128]),
            }),
        }
    }

    /// 대화 상자 설정: what 구성 saves of 글자 모양 comes back as the same shape.
    #[test]
    fn a_saved_set_gives_the_dialog_its_shape_back() {
        let values = preset_values(&rich(), &fonts());
        let saved = presets::format(&[(PRESETS.to_owned(), presets::Preset { name: "진하게/밑줄".into(), values })]);
        let values = presets::parse(&saved).remove(0).1.values;
        assert_eq!(preset_shape(&values, &plain(), &fonts()), rich(), "over text with another shape");
        assert_eq!(preset_shape(&presets::Values::new(), &rich(), &fonts()), rich(), "an empty set changes nothing");
    }

    #[test]
    fn a_set_keeps_fonts_this_document_lacks_and_parts_it_cannot_read() {
        let values = preset_values(&rich(), &fonts());
        // Another document: it declares only the two 함초롬 fonts, under other numbers.
        let other: Vec<Vec<(u16, String)>> = (0..7).map(|_| vec![(5, "함초롬돋움".to_owned()), (9, "함초롬바탕".to_owned())]).collect();
        let now = CharacterShape { fonts: [9; 7], effects: None, shade: None, decoration: None, ..plain() };
        let shape = preset_shape(&values, &now, &other);
        assert_eq!(shape.fonts, [5, 9, 9, 9, 5, 5, 9], "fonts go by name; one not declared here stays");
        assert_eq!((shape.effects, shape.shade, shape.decoration), (None, None, None), "what could not be read stays unread");
        assert_eq!((shape.size, shape.bold, shape.script, shape.color), (1450, true, BodyScript::Superscript, [200, 16, 46]));
        // Out-of-range and broken values keep the dialog's own.
        let broken: presets::Values = [
            ("size", "50"), ("ratios", "100,100,100"), ("spacings", "0,0,0,0,0,0,99"), ("color", "red"), ("script", "7"),
            ("outline", "9"), ("side.0", "12,1,000000"), ("side.1", "1,2,00FF00"), ("fill", "zz"), ("pattern", "0"), ("pattern_color", "FFFFFF"),
        ].iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect();
        let kept = preset_shape(&broken, &rich(), &fonts());
        let mut expected = rich();
        if let Some(frame) = expected.decoration.as_mut() {
            frame.sides[1] = (1, 2, [0, 255, 0]);
            frame.pattern = (0, [0, 0, 0]);
        }
        assert_eq!(kept, expected);
    }
}
