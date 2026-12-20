//! 차트: one dialog for a new chart and for the chosen one, whatever program made it. Its tabs are
//! 종류, 데이터 (a sheet), 구성 요소, 디자인 (레이아웃, 스타일, 색), 서식 (the fill, line, letters, range
//! and format of one element) and 계열 (how a 혼합형 draws one series, its 추세선 and 오차 막대); the
//! preview follows every change.
use std::cell::{Cell, RefCell};

use jueony_editor_native::DrawnContent;
use jueony_editor_native::chart_spec::{
    ChartKind, ChartSeries, ChartSpec, ErrorAmount, ErrorBars, ErrorSide, LegendPlace, Look, MAX_ROWS, MAX_SERIES, Mark, Paint, Rgb, Stroke,
    Trend, TrendKind,
};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DrawTextW, HGDIOBJ, InvalidateRect, ScreenToClient,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetClientRect, GetCursorPos, GetWindowLongPtrW, IDCANCEL, IDOK, PostMessageW, SendMessageW,
    SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_GETFONT, WM_INITDIALOG, WM_LBUTTONDOWN, WM_MOUSEWHEEL,
};

use crate::chart_designs::{self as designs, Element};
use crate::clipboard::TextClipboard;
use crate::drawn_dialog::*;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// The sheet's field asks to move: `WPARAM` is a [`Step`]'s place.
const MOVE_CELL: u32 = 0x8000 + 41;
const PASTE_CELLS: u32 = 0x8000 + 42;

/// The tab the dialog opens on.
pub(crate) const KIND_TAB: usize = 0;
pub(crate) const DATA_TAB: usize = 1;
pub(crate) const PARTS_TAB: usize = 2;
pub(crate) const DESIGN_TAB: usize = 3;
pub(crate) const FORMAT_TAB: usize = 4;
pub(crate) const SERIES_TAB: usize = 5;

const PREVIEW: u16 = 5390;
const STATUS: u16 = 5391;
// 종류
const KIND_LIST: u16 = 5401;
const GAP: u16 = 5403;
const OVERLAP: u16 = 5405;
const HOLE: u16 = 5407;
// 데이터
const CELL_NAME: u16 = 5500;
const CELL: u16 = 5501;
const GRID: u16 = 5502;
const ADD_ROW: u16 = 5503;
const DROP_ROW: u16 = 5504;
const ADD_COLUMN: u16 = 5505;
const DROP_COLUMN: u16 = 5506;
const TURN: u16 = 5507;
// 구성 요소
const TITLE: u16 = 5601;
const TITLE_TEXT: u16 = 5602;
const X_TITLE: u16 = 5603;
const X_TITLE_TEXT: u16 = 5604;
const Y_TITLE: u16 = 5605;
const Y_TITLE_TEXT: u16 = 5606;
const LEGEND: u16 = 5608;
const LABEL_VALUE: u16 = 5610;
const LABEL_PERCENT: u16 = 5611;
const LABEL_CATEGORY: u16 = 5612;
const LABEL_SERIES: u16 = 5613;
const LABEL_PLACE: u16 = 5615;
const Y_GRID: u16 = 5617;
const Y_MINOR: u16 = 5618;
const X_GRID: u16 = 5619;
const X_MINOR: u16 = 5620;
const X_AXIS: u16 = 5622;
const Y_AXIS: u16 = 5623;
const TABLE: u16 = 5624;
const TABLE_KEYS: u16 = 5625;
// 디자인
const LAYOUTS: u16 = 5701;
const STYLES: u16 = 5703;
const COLOURS: u16 = 5710;
// 서식
const ELEMENT: u16 = 5801;
const FILL: u16 = 5803;
const FILL_FROM: u16 = 5804;
const FILL_TO: u16 = 5805;
const FILL_WAY: u16 = 5807;
const LINE: u16 = 5809;
const LINE_COLOUR: u16 = 5810;
const LINE_WIDTH: u16 = 5812;
const LINE_DASH: u16 = 5813;
const FONT: u16 = 5815;
const FONT_SIZE: u16 = 5817;
const FONT_COLOUR: u16 = 5818;
const BOLD: u16 = 5819;
const ITALIC: u16 = 5820;
const FONT_AUTO: u16 = 5821;
const AXIS_MIN: u16 = 5824;
const AXIS_MAX: u16 = 5826;
const AXIS_UNIT: u16 = 5828;
const NUMBER_FORMAT: u16 = 5830;
const RESET: u16 = 5831;
// 계열
const SERIES: u16 = 5901;
const DRAWN: u16 = 5904;
const SECOND: u16 = 5905;
const TREND: u16 = 5907;
const TREND_PART: u16 = 5909;
const FORWARD: u16 = 5911;
const BACKWARD: u16 = 5913;
const EQUATION: u16 = 5914;
const SQUARE: u16 = 5915;
const ERRORS: u16 = 5917;
const ERROR_AMOUNT: u16 = 5918;
const ERROR_SIDE: u16 = 5920;
const ERROR_CAP: u16 = 5921;

const LEGENDS: [(&str, Option<LegendPlace>); 6] = [
    ("없음", None), ("오른쪽", Some(LegendPlace::Right)), ("왼쪽", Some(LegendPlace::Left)), ("위쪽", Some(LegendPlace::Top)),
    ("아래쪽", Some(LegendPlace::Bottom)), ("오른쪽 위", Some(LegendPlace::Corner)),
];
const FORMATS: [&str; 10] = ["자료대로", "0", "0.0", "0.00", "#,##0", "#,##0.0", "0%", "0.0%", "#,##0\"원\"", "\"₩\"#,##0"];

const MARKS: [(&str, Mark); 3] = [("막대", Mark::Column), ("꺾은선", Mark::Line), ("영역", Mark::Area)];
/// 추세선 choices after 없음; the number is the 차수 or 구간 a new one starts with.
const TRENDS: [(&str, TrendKind); 6] = [
    ("선형", TrendKind::Linear), ("지수", TrendKind::Exponential), ("로그", TrendKind::Logarithmic), ("다항식", TrendKind::Polynomial(2)),
    ("거듭제곱", TrendKind::Power), ("이동 평균", TrendKind::Moving(2)),
];
const ERROR_KINDS: [(&str, ErrorAmount); 4] = [
    ("고정값", ErrorAmount::Fixed(1.0)), ("백분율", ErrorAmount::Percent(5.0)), ("표준 편차", ErrorAmount::Deviation(1.0)),
    ("표준 오차", ErrorAmount::Standard),
];
const SIDES: [(&str, ErrorSide); 3] = [("모두", ErrorSide::Both), ("음의 값", ErrorSide::Minus), ("양의 값", ErrorSide::Plus)];

static TABS: [&str; 6] = ["종류", "데이터", "구성 요소", "디자인", "서식", "계열"];
static DECOR: [Decor; 1] = [Decor::Tabs { x: 382, y: 14, labels: &TABS }];
static LAYOUT: Layout = Layout { width: 880, height: 500, controls: CONTROLS, decor: &DECOR };

const fn swatch(index: u16) -> Control {
    let (column, row) = ((index % 3) as i32, (index / 3) as i32);
    c(COLOURS + index, Kind::OwnerButton, [384 + column * 128, 312 + row * 52, 118, 44], "")
}

