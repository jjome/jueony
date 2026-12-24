//! Hangul 2024's 문단 모양 (paragraph shape) dialog, 기본 tab.

use std::cell::{Cell, RefCell};

use jueony_editor_native::{ParagraphAlignment, ParagraphBreaking, ParagraphOptions, ParagraphTabStop, ParagraphTabs};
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

use crate::dialog_presets as presets;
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
/// 번호 문단's level list: Hangul shows it empty and greyed beside 번호 문단, which Jueony cannot
/// choose here.
const NUMBER_LEVEL: u16 = 1115;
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
/// The 탭 설정 tab's controls use 1140–1179 (and the position field's spin at +SPIN).
const TABS: u16 = 1140;
const TAB_KIND: u16 = 1150;
const TAB_LEADER: u16 = 1154;
const TAB_POSITION: u16 = 1155;
const TAB_ADD: u16 = 1156;
const TAB_LIST: u16 = 1157;
const TAB_DELETE: u16 = 1158;
const TAB_CLEAR: u16 = 1159;
const TAB_AUTO_LEFT: u16 = 1160;
const TAB_AUTO_RIGHT: u16 = 1161;
const TAB_LAST: u16 = 1179;
/// 탭 종류 in the stored order, and 채울 모양 by its stored line code.
const TAB_KINDS: [&str; 4] = ["왼쪽", "오른쪽", "가운데", "소수점"];
const TAB_LEADERS: [&str; 4] = ["없음", "실선", "파선", "점선"];
const MAX_TAB_STOPS: usize = 32;
/// The 테두리/배경 tab's controls use 1180–1199.
const DECOR: u16 = 1180;
/// 테두리/배경: 굵기, 무늬 모양, 무늬 색, the side buttons and box, 간격 and the two flags.
const BORDER_WIDTH: u16 = 1187;
const PATTERN_KIND: u16 = 1188;
const PATTERN_COLOUR: u16 = 1189;
const BORDER_CONNECT: u16 = 1303;
const BORDER_AT_ONCE: u16 = 1304;
const SIDES: u16 = 1305;
const SIDE_TOP: u16 = 1306;
const SIDE_BOTTOM: u16 = 1307;
const SIDE_LEFT: u16 = 1308;
const SIDE_RIGHT: u16 = 1309;
const SIDE_ALL: u16 = 1310;
const GAP_LEFT: u16 = 1317;
const GAP_RIGHT: u16 = 1319;
const GAP_TOP: u16 = 1321;
const GAP_BOTTOM: u16 = 1323;
const IGNORE_MARGIN: u16 = 1325;
const BORDER_KIND: u16 = 1190;
const BORDER_COLOUR: u16 = 1191;
const FILL_KIND: u16 = 1192;
const FILL_COLOUR: u16 = 1193;
const DECOR_LAST: u16 = 1199;

/// A paragraph's solid border colour and solid background colour; `None` means it has none.
pub(crate) type Decoration = jueony_editor_native::ParagraphFrame;
const MAX_TAB_UNITS: u32 = 283_465;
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

static LAYOUT: Layout = Layout { width: 551, height: 611, controls: &CONTROLS, decor: &[
    Decor::Tabs { x: 26, y: 11, labels: &["기본", "확장", "탭 설정", "테두리/배경"] },
    Decor::Frame([16, 40, 432, 516]),
    Decor::Frame([33, 421, 399, 118]),
] };

