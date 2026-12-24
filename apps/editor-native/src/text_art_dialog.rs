//! 글맵시 만들기 and 글맵시 고치기: the text, font, shape, spacing, alignment, fill, outline and shadow
//! of a 글맵시, with Jueony's own styles and a live preview.
use std::cell::{Cell, RefCell};

use jueony_editor_native::chart_spec::{Paint, Rgb, Stroke};
use jueony_editor_native::{DrawnContent, TextArtLook};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetWindowLongPtrW, IDCANCEL, IDOK, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
};

use crate::drawn_dialog::*;
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const TEXT: u16 = 5951;
const PREVIEW: u16 = 5953;
const FONT: u16 = 5955;
const BOLD: u16 = 5956;
const ITALIC: u16 = 5957;
const SHAPE: u16 = 5959;
const ALIGN: u16 = 5961;
const LINE_SPACE: u16 = 5963;
const CHAR_SPACE: u16 = 5965;
const FILL: u16 = 5967;
const FILL_FROM: u16 = 5968;
const FILL_TO: u16 = 5969;
const FILL_WAY: u16 = 5970;
const LINE: u16 = 5972;
const LINE_COLOUR: u16 = 5973;
const LINE_WIDTH: u16 = 5975;
const LINE_DASH: u16 = 5976;
const SHADOW: u16 = 5978;
const SHADOW_COLOUR: u16 = 5979;
const SHADOW_X: u16 = 5981;
const SHADOW_Y: u16 = 5983;
const STYLES: u16 = 5985;

/// 글맵시 모양 in the order of their codes, named by what they do to the text.
pub(crate) const SHAPES: [&str; 55] = [
    "평행사변형", "역평행사변형", "역위로 계단식", "역아래로 계단식", "위로 계단식", "아래로 계단식", "오른쪽 줄이기", "왼쪽 줄이기", "위쪽 줄이기",
    "아래쪽 줄이기", "위 리본 사각형", "아래 리본 사각형", "갈매기형", "역갈매기형", "나비넥타이", "육각형", "물결 1", "물결 2", "물결 3", "물결 4",
    "왼쪽으로 기운 원통", "오른쪽으로 기운 원통", "아래쪽이 넓은 원통", "위쪽이 넓은 원통", "얇은 위로 휘기 1", "얇은 위로 휘기 2", "얇은 아래로 휘기 1",
    "얇은 아래로 휘기 2", "역손톱 모양", "손톱 모양", "은행잎 1", "은행잎 2", "오른쪽 팽창", "왼쪽 팽창", "위로 볼록하게 팽창", "아래로 볼록하게 팽창",
    "위쪽 수축", "아래쪽 수축", "수축", "팽창", "위쪽 팽창", "아래쪽 팽창", "사각형", "왼쪽 원통", "원통", "오른쪽 원통", "원", "아래로 휘기",
    "위쪽 반원", "아래쪽 반원", "한 줄 원형 1", "한 줄 원형 2", "세 줄 원형 1", "세 줄 원형 2", "두 줄 원형",
];
const ALIGNS: [&str; 5] = ["왼쪽 정렬", "오른쪽 정렬", "가운데 정렬", "양쪽 정렬", "배분 정렬"];

struct Style {
    name: &'static str,
    shape: u32,
    from: u32,
    /// The gradient's other colour; none for one colour.
    to: Option<u32>,
    angle: f64,
    edge: Option<(u32, f64)>,
    shadow: Option<(u8, u32, i32, i32)>,
    bold: bool,
}

const fn style(
    name: &'static str, shape: u32, from: u32, to: Option<u32>, angle: f64, edge: Option<(u32, f64)>, shadow: Option<(u8, u32, i32, i32)>,
    bold: bool,
) -> Style {
    Style { name, shape, from, to, angle, edge, shadow, bold }
}