const CONTROLS: &[Control] = &[
    c(OK, Kind::DefaultButton, [784, 16, 80, 28], "확인(&D)"),
    c(CANCEL, Kind::Button, [784, 50, 80, 28], "취소"),
    c(5389, Kind::Section, [16, 14, 330, 16], "미리 보기"),
    c(PREVIEW, Kind::OwnerStatic, [16, 40, 340, 250], ""),
    c(STATUS, Kind::Status, [16, 300, 340, 40], ""),
    // 종류
    c(5400, Kind::Section, [372, 52, 390, 16], "차트 종류"),
    c(KIND_LIST, Kind::List, [373, 78, 250, 408], ""),
    c(5402, Kind::Label, [640, 80, 120, 20], "간격 너비"),
    field(GAP, [644, 106, 60, 18], "%"),
    c(5404, Kind::Label, [640, 140, 120, 20], "겹치기"),
    field(OVERLAP, [644, 166, 60, 18], "%"),
    c(5406, Kind::Label, [640, 200, 120, 20], "도넛 구멍 크기"),
    field(HOLE, [644, 226, 60, 18], "%"),
    // 데이터
    c(CELL_NAME, Kind::Label, [372, 52, 110, 22], ""),
    field(CELL, [490, 54, 272, 18], ""),
    c(GRID, Kind::OwnerStatic, [372, 84, 394, 336], ""),
    c(ADD_ROW, Kind::Button, [372, 430, 72, 26], "행 넣기"),
    c(DROP_ROW, Kind::Button, [450, 430, 72, 26], "행 지우기"),
    c(ADD_COLUMN, Kind::Button, [528, 430, 72, 26], "열 넣기"),
    c(DROP_COLUMN, Kind::Button, [606, 430, 72, 26], "열 지우기"),
    c(TURN, Kind::Button, [684, 430, 82, 26], "행/열 전환"),
    c(5508, Kind::Label, [372, 464, 394, 20], "Enter·Tab·화살표로 옮기고, 표에서 복사한 내용을 붙여 넣습니다."),
    // 구성 요소
    c(5600, Kind::Section, [372, 52, 390, 16], "제목"),
    c(TITLE, Kind::Check, [384, 78, 110, 18], "차트 제목"),
    field(TITLE_TEXT, [504, 77, 250, 18], ""),
    c(X_TITLE, Kind::Check, [384, 108, 110, 18], "항목 축 제목"),
    field(X_TITLE_TEXT, [504, 107, 250, 18], ""),
    c(Y_TITLE, Kind::Check, [384, 138, 110, 18], "값 축 제목"),
    field(Y_TITLE_TEXT, [504, 137, 250, 18], ""),
    c(5607, Kind::Section, [372, 172, 390, 16], "범례"),
    c(LEGEND, Kind::Combo, [384, 196, 160, 24], ""),
    c(5609, Kind::Section, [372, 234, 390, 16], "데이터 레이블"),
    c(LABEL_VALUE, Kind::Check, [384, 260, 60, 18], "값"),
    c(LABEL_PERCENT, Kind::Check, [450, 260, 74, 18], "백분율"),
    c(LABEL_CATEGORY, Kind::Check, [530, 260, 86, 18], "항목 이름"),
    c(LABEL_SERIES, Kind::Check, [622, 260, 86, 18], "계열 이름"),
    c(5614, Kind::Label, [384, 288, 40, 24], "위치"),
    c(LABEL_PLACE, Kind::Combo, [430, 288, 160, 24], ""),
    c(5616, Kind::Section, [372, 328, 390, 16], "눈금선"),
    c(Y_GRID, Kind::Check, [384, 354, 150, 18], "값 축 주 눈금선"),
    c(Y_MINOR, Kind::Check, [560, 354, 160, 18], "값 축 보조 눈금선"),
    c(X_GRID, Kind::Check, [384, 380, 150, 18], "항목 축 주 눈금선"),
    c(X_MINOR, Kind::Check, [560, 380, 160, 18], "항목 축 보조 눈금선"),
    c(5621, Kind::Section, [372, 416, 390, 16], "축"),
    c(X_AXIS, Kind::Check, [384, 442, 150, 18], "항목 축 보이기"),
    c(Y_AXIS, Kind::Check, [560, 442, 150, 18], "값 축 보이기"),
    c(TABLE, Kind::Check, [384, 468, 150, 18], "데이터 표"),
    c(TABLE_KEYS, Kind::Check, [560, 468, 160, 18], "표에 범례 표지"),
    // 디자인
    c(5700, Kind::Section, [372, 52, 190, 16], "레이아웃"),
    c(LAYOUTS, Kind::List, [373, 78, 190, 192], ""),
    c(5702, Kind::Section, [580, 52, 186, 16], "스타일"),
    c(STYLES, Kind::List, [581, 78, 184, 192], ""),
    c(5704, Kind::Section, [372, 286, 390, 16], "색"),
    swatch(0), swatch(1), swatch(2), swatch(3), swatch(4), swatch(5), swatch(6), swatch(7), swatch(8),
    // 서식
    c(5800, Kind::Label, [372, 52, 64, 24], "요소 고르기"),
    c(ELEMENT, Kind::Combo, [446, 52, 316, 24], ""),
    c(5802, Kind::Section, [372, 90, 390, 16], "채우기"),
    c(FILL, Kind::Combo, [384, 114, 110, 24], ""),
    c(FILL_FROM, Kind::OwnerButton, [504, 114, 60, 24], "색"),
    c(FILL_TO, Kind::OwnerButton, [572, 114, 60, 24], "끝 색"),
    c(5806, Kind::Label, [640, 114, 30, 24], "방향"),
    c(FILL_WAY, Kind::Combo, [672, 114, 94, 24], ""),
    c(5808, Kind::Section, [372, 152, 390, 16], "선"),
    c(LINE, Kind::Combo, [384, 176, 110, 24], ""),
    c(LINE_COLOUR, Kind::OwnerButton, [504, 176, 60, 24], "색"),
    c(5811, Kind::Label, [572, 176, 30, 24], "굵기"),
    field(LINE_WIDTH, [608, 179, 30, 18], "pt"),
    c(LINE_DASH, Kind::Combo, [672, 176, 94, 24], ""),
    c(5814, Kind::Section, [372, 214, 390, 16], "글자"),
    c(FONT, Kind::Combo, [384, 238, 180, 24], ""),
    c(5816, Kind::Label, [572, 238, 30, 24], "크기"),
    field(FONT_SIZE, [608, 241, 30, 18], "pt"),
    c(FONT_COLOUR, Kind::OwnerButton, [672, 238, 60, 24], "색"),
    c(BOLD, Kind::Check, [384, 272, 70, 18], "굵게"),
    c(ITALIC, Kind::Check, [464, 272, 80, 18], "기울임"),
    c(FONT_AUTO, Kind::Check, [672, 272, 90, 18], "차트 글자색"),
    c(5822, Kind::Section, [372, 306, 390, 16], "축 범위와 표시 형식"),
    c(5823, Kind::Label, [384, 330, 50, 24], "최솟값"),
    field(AXIS_MIN, [444, 333, 70, 18], ""),
    c(5825, Kind::Label, [540, 330, 50, 24], "최댓값"),
    field(AXIS_MAX, [602, 333, 70, 18], ""),
    c(5827, Kind::Label, [384, 362, 50, 24], "주 단위"),
    field(AXIS_UNIT, [444, 365, 70, 18], ""),
    c(5829, Kind::Label, [540, 362, 56, 24], "표시 형식"),
    c(NUMBER_FORMAT, Kind::EditCombo, [598, 362, 168, 24], ""),
    c(5832, Kind::Label, [384, 392, 380, 20], "비워 두면 자료에 맞춥니다."),
    c(RESET, Kind::Button, [384, 424, 120, 26], "처음 서식으로"),
    // 계열
    c(5900, Kind::Label, [372, 52, 64, 24], "계열"),
    c(SERIES, Kind::Combo, [446, 52, 316, 24], ""),
    c(5902, Kind::Section, [372, 94, 390, 16], "혼합형"),
    c(5903, Kind::Label, [384, 118, 50, 24], "그리기"),
    c(DRAWN, Kind::Combo, [444, 118, 120, 24], ""),
    c(SECOND, Kind::Check, [590, 121, 150, 18], "보조 축으로 그리기"),
    c(5906, Kind::Section, [372, 160, 390, 16], "추세선"),
    c(TREND, Kind::Combo, [384, 184, 150, 24], ""),
    c(5908, Kind::Label, [556, 184, 64, 24], "차수/구간"),
    field(TREND_PART, [628, 187, 50, 18], ""),
    c(5910, Kind::Label, [384, 218, 74, 24], "앞으로 예측"),
    field(FORWARD, [466, 221, 60, 18], "구간"),
    c(5912, Kind::Label, [556, 218, 64, 24], "뒤로 예측"),
    field(BACKWARD, [628, 221, 60, 18], "구간"),
    c(EQUATION, Kind::Check, [384, 254, 160, 18], "수식을 차트에 표시"),
    c(SQUARE, Kind::Check, [556, 254, 206, 18], "R-제곱 값을 차트에 표시"),
    c(5916, Kind::Section, [372, 292, 390, 16], "오차 막대"),
    c(ERRORS, Kind::Combo, [384, 316, 150, 24], ""),
    field(ERROR_AMOUNT, [556, 319, 80, 18], ""),
    c(5919, Kind::Label, [384, 350, 40, 24], "방향"),
    c(ERROR_SIDE, Kind::Combo, [434, 350, 100, 24], ""),
    c(ERROR_CAP, Kind::Check, [556, 353, 160, 18], "끝 모양 보이기"),
    c(5922, Kind::Label, [384, 392, 380, 20], "추세선과 오차 막대의 선은 서식에서 요소를 골라 바꿉니다."),
];