static CONTROLS: [Control; 127] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(565, 457);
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
        off(KIND_FIRST + 1, Kind::Radio, [44, 106, 74, 20], "개요 문단"),
        off(KIND_FIRST + 2, Kind::Radio, [44, 136, 74, 20], "번호 문단"),
        off(KIND_FIRST + 3, Kind::Radio, [44, 164, 110, 20], "글머리표 문단"),
        // Hangul puts the level lists right after 개요 문단 and 번호 문단, without a caption (12-13).
        c(EXTENDED + 1, Kind::Label, [0, 0, 0, 0], ""),
        off(LEVEL, Kind::Combo, [119, 104, 91, 23], ""),
        off(NUMBER_LEVEL, Kind::Combo, [119, 134, 91, 23], ""),
        c(EXTENDED + 2, Kind::Section, [32, 191, 400, 16], "기타"),
        c(WIDOW_ORPHAN, Kind::Check, [44, 213, 300, 20], "외톨이줄 보호"),
        c(KEEP_WITH_NEXT, Kind::Check, [44, 237, 300, 20], "다음 문단과 함께"),
        c(KEEP_LINES, Kind::Check, [44, 261, 300, 20], "문단 보호"),
        c(PAGE_BREAK_BEFORE, Kind::Check, [44, 285, 300, 20], "문단 앞에서 항상 쪽 나눔"),
        c(SINGLE_LINE, Kind::Check, [44, 333, 300, 20], "한 줄로 입력"),
        c(AUTO_SPACE_ENGLISH, Kind::Check, [44, 357, 300, 20], "한글과 영어 간격을 자동 조절"),
        c(AUTO_SPACE_NUMBER, Kind::Check, [44, 381, 300, 20], "한글과 숫자 간격을 자동 조절"),
        c(FONT_LINE_HEIGHT, Kind::Check, [44, 309, 300, 20], "글꼴에 어울리는 줄 높이"),
        c(EXTENDED + 3, Kind::Label, [0, 0, 0, 0], ""),
        c(EXTENDED + 4, Kind::Label, [44, 409, 52, 23], "세로 정렬"),
        c(VERTICAL_ALIGN, Kind::Combo, [98, 409, 91, 23], ""),
        c(TABS, Kind::Section, [32, 58, 400, 16], "탭 종류"),
        c(TAB_KIND, Kind::Radio, [44, 80, 52, 20], "왼쪽"),
        c(TAB_KIND + 1, Kind::Radio, [100, 80, 62, 20], "오른쪽"),
        c(TAB_KIND + 2, Kind::Radio, [166, 80, 62, 20], "가운데"),
        c(TAB_KIND + 3, Kind::Radio, [232, 80, 62, 20], "소수점"),
        c(TABS + 1, Kind::Label, [44, 104, 52, 23], "채울 모양"),
        c(TAB_LEADER, Kind::Combo, [98, 104, 91, 23], ""),
        c(TABS + 2, Kind::Label, [44, 134, 52, 23], "탭 위치"),
        field(TAB_POSITION, [103, 137, 44, 18], "pt"),
        c(TAB_POSITION + SPIN, Kind::Spin, [176, 133, 15, 25], ""),
        c(TAB_ADD, Kind::Button, [195, 134, 34, 24], "추가"),
        c(TABS + 3, Kind::Section, [32, 167, 400, 16], "탭 목록"),
        c(TAB_LIST, Kind::List, [44, 217, 186, 205], ""),
        c(TAB_DELETE, Kind::Button, [44, 427, 70, 24], "지우기"),
        c(TAB_CLEAR, Kind::Button, [121, 427, 70, 24], "모두 지우기"),
        c(TABS + 4, Kind::Section, [32, 461, 172, 16], "자동 탭"),
        c(TAB_AUTO_LEFT, Kind::Check, [44, 482, 150, 20], "내어쓰기용 자동 탭"),
        c(TAB_AUTO_RIGHT, Kind::Check, [44, 506, 160, 20], "문단 오른쪽 끝 자동 탭"),
        c(1162, Kind::Label, [44, 190, 60, 20], "탭 목록"),
        c(1163, Kind::Label, [235, 190, 80, 20], "지운 탭 목록"),
        off(1164, Kind::List, [234, 217, 186, 205], ""),
        c(1165, Kind::Section, [226, 461, 206, 16], "기본 탭"),
        c(1166, Kind::Label, [236, 484, 90, 20], "구역 기본 탭 간격"),
        Control { enabled: false, ..field(1167, [332, 485, 59, 18], "pt") },
        off(1168, Kind::Button, [236, 512, 46, 24], "변경"),
        c(DECOR, Kind::Section, [32, 58, 400, 16], "테두리"),
        c(1300, Kind::Label, [44, 81, 26, 20], "종류"),
        c(BORDER_KIND, Kind::Combo, [73, 79, 127, 23], ""),
        c(1301, Kind::Label, [44, 111, 26, 20], "굵기"),
        c(BORDER_WIDTH, Kind::Combo, [73, 109, 127, 23], ""),
        c(1302, Kind::Label, [44, 141, 26, 20], "색"),
        c(BORDER_COLOUR, Kind::OwnerButton, [73, 139, 127, 23], "테두리 색"),
        c(BORDER_CONNECT, Kind::Check, [44, 169, 150, 20], "문단 테두리 연결"),
        c(BORDER_AT_ONCE, Kind::Check, [44, 193, 150, 20], "선 모양 바로 적용"),
        c(SIDES, Kind::OwnerStatic, [227, 79, 162, 134], ""),
        c(SIDE_TOP, Kind::Button, [395, 79, 24, 24], "▔"),
        c(SIDE_BOTTOM, Kind::Button, [395, 189, 24, 24], "▁"),
        c(SIDE_LEFT, Kind::Button, [227, 219, 24, 24], "▏"),
        c(SIDE_RIGHT, Kind::Button, [365, 219, 24, 24], "▕"),
        c(SIDE_ALL, Kind::Button, [395, 219, 24, 24], "□"),
        c(1311, Kind::Section, [32, 253, 400, 16], "배경"),
        c(1312, Kind::Label, [44, 276, 50, 20], "면 색"),
        c(FILL_KIND, Kind::Combo, [98, 274, 91, 23], ""),
        c(FILL_COLOUR, Kind::OwnerButton, [195, 274, 40, 23], "면 색"),
        c(1313, Kind::Label, [44, 306, 50, 20], "무늬 색"),
        c(PATTERN_COLOUR, Kind::OwnerButton, [98, 304, 91, 23], "무늬 색"),
        c(1314, Kind::Label, [44, 336, 52, 20], "무늬 모양"),
        c(PATTERN_KIND, Kind::Combo, [98, 334, 91, 23], ""),
        c(1315, Kind::Section, [32, 368, 400, 16], "간격"),
        c(1316, Kind::Label, [44, 391, 30, 20], "왼쪽"),
        field(GAP_LEFT, [89, 392, 44, 18], "mm"),
        c(1318, Kind::Label, [44, 421, 38, 20], "오른쪽"),
        field(GAP_RIGHT, [89, 422, 44, 18], "mm"),
        c(1320, Kind::Label, [195, 391, 30, 20], "위쪽"),
        field(GAP_TOP, [239, 392, 44, 18], "mm"),
        c(1322, Kind::Label, [195, 421, 38, 20], "아래쪽"),
        field(GAP_BOTTOM, [239, 422, 44, 18], "mm"),
        off(1324, Kind::Label, [345, 406, 26, 20], "모두"),
        c(IGNORE_MARGIN, Kind::Check, [44, 449, 150, 20], "문단 여백 무시"),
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
    /// The paragraph's tab stops as edited on 탭 설정; `None` when they cannot be edited here.
    tabs: RefCell<Option<ParagraphTabs>>,
    /// Whether 테두리/배경 can be edited for this paragraph, and the colours its buttons show.
    decorated: bool,
    initial_decoration: Option<Decoration>,
    border_colour: Cell<[u8; 3]>,
    fill_colour: Cell<[u8; 3]>,
    pattern_colour: Cell<[u8; 3]>,
    /// 왼쪽, 오른쪽, 위, 아래 as the side buttons left them.
    sides: Cell<[(u8, u8, [u8; 3]); 4]>,
    result: RefCell<Option<ShapeChoice>>,
}