/// Jueony's own 글맵시 styles.
const LOOKS: [Style; 14] = [
    style("단정한 파랑", 42, 0x2A5C94, None, 90.0, None, None, true),
    style("파랑 물결", 17, 0x2E86DE, Some(0x17375E), 90.0, None, Some((1, 0xC7D3E0, 2, 4)), true),
    style("노을 언덕", 47, 0xF5B64A, Some(0xC2453F), 90.0, None, None, true),
    style("숲 무지개다리", 48, 0x5B8C4A, None, 90.0, Some((0x2F5D3A, 0.75)), None, true),
    style("붉은 띠", 42, 0xC0392B, None, 90.0, Some((0x7B1E14, 1.0)), Some((1, 0xD9B8B3, 2, 5)), true),
    style("빈 글자", 42, 0xFFFFFF, None, 90.0, Some((0x262626, 1.0)), None, true),
    style("두꺼운 그림자", 42, 0xFCD801, None, 90.0, Some((0x7A5B00, 0.75)), Some((2, 0x8A6A3B, 3, 8)), true),
    style("보라 부풀리기", 39, 0x9B5DE5, Some(0x5B2E9C), 90.0, None, None, true),
    style("청록 깃발", 18, 0x17A398, Some(0x0B4F6C), 0.0, None, None, true),
    style("먹빛 누르기", 38, 0x262626, None, 90.0, None, None, false),
    style("분홍 기울기", 0, 0xE67FA9, Some(0xB23A6F), 45.0, None, Some((1, 0xEBD3DD, -2, 4)), true),
    style("은빛 원통", 44, 0xD0D4DA, Some(0x6B7480), 90.0, Some((0x515863, 0.5)), None, true),
    style("둥근 도장", 50, 0xB03A2E, None, 90.0, None, None, true),
    style("초록 갈매기", 12, 0x55A37C, Some(0x1C4A35), 90.0, None, None, true),
];

fn rgb(value: u32) -> Rgb {
    [(value >> 16) as u8, (value >> 8) as u8, value as u8]
}

/// What a new 글맵시 opens with: Hangul 2024's own start (read from an object its 글맵시 만들기 made
/// untouched, 12-24) — 함초롬바탕 보통, 물결 2, plain blue, no line and no shadow.
pub(crate) fn new_look() -> TextArtLook {
    TextArtLook {
        text: "내용을 입력하세요.".to_owned(), font: "함초롬바탕".to_owned(), bold: false, italic: false, shape: 17, align: 0, line_spacing: 120, char_spacing: 100,
        fill: Paint::Solid(rgb(0x0000FF)), line: Stroke { paint: Paint::None, ..Stroke::default() }, shadow: 0, shadow_color: [0; 3],
        shadow_offset: (0, 0),
    }
}

pub(crate) fn style_names() -> Vec<&'static str> {
    LOOKS.iter().map(|style| style.name).collect()
}

/// Takes the shape and colours of a style; the text, font, spacing and alignment stay.
pub(crate) fn apply_style(look: &mut TextArtLook, index: usize) {
    let Some(style) = LOOKS.get(index) else { return };
    look.shape = style.shape;
    look.bold = style.bold;
    look.fill = match style.to {
        Some(to) => Paint::Gradient(rgb(style.from), rgb(to), style.angle),
        None => Paint::Solid(rgb(style.from)),
    };
    look.line = match style.edge {
        Some((colour, width)) => Stroke { paint: Paint::Solid(rgb(colour)), width, dash: 0 },
        None => Stroke { paint: Paint::None, ..Stroke::default() },
    };
    look.shadow = 0;
    if let Some((kind, colour, x, y)) = style.shadow {
        (look.shadow, look.shadow_color, look.shadow_offset) = (kind, rgb(colour), (x, y));
    }
}

static LAYOUT: Layout = Layout { width: 800, height: 500, controls: CONTROLS, decor: &[] };