/// Rows and columns of the sheet count its names: (0, 0) is the empty corner.
type Place = (usize, usize);

struct State {
    /// The stored part a chosen chart was read from; empty for a new one.
    source: Vec<u8>,
    ratio: f64,
    spec: RefCell<ChartSpec>,
    tab: Cell<usize>,
    /// Set while the dialog itself fills controls, whose notices then mean nothing.
    filling: Cell<bool>,
    cell: Cell<Place>,
    top: Cell<Place>,
    element: Cell<usize>,
    /// The series the 계열 tab shows.
    series: Cell<usize>,
    fonts: Vec<String>,
    accepted: Cell<bool>,
}

/// Shows the dialog for `spec` on `tab`; the changed chart for 확인. `ratio` is the object's width
/// over its height.
pub(crate) fn edit(owner: HWND, title: &str, spec: ChartSpec, source: Vec<u8>, ratio: f64, tab: usize) -> Option<ChartSpec> {
    let mut fonts = vec!["자동".to_owned()];
    fonts.extend(crate::font_check::installed_families());
    let state = State {
        source, ratio, spec: RefCell::new(spec), tab: Cell::new(tab.min(SERIES_TAB)), filling: Cell::new(false), cell: Cell::new((1, 1)),
        top: Cell::new((0, 0)), element: Cell::new(0), series: Cell::new(0), fonts, accepted: Cell::new(false),
    };
    let template = hd::template(title, &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.accepted.get().then(|| state.spec.into_inner())
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn refresh(window: HWND) {
    repaint(window, &[PREVIEW]);
}

fn show_tab(window: HWND, state: &State) {
    let tab = state.tab.get();
    for control in CONTROLS {
        if (5400..6000).contains(&control.id) {
            show(window, control.id, usize::from((control.id - 5400) / 100) == tab);
        }
    }
    hd::set_active_tab(window, tab);
    fill_tab(window, state);
    let first = [KIND_LIST, CELL, TITLE, LAYOUTS, ELEMENT, SERIES][tab];
    if let Some(control) = item(window, first) {
        const WM_NEXTDLGCTL: u32 = 0x0028;
        let _ = unsafe { PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(control.0 as usize), LPARAM(1)) };
    }
}

fn fill_tab(window: HWND, state: &State) {
    state.filling.set(true);
    match state.tab.get() {
        KIND_TAB => fill_kinds(window, &state.spec.borrow()),
        DATA_TAB => show_cell(window, state),
        PARTS_TAB => fill_parts(window, &state.spec.borrow()),
        DESIGN_TAB => {
            fill_list(window, LAYOUTS, &designs::LAYOUTS, None);
            fill_list(window, STYLES, &designs::STYLES, None);
        }
        FORMAT_TAB => fill_elements(window, state),
        _ => fill_series(window, state),
    }
    state.filling.set(false);
}

fn fill_kinds(window: HWND, spec: &ChartSpec) {
    let names: Vec<&str> = designs::KINDS.iter().map(|kind| kind.name).collect();
    fill_list(window, KIND_LIST, &names, designs::kind_of(spec));
    set_text(window, GAP, &spec.gap.to_string());
    set_text(window, OVERLAP, &spec.overlap.to_string());
    set_text(window, HOLE, &spec.hole.to_string());
    let bars = matches!(spec.kind, ChartKind::Column | ChartKind::Bar | ChartKind::Combo);
    enable(window, &[GAP, 5402], bars);
    enable(window, &[OVERLAP, 5404], bars && !spec.solid && spec.stacking == Default::default());
    enable(window, &[HOLE, 5406], spec.kind == ChartKind::Doughnut);
    set_text(window, STATUS, match spec.kind {
        ChartKind::Other => "목록에 없는 종류입니다. 데이터와 서식을 고칠 수 있고, 목록에서 고르면 그 종류로 바뀝니다.",
        ChartKind::Combo => "계열마다 막대, 꺾은선, 영역과 보조 축을 고르려면 계열을 누르세요.",
        ChartKind::Bubble => "항목은 가로 값이고, 계열마다 세로 값과 거품 크기가 있습니다.",
        ChartKind::Stock if spec.volume => "첫 계열은 거래량 막대로 왼쪽 축에, 나머지 가격은 오른쪽 보조 축에 그립니다.",
        ChartKind::Surface => "항목은 가로, 계열은 깊이로 놓이고, 값의 구간마다 색이 다릅니다. 범례는 값의 구간입니다.",
        _ => "",
    });
}

/// 위치 choices of the data labels for a kind, with their stored codes.
fn label_places(spec: &ChartSpec) -> &'static [(&'static str, &'static str)] {
    match spec.kind {
        ChartKind::Column | ChartKind::Bar | ChartKind::Line | ChartKind::Area if spec.solid => &[("자동", "")],
        ChartKind::Column | ChartKind::Bar if spec.stacking == Default::default() => {
            &[("자동", ""), ("바깥쪽 끝", "outEnd"), ("안쪽 끝", "inEnd"), ("가운데", "ctr"), ("안쪽 밑", "inBase")]
        }
        ChartKind::Column | ChartKind::Bar => &[("자동", ""), ("가운데", "ctr"), ("안쪽 끝", "inEnd"), ("안쪽 밑", "inBase")],
        ChartKind::Pie => &[("자동", ""), ("바깥쪽 끝", "outEnd"), ("안쪽 끝", "inEnd"), ("가운데", "ctr")],
        ChartKind::Line | ChartKind::Scatter | ChartKind::Stock => &[("자동", ""), ("위쪽", "t"), ("아래쪽", "b"), ("왼쪽", "l"), ("오른쪽", "r"), ("가운데", "ctr")],
        _ => &[("자동", "")],
    }
}

fn fill_parts(window: HWND, spec: &ChartSpec) {
    let axes = !spec.kind.round();
    for (check, field, title) in [
        (TITLE, TITLE_TEXT, &spec.title), (X_TITLE, X_TITLE_TEXT, &spec.x_axis.title), (Y_TITLE, Y_TITLE_TEXT, &spec.y_axis.title),
    ] {
        tick(window, check, title.shown);
        set_text(window, field, &title.text.replace('\n', " "));
        enable(window, &[field], title.shown);
    }
    let names: Vec<&str> = LEGENDS.iter().map(|(name, _)| *name).collect();
    refill_combo(window, LEGEND, &names, LEGENDS.iter().position(|(_, place)| *place == spec.legend).unwrap_or(0));
    tick(window, LABEL_VALUE, spec.labels.value);
    tick(window, LABEL_PERCENT, spec.labels.percent);
    tick(window, LABEL_CATEGORY, spec.labels.category);
    tick(window, LABEL_SERIES, spec.labels.series);
    // A 표면형 shows its values by colour, not by labels.
    enable(window, &[LABEL_VALUE, LABEL_PERCENT, LABEL_CATEGORY, LABEL_SERIES], spec.kind != ChartKind::Surface);
    let places = label_places(spec);
    let names: Vec<&str> = places.iter().map(|(name, _)| *name).collect();
    refill_combo(window, LABEL_PLACE, &names, places.iter().position(|(_, code)| *code == spec.labels.place).unwrap_or(0));
    enable(window, &[LABEL_PLACE, 5614], spec.labels.shown() && places.len() > 1);
    tick(window, Y_GRID, spec.y_axis.grid);
    tick(window, Y_MINOR, spec.y_axis.minor_grid);
    tick(window, X_GRID, spec.x_axis.grid);
    tick(window, X_MINOR, spec.x_axis.minor_grid);
    tick(window, X_AXIS, spec.x_axis.shown);
    tick(window, Y_AXIS, spec.y_axis.shown);
    enable(window, &[X_TITLE, Y_TITLE, Y_GRID, Y_MINOR, X_GRID, X_MINOR, X_AXIS, Y_AXIS], axes);
    tick(window, TABLE, spec.table.shown);
    tick(window, TABLE_KEYS, spec.table.keys);
    enable(window, &[TABLE], spec.takes_table());
    enable(window, &[TABLE_KEYS], spec.takes_table() && spec.table.shown);
}

// ---- 계열 ----