/// What 설정 returns: the shape, the tab stops when 탭 설정 changed them, and the border and
/// background when 테두리/배경 changed them.
pub(crate) type ShapeChoice = (ParagraphShape, Option<ParagraphTabs>, Option<Decoration>);

/// Shows 문단 모양. `tabs` are the paragraph's tab stops and `decoration` its solid border and
/// background; either is `None` when this paragraph's cannot be edited.
pub(crate) fn edit_paragraph_shape(
    owner: HWND, target: ParagraphShapeTarget, tabs: Option<ParagraphTabs>, decoration: Option<Decoration>,
) -> Option<ShapeChoice> {
    let tabs = tabs.filter(|tabs| tabs.stops.iter().all(|stop| stop.alignment < 4 && stop.leader < 4));
    let initial = tabs.clone();
    let state = State {
        alignment: Cell::new(target.shape.alignment), tab: Cell::new(0), target, tabs: RefCell::new(tabs),
        decorated: decoration.is_some(),
        initial_decoration: decoration,
        border_colour: Cell::new(decoration.and_then(|frame| frame.sides.iter().find(|side| side.0 != 0).map(|side| side.2)).unwrap_or([0, 0, 0])),
        fill_colour: Cell::new(decoration.and_then(|frame| frame.fill).unwrap_or([229, 229, 229])),
        pattern_colour: Cell::new(decoration.filter(|frame| frame.pattern.0 != 0).map_or([0x99, 0x99, 0x99], |frame| frame.pattern.1)),
        sides: Cell::new(decoration.map_or([NO_SIDE; 4], |frame| frame.sides)),
        result: RefCell::new(None),
    };
    let template = hd::template("문단 모양", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner().map(|(shape, tabs, chosen)| {
        (shape, tabs.filter(|tabs| Some(tabs) != initial.as_ref()), chosen.filter(|chosen| Some(*chosen) != decoration))
    })
}

thread_local! {
    /// The caret paragraph's 개요 수준 and the levels its definition supports, while 문단 종류 can
    /// be changed here.
    static OUTLINE_OFFER: Cell<Option<(Option<u8>, [bool; 10])>> = const { Cell::new(None) };
    /// What 설정 chose for 문단 종류, when it differs from the paragraph's own.
    static OUTLINE_CHOICE: Cell<Option<Option<u8>>> = const { Cell::new(None) };
}

/// Lets the next 문단 모양 change 없음 / 개요 문단 and 수준; `None` keeps them greyed.
pub(crate) fn offer_outline(offer: Option<(Option<u8>, [bool; 10])>) {
    OUTLINE_OFFER.with(|cell| cell.set(offer));
    OUTLINE_CHOICE.with(|cell| cell.set(None));
}

/// The 개요 수준 설정 chose (`Some(None)` is 없음), once.
pub(crate) fn take_outline_choice() -> Option<Option<u8>> {
    OUTLINE_OFFER.with(|cell| cell.set(None));
    OUTLINE_CHOICE.with(Cell::take)
}

fn enable_outline(window: HWND) {
    if OUTLINE_OFFER.with(Cell::get).is_none() {
        return;
    }
    for id in [KIND_FIRST, KIND_FIRST + 1, LEVEL] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { EnableWindow(control, true) };
        }
    }
}

fn store_outline_choice(window: HWND) -> Result<(), &'static str> {
    let Some((current, supported)) = OUTLINE_OFFER.with(Cell::get) else { return Ok(()) };
    let choice = if checked(window, KIND_FIRST) {
        None
    } else if checked(window, KIND_FIRST + 1) {
        match hd::combo_selection(window, LEVEL) {
            Some(level) if level < 10 && supported[level] => Some(level as u8),
            _ => return Err("이 구역의 개요 정의가 지원하지 않는 수준입니다. 다른 수준을 고르세요."),
        }
    } else {
        return Ok(());
    };
    if choice != current {
        OUTLINE_CHOICE.with(|cell| cell.set(Some(choice)));
    }
    Ok(())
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

/// 개요 문단's level list as Hangul 2024 opens it on an outline paragraph (12-13): "1 수준" to
/// "10 수준".
fn outline_levels() -> Vec<String> {
    (1..=10).map(|level| format!("{level} 수준")).collect()
}

fn show_options(window: HWND, options: Option<ParagraphOptions>) {
    let shown = options.unwrap_or(ParagraphOptions {
        kind: 0, level: 0, widow_orphan: false, keep_with_next: false, keep_lines: false, page_break_before: false,
        vertical_align: 0, font_line_height: false, single_line: false, auto_space_korean_english: false,
        auto_space_korean_number: false,
    });
    let kind = u16::from(shown.kind.min(3));
    let _ = unsafe { CheckRadioButton(window, i32::from(KIND_FIRST), i32::from(KIND_FIRST + 3), i32::from(KIND_FIRST + kind)) };
    let levels = outline_levels();
    let levels: Vec<&str> = levels.iter().map(String::as_str).collect();
    hd::fill_combo(window, LEVEL, &levels, usize::from(shown.level.min(9)));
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

fn tab_row(stop: &ParagraphTabStop) -> String {
    let kind = TAB_KINDS[usize::from(stop.alignment.min(3))];
    let leader = TAB_LEADERS[usize::from(stop.leader.min(3))];
    format!("{:.1} pt\t{kind} · {leader}", f64::from(stop.position) / 100.0)
}

fn show_tab_list(window: HWND, state: &State, selected: Option<usize>) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(TAB_LIST)) }) else { return };
    // LB_RESETCONTENT, LB_ADDSTRING, LB_SETCURSEL
    unsafe { SendMessageW(list, 0x0184, None, None) };
    if let Some(tabs) = state.tabs.borrow().as_ref() {
        for stop in &tabs.stops {
            let row: Vec<u16> = tab_row(stop).encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, 0x0180, None, Some(LPARAM(row.as_ptr() as isize))) };
        }
        if let Some(row) = selected.filter(|&row| row < tabs.stops.len()) {
            unsafe { SendMessageW(list, 0x0186, Some(WPARAM(row)), None) };
        }
    }
}