const CONTROLS: &[Control] = &[
    c(OK, Kind::DefaultButton, [704, 16, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [704, 50, 80, 28], "취소"),
    c(5950, Kind::Section, [16, 14, 320, 16], "내용"),
    c(TEXT, Kind::TextArea, [22, 42, 306, 72], ""),
    c(5952, Kind::Section, [16, 130, 320, 16], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [18, 156, 316, 160], ""),
    c(5984, Kind::Section, [16, 330, 320, 16], "글맵시 스타일"),
    c(STYLES, Kind::List, [19, 356, 314, 120], ""),
    c(5954, Kind::Section, [356, 14, 330, 16], "글맵시 모양"),
    c(5958, Kind::Label, [368, 40, 56, 24], "모양"),
    c(SHAPE, Kind::Combo, [430, 40, 250, 24], ""),
    c(5986, Kind::Label, [368, 72, 56, 24], "글꼴"),
    c(FONT, Kind::Combo, [430, 72, 250, 24], ""),
    c(BOLD, Kind::Check, [430, 104, 70, 18], "굵게"),
    c(ITALIC, Kind::Check, [510, 104, 80, 18], "기울임"),
    c(5960, Kind::Label, [368, 132, 56, 24], "정렬"),
    c(ALIGN, Kind::Combo, [430, 132, 120, 24], ""),
    c(5962, Kind::Label, [368, 164, 56, 24], "줄 간격"),
    field(LINE_SPACE, [434, 167, 44, 18], "%"),
    c(5964, Kind::Label, [530, 164, 56, 24], "글자 간격"),
    field(CHAR_SPACE, [596, 167, 44, 18], "%"),
    c(5966, Kind::Section, [356, 204, 330, 16], "채우기"),
    c(FILL, Kind::Combo, [368, 230, 110, 24], ""),
    c(FILL_FROM, Kind::OwnerButton, [486, 230, 48, 24], "색"),
    c(FILL_TO, Kind::OwnerButton, [540, 230, 48, 24], "끝 색"),
    c(FILL_WAY, Kind::Combo, [594, 230, 92, 24], ""),
    c(5971, Kind::Section, [356, 270, 330, 16], "외곽선"),
    c(LINE, Kind::Combo, [368, 296, 70, 24], ""),
    c(LINE_COLOUR, Kind::OwnerButton, [446, 296, 48, 24], "색"),
    c(5974, Kind::Label, [502, 296, 30, 24], "굵기"),
    field(LINE_WIDTH, [538, 299, 26, 18], "pt"),
    c(LINE_DASH, Kind::Combo, [594, 296, 92, 24], ""),
    c(5977, Kind::Section, [356, 336, 330, 16], "그림자"),
    c(SHADOW, Kind::Combo, [368, 362, 110, 24], ""),
    c(SHADOW_COLOUR, Kind::OwnerButton, [486, 362, 48, 24], "색"),
    c(5980, Kind::Label, [368, 394, 56, 24], "가로 거리"),
    field(SHADOW_X, [434, 397, 44, 18], "%"),
    c(5982, Kind::Label, [530, 394, 56, 24], "세로 거리"),
    field(SHADOW_Y, [596, 397, 44, 18], "%"),
];

struct State {
    ratio: f64,
    /// Another program's pattern or picture, which 자동 keeps.
    kept: bool,
    look: RefCell<TextArtLook>,
    filling: Cell<bool>,
    fonts: Vec<String>,
    accepted: Cell<bool>,
}

/// Shows the dialog for `look`; the changed one for 설정. `ratio` is the object's width over its
/// height.
pub(crate) fn edit(owner: HWND, title: &str, look: TextArtLook, ratio: f64) -> Option<TextArtLook> {
    let mut fonts = crate::font_check::installed_families();
    if !fonts.contains(&look.font) {
        fonts.insert(0, look.font.clone());
    }
    let state = State {
        ratio, kept: look.fill == Paint::Auto, look: RefCell::new(look), filling: Cell::new(false), fonts, accepted: Cell::new(false),
    };
    let template = hd::template(title, &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.accepted.get().then(|| state.look.into_inner())
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// The fills the list offers; 그대로 only for a fill it cannot show.
fn fill_names(state: &State) -> &'static [&'static str] {
    if state.kept { &["그대로", "없음", "단색", "그러데이션"] } else { &["없음", "단색", "그러데이션"] }
}

fn fill_controls(window: HWND, state: &State) {
    let was = state.filling.replace(true);
    let look = state.look.borrow().clone();
    set_text(window, TEXT, &look.text.replace('\n', "\r\n"));
    let fonts: Vec<&str> = state.fonts.iter().map(String::as_str).collect();
    refill_combo(window, FONT, &fonts, state.fonts.iter().position(|name| *name == look.font).unwrap_or(0));
    refill_combo(window, SHAPE, &SHAPES, (look.shape as usize).min(SHAPES.len() - 1));
    refill_combo(window, ALIGN, &ALIGNS, (look.align as usize).min(ALIGNS.len() - 1));
    tick(window, BOLD, look.bold);
    tick(window, ITALIC, look.italic);
    set_text(window, LINE_SPACE, &look.line_spacing.to_string());
    set_text(window, CHAR_SPACE, &look.char_spacing.to_string());
    refill_combo(window, FILL, fill_names(state), paint_index(&look.fill).saturating_sub(usize::from(!state.kept)));
    let way = if let Paint::Gradient(_, _, angle) = look.fill { direction_index(angle) } else { 0 };
    refill_combo(window, FILL_WAY, &DIRECTIONS.map(|(name, _)| name), way);
    refill_combo(window, LINE, &["없음", "단색"], usize::from(look.line.paint != Paint::None));
    set_text(window, LINE_WIDTH, &shown(if look.line.width > 0.0 { look.line.width } else { 0.5 }));
    refill_combo(window, LINE_DASH, &DASH_NAMES, usize::from(look.line.dash).min(DASH_NAMES.len() - 1));
    refill_combo(window, SHADOW, &["없음", "비연속", "연속"], usize::from(look.shadow.min(2)));
    set_text(window, SHADOW_X, &look.shadow_offset.0.to_string());
    set_text(window, SHADOW_Y, &look.shadow_offset.1.to_string());
    state.filling.set(was);
    enable_controls(window, &look);
}

fn enable_controls(window: HWND, look: &TextArtLook) {
    let fill = paint_index(&look.fill);
    enable(window, &[FILL_FROM], fill >= 2);
    enable(window, &[FILL_TO, FILL_WAY], fill == 3);
    enable(window, &[LINE_COLOUR, LINE_WIDTH, LINE_DASH, 5974], look.line.paint != Paint::None);
    enable(window, &[SHADOW_COLOUR, SHADOW_X, SHADOW_Y, 5980, 5982], look.shadow > 0);
    repaint(window, &[FILL_FROM, FILL_TO, LINE_COLOUR, SHADOW_COLOUR, PREVIEW]);
}

fn change(window: HWND, state: &State, change: impl FnOnce(&mut TextArtLook)) {
    {
        let mut look = state.look.borrow_mut();
        change(&mut *look);
    }
    enable_controls(window, &state.look.borrow().clone());
}

fn draw(window: HWND, drawn: &DRAWITEMSTRUCT, state: &State) -> bool {
    let look = state.look.borrow().clone();
    match drawn.CtlID as u16 {
        PREVIEW => draw_preview(window, drawn, &DrawnContent::TextArt(Box::new(look)), state.ratio),
        FILL_FROM => draw_colour(drawn, paint_colours(&look.fill).0),
        FILL_TO => draw_colour(drawn, paint_colours(&look.fill).1),
        LINE_COLOUR => draw_colour(drawn, stroke_colour(&look.line)),
        SHADOW_COLOUR => draw_colour(drawn, look.shadow_color),
        _ => return false,
    }
    true
}

fn accept(window: HWND, state: &State) {
    if state.look.borrow().text.trim().is_empty() {
        return warn(window, "글맵시", "글맵시로 만들 내용을 입력하세요.");
    }
    if state.look.borrow().text.chars().count() > 500 {
        return warn(window, "글맵시", "내용은 500자까지 넣을 수 있습니다.");
    }
    state.accepted.set(true);
    let _ = unsafe { EndDialog(window, OK as isize) };
}

const EN_CHANGE: u16 = 0x0300;
const CHOSEN: u16 = 1;

fn command(window: HWND, state: &State, id: u16, code: u16) {
    let chosen = || hd::combo_selection(window, id).unwrap_or(0);
    match (id, code) {
        (OK, 0) => accept(window, state),
        (TEXT, EN_CHANGE) => {
            let typed = text(window, TEXT).replace("\r\n", "\n").replace(['\r', '\t'], " ");
            change(window, state, |look| look.text = typed);
        }
        (FONT, CHOSEN) => {
            if let Some(name) = state.fonts.get(chosen()).cloned() {
                change(window, state, |look| look.font = name);
            }
        }
        (SHAPE, CHOSEN) => change(window, state, |look| look.shape = chosen() as u32),
        (ALIGN, CHOSEN) => change(window, state, |look| look.align = chosen() as u32),
        (BOLD | ITALIC, 0) => {
            let on = checked(window, id);
            change(window, state, |look| if id == BOLD { look.bold = on } else { look.italic = on });
        }
        (LINE_SPACE | CHAR_SPACE | SHADOW_X | SHADOW_Y, EN_CHANGE) => {
            let Some(value) = number(window, id).map(|value| value.round() as i32) else { return };
            change(window, state, |look| match id {
                LINE_SPACE => look.line_spacing = value.clamp(50, 500),
                CHAR_SPACE => look.char_spacing = value.clamp(50, 500),
                SHADOW_X => look.shadow_offset.0 = value.clamp(-48, 48),
                _ => look.shadow_offset.1 = value.clamp(-48, 48),
            });
        }
        (FILL | FILL_WAY, CHOSEN) => {
            let kind = hd::combo_selection(window, FILL).unwrap_or(0) + usize::from(!state.kept);
            let way = hd::combo_selection(window, FILL_WAY).unwrap_or(0);
            change(window, state, |look| look.fill = paint_from(kind, paint_colours(&look.fill), way));
        }
        (LINE, CHOSEN) => {
            let on = chosen() == 1;
            let width = number(window, LINE_WIDTH).unwrap_or(0.5).clamp(0.1, 20.0);
            change(window, state, |look| {
                look.line.paint = if on { Paint::Solid(stroke_colour(&look.line)) } else { Paint::None };
                look.line.width = width;
            });
        }
        (LINE_WIDTH, EN_CHANGE) => {
            let Some(width) = number(window, LINE_WIDTH).filter(|width| *width > 0.0) else { return };
            change(window, state, |look| look.line.width = width.min(20.0));
        }
        (LINE_DASH, CHOSEN) => change(window, state, |look| look.line.dash = chosen() as u8),
        (SHADOW, CHOSEN) => change(window, state, |look| look.shadow = chosen().min(2) as u8),
        (FILL_FROM | FILL_TO | LINE_COLOUR | SHADOW_COLOUR, 0) => {
            let Some(colour) = pick_under(window, id) else { return };
            change(window, state, |look| match id {
                LINE_COLOUR => look.line.paint = Paint::Solid(colour),
                SHADOW_COLOUR => look.shadow_color = colour,
                _ => {
                    look.fill = match (&look.fill, id) {
                        (Paint::Gradient(_, to, angle), FILL_FROM) => Paint::Gradient(colour, *to, *angle),
                        (Paint::Gradient(from, _, angle), _) => Paint::Gradient(*from, colour, *angle),
                        _ => Paint::Solid(colour),
                    };
                }
            });
        }
        (STYLES, CHOSEN) => {
            if let Some(index) = list_selection(window, STYLES) {
                apply_style(&mut state.look.borrow_mut(), index);
                fill_controls(window, state);
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            state.filling.set(true);
            fill_list(window, STYLES, &style_names(), None);
            fill_controls(window, state);
            state.filling.set(false);
            if let Some(field) = item(window, TEXT) {
                const WM_NEXTDLGCTL: u32 = 0x0028;
                let _ = unsafe {
                    windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(field.0 as usize), LPARAM(1))
                };
            }
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM && draw(window, unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) }, state) {
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    if message == WM_CLOSE || (message == WM_COMMAND && id == CANCEL && code == 0) {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || state.filling.get() {
        return 0;
    }
    command(window, state, id, code);
    1
}