fn fill_series(window: HWND, state: &State) {
    let spec = state.spec.borrow();
    let chosen = state.series.get().min(spec.series.len().saturating_sub(1));
    state.series.set(chosen);
    let names: Vec<String> = spec.series.iter().enumerate()
        .map(|(index, series)| if series.name.is_empty() { format!("계열 {}", index + 1) } else { series.name.clone() }).collect();
    refill_combo(window, SERIES, &names.iter().map(String::as_str).collect::<Vec<_>>(), chosen);
    let Some(series) = spec.series.get(chosen) else { return };

    refill_combo(window, DRAWN, &MARKS.map(|(name, _)| name), MARKS.iter().position(|(_, mark)| *mark == series.drawn).unwrap_or(0));
    tick(window, SECOND, series.second);
    enable(window, &[DRAWN, SECOND, 5903], spec.kind == ChartKind::Combo);

    let names: Vec<&str> = std::iter::once("없음").chain(TRENDS.iter().map(|(name, _)| *name)).collect();
    let same = |a: TrendKind, b: TrendKind| std::mem::discriminant(&a) == std::mem::discriminant(&b);
    let trend = series.trend.as_ref();
    let place = trend.and_then(|trend| TRENDS.iter().position(|(_, kind)| same(*kind, trend.kind)));
    refill_combo(window, TREND, &names, place.map_or(0, |place| place + 1));
    let part = match trend.map(|trend| trend.kind) {
        Some(TrendKind::Polynomial(part) | TrendKind::Moving(part)) => Some(part),
        _ => None,
    };
    set_text(window, TREND_PART, &part.map_or_else(String::new, |part| part.to_string()));
    set_text(window, FORWARD, &trend.map_or_else(String::new, |trend| shown(trend.forward)));
    set_text(window, BACKWARD, &trend.map_or_else(String::new, |trend| shown(trend.backward)));
    tick(window, EQUATION, trend.is_some_and(|trend| trend.equation));
    tick(window, SQUARE, trend.is_some_and(|trend| trend.square));
    let takes = spec.takes_trends();
    let curve = takes && trend.is_some_and(|trend| !matches!(trend.kind, TrendKind::Moving(_)));
    enable(window, &[TREND], takes);
    enable(window, &[TREND_PART, 5908], takes && part.is_some());
    enable(window, &[FORWARD, BACKWARD, EQUATION, SQUARE, 5910, 5912], curve);

    let names: Vec<&str> = std::iter::once("없음").chain(ERROR_KINDS.iter().map(|(name, _)| *name)).collect();
    let errors = series.errors.as_ref();
    let place = errors.map_or(0, |errors| match errors.amount {
        ErrorAmount::Fixed(_) => 1,
        ErrorAmount::Percent(_) => 2,
        ErrorAmount::Deviation(_) => 3,
        ErrorAmount::Standard => 4,
    });
    refill_combo(window, ERRORS, &names, place);
    let amount = errors.and_then(|errors| error_amount(errors.amount));
    set_text(window, ERROR_AMOUNT, &amount.map_or_else(String::new, shown));
    let side = errors.map_or(ErrorSide::Both, |errors| errors.side);
    refill_combo(window, ERROR_SIDE, &SIDES.map(|(name, _)| name), SIDES.iter().position(|(_, known)| *known == side).unwrap_or(0));
    tick(window, ERROR_CAP, errors.is_none_or(|errors| errors.cap));
    let takes = spec.takes_errors();
    enable(window, &[ERRORS], takes);
    enable(window, &[ERROR_AMOUNT], takes && amount.is_some());
    enable(window, &[ERROR_SIDE, ERROR_CAP, 5919], takes && errors.is_some());
}

fn error_amount(amount: ErrorAmount) -> Option<f64> {
    match amount {
        ErrorAmount::Fixed(amount) | ErrorAmount::Percent(amount) | ErrorAmount::Deviation(amount) => Some(amount),
        ErrorAmount::Standard => None,
    }
}

/// Changes the series the 계열 tab shows; `again` fills the tab for what came of it.
fn change_series(window: HWND, state: &State, again: bool, change_one: impl FnOnce(&mut ChartSeries)) {
    let index = state.series.get();
    change(window, state, |spec| {
        if let Some(series) = spec.series.get_mut(index) {
            change_one(series);
        }
        designs::set_second_axis(spec);
    });
    if again {
        state.filling.set(true);
        fill_series(window, state);
        state.filling.set(false);
    }
}

fn series_command(window: HWND, state: &State, id: u16, code: u16) {
    let chosen = || hd::combo_selection(window, id).unwrap_or(0);
    let trend = |again: bool, set: &dyn Fn(&mut Trend)| {
        change_series(window, state, again, |series| {
            if let Some(trend) = series.trend.as_mut() {
                set(trend);
            }
        });
    };
    let errors = |set: &dyn Fn(&mut ErrorBars)| {
        change_series(window, state, false, |series| {
            if let Some(errors) = series.errors.as_mut() {
                set(errors);
            }
        });
    };
    match (id, code) {
        (SERIES, CHOSEN) => {
            state.series.set(chosen());
            state.filling.set(true);
            fill_series(window, state);
            state.filling.set(false);
        }
        (DRAWN, CHOSEN) => {
            if let Some((_, mark)) = MARKS.get(chosen()) {
                change_series(window, state, false, |series| series.drawn = *mark);
            }
        }
        (SECOND, 0) => {
            let on = checked(window, SECOND);
            change_series(window, state, false, |series| series.second = on);
        }
        (TREND, CHOSEN) => {
            let kind = chosen().checked_sub(1).and_then(|index| TRENDS.get(index)).map(|(_, kind)| *kind);
            change_series(window, state, true, |series| {
                series.trend = kind.map(|kind| Trend { kind, ..series.trend.take().unwrap_or_default() });
            });
        }
        (TREND_PART, EN_CHANGE) => {
            let Some(part) = number(window, TREND_PART).map(|part| part.round().clamp(2.0, 255.0) as u8) else { return };
            trend(false, &|trend| trend.kind = match trend.kind {
                TrendKind::Polynomial(_) => TrendKind::Polynomial(part.min(6)),
                TrendKind::Moving(_) => TrendKind::Moving(part),
                kind => kind,
            });
        }
        (FORWARD | BACKWARD, EN_CHANGE) => {
            let reach = number(window, id).unwrap_or(0.0).clamp(0.0, 1_000.0);
            trend(false, &|trend| if id == FORWARD { trend.forward = reach } else { trend.backward = reach });
        }
        (EQUATION | SQUARE, 0) => {
            let on = checked(window, id);
            trend(false, &|trend| if id == EQUATION { trend.equation = on } else { trend.square = on });
        }
        (ERRORS, CHOSEN) => {
            let amount = chosen().checked_sub(1).and_then(|index| ERROR_KINDS.get(index)).map(|(_, amount)| *amount);
            change_series(window, state, true, |series| {
                series.errors = amount.map(|amount| ErrorBars { amount, ..series.errors.take().unwrap_or_default() });
            });
        }
        (ERROR_AMOUNT, EN_CHANGE) => {
            let Some(value) = number(window, ERROR_AMOUNT).filter(|value| *value >= 0.0) else { return };
            errors(&|errors| errors.amount = match errors.amount {
                ErrorAmount::Fixed(_) => ErrorAmount::Fixed(value),
                ErrorAmount::Percent(_) => ErrorAmount::Percent(value),
                ErrorAmount::Deviation(_) => ErrorAmount::Deviation(value),
                ErrorAmount::Standard => ErrorAmount::Standard,
            });
        }
        (ERROR_SIDE, CHOSEN) => {
            if let Some((_, side)) = SIDES.get(chosen()) {
                errors(&|errors| errors.side = *side);
            }
        }
        (ERROR_CAP, 0) => {
            let on = checked(window, ERROR_CAP);
            errors(&|errors| errors.cap = on);
        }
        _ => {}
    }
}

// ---- 서식 ----

fn element(state: &State) -> Element {
    designs::elements(&state.spec.borrow()).get(state.element.get()).map_or(Element::Area, |(element, _)| *element)
}

fn fill_elements(window: HWND, state: &State) {
    let list = designs::elements(&state.spec.borrow());
    state.element.set(state.element.get().min(list.len() - 1));
    let names: Vec<&str> = list.iter().map(|(_, name)| name.as_str()).collect();
    refill_combo(window, ELEMENT, &names, state.element.get());
    fill_look(window, state);
}