fn initialize_tabs(window: HWND, state: &State) {
    hd::fill_combo(window, TAB_LEADER, &TAB_LEADERS, 0);
    let _ = unsafe { CheckRadioButton(window, i32::from(TAB_KIND), i32::from(TAB_KIND + 3), i32::from(TAB_KIND)) };
    set_text(window, TAB_POSITION, "40.0");
    let tabs = state.tabs.borrow();
    match tabs.as_ref() {
        Some(tabs) => {
            set_check(window, TAB_AUTO_LEFT, tabs.auto_left);
            set_check(window, TAB_AUTO_RIGHT, tabs.auto_right);
        }
        None => {
            for id in (TAB_KIND..=TAB_AUTO_RIGHT).chain([TAB_POSITION + SPIN]) {
                enable(window, id, false);
            }
        }
    }
    drop(tabs);
    show_tab_list(window, state, None);
}

/// 추가: puts a stop of the chosen kind at 탭 위치, replacing one already there.
fn add_tab(window: HWND, state: &State) -> Result<(), &'static str> {
    let position = get_number(window, TAB_POSITION).map(|points| (points * 100.0).round())
        .filter(|units| (1.0..=f64::from(MAX_TAB_UNITS)).contains(units))
        .ok_or("탭 위치에 0보다 큰 수를 입력하세요.")? as u32;
    let alignment = (0..4_u16).find(|&kind| checked(window, TAB_KIND + kind)).unwrap_or(0) as u8;
    let leader = hd::combo_selection(window, TAB_LEADER).map_or(0, |index| index.min(3) as u8);
    let stop = ParagraphTabStop { position, alignment, leader };
    let row = {
        let mut tabs = state.tabs.borrow_mut();
        let Some(tabs) = tabs.as_mut() else { return Ok(()) };
        match tabs.stops.binary_search_by_key(&position, |stop| stop.position) {
            Ok(row) => {
                tabs.stops[row] = stop;
                row
            }
            Err(_) if tabs.stops.len() >= MAX_TAB_STOPS => return Err("탭은 32개까지 넣을 수 있습니다."),
            Err(row) => {
                tabs.stops.insert(row, stop);
                row
            }
        }
    };
    show_tab_list(window, state, Some(row));
    Ok(())
}

fn remove_tabs(window: HWND, state: &State, all: bool) {
    let row = unsafe { GetDlgItem(Some(window), i32::from(TAB_LIST)) }
        .map_or(-1, |list| unsafe { SendMessageW(list, 0x0188, None, None) }.0);
    {
        let mut tabs = state.tabs.borrow_mut();
        let Some(tabs) = tabs.as_mut() else { return };
        if all {
            tabs.stops.clear();
        } else if row >= 0 && (row as usize) < tabs.stops.len() {
            tabs.stops.remove(row as usize);
        } else {
            return;
        }
    }
    show_tab_list(window, state, (!all).then_some(row.max(0) as usize));
}

/// The stops as edited, with the 자동 탭 boxes read from the dialog.
fn read_tabs(window: HWND, state: &State) -> Option<ParagraphTabs> {
    let mut tabs = state.tabs.borrow().clone()?;
    tabs.auto_left = checked(window, TAB_AUTO_LEFT);
    tabs.auto_right = checked(window, TAB_AUTO_RIGHT);
    Some(tabs)
}

/// 테두리 종류 as listed, by line code from 1 (실선) to 11 (삼중선).
pub(crate) const LINE_KINDS: [&str; 11] = [
    "실선", "파선", "점선", "일점 쇄선", "이점 쇄선", "긴 파선", "원형 점선", "이중선", "가는선-굵은선", "굵은선-가는선", "삼중선",
];
/// 굵기 as listed, by width step from 0.
pub(crate) const LINE_WIDTHS: [&str; 16] = [
    "0.1 mm", "0.12 mm", "0.15 mm", "0.2 mm", "0.25 mm", "0.3 mm", "0.4 mm", "0.5 mm", "0.6 mm", "0.7 mm", "1.0 mm", "1.5 mm",
    "2.0 mm", "3.0 mm", "4.0 mm", "5.0 mm",
];
/// The same widths in tenths of a millimetre, to draw them.
const LINE_TENTHS: [u16; 16] = [1, 1, 2, 2, 3, 3, 4, 5, 6, 7, 10, 15, 20, 30, 40, 50];
/// 무늬 모양 as listed, by pattern code from 0.
pub(crate) const PATTERNS: [&str; 7] = ["없음", "가로줄", "세로줄", "역대각선", "대각선", "십자", "격자"];
/// The 간격 fields: 왼쪽, 오른쪽, 위쪽, 아래쪽, as the frame stores them.
const GAPS: [u16; 4] = [GAP_LEFT, GAP_RIGHT, GAP_TOP, GAP_BOTTOM];
const NO_SIDE: (u8, u8, [u8; 3]) = (0, 0, [0, 0, 0]);

fn initialize_decoration(window: HWND, state: &State, decoration: Option<Decoration>) {
    let frame = decoration.unwrap_or(Decoration {
        sides: [NO_SIDE; 4], fill: None, pattern: (0, [0, 0, 0]), spacing: [0; 4], connect: false, ignore_margin: false,
    });
    // The line the side buttons draw starts as the paragraph's first drawn side, or a thin solid black one.
    let (kind, width, _) = frame.sides.iter().copied().find(|side| side.0 != 0).unwrap_or((1, 1, [0, 0, 0]));
    hd::fill_combo(window, BORDER_KIND, &LINE_KINDS, usize::from(kind.clamp(1, 11) - 1));
    hd::fill_combo(window, BORDER_WIDTH, &LINE_WIDTHS, usize::from(width.min(15)));
    hd::fill_combo(window, FILL_KIND, &["색 없음", "색 채우기"], usize::from(frame.fill.is_some()));
    hd::fill_combo(window, PATTERN_KIND, &PATTERNS, usize::from(frame.pattern.0.min(6)));
    for (id, value) in GAPS.iter().zip(frame.spacing) {
        set_text(window, *id, &format!("{:.1}", f64::from(value) * 25.4 / 7200.0));
    }
    let tick = |id: u16, on: bool| if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        unsafe { SendMessageW(control, BM_SETCHECK, Some(WPARAM(usize::from(on))), None) };
    };
    tick(BORDER_CONNECT, frame.connect);
    tick(IGNORE_MARGIN, frame.ignore_margin);
    tick(BORDER_AT_ONCE, true);
    if !state.decorated {
        for id in [
            BORDER_KIND, BORDER_WIDTH, BORDER_COLOUR, BORDER_CONNECT, BORDER_AT_ONCE, SIDE_TOP, SIDE_BOTTOM, SIDE_LEFT,
            SIDE_RIGHT, SIDE_ALL, FILL_KIND, FILL_COLOUR, PATTERN_COLOUR, PATTERN_KIND, GAP_LEFT, GAP_RIGHT, GAP_TOP,
            GAP_BOTTOM, IGNORE_MARGIN,
        ] {
            enable(window, id, false);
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
    repaint_frame(window);
}

/// With 선 모양 바로 적용 ticked, a new 종류, 굵기 or 색 goes onto every side drawn already.
fn pen_changed(window: HWND, state: &State) {
    if checked(window, BORDER_AT_ONCE) {
        let pen = pen(window, state);
        state.sides.set(state.sides.get().map(|side| if side.0 == 0 { side } else { pen }));
    }
    repaint_frame(window);
}

fn repaint_frame(window: HWND) {
    for id in [SIDES, PREVIEW, BORDER_COLOUR, FILL_COLOUR, PATTERN_COLOUR] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
        }
    }
}

fn read_decoration(window: HWND, state: &State) -> Result<Option<Decoration>, &'static str> {
    if !state.decorated {
        return Ok(None);
    }
    let mut spacing = [0_u16; 4];
    for (value, id) in spacing.iter_mut().zip(GAPS) {
        let mm = get_number(window, id).filter(|mm| (0.0..=20.0).contains(mm)).ok_or("테두리 간격에 0~20 mm 사이의 수를 입력하세요.")?;
        *value = (mm * 7200.0 / 25.4).round() as u16;
    }
    let pattern = hd::combo_selection(window, PATTERN_KIND).map_or(0, |index| index.min(6) as u8);
    Ok(Some(Decoration {
        sides: state.sides.get(),
        fill: (hd::combo_selection(window, FILL_KIND) == Some(1)).then(|| state.fill_colour.get()),
        pattern: (pattern, if pattern == 0 { [0, 0, 0] } else { state.pattern_colour.get() }),
        spacing,
        connect: checked(window, BORDER_CONNECT),
        ignore_margin: checked(window, IGNORE_MARGIN),
    }))
}

/// One border side from `from` to `to` (a level or upright line) in its kind, `px` thick.
pub(crate) fn draw_side(hdc: windows::Win32::Graphics::Gdi::HDC, from: (i32, i32), to: (i32, i32), (kind, width, [r, g, b]): (u8, u8, [u8; 3]), scale: f32) {
    use windows::Win32::Graphics::Gdi::CreateSolidBrush;
    if kind == 0 {
        return;
    }
    let px = ((f32::from(LINE_TENTHS[usize::from(width.min(15))]) * 0.38 * scale).round() as i32).max(1);
    let level = from.1 == to.1;
    let length = if level { to.0 - from.0 } else { to.1 - from.1 };
    // Strokes across the line: double and triple lines draw two or three thin ones.
    let strokes: &[(i32, i32)] = match kind {
        8 => &[(-2, 1), (2, 1)],
        9 => &[(-2, 1), (2, 2)],
        10 => &[(-2, 2), (2, 1)],
        11 => &[(-3, 1), (0, 1), (3, 1)],
        _ => &[(0, 0)],
    };
    let pattern: &[i32] = match kind {
        2 => &[6, 3],
        3 | 7 => &[1, 2],
        4 => &[6, 2, 1, 2],
        5 => &[6, 2, 1, 2, 1, 2],
        6 => &[12, 4],
        _ => &[],
    };
    let brush = unsafe { CreateSolidBrush(COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))) };
    for (offset, own) in strokes {
        let thick = if *own == 0 { px } else { *own };
        let (mut at, mut piece) = (0, 0);
        while at < length {
            let step = pattern.get(piece % pattern.len().max(1)).map_or(length, |step| step * px.max(1));
            if piece % 2 == 0 {
                let end = (at + step).min(length);
                let rect = if level {
                    RECT { left: from.0 + at, top: from.1 + offset - thick / 2, right: from.0 + end, bottom: from.1 + offset - thick / 2 + thick }
                } else {
                    RECT { left: from.0 + offset - thick / 2, top: from.1 + at, right: from.0 + offset - thick / 2 + thick, bottom: from.1 + end }
                };
                unsafe { FillRect(hdc, &rect, brush) };
            }
            at += step.max(1);
            piece += 1;
        }
    }
    let _ = unsafe { DeleteObject(HGDIOBJ(brush.0)) };
}