fn fill_look(window: HWND, state: &State) {
    let element = element(state);
    let mut spec = state.spec.borrow().clone();
    let look = element.look(&spec);
    refill_combo(window, FILL, &["자동", "없음", "단색", "그러데이션"], paint_index(&look.fill));
    let way = if let Paint::Gradient(_, _, angle) = look.fill { direction_index(angle) } else { 0 };
    refill_combo(window, FILL_WAY, &DIRECTIONS.map(|(name, _)| name), way);
    let line = if look.line.paint == Paint::None { 1 } else { usize::from(look.line.paint != Paint::Auto) * 2 };
    refill_combo(window, LINE, &["자동", "없음", "단색"], line);
    set_text(window, LINE_WIDTH, &if look.line.width > 0.0 { shown(look.line.width) } else { String::new() });
    refill_combo(window, LINE_DASH, &DASH_NAMES, usize::from(look.line.dash).min(DASH_NAMES.len() - 1));
    let fonts: Vec<&str> = state.fonts.iter().map(String::as_str).collect();
    refill_combo(window, FONT, &fonts, state.fonts.iter().skip(1).position(|name| *name == look.font.name).map_or(0, |index| index + 1));
    set_text(window, FONT_SIZE, &if look.font.size > 0.0 { shown(look.font.size) } else { String::new() });
    tick(window, BOLD, look.font.bold);
    tick(window, ITALIC, look.font.italic);
    tick(window, FONT_AUTO, look.font.color.is_none());
    let format = match element {
        Element::XAxis => spec.x_axis.format.clone(),
        Element::YAxis => spec.y_axis.format.clone(),
        Element::SecondAxis => spec.second_axis.format.clone(),
        Element::Labels => spec.labels.format.clone(),
        _ => String::new(),
    };
    refill_combo(window, NUMBER_FORMAT, &FORMATS, 0);
    set_text(window, NUMBER_FORMAT, if format.is_empty() { FORMATS[0] } else { &format });
    let scatter = spec.kind.measured();
    let axis = element.axis(&mut spec).cloned();
    let ranged = matches!(element, Element::YAxis | Element::SecondAxis) || (scatter && element == Element::XAxis);
    for (id, value) in [
        (AXIS_MIN, axis.as_ref().and_then(|axis| axis.min)), (AXIS_MAX, axis.as_ref().and_then(|axis| axis.max)),
        (AXIS_UNIT, axis.as_ref().and_then(|axis| axis.unit)),
    ] {
        set_text(window, id, &value.map_or_else(String::new, shown));
    }
    enable(window, &[AXIS_MIN, AXIS_MAX, AXIS_UNIT, 5823, 5825, 5827], ranged);
    enable(window, &[NUMBER_FORMAT, 5829], ranged || element == Element::Labels);
    enable(window, &[FILL], element.has_fill());
    enable(window, &[FONT, FONT_SIZE, FONT_COLOUR, BOLD, ITALIC, FONT_AUTO, 5816], element.has_font());
    enable_look(window, &look, element);
}

fn enable_look(window: HWND, look: &Look, element: Element) {
    let fill = if element.has_fill() { paint_index(&look.fill) } else { 0 };
    enable(window, &[FILL_FROM], fill >= 2);
    enable(window, &[FILL_TO, FILL_WAY, 5806], fill == 3);
    let line = element.has_line();
    let lined = line && look.line.paint != Paint::None;
    enable(window, &[LINE], line);
    enable(window, &[LINE_COLOUR], lined && look.line.paint != Paint::Auto);
    enable(window, &[LINE_WIDTH, LINE_DASH, 5811], lined);
    repaint(window, &[FILL_FROM, FILL_TO, LINE_COLOUR, FONT_COLOUR]);
}

fn change_look(window: HWND, state: &State, change: impl FnOnce(&mut Look)) {
    let element = element(state);
    let mut look = element.look(&state.spec.borrow());
    change(&mut look);
    element.set_look(&mut state.spec.borrow_mut(), look.clone());
    enable_look(window, &look, element);
    refresh(window);
}

/// Reads 최솟값, 최댓값, 주 단위 and 표시 형식; a field that is not a number is left for later.
fn read_axis(window: HWND, state: &State) {
    let element = element(state);
    let part = |id: u16| {
        let typed = text(window, id);
        if typed.trim().is_empty() { Some(None) } else { number(window, id).map(Some) }
    };
    let (Some(min), Some(max), Some(unit)) = (part(AXIS_MIN), part(AXIS_MAX), part(AXIS_UNIT)) else {
        return set_text(window, STATUS, "축의 값에는 수를 입력하세요.");
    };
    let typed = text(window, NUMBER_FORMAT);
    let format = if typed == FORMATS[0] { String::new() } else { typed.trim().to_owned() };
    let mut spec = state.spec.borrow_mut();
    if element == Element::Labels {
        spec.labels.format = format;
    } else if let Some(axis) = element.axis(&mut spec) {
        if min.zip(max).is_some_and(|(min, max)| min >= max) || unit.is_some_and(|unit| unit <= 0.0) {
            drop(spec);
            return set_text(window, STATUS, "최솟값은 최댓값보다 작고 주 단위는 0보다 커야 합니다.");
        }
        (axis.min, axis.max, axis.unit, axis.format) = (min, max, unit, format);
    }
    drop(spec);
    set_text(window, STATUS, "");
    refresh(window);
}

// ---- 데이터 ----

const ROW_HEIGHT: i32 = 22;
const NAME_WIDTH: i32 = 96;
const CELL_WIDTH: i32 = 74;

/// Columns of the sheet for one series: its values, and the sizes of a 거품형.
fn breadth(spec: &ChartSpec) -> usize {
    if spec.kind == ChartKind::Bubble { 2 } else { 1 }
}

/// The series a column after the names is of, and whether it has the sizes.
fn series_at(spec: &ChartSpec, column: usize) -> (usize, bool) {
    let column = column.saturating_sub(1);
    (column / breadth(spec), column % breadth(spec) == 1)
}

fn sheet_size(spec: &ChartSpec) -> Place {
    (spec.categories.len() + 1, spec.series.len() * breadth(spec) + 1)
}

fn new_series(spec: &ChartSpec, name: String) -> ChartSeries {
    let blank = vec![None; spec.categories.len()];
    let sizes = if spec.kind == ChartKind::Bubble { blank.clone() } else { Vec::new() };
    ChartSeries { name, values: blank, sizes, ..ChartSeries::default() }
}

fn cell_text(spec: &ChartSpec, (row, column): Place) -> String {
    match (row, column) {
        (0, 0) => String::new(),
        (0, column) if series_at(spec, column).1 => "거품 크기".to_owned(),
        (0, column) => spec.series.get(series_at(spec, column).0).map(|series| series.name.clone()).unwrap_or_default(),
        (row, 0) => spec.categories.get(row - 1).cloned().unwrap_or_default(),
        (row, column) => {
            let (index, sizes) = series_at(spec, column);
            let cells = spec.series.get(index).map(|series| if sizes { &series.sizes } else { &series.values });
            cells.and_then(|cells| cells.get(row - 1).copied().flatten()).map_or_else(String::new, shown)
        }
    }
}

/// False when a value is not a number.
fn set_cell(spec: &mut ChartSpec, (row, column): Place, text: &str) -> bool {
    match (row, column) {
        (0, 0) => return text.trim().is_empty(),
        (0, column) => {
            let (index, sizes) = series_at(spec, column);
            if let Some(series) = spec.series.get_mut(index).filter(|_| !sizes) {
                series.name = text.trim().to_owned();
            }
        }
        (row, 0) => {
            let value = designs::typed_number(text);
            if spec.kind.measured() && value.is_none() {
                return false;
            }
            let measured = value.filter(|_| spec.kind.measured());
            if let Some(name) = spec.categories.get_mut(row - 1) {
                *name = measured.map_or_else(|| text.trim().to_owned(), shown);
            }
        }
        (row, column) => {
            let value = designs::typed_number(text);
            if value.is_none() && !text.trim().is_empty() {
                return false;
            }
            let (index, sizes) = series_at(spec, column);
            let cells = spec.series.get_mut(index).map(|series| if sizes { &mut series.sizes } else { &mut series.values });
            if let Some(cell) = cells.and_then(|cells| cells.get_mut(row - 1)) {
                *cell = value;
            }
        }
    }
    true
}

fn visible(window: HWND) -> (usize, usize) {
    let mut area = RECT::default();
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    if let Some(grid) = item(window, GRID) {
        let _ = unsafe { GetClientRect(grid, &mut area) };
    }
    let (width, height) = (area.right * 96 / dpi, area.bottom * 96 / dpi);
    (((height / ROW_HEIGHT) - 1).max(1) as usize, ((width - NAME_WIDTH) / CELL_WIDTH).max(1) as usize)
}