/// The box beside the side buttons: corner marks and the sides as chosen.
fn draw_sides(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, FrameRect};
    let area = item.rcItem;
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    unsafe {
        FillRect(item.hDC, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
        FrameRect(item.hDC, &area, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
    let inset = (16.0 * scale) as i32;
    let (left, top, right, bottom) = (area.left + inset, area.top + inset, area.right - inset, area.bottom - inset);
    let [west, east, north, south] = state.sides.get();
    draw_side(item.hDC, (left, top), (right, top), north, scale);
    draw_side(item.hDC, (left, bottom), (right, bottom), south, scale);
    draw_side(item.hDC, (left, top), (left, bottom), west, scale);
    draw_side(item.hDC, (right, top), (right, bottom), east, scale);
}

/// A colour button: the chosen colour inside a grey edge.
fn draw_colour(item: &DRAWITEMSTRUCT, [r, g, b]: [u8; 3]) {
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, FrameRect};
    let colour = COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16));
    unsafe {
        FillRect(item.hDC, &item.rcItem, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let inner = RECT { left: item.rcItem.left + 3, top: item.rcItem.top + 3, right: item.rcItem.right - 3, bottom: item.rcItem.bottom - 3 };
        let fill = CreateSolidBrush(colour);
        FillRect(item.hDC, &inner, fill);
        let _ = DeleteObject(HGDIOBJ(fill.0));
        let edge = CreateSolidBrush(COLORREF(0x00AD_ADAD));
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

/// Opens the palette under a colour button and turns that border or background on.
fn choose_colour(window: HWND, state: &State, id: u16) {
    let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return };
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
            repaint_frame(window);
        }
        _ => {
            state.fill_colour.set(colour);
            // A colour chosen for 면 색 turns 색 채우기 on.
            if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(FILL_KIND)) } {
                // CB_SETCURSEL
                unsafe { SendMessageW(combo, 0x014E, Some(WPARAM(1)), None) };
            }
            repaint_frame(window);
        }
    }
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(button), None, true) };
}