/// Shows the chosen cell in the field and scrolls the sheet to it.
fn show_cell(window: HWND, state: &State) {
    let spec = state.spec.borrow();
    let (rows, columns) = sheet_size(&spec);
    let (row, column) = (state.cell.get().0.min(rows - 1), state.cell.get().1.min(columns - 1));
    state.cell.set((row, column));
    let (shown_rows, shown_columns) = visible(window);
    let (mut top, mut left) = state.top.get();
    // The names stay in sight, so only the rows and columns after them move.
    let settle = |first: &mut usize, at: usize, count: usize, all: usize| {
        let at = at.saturating_sub(1);
        *first = (*first).min(at).max((at + 1).saturating_sub(count)).min((all - 1).saturating_sub(count.min(all - 1)));
    };
    settle(&mut top, row, shown_rows, rows);
    settle(&mut left, column, shown_columns, columns);
    state.top.set((top, left));
    let was = state.filling.replace(true);
    set_text(window, CELL_NAME, match (row, column) {
        (0, 0) => "",
        (0, column) if series_at(&spec, column).1 => "",
        (0, _) => "계열 이름",
        (_, 0) if spec.kind.measured() => "가로 값",
        (_, 0) => "항목 이름",
        (_, column) if series_at(&spec, column).1 => "거품 크기",
        _ => "값",
    });
    set_text(window, CELL, &cell_text(&spec, (row, column)));
    if let Some(field) = item(window, CELL) {
        // EM_SETSEL: typing writes over the cell, as in a sheet.
        unsafe { SendMessageW(field, 0x00B1, Some(WPARAM(0)), Some(LPARAM(-1))) };
    }
    enable(window, &[CELL], (row, column) != (0, 0) && (row > 0 || !series_at(&spec, column).1));
    enable(window, &[DROP_ROW], rows > 2);
    enable(window, &[DROP_COLUMN], spec.series.len() > 1);
    state.filling.set(was);
    repaint(window, &[GRID]);
}

fn move_cell(window: HWND, state: &State, (down, right): (i32, i32)) {
    let (rows, columns) = sheet_size(&state.spec.borrow());
    let (mut row, mut column) = (state.cell.get().0 as i32 + down, state.cell.get().1 as i32 + right);
    // Tab goes on at the next row.
    if right > 0 && column >= columns as i32 && row + 1 < rows as i32 {
        (row, column) = (row + 1, 0);
    } else if right < 0 && column < 0 && row > 0 {
        (row, column) = (row - 1, columns as i32 - 1);
    }
    let place = (row.clamp(0, rows as i32 - 1) as usize, column.clamp(0, columns as i32 - 1) as usize);
    state.cell.set(if place == (0, 0) { (0, 1) } else { place });
    set_text(window, STATUS, "");
    show_cell(window, state);
}

fn change_sheet(window: HWND, state: &State, id: u16) {
    let (row, column) = state.cell.get();
    let mut spec = state.spec.borrow_mut();
    let (rows, _) = sheet_size(&spec);
    match id {
        ADD_ROW if rows <= MAX_ROWS => {
            let at = row.min(rows - 1);
            let name = if spec.kind.measured() { rows.to_string() } else { format!("항목 {rows}") };
            spec.categories.insert(at, name);
            for series in &mut spec.series {
                series.values.insert(at, None);
                if !series.sizes.is_empty() {
                    series.sizes.insert(at, None);
                }
                if at < series.points.len() {
                    series.points.insert(at, Paint::Auto);
                }
            }
            state.cell.set((at + 1, column));
        }
        DROP_ROW if rows > 2 && row > 0 => {
            spec.categories.remove(row - 1);
            for series in &mut spec.series {
                series.values.remove(row - 1);
                if row - 1 < series.sizes.len() {
                    series.sizes.remove(row - 1);
                }
                if row - 1 < series.points.len() {
                    series.points.remove(row - 1);
                }
            }
        }
        ADD_COLUMN if spec.series.len() < MAX_SERIES => {
            let at = if column == 0 { 0 } else { (series_at(&spec, column).0 + 1).min(spec.series.len()) };
            let made = new_series(&spec, format!("계열 {}", spec.series.len() + 1));
            spec.series.insert(at, made);
            state.cell.set((row, at * breadth(&spec) + 1));
        }
        DROP_COLUMN if spec.series.len() > 1 && column > 0 => {
            let at = series_at(&spec, column).0;
            spec.series.remove(at);
            designs::set_second_axis(&mut spec);
        }
        TURN if spec.categories.len() <= MAX_SERIES => {
            let turned = spec.transposed();
            *spec = turned;
            designs::set_second_axis(&mut spec);
            state.cell.set((column, row));
            state.top.set((0, 0));
        }
        DROP_ROW | DROP_COLUMN => {
            drop(spec);
            return set_text(window, STATUS, "지울 행이나 열의 칸을 고르세요. 한 줄은 남아야 합니다.");
        }
        _ => {
            drop(spec);
            return set_text(window, STATUS, "더 늘릴 수 없습니다.");
        }
    }
    drop(spec);
    set_text(window, STATUS, "");
    show_cell(window, state);
    refresh(window);
}

/// Cells copied from a table or sheet go in from the chosen cell on; the sheet grows for them.
fn paste(window: HWND, state: &State) {
    let Ok(Some(text)) = crate::clipboard::WindowsClipboard(window).read() else { return };
    let rows: Vec<Vec<&str>> = text.trim_end_matches(['\r', '\n']).lines().map(|line| line.split('\t').collect()).collect();
    if rows.len() == 1 && rows[0].len() == 1 {
        if let Some(field) = item(window, CELL) {
            // EM_REPLACESEL into the cell being typed.
            let wide: Vec<u16> = rows[0][0].encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(field, 0x00C2, Some(WPARAM(1)), Some(LPARAM(wide.as_ptr() as isize))) };
        }
        return;
    }
    let (top, left) = state.cell.get();
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut spec = state.spec.borrow_mut();
    let need = ((top + rows.len()).min(MAX_ROWS + 1), (left + width).min(MAX_SERIES * breadth(&spec) + 1));
    while spec.categories.len() + 1 < need.0 {
        let name = (spec.categories.len() + 1).to_string();
        let name = if spec.kind.measured() { name } else { format!("항목 {name}") };
        spec.categories.push(name);
        for series in &mut spec.series {
            if series.sizes.len() == series.values.len() {
                series.sizes.push(None);
            }
            series.values.push(None);
        }
    }
    while spec.series.len() * breadth(&spec) + 1 < need.1 {
        let made = new_series(&spec, format!("계열 {}", spec.series.len() + 1));
        spec.series.push(made);
    }
    let mut skipped = 0;
    for (row, cells) in rows.iter().enumerate() {
        for (column, cell) in cells.iter().enumerate() {
            let place = (top + row, left + column);
            if place.0 < need.0 && place.1 < need.1 && !set_cell(&mut spec, place, cell) {
                skipped += 1;
            }
        }
    }
    drop(spec);
    set_text(window, STATUS, &if skipped > 0 { format!("수가 아닌 {skipped}칸은 그대로 두었습니다.") } else { String::new() });
    show_cell(window, state);
    refresh(window);
}

fn draw_grid(window: HWND, drawn: &DRAWITEMSTRUCT, state: &State) {
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    let area = drawn.rcItem;
    let spec = state.spec.borrow();
    let (rows, columns) = sheet_size(&spec);
    let (shown_rows, shown_columns) = visible(window);
    let (top, left) = state.top.get();
    fill(drawn, area, [255; 3]);
    let font = unsafe { SendMessageW(window, WM_GETFONT, None, None) }.0;
    let old = (font != 0).then(|| unsafe { SelectObject(drawn.hDC, HGDIOBJ(font as *mut _)) });
    unsafe { SetBkMode(drawn.hDC, TRANSPARENT) };
    for line in 0..=shown_rows {
        let row = if line == 0 { 0 } else { top + line };
        if row >= rows {
            break;
        }
        for place in 0..=shown_columns {
            let column = if place == 0 { 0 } else { left + place };
            if column >= columns {
                break;
            }
            let x = area.left + if place == 0 { 0 } else { s(NAME_WIDTH + CELL_WIDTH * (place as i32 - 1)) };
            let y = area.top + s(ROW_HEIGHT * line as i32);
            let width = if place == 0 { s(NAME_WIDTH) } else { s(CELL_WIDTH) };
            let cell = RECT { left: x, top: y, right: x + width + 1, bottom: y + s(ROW_HEIGHT) + 1 };
            let named = row == 0 || column == 0;
            if named {
                fill(drawn, cell, [243, 246, 251]);
            }
            frame(drawn, cell, [217; 3]);
            if row == 0 && column > 0 {
                // The series' own colour under its name.
                let index = series_at(&spec, column).0;
                let look = &spec.series[index].look;
                let (colour, _) = paint_colours(&look.fill);
                let colour = if matches!(look.fill, Paint::Auto | Paint::None) { designs::COLOUR_SETS[0].1[index % 6] } else { colour };
                fill(drawn, RECT { left: cell.left + 1, top: cell.bottom - 4, right: cell.right - 1, bottom: cell.bottom - 1 }, colour);
            }
            let mut text: Vec<u16> = cell_text(&spec, (row, column)).encode_utf16().collect();
            if !text.is_empty() {
                let mut inner = RECT { left: cell.left + s(5), top: cell.top, right: cell.right - s(5), bottom: cell.bottom };
                let side = if row == 0 { DT_CENTER } else if column == 0 { DT_LEFT } else { DT_RIGHT };
                unsafe {
                    SetTextColor(drawn.hDC, COLORREF(0x0022_2222));
                    DrawTextW(drawn.hDC, &mut text, &mut inner, side | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
                }
            }
            if (row, column) == state.cell.get() {
                frame(drawn, cell, [20, 147, 234]);
                frame(drawn, RECT { left: cell.left + 1, top: cell.top + 1, right: cell.right - 1, bottom: cell.bottom - 1 }, [20, 147, 234]);
            }
        }
    }
    if let Some(old) = old {
        unsafe { SelectObject(drawn.hDC, old) };
    }
    frame(drawn, area, [201; 3]);
}

fn click_grid(window: HWND, state: &State) {
    let Some(grid) = item(window, GRID) else { return };
    let mut at = POINT::default();
    if unsafe { GetCursorPos(&mut at) }.is_err() || !unsafe { ScreenToClient(grid, &mut at) }.as_bool() {
        return;
    }
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let (x, y) = (at.x * 96 / dpi, at.y * 96 / dpi);
    let (rows, columns) = sheet_size(&state.spec.borrow());
    let (top, left) = state.top.get();
    let line = (y / ROW_HEIGHT).max(0) as usize;
    let row = if line == 0 { 0 } else { top + line };
    let column = if x < NAME_WIDTH { 0 } else { left + 1 + ((x - NAME_WIDTH) / CELL_WIDTH) as usize };
    if row < rows && column < columns && (row, column) != (0, 0) {
        state.cell.set((row, column));
        set_text(window, STATUS, "");
        show_cell(window, state);
        if let Some(field) = item(window, CELL) {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(field)) };
        }
    }
}