/// Shows the controls of tab `tab`: 0 기본, 1 확장, 2 탭 설정, 3 테두리/배경.
fn show_tab(window: HWND, tab: usize) {
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        let shared = matches!(id, APPLY | CANCEL | 0x73F0 | 0x73F1) || (!(EXTENDED..=DECOR_LAST).contains(&id) && {
            let mut buffer = [0_u16; 16];
            let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
            String::from_utf16_lossy(&buffer[..length]) == "대화 상자 설정"
        });
        if !shared {
            let page = match id {
                UNAVAILABLE => 4,
                DECOR..=DECOR_LAST | 1300..=1339 => 3,
                EXTENDED..UNAVAILABLE => 1,
                TABS..=TAB_LAST => 2,
                id if id == TAB_POSITION + SPIN => 2,
                _ => 0,
            };
            let visible = page == tab.min(3);
            let _ = unsafe { ShowWindow(control, if visible { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    hd::set_active_tab(window, tab);
}

/// The name 대화 상자 설정 keeps this dialog's saved sets under.
const PRESETS: &str = "paragraph-shape";

/// What 대화 상자 설정 saves of the dialog: the 기본 and 확장 tabs' shape. 탭 설정 and 테두리/배경
/// belong to the paragraph and are not saved.
pub(crate) fn preset_values(shape: &ParagraphShape) -> presets::Values {
    let mut values = presets::Values::new();
    presets::put(&mut values, "alignment", ALIGNMENTS.iter().position(|(alignment, _)| *alignment == shape.alignment).unwrap_or(0));
    presets::put(&mut values, "margin_left", shape.geometry.margin_left);
    presets::put(&mut values, "margin_right", shape.geometry.margin_right);
    presets::put(&mut values, "indent", shape.geometry.indent);
    presets::put(&mut values, "spacing_before", shape.geometry.spacing_before);
    presets::put(&mut values, "spacing_after", shape.geometry.spacing_after);
    presets::put(&mut values, "line_spacing", shape.line_spacing);
    if let Some(breaking) = shape.breaking {
        presets::put(&mut values, "korean_by_word", breaking.korean_by_word);
        presets::put(&mut values, "english", breaking.english);
        presets::put(&mut values, "minimum_space", breaking.minimum_space);
        presets::put(&mut values, "grid", breaking.grid);
    }
    if let Some(options) = shape.options {
        for (name, on) in OPTION_NAMES.into_iter().zip(option_flags(&options)) {
            presets::put(&mut values, name, on);
        }
        presets::put(&mut values, "vertical_align", options.vertical_align);
    }
    values
}

/// The 확장 checkboxes' names in a saved set, in `OPTION_CHECKS` order.
const OPTION_NAMES: [&str; 8] = [
    "widow_orphan", "keep_with_next", "keep_lines", "page_break_before", "single_line", "auto_space_korean_english",
    "auto_space_korean_number", "font_line_height",
];

/// The shape a saved set gives the dialog, over the shape it shows `now`. A value the set
/// lacks or the dialog's fields would refuse, and the 줄 나눔 기준 and 확장 parts where this
/// paragraph's cannot be changed, keep what the dialog has; 문단 종류 is never changed.
pub(crate) fn preset_shape(values: &presets::Values, now: &ParagraphShape) -> ParagraphShape {
    // The fields take 0 to 1000 pt, 200 units each.
    let length = |key: &str, now: i32| presets::parsed::<i32>(values, key).filter(|units| (0..=200_000).contains(units)).unwrap_or(now);
    let flag = |key: &str, now: bool| presets::parsed::<bool>(values, key).unwrap_or(now);
    let mut shape = *now;
    shape.alignment = presets::parsed::<usize>(values, "alignment").and_then(|index| ALIGNMENTS.get(index)).map_or(now.alignment, |(alignment, _)| *alignment);
    shape.geometry.margin_left = length("margin_left", now.geometry.margin_left);
    shape.geometry.margin_right = length("margin_right", now.geometry.margin_right);
    shape.geometry.indent = presets::parsed::<i32>(values, "indent").filter(|units| (-200_000..=200_000).contains(units)).unwrap_or(now.geometry.indent);
    shape.geometry.spacing_before = length("spacing_before", now.geometry.spacing_before);
    shape.geometry.spacing_after = length("spacing_after", now.geometry.spacing_after);
    shape.line_spacing = presets::parsed::<i32>(values, "line_spacing").filter(|percent| (50..=500).contains(percent)).unwrap_or(now.line_spacing);
    if let Some(breaking) = shape.breaking.as_mut() {
        breaking.korean_by_word = flag("korean_by_word", breaking.korean_by_word);
        breaking.english = presets::parsed::<u8>(values, "english").filter(|unit| *unit <= 2).unwrap_or(breaking.english);
        breaking.minimum_space = presets::parsed::<u8>(values, "minimum_space").filter(|space| (25..=100).contains(space)).unwrap_or(breaking.minimum_space);
        breaking.grid = flag("grid", breaking.grid);
    }
    if let Some(options) = shape.options.as_mut() {
        let [widow_orphan, keep_with_next, keep_lines, page_break_before, single_line, english, number, font_line_height] = option_flags(options);
        options.widow_orphan = flag(OPTION_NAMES[0], widow_orphan);
        options.keep_with_next = flag(OPTION_NAMES[1], keep_with_next);
        options.keep_lines = flag(OPTION_NAMES[2], keep_lines);
        options.page_break_before = flag(OPTION_NAMES[3], page_break_before);
        options.single_line = flag(OPTION_NAMES[4], single_line);
        options.auto_space_korean_english = flag(OPTION_NAMES[5], english);
        options.auto_space_korean_number = flag(OPTION_NAMES[6], number);
        options.font_line_height = flag(OPTION_NAMES[7], font_line_height);
        options.vertical_align = presets::parsed::<u8>(values, "vertical_align").filter(|align| *align <= 3).unwrap_or(options.vertical_align);
    }
    shape
}

fn select(window: HWND, id: u16, index: usize) {
    const CB_SETCURSEL: u32 = 0x014E;
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None) };
    }
}

/// Fills the 기본 and 확장 tabs from the set the 대화 상자 설정 list shows, laid over what the
/// dialog holds now; 사용자 지정, or fields that do not read as a shape, change nothing.
fn apply_preset(window: HWND, state: &State) {
    let Some(values) = presets::chosen(window, PRESETS) else { return };
    let Ok(now) = read(window, state) else { return presets::show_custom(window) };
    let shape = preset_shape(&values, &now);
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
    if let Some(breaking) = shape.breaking {
        select(window, KOREAN_BREAK, usize::from(!breaking.korean_by_word));
        select(window, ENGLISH_BREAK, usize::from(breaking.english.min(2)));
        set_text(window, MIN_SPACE, &breaking.minimum_space.to_string());
        set_check(window, GRID, breaking.grid);
    }
    if let Some(options) = shape.options {
        for (id, on) in OPTION_CHECKS.into_iter().zip(option_flags(&options)) {
            set_check(window, id, on);
        }
        select(window, VERTICAL_ALIGN, usize::from(options.vertical_align.min(3)));
    }
    first_line_mode(window);
    state.alignment.set(shape.alignment);
    show_alignment(window, shape.alignment);
}

fn initialize(window: HWND, state: &State) {
    let owner = unsafe { GetParent(window) }.ok();
    hd::place(window, owner, &LAYOUT);
    // The preview frame belongs to 기본 only, as in Hangul.
    hd::set_first_page_decor(window, 2);
    presets::attach(window, PRESETS);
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
    initialize_tabs(window, state);
    initialize_decoration(window, state, state.initial_decoration);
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
            enable_outline(window);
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
        if item.CtlID as u16 == SIDES {
            draw_sides(window, item, state);
            return 1;
        }
        if matches!(item.CtlID as u16, BORDER_COLOUR | FILL_COLOUR | PATTERN_COLOUR) {
            let cell = match item.CtlID as u16 {
                BORDER_COLOUR => &state.border_colour,
                PATTERN_COLOUR => &state.pattern_colour,
                _ => &state.fill_colour,
            };
            draw_colour(item, cell.get());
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
        APPLY => match read(window, state).and_then(|shape| read_decoration(window, state).map(|frame| (shape, frame)))
            .and_then(|chosen| store_outline_choice(window).map(|()| chosen))
        {
            Ok((shape, frame)) => {
                *state.result.borrow_mut() = Some((shape, read_tabs(window, state), frame));
                let _ = unsafe { EndDialog(window, APPLY as isize) };
            }
            Err(message) => {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("문단 모양"), MB_ICONWARNING) };
            }
        },
        presets::COMBO if (word.0 >> 16) as u16 == 1 => apply_preset(window, state),
        presets::CONFIGURE => match read(window, state) {
            Ok(shape) => presets::configure(window, PRESETS, &preset_values(&shape)),
            Err(message) => {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("문단 모양"), MB_ICONWARNING) };
            }
        },
        NORMAL | INDENT | HANGING => first_line_mode(window),
        TAB_ADD => {
            if let Err(message) = add_tab(window, state) {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("문단 모양"), MB_ICONWARNING) };
            }
        }
        BORDER_COLOUR | FILL_COLOUR | PATTERN_COLOUR => choose_colour(window, state, id),
        SIDE_TOP => toggle_sides(window, state, &[2]),
        SIDE_BOTTOM => toggle_sides(window, state, &[3]),
        SIDE_LEFT => toggle_sides(window, state, &[0]),
        SIDE_RIGHT => toggle_sides(window, state, &[1]),
        SIDE_ALL => toggle_sides(window, state, &[0, 1, 2, 3]),
        // CBN_SELCHANGE on 종류 or 굵기; 면 색 and 무늬 only redraw.
        BORDER_KIND | BORDER_WIDTH if (word.0 >> 16) as u16 == 1 => pen_changed(window, state),
        FILL_KIND | PATTERN_KIND if (word.0 >> 16) as u16 == 1 => repaint_frame(window),
        TAB_DELETE => remove_tabs(window, state, false),
        TAB_CLEAR => remove_tabs(window, state, true),
        id if (ALIGN_FIRST..ALIGN_FIRST + 6).contains(&id) => {
            let alignment = ALIGNMENTS[usize::from(id - ALIGN_FIRST)].0;
            state.alignment.set(alignment);
            show_alignment(window, alignment);
        }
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

    #[test]
    fn outline_level_list_and_place_are_hanguls() {
        // 12-13, 한글 2024 문단 모양 > 확장 on an outline paragraph: the drop-down lists 1 수준 to 10 수준.
        let levels = outline_levels();
        assert_eq!(levels.len(), 10);
        assert_eq!((levels[0].as_str(), levels[9].as_str()), ("1 수준", "10 수준"));
        // The level lists sit right after 개요 문단 and 번호 문단 (Hangul 119,134 and 119,164 in its
        // window, 91 wide) with no 수준 caption; 번호 문단's stays greyed.
        assert_eq!(control(LEVEL).rect, [119, 104, 91, 23]);
        assert_eq!(control(NUMBER_LEVEL).rect, [119, 134, 91, 23]);
        assert!(!control(NUMBER_LEVEL).enabled);
        assert!(control(EXTENDED + 1).text.is_empty());
        let outline = control(KIND_FIRST + 1).rect;
        assert!(outline[0] + outline[2] <= control(LEVEL).rect[0]);
        let mut ids: Vec<u16> = CONTROLS.iter().map(|control| control.id).filter(|id| *id != 0).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "control ids repeat");
    }

    fn body() -> ParagraphShape {
        ParagraphShape {
            alignment: ParagraphAlignment::Justify,
            geometry: jueony_editor_native::ParagraphGeometry { margin_left: 0, margin_right: 0, indent: 0, spacing_before: 0, spacing_after: 0 },
            line_spacing: 160,
            breaking: Some(ParagraphBreaking { korean_by_word: false, english: 0, minimum_space: 100, grid: true }),
            options: Some(ParagraphOptions {
                kind: 1, level: 2, widow_orphan: false, keep_with_next: false, keep_lines: false, page_break_before: false,
                vertical_align: 0, font_line_height: false, single_line: false, auto_space_korean_english: false,
                auto_space_korean_number: false,
            }),
        }
    }

    /// 대화 상자 설정: what 구성 saves of 문단 모양 comes back as the same shape, except 문단 종류.
    #[test]
    fn a_saved_set_gives_the_dialog_its_shape_back() {
        let quote = ParagraphShape {
            alignment: ParagraphAlignment::Center,
            geometry: jueony_editor_native::ParagraphGeometry { margin_left: 2000, margin_right: 1000, indent: -3000, spacing_before: 500, spacing_after: 250 },
            line_spacing: 130,
            breaking: Some(ParagraphBreaking { korean_by_word: true, english: 2, minimum_space: 60, grid: false }),
            options: Some(ParagraphOptions {
                kind: 0, level: 0, widow_orphan: true, keep_with_next: true, keep_lines: false, page_break_before: true,
                vertical_align: 3, font_line_height: true, single_line: false, auto_space_korean_english: true,
                auto_space_korean_number: false,
            }),
        };
        let saved = presets::format(&[(PRESETS.to_owned(), presets::Preset { name: "인용".into(), values: preset_values(&quote) })]);
        let values = presets::parse(&saved).remove(0).1.values;
        let applied = preset_shape(&values, &body());
        // The outline paragraph stays an outline paragraph of its level.
        let expected = ParagraphShape { options: quote.options.map(|options| ParagraphOptions { kind: 1, level: 2, ..options }), ..quote };
        assert_eq!(applied, expected);
        assert_eq!(preset_shape(&presets::Values::new(), &quote), quote, "an empty set changes nothing");
    }

    #[test]
    fn a_set_keeps_what_the_fields_would_refuse_or_the_paragraph_cannot_take() {
        let values: presets::Values = [
            ("alignment", "9"), ("margin_left", "-200"), ("margin_right", "4000"), ("line_spacing", "20"), ("english", "5"),
            ("minimum_space", "10"), ("grid", "false"), ("widow_orphan", "true"), ("vertical_align", "8"),
        ].iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect();
        let mut expected = body();
        expected.geometry.margin_right = 4000;
        if let (Some(breaking), Some(options)) = (expected.breaking.as_mut(), expected.options.as_mut()) {
            breaking.grid = false;
            options.widow_orphan = true;
        }
        assert_eq!(preset_shape(&values, &body()), expected);
        let locked = ParagraphShape { breaking: None, options: None, ..body() };
        assert_eq!(preset_shape(&values, &locked), ParagraphShape { geometry: expected.geometry, ..locked }, "unreadable parts stay unread");
    }

    #[test]
    fn tab_settings_buttons_and_base_field_sit_where_hangul_has_them() {
        // 12-13 접근성 dump of Hangul's 탭 설정 (window places, 30 below Jueony's client places):
        // 추가 195,164 34x24; 모두 지우기 121,458 70 wide; 구역 기본 탭 간격 edit 328,513 91 wide.
        assert_eq!(control(TAB_ADD).rect, [195, 134, 34, 24]);
        assert_eq!(control(TAB_CLEAR).rect[2], 70);
        // A field's box starts 4 left of it and ends past its 24-pixel unit and 4 more.
        let [x, _, w, _] = control(1167).rect;
        assert_eq!((x - 4, x + w + 24 + 4), (328, 328 + 91));
        let label = control(1166).rect;
        assert!(label[0] + label[2] <= x - 4);
    }
}