/// The steps the sheet's field asks for, by their place in the message.
const STEPS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Keys of a sheet in the field: Enter and the arrows go up and down, Tab across, and a paste of
/// many cells fills the sheet.
unsafe extern "system" fn cell_proc(field: HWND, message: u32, word: WPARAM, parameter: LPARAM, _id: usize, dialog: usize) -> LRESULT {
    const WM_GETDLGCODE: u32 = 0x0087;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_CHAR: u32 = 0x0102;
    const WM_PASTE: u32 = 0x0302;
    const WM_NCDESTROY: u32 = 0x0082;
    let dialog = HWND(dialog as *mut _);
    let post = |message: u32, word: usize| {
        let _ = unsafe { PostMessageW(Some(dialog), message, WPARAM(word), LPARAM(0)) };
        LRESULT(0)
    };
    match message {
        // DLGC_WANTALLKEYS | DLGC_HASSETSEL
        WM_GETDLGCODE => return LRESULT(0x000C),
        WM_KEYDOWN => {
            let back = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
            match word.0 {
                0x0D => return post(MOVE_CELL, usize::from(back)),
                0x28 => return post(MOVE_CELL, 0),
                0x26 => return post(MOVE_CELL, 1),
                0x09 => return post(MOVE_CELL, 2 + usize::from(back)),
                0x1B => return post(WM_COMMAND, usize::from(CANCEL)),
                _ => {}
            }
        }
        WM_CHAR if matches!(word.0, 0x09 | 0x0D | 0x1B) => return LRESULT(0),
        WM_PASTE => return post(PASTE_CELLS, 0),
        WM_NCDESTROY => {
            let _ = unsafe { RemoveWindowSubclass(field, Some(cell_proc), 1) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(field, message, word, parameter) }
}

// ---- the dialog ----

fn draw_swatch(drawn: &DRAWITEMSTRUCT, index: usize) {
    let Some((name, colours)) = designs::COLOUR_SETS.get(index) else { return };
    let area = drawn.rcItem;
    fill(drawn, area, [255; 3]);
    frame(drawn, area, [217; 3]);
    let width = (area.right - area.left - 8) / colours.len() as i32;
    let middle = area.top + (area.bottom - area.top) * 9 / 20;
    for (at, colour) in colours.iter().enumerate() {
        let left = area.left + 4 + width * at as i32;
        fill(drawn, RECT { left, top: area.top + 4, right: left + width - 1, bottom: middle }, *colour);
    }
    let mut text: Vec<u16> = name.encode_utf16().collect();
    let mut place = RECT { top: middle, ..area };
    unsafe {
        SetBkMode(drawn.hDC, TRANSPARENT);
        SetTextColor(drawn.hDC, COLORREF(0x0022_2222));
        DrawTextW(drawn.hDC, &mut text, &mut place, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
}

fn draw(window: HWND, drawn: &DRAWITEMSTRUCT, state: &State) -> bool {
    let id = drawn.CtlID as u16;
    match id {
        PREVIEW => {
            let content = DrawnContent::Chart { spec: Box::new(state.spec.borrow().clone()), source: state.source.clone() };
            draw_preview(window, drawn, &content, state.ratio);
        }
        GRID => draw_grid(window, drawn, state),
        FILL_FROM | FILL_TO | LINE_COLOUR | FONT_COLOUR => {
            let look = element(state).look(&state.spec.borrow());
            let (from, to) = paint_colours(&look.fill);
            draw_colour(drawn, match id {
                FILL_FROM => from,
                FILL_TO => to,
                LINE_COLOUR => stroke_colour(&look.line),
                _ => look.font.color.unwrap_or([0; 3]),
            });
        }
        id if (COLOURS..COLOURS + designs::COLOUR_SETS.len() as u16).contains(&id) => draw_swatch(drawn, usize::from(id - COLOURS)),
        _ => return false,
    }
    true
}

fn change(window: HWND, state: &State, change: impl FnOnce(&mut ChartSpec)) {
    {
        let mut spec = state.spec.borrow_mut();
        change(&mut *spec);
    }
    refresh(window);
}

fn accept(window: HWND, state: &State) {
    if !state.spec.borrow().valid() {
        return warn(window, "차트", "항목과 계열이 하나 이상 있어야 하고, 축의 최솟값은 최댓값보다 작아야 합니다.");
    }
    if state.spec.borrow().series.iter().all(|series| series.values.iter().all(Option::is_none)) {
        return warn(window, "차트", "데이터에 수를 하나 이상 입력하세요.");
    }
    state.accepted.set(true);
    let _ = unsafe { EndDialog(window, OK as isize) };
}

fn pick_colour(window: HWND, state: &State, id: u16) {
    let Some(colour): Option<Rgb> = pick_under(window, id) else { return };
    change_look(window, state, |look| match id {
        FILL_FROM | FILL_TO => {
            look.fill = match (&look.fill, id) {
                (Paint::Gradient(_, to, angle), FILL_FROM) => Paint::Gradient(colour, *to, *angle),
                (Paint::Gradient(from, _, angle), _) => Paint::Gradient(*from, colour, *angle),
                _ => Paint::Solid(colour),
            };
        }
        LINE_COLOUR => look.line.paint = Paint::Solid(colour),
        _ => look.font.color = Some(colour),
    });
    if id == FONT_COLOUR {
        tick(window, FONT_AUTO, false);
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(field) = item(window, CELL) {
            let _ = unsafe { SetWindowSubclass(field, Some(cell_proc), 1, window.0 as usize) };
        }
        if let Some(state) = state(window) {
            show_tab(window, state);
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
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            return 1;
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y) {
                state.tab.set(tab);
                set_text(window, STATUS, "");
                show_tab(window, state);
                let _ = unsafe { InvalidateRect(Some(window), None, true) };
            }
            return 1;
        }
        WM_MOUSEWHEEL if state.tab.get() == DATA_TAB => {
            let down = (((word.0 >> 16) & 0xFFFF) as u16 as i16) < 0;
            move_cell(window, state, if down { (3, 0) } else { (-3, 0) });
            return 1;
        }
        MOVE_CELL => {
            if let Some(step) = STEPS.get(word.0) {
                move_cell(window, state, *step);
            }
            return 1;
        }
        PASTE_CELLS => {
            paste(window, state);
            return 1;
        }
        WM_COMMAND => {}
        _ => return 0,
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    if id == CANCEL && code == 0 {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if state.filling.get() {
        return 0;
    }
    command(window, state, id, code);
    1
}

const EN_CHANGE: u16 = 0x0300;
/// CBN_SELCHANGE and LBN_SELCHANGE.
const CHOSEN: u16 = 1;
const CBN_EDITCHANGE: u16 = 5;

fn command(window: HWND, state: &State, id: u16, code: u16) {
    match (id, code) {
        (OK, 0) => accept(window, state),
        // 종류
        (KIND_LIST, CHOSEN) => {
            if let Some(index) = list_selection(window, KIND_LIST) {
                let mut kept = Ok(());
                change(window, state, |spec| kept = designs::apply_kind(spec, index));
                state.filling.set(true);
                fill_kinds(window, &state.spec.borrow());
                state.filling.set(false);
                if let Err(reason) = kept {
                    set_text(window, STATUS, reason);
                }
            }
        }
        (GAP | OVERLAP | HOLE, EN_CHANGE) => {
            let Some(value) = number(window, id).map(|value| value.round() as i32) else { return };
            change(window, state, |spec| match id {
                GAP => spec.gap = value.clamp(0, 500),
                OVERLAP => spec.overlap = value.clamp(-100, 100),
                _ => spec.hole = value.clamp(10, 90),
            });
        }
        // 데이터
        (CELL, EN_CHANGE) => {
            let typed = text(window, CELL);
            let kept = set_cell(&mut state.spec.borrow_mut(), state.cell.get(), &typed);
            set_text(window, STATUS, if kept { "" } else { "이 칸에는 수를 입력하세요." });
            repaint(window, &[GRID]);
            refresh(window);
        }
        (GRID, 0) => click_grid(window, state),
        (ADD_ROW | DROP_ROW | ADD_COLUMN | DROP_COLUMN | TURN, 0) => change_sheet(window, state, id),
        // 구성 요소
        (TITLE | X_TITLE | Y_TITLE, 0) => {
            let on = checked(window, id);
            change(window, state, |spec| match id {
                TITLE => spec.title.shown = on,
                X_TITLE => spec.x_axis.title.shown = on,
                _ => spec.y_axis.title.shown = on,
            });
            enable(window, &[id + 1], on);
        }
        (TITLE_TEXT | X_TITLE_TEXT | Y_TITLE_TEXT, EN_CHANGE) => {
            let typed = text(window, id).trim().to_owned();
            change(window, state, |spec| match id {
                TITLE_TEXT => spec.title.text = typed,
                X_TITLE_TEXT => spec.x_axis.title.text = typed,
                _ => spec.y_axis.title.text = typed,
            });
        }
        (LEGEND, CHOSEN) => {
            let place = hd::combo_selection(window, LEGEND).and_then(|index| LEGENDS.get(index)).and_then(|(_, place)| *place);
            change(window, state, |spec| spec.legend = place);
        }
        (LABEL_VALUE | LABEL_PERCENT | LABEL_CATEGORY | LABEL_SERIES, 0) => {
            let on = checked(window, id);
            change(window, state, |spec| match id {
                LABEL_VALUE => spec.labels.value = on,
                LABEL_PERCENT => spec.labels.percent = on,
                LABEL_CATEGORY => spec.labels.category = on,
                _ => spec.labels.series = on,
            });
            let spec = state.spec.borrow();
            enable(window, &[LABEL_PLACE, 5614], spec.labels.shown() && label_places(&spec).len() > 1);
        }
        (LABEL_PLACE, CHOSEN) => {
            let index = hd::combo_selection(window, LABEL_PLACE).unwrap_or(0);
            change(window, state, |spec| {
                spec.labels.place = label_places(spec).get(index).map_or_else(String::new, |(_, code)| (*code).to_owned());
            });
        }
        (Y_GRID | Y_MINOR | X_GRID | X_MINOR | X_AXIS | Y_AXIS, 0) => {
            let on = checked(window, id);
            change(window, state, |spec| match id {
                Y_GRID => spec.y_axis.grid = on,
                Y_MINOR => spec.y_axis.minor_grid = on,
                X_GRID => spec.x_axis.grid = on,
                X_MINOR => spec.x_axis.minor_grid = on,
                X_AXIS => spec.x_axis.shown = on,
                _ => spec.y_axis.shown = on,
            });
        }
        (TABLE | TABLE_KEYS, 0) => {
            let on = checked(window, id);
            change(window, state, |spec| if id == TABLE { spec.table.shown = on } else { spec.table.keys = on });
            enable(window, &[TABLE_KEYS], checked(window, TABLE));
        }
        (5900..=5999, _) => series_command(window, state, id, code),
        // 디자인
        (LAYOUTS, CHOSEN) => {
            if let Some(index) = list_selection(window, LAYOUTS) {
                change(window, state, |spec| designs::apply_layout(spec, index));
            }
        }
        (STYLES, CHOSEN) => {
            if let Some(index) = list_selection(window, STYLES) {
                change(window, state, |spec| designs::apply_style(spec, index));
            }
        }
        (id, 0) if (COLOURS..COLOURS + designs::COLOUR_SETS.len() as u16).contains(&id) => {
            change(window, state, |spec| designs::apply_colours(spec, usize::from(id - COLOURS)));
        }
        // 서식
        (ELEMENT, CHOSEN) => {
            state.element.set(hd::combo_selection(window, ELEMENT).unwrap_or(0));
            state.filling.set(true);
            fill_look(window, state);
            state.filling.set(false);
        }
        (FILL | FILL_WAY, CHOSEN) => {
            let (kind, way) = (hd::combo_selection(window, FILL).unwrap_or(0), hd::combo_selection(window, FILL_WAY).unwrap_or(0));
            change_look(window, state, |look| look.fill = paint_from(kind, paint_colours(&look.fill), way));
        }
        (LINE, CHOSEN) => {
            let kind = hd::combo_selection(window, LINE).unwrap_or(0);
            change_look(window, state, |look| {
                look.line.paint = match kind {
                    1 => Paint::None,
                    2 => Paint::Solid(stroke_colour(&look.line)),
                    _ => Paint::Auto,
                };
            });
        }
        (LINE_DASH, CHOSEN) => {
            let dash = hd::combo_selection(window, LINE_DASH).unwrap_or(0) as u8;
            change_look(window, state, |look| look.line.dash = dash);
        }
        (LINE_WIDTH, EN_CHANGE) => {
            let width = number(window, LINE_WIDTH).unwrap_or(0.0).clamp(0.0, 50.0);
            change_look(window, state, |look| look.line = Stroke { width, ..look.line.clone() });
        }
        (FILL_FROM | FILL_TO | LINE_COLOUR | FONT_COLOUR, 0) => pick_colour(window, state, id),
        (FONT, CHOSEN) => {
            let index = hd::combo_selection(window, FONT).unwrap_or(0);
            let name = if index == 0 { String::new() } else { state.fonts.get(index).cloned().unwrap_or_default() };
            change_look(window, state, |look| look.font.name = name);
        }
        (FONT_SIZE, EN_CHANGE) => {
            let size = number(window, FONT_SIZE).filter(|size| *size >= 1.0).unwrap_or(0.0).min(200.0);
            change_look(window, state, |look| look.font.size = size);
        }
        (BOLD | ITALIC, 0) => {
            let on = checked(window, id);
            change_look(window, state, |look| if id == BOLD { look.font.bold = on } else { look.font.italic = on });
        }
        (FONT_AUTO, 0) => {
            let auto = checked(window, FONT_AUTO);
            change_look(window, state, |look| look.font.color = (!auto).then(|| look.font.color.unwrap_or([0; 3])));
        }
        (AXIS_MIN | AXIS_MAX | AXIS_UNIT, EN_CHANGE) | (NUMBER_FORMAT, CBN_EDITCHANGE) => read_axis(window, state),
        (NUMBER_FORMAT, CHOSEN) => {
            // The box takes the chosen text only after this notice.
            if let Some(format) = hd::combo_selection(window, NUMBER_FORMAT).and_then(|index| FORMATS.get(index)) {
                state.filling.set(true);
                set_text(window, NUMBER_FORMAT, format);
                state.filling.set(false);
                read_axis(window, state);
            }
        }
        (RESET, 0) => {
            change_look(window, state, |look| *look = Look::default());
            state.filling.set(true);
            fill_look(window, state);
            state.filling.set(false);
        }
        _ => {}
    }
}
