//! Hangul 2024's 표/셀 속성 for a chosen table (P, L and C), laid out as Hangul measures it (670 x
//! 715 with its title bar) with its six tabs: 기본, 여백/캡션, 테두리, 배경, 표 and 셀. Jueony changes
//! the 바깥 여백, a caption under the table, the cells' 면 색, 쪽 경계에서 나누는 방식, 제목 줄 자동
//! 반복, 모든 셀의 안 여백, the caption's place and size and the 셀 tab. Hangul does not turn tables, so
//! 개체 회전 and 기울이기 stay greyed.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, DrawTextW, FillRect, FrameRect, HGDIOBJ, InvalidateRect, SetBkMode, SetTextColor,
    DT_CALCRECT, DT_CENTER, DT_WORDBREAK, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked, ODS_DISABLED};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CBN_SELCHANGE, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowRect, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LBN_SELCHANGE, SW_HIDE, SW_SHOW, SendMessageW, SetWindowTextW, ShowWindow,
    WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use jueony_editor_native::cell_looks::{CaptionEdit, CaptionPlace, CellSettings, CellsEdit, CellsState, TableBorder};
use jueony_editor_native::{TablePageBreak, TablePagination};

use crate::dialog_presets as presets;
use crate::gradient_presets::{CUSTOM, GradientPreset, NAMED, PRESET_STEP};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::preview::TableProperties;

const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;

/// Each tab owns 200 control IDs from here: 4000 기본, 4200 여백/캡션, 4400 테두리, 4600 배경, 4800 표.
const FIRST_TAB: u16 = 4000;
pub(crate) const TABS: [&str; 6] = ["기본", "여백/캡션", "테두리", "배경", "표", "셀"];

// 기본
const WIDTH: u16 = 4003;
const HEIGHT: u16 = 4006;
const SIZE_LOCK: u16 = 4007;
const OBJECT_LOCK: u16 = 4043;
/// 개체 설명문: opens a one-line editor for the table's description.
const DESCRIBE: u16 = 4044;
/// 가로·세로 위치: 기준, 정렬 and 거리, then 쪽 영역 안으로 제한 and 서로 겹침 허용.
const HORZ_RELATIVE: u16 = 4018;
const HORZ_ALIGN: u16 = 4020;
const HORZ_OFFSET: u16 = 4022;
const VERT_RELATIVE: u16 = 4024;
const VERT_ALIGN: u16 = 4026;
const VERT_OFFSET: u16 = 4028;
const RESTRICT: u16 = 4029;
const OVERLAP: u16 = 4030;
const KEEP: u16 = 4031;
/// 본문 위치 beside an 어울림 table.
const TEXT_FLOW: u16 = 4016;
const TEXT_FLOWS: [&str; 4] = ["양쪽", "왼쪽", "오른쪽", "큰 쪽"];
const POSITION_CONTROLS: [u16; 10] = [HORZ_RELATIVE, HORZ_ALIGN, HORZ_OFFSET, VERT_RELATIVE, VERT_ALIGN, VERT_OFFSET, RESTRICT, OVERLAP, TEXT_FLOW, KEEP];
const HORZ_RELATIVES: [&str; 4] = ["종이", "쪽", "단", "문단"];
const HORZ_ALIGNS: [&str; 5] = ["왼쪽", "가운데", "오른쪽", "안쪽", "바깥쪽"];
const VERT_RELATIVES: [&str; 3] = ["종이", "쪽", "문단"];
const VERT_ALIGNS: [&str; 5] = ["위", "가운데", "아래", "안쪽", "바깥쪽"];
const TREAT: u16 = 4009;
/// 본문과의 배치: 어울림, 자리 차지, 글 앞으로, 글 뒤로.
const WRAP_FIRST: u16 = 4011;
// 여백/캡션
const OUTER_LEFT: u16 = 4210;
const OUTER_RIGHT: u16 = 4211;
const OUTER_TOP: u16 = 4212;
const OUTER_BOTTOM: u16 = 4213;
/// The nine caption places, row by row; the centre is 캡션 없음.
const CAPTION_FIRST: u16 = 4230;
const CAPTION_NONE: u16 = CAPTION_FIRST + 4;
const CAPTION_BELOW: u16 = CAPTION_FIRST + 7;
const CAPTION_SIZE: u16 = 4241;
const CAPTION_GAP: u16 = 4243;
const CAPTION_WIDE: u16 = 4244;
/// The engine's caption place (0 위, 1 아래, 2–4 왼쪽, 5–7 오른쪽) of each of the nine buttons.
const CAPTION_PLACES: [Option<u8>; 9] = [Some(2), Some(0), Some(5), Some(3), None, Some(6), Some(4), Some(1), Some(7)];
// 테두리: 셀 간격, which also lets the table's own border show.
const SPACING_ON: u16 = 4401;
const SPACING: u16 = 4402;
/// The table's own border: 종류, 굵기 and 색, shown once the table has 셀 간격.
const BORDER_KIND: u16 = 4404;
const BORDER_WIDTH: u16 = 4406;
const BORDER_COLOUR: u16 = 4408;
const BORDER_KINDS: [&str; 18] = ["없음", "실선", "파선", "점선", "일점 쇄선", "이점 쇄선", "긴 파선", "원형 점선", "이중 실선",
    "가는+굵은 이중선", "굵은+가는 이중선", "가는+굵은+가는 삼중선", "물결선", "이중 물결선", "두꺼운 3D", "두꺼운 3D(반전)", "3D", "3D(반전)"];
const BORDER_WIDTHS: [&str; 16] = ["0.1 mm", "0.12 mm", "0.15 mm", "0.2 mm", "0.25 mm", "0.3 mm", "0.4 mm", "0.5 mm",
    "0.6 mm", "0.7 mm", "1.0 mm", "1.5 mm", "2.0 mm", "3.0 mm", "4.0 mm", "5.0 mm"];
// 배경
const FILL_NONE: u16 = 4610;
const FILL_COLOUR: u16 = 4611;
const FILL_GRADIENT: u16 = 4612;
const FACE: u16 = 4613;
const PATTERN: u16 = 4616;
/// 무늬 모양: none, then the six hatches in the engine's order.
const PATTERN_KIND: u16 = 4618;
const PATTERN_KINDS: [&str; 7] = ["없음", "가로줄", "세로줄", "역대각선", "대각선", "십자", "대각선 십자"];
/// 그러데이션: its two colours, 유형 preset, 형태 buttons and number fields.
const GRAD_START: u16 = 4621;
const GRAD_END: u16 = 4623;
const GRAD_PRESET: u16 = 4625;
/// 줄무늬, 원형, 사각형 and 원뿔, as Hangul lays them out; each holds the engine's 형태 number.
const GRAD_SHAPES: [(u16, u8); 4] = [(4626, 1), (4627, 2), (4628, 4), (4629, 3)];
/// 그림: a picture every cell shows, from a PNG or JPEG file, always kept in the document.
/// 번호 종류: which caption numbers the table counts with.
const NUMBERING: u16 = 4042;
const NUMBERINGS: [&str; 4] = ["없음", "그림", "표", "수식"];
const PICTURE_ON: u16 = 4619;
const PICTURE_FILE: u16 = 4641;
const PICTURE_PICK: u16 = 4642;
const PICTURE_EMBED: u16 = 4643;
const PICTURE_MODE: u16 = 4645;
pub(crate) const PICTURE_MODES: [&str; 15] = ["바둑판식으로-모두", "바둑판식으로-가로/위", "바둑판식으로-가로/아래", "바둑판식으로-세로/왼쪽",
    "바둑판식으로-세로/오른쪽", "크기에 맞추어", "가운데로", "가운데 위로", "가운데 아래로", "왼쪽 가운데로", "왼쪽 위로", "왼쪽 아래로",
    "오른쪽 가운데로", "오른쪽 위로", "오른쪽 아래로"];
const GRAD_CENTER_X: u16 = 4631;
const GRAD_CENTER_Y: u16 = 4633;
const GRAD_ANGLE: u16 = 4635;
const GRAD_BLUR: u16 = 4637;
const GRAD_BLUR_CENTER: u16 = 4639;
/// One 유형 entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GradPreset {
    /// A direction: 줄무늬 with this 기울임, 가로 중심 and 세로 중심.
    Direction(i16, i16, i16),
    /// A named preset, shared with 프레젠테이션 설정.
    Named(GradientPreset),
    /// 사용자 정의: the fields stay as they are.
    Custom,
}
/// The directions at the top of 유형, as Hangul stores them (12-13).
const DIRECTIONS: [(&str, (i16, i16, i16)); 5] = [
    ("세로", (90, 0, 0)), ("가로", (0, 0, 0)), ("오른쪽 대각선", (135, 50, 50)), ("왼쪽 대각선", (45, 50, 50)), ("가운데에서", (0, 50, 50)),
];
/// 유형, as Hangul 2024's 표/셀 속성 > 배경 lists it (12-13, read from a private Hangul's dialog and
/// from what it saved for each entry): the five directions, the named presets 프레젠테이션 설정 also
/// lists, then 사용자 정의.
pub(crate) const GRAD_PRESETS: [(&str, GradPreset); 23] = {
    let mut list = [(CUSTOM, GradPreset::Custom); 23];
    let mut index = 0;
    while index < DIRECTIONS.len() {
        list[index] = (DIRECTIONS[index].0, GradPreset::Direction(DIRECTIONS[index].1.0, DIRECTIONS[index].1.1, DIRECTIONS[index].1.2));
        index += 1;
    }
    let mut named = 0;
    while named < NAMED.len() {
        list[DIRECTIONS.len() + named] = (NAMED[named].0, GradPreset::Named(NAMED[named].1));
        named += 1;
    }
    list
};

/// What Hangul's fields hold when 그러데이션 is first chosen for a table without one (12-13).
pub(crate) const FIRST_GRADIENT: jueony_editor_native::TableGradient = jueony_editor_native::TableGradient {
    start: [0xFF, 0xFF, 0xFF], end: [0x00, 0x00, 0x00], kind: 1, angle: 90, center_x: 0, center_y: 0, blur: 255, blur_center: 50,
};

/// The 유형 entry a gradient shows: a named preset when every value is its own, else a direction when
/// its 줄무늬 geometry is, else 사용자 정의.
pub(crate) fn preset_of(gradient: &jueony_editor_native::TableGradient) -> usize {
    let named = GRAD_PRESETS.iter().position(|(_, preset)| match *preset {
        GradPreset::Named((kind, angle, center_x, center_y, start, end)) => {
            (kind, i32::from(gradient.angle), i32::from(gradient.center_x), i32::from(gradient.center_y)) == (gradient.kind, angle, center_x, center_y)
                && (gradient.start, gradient.end) == (start, end)
                && (i32::from(gradient.blur), gradient.blur_center) == PRESET_STEP
        }
        _ => false,
    });
    let direction = || GRAD_PRESETS.iter().position(|(_, preset)| {
        *preset == GradPreset::Direction(gradient.angle, gradient.center_x, gradient.center_y) && gradient.kind == 1
    });
    named.or_else(direction).unwrap_or(GRAD_PRESETS.len() - 1)
}

/// What picking 유형 entry `index` makes of `gradient`: a direction sets 줄무늬, its 기울임 and centres
/// and 번짐 255/50 and keeps the colours (Hangul kept #0000E1 from 클래식 and put a typed 번짐 정도 100
/// back to 255), a named preset sets its colours too; `None` for 사용자 정의, which keeps the fields.
pub(crate) fn apply_preset(index: usize, gradient: jueony_editor_native::TableGradient) -> Option<jueony_editor_native::TableGradient> {
    match GRAD_PRESETS.get(index)?.1 {
        GradPreset::Direction(angle, center_x, center_y) => Some(jueony_editor_native::TableGradient { kind: 1, angle, center_x, center_y, blur: PRESET_STEP.0 as i16, blur_center: PRESET_STEP.1, ..gradient }),
        GradPreset::Named((kind, angle, center_x, center_y, start, end)) => Some(jueony_editor_native::TableGradient {
            start, end, kind, angle: angle as i16, center_x: center_x as i16, center_y: center_y as i16,
            blur: PRESET_STEP.0 as i16, blur_center: PRESET_STEP.1,
        }),
        GradPreset::Custom => None,
    }
}
// 표
const BREAK_ROW: u16 = 4810;
const BREAK_CELL: u16 = 4811;
const BREAK_NONE: u16 = 4812;
const REPEAT: u16 = 4813;
const PAD_LEFT: u16 = 4820;
const PAD_RIGHT: u16 = 4821;
const PAD_TOP: u16 = 4822;
const PAD_BOTTOM: u16 = 4823;
/// 자동으로 나뉜 표의 경계선 설정 with its 종류, 굵기 and 색.
const BREAK_LINE: u16 = 4814;
const BREAK_KIND: u16 = 4831;
const BREAK_WIDTH: u16 = 4833;
const BREAK_COLOUR: u16 = 4835;
// 셀
const CELL_SIZE_ON: u16 = 5001;
const CELL_WIDTH: u16 = 5003;
const CELL_HEIGHT: u16 = 5005;
const CELL_PADDING_ON: u16 = 5010;
const CELL_PADDING: [u16; 4] = [5012, 5014, 5016, 5018];
const CELL_SINGLE: u16 = 5021;
const CELL_PROTECT: u16 = 5022;
const CELL_HEADER: u16 = 5023;
const CELL_VERTICAL: u16 = 5031;
const CELL_FIELD: u16 = 5041;
const CELL_EDITABLE: u16 = 5042;

const fn off_field(id: u16, rect: [i32; 4], unit: &'static str) -> Control {
    Control { id, kind: Kind::Field, rect, text: "", enabled: false, unit }
}

static LAYOUT: Layout = Layout { width: 668, height: 684, controls: &CONTROLS, decor: &DECOR };

static DECOR: [Decor; 2] = [
    Decor::Tabs { x: 26, y: 14, labels: &TABS },
    Decor::Frame([16, 40, 549, 589]),
];

static CONTROLS: [Control; 190] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(638, 668);
    [
        c(APPLY, Kind::DefaultButton, [576, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [576, 45, 80, 28], "취소"),
        // 기본: Jueony cannot change a table's size, placement, rotation or protection yet.
        c(4000, Kind::Section, [29, 54, 521, 16], "크기"),
        c(4001, Kind::Label, [44, 79, 22, 24], "너비"),
        off(4002, Kind::Combo, [72, 79, 150, 24], ""),
        field(WIDTH, [232, 82, 70, 18], "mm"),
        c(4004, Kind::Label, [44, 109, 22, 24], "높이"),
        off(4005, Kind::Combo, [72, 109, 150, 24], ""),
        field(HEIGHT, [232, 112, 70, 18], "mm"),
        c(SIZE_LOCK, Kind::Check, [44, 139, 90, 18], "크기 고정"),
        c(4008, Kind::Section, [29, 163, 521, 16], "위치"),
        c(TREAT, Kind::Check, [44, 188, 110, 18], "글자처럼 취급"),
        c(4010, Kind::Label, [44, 212, 80, 24], "본문과의 배치"),
        c(WRAP_FIRST, Kind::OwnerButton, [44, 242, 40, 40], "어울림"),
        c(WRAP_FIRST + 1, Kind::OwnerButton, [90, 242, 40, 40], "자리\n차지"),
        c(WRAP_FIRST + 2, Kind::OwnerButton, [136, 242, 40, 40], "글\n앞으로"),
        c(WRAP_FIRST + 3, Kind::OwnerButton, [182, 242, 40, 40], "글\n뒤로"),
        c(4015, Kind::Label, [236, 242, 58, 24], "본문 위치"),
        c(TEXT_FLOW, Kind::Combo, [297, 242, 91, 24], ""),
        c(4017, Kind::Label, [44, 292, 22, 24], "가로"),
        c(HORZ_RELATIVE, Kind::Combo, [72, 292, 91, 24], ""),
        c(4019, Kind::Label, [169, 292, 11, 24], "의"),
        c(HORZ_ALIGN, Kind::Combo, [186, 292, 91, 24], ""),
        c(4021, Kind::Label, [283, 292, 22, 24], "기준"),
        field(HORZ_OFFSET, [315, 295, 70, 18], "mm"),
        c(4023, Kind::Label, [44, 322, 22, 24], "세로"),
        c(VERT_RELATIVE, Kind::Combo, [72, 322, 91, 24], ""),
        c(4025, Kind::Label, [169, 322, 11, 24], "의"),
        c(VERT_ALIGN, Kind::Combo, [186, 322, 91, 24], ""),
        c(4027, Kind::Label, [283, 322, 22, 24], "기준"),
        field(VERT_OFFSET, [315, 325, 70, 18], "mm"),
        c(RESTRICT, Kind::Check, [44, 356, 140, 18], "쪽 영역 안으로 제한"),
        c(OVERLAP, Kind::Check, [44, 380, 120, 18], "서로 겹침 허용"),
        c(KEEP, Kind::Check, [44, 404, 250, 18], "개체와 조판 부호를 항상 같은 쪽에 놓기"),
        c(4032, Kind::Section, [29, 428, 254, 16], "개체 회전"),
        c(4033, Kind::Label, [44, 453, 42, 24], "회전각"),
        off_field(4034, [91, 456, 56, 18], "°"),
        c(4035, Kind::Section, [297, 428, 253, 16], "기울이기"),
        c(4036, Kind::Label, [312, 453, 22, 24], "가로"),
        off_field(4037, [344, 456, 60, 18], "°"),
        c(4038, Kind::Label, [312, 483, 22, 24], "세로"),
        off_field(4039, [344, 486, 60, 18], "°"),
        c(4040, Kind::Section, [29, 513, 521, 16], "기타"),
        c(4041, Kind::Label, [44, 538, 56, 24], "번호 종류"),
        c(NUMBERING, Kind::Combo, [102, 538, 91, 24], ""),
        c(OBJECT_LOCK, Kind::Check, [44, 568, 110, 18], "개체 보호하기"),
        c(DESCRIBE, Kind::Button, [300, 538, 82, 24], "개체 설명문..."),
        // 여백/캡션
        c(4200, Kind::Section, [29, 54, 521, 16], "바깥 여백"),
        c(4201, Kind::Label, [44, 79, 40, 24], "왼쪽"),
        field(OUTER_LEFT, [88, 82, 50, 18], "mm"),
        c(OUTER_LEFT + SPIN, Kind::Spin, [165, 78, 15, 25], ""),
        c(4202, Kind::Label, [44, 109, 40, 24], "오른쪽"),
        field(OUTER_RIGHT, [88, 112, 50, 18], "mm"),
        c(OUTER_RIGHT + SPIN, Kind::Spin, [165, 108, 15, 25], ""),
        c(4203, Kind::Label, [194, 79, 40, 24], "위쪽"),
        field(OUTER_TOP, [238, 82, 50, 18], "mm"),
        c(OUTER_TOP + SPIN, Kind::Spin, [315, 78, 15, 25], ""),
        c(4204, Kind::Label, [194, 109, 40, 24], "아래쪽"),
        field(OUTER_BOTTOM, [238, 112, 50, 18], "mm"),
        c(OUTER_BOTTOM + SPIN, Kind::Spin, [315, 108, 15, 25], ""),
        c(4205, Kind::Section, [29, 139, 521, 16], "캡션"),
        c(CAPTION_FIRST, Kind::OwnerButton, [44, 164, 44, 44], "↖"),
        c(CAPTION_FIRST + 1, Kind::OwnerButton, [94, 164, 44, 44], "↑"),
        c(CAPTION_FIRST + 2, Kind::OwnerButton, [144, 164, 44, 44], "↗"),
        c(CAPTION_FIRST + 3, Kind::OwnerButton, [44, 214, 44, 44], "←"),
        c(CAPTION_NONE, Kind::OwnerButton, [94, 214, 44, 44], "없음"),
        c(CAPTION_FIRST + 5, Kind::OwnerButton, [144, 214, 44, 44], "→"),
        c(CAPTION_FIRST + 6, Kind::OwnerButton, [44, 264, 44, 44], "↙"),
        c(CAPTION_BELOW, Kind::OwnerButton, [94, 264, 44, 44], "↓"),
        c(CAPTION_FIRST + 8, Kind::OwnerButton, [144, 264, 44, 44], "↘"),
        c(4240, Kind::Label, [208, 164, 22, 24], "크기"),
        field(CAPTION_SIZE, [287, 167, 70, 18], "mm"),
        c(4242, Kind::Label, [208, 194, 74, 24], "개체와의 간격"),
        field(CAPTION_GAP, [287, 197, 70, 18], "mm"),
        c(CAPTION_WIDE, Kind::Check, [208, 228, 170, 18], "여백 부분까지 너비 확대"),
        off(4245, Kind::Check, [208, 252, 110, 18], "한 줄로 입력"),
        // 테두리: a whole table's own border needs 셀 간격, which Jueony cannot set yet.
        c(4400, Kind::Section, [29, 54, 521, 16], "테두리"),
        c(SPACING_ON, Kind::Check, [44, 82, 70, 18], "셀 간격"),
        field(SPACING, [118, 82, 50, 18], "mm"),
        c(SPACING + SPIN, Kind::Spin, [195, 78, 15, 25], ""),
        c(4403, Kind::Label, [44, 109, 22, 24], "종류"),
        c(BORDER_KIND, Kind::Combo, [113, 109, 127, 24], ""),
        c(4405, Kind::Label, [44, 139, 22, 24], "굵기"),
        c(BORDER_WIDTH, Kind::Combo, [113, 139, 127, 24], ""),
        c(4407, Kind::Label, [44, 169, 22, 24], "색"),
        c(BORDER_COLOUR, Kind::OwnerButton, [113, 169, 127, 24], "색"),
        c(4409, Kind::Label, [32, 329, 300, 24], "표 테두리는 [셀 간격]에 값을 입력해야 나타납니다."),
        // 배경: 면 색 goes to every cell of the table.
        c(4600, Kind::Section, [29, 54, 521, 16], "채우기"),
        c(FILL_NONE, Kind::Radio, [44, 79, 120, 18], "색 채우기 없음"),
        c(FILL_COLOUR, Kind::Radio, [44, 103, 50, 18], "색"),
        c(FILL_GRADIENT, Kind::Radio, [44, 187, 100, 18], "그러데이션"),
        c(4620, Kind::Label, [64, 208, 40, 24], "시작 색"),
        c(GRAD_START, Kind::OwnerButton, [107, 208, 91, 24], "시작 색"),
        c(4622, Kind::Label, [220, 208, 30, 24], "끝 색"),
        c(GRAD_END, Kind::OwnerButton, [252, 208, 91, 24], "끝 색"),
        c(4624, Kind::Label, [64, 238, 24, 24], "유형"),
        // Hangul keeps 유형 an open list box (224 x 235, 24-pixel rows; 12-13).
        c(GRAD_PRESET, Kind::List, [89, 235, 224, 235], ""),
        c(4626, Kind::OwnerButton, [316, 320, 30, 30], "줄무늬"),
        c(4627, Kind::OwnerButton, [352, 320, 30, 30], "원형"),
        c(4628, Kind::OwnerButton, [316, 356, 30, 30], "사각형"),
        c(4629, Kind::OwnerButton, [352, 356, 30, 30], "원뿔"),
        c(4630, Kind::Label, [388, 280, 50, 24], "가로 중심"),
        field(GRAD_CENTER_X, [446, 284, 50, 18], "%"),
        c(GRAD_CENTER_X + SPIN, Kind::Spin, [523, 280, 15, 25], ""),
        c(4632, Kind::Label, [388, 310, 50, 24], "세로 중심"),
        field(GRAD_CENTER_Y, [446, 314, 50, 18], "%"),
        c(GRAD_CENTER_Y + SPIN, Kind::Spin, [523, 310, 15, 25], ""),
        c(4634, Kind::Label, [388, 340, 50, 24], "기울임"),
        field(GRAD_ANGLE, [446, 344, 50, 18], ""),
        c(GRAD_ANGLE + SPIN, Kind::Spin, [523, 340, 15, 25], ""),
        c(4636, Kind::Label, [388, 370, 50, 24], "번짐 정도"),
        field(GRAD_BLUR, [446, 374, 50, 18], ""),
        c(GRAD_BLUR + SPIN, Kind::Spin, [523, 370, 15, 25], ""),
        c(4638, Kind::Label, [388, 400, 50, 24], "번짐 중심"),
        field(GRAD_BLUR_CENTER, [446, 404, 50, 18], ""),
        c(GRAD_BLUR_CENTER + SPIN, Kind::Spin, [523, 400, 15, 25], ""),
        c(4614, Kind::Label, [64, 124, 30, 24], "면 색"),
        c(FACE, Kind::OwnerButton, [107, 124, 91, 24], "면 색"),
        c(4615, Kind::Label, [64, 154, 40, 24], "무늬 색"),
        c(PATTERN, Kind::OwnerButton, [107, 154, 91, 24], "무늬 색"),
        c(4617, Kind::Label, [216, 154, 56, 24], "무늬 모양"),
        c(PATTERN_KIND, Kind::Combo, [274, 154, 91, 24], ""),
        c(PICTURE_ON, Kind::Check, [44, 476, 60, 18], "그림"),
        c(4640, Kind::Label, [64, 497, 56, 24], "그림 파일"),
        c(PICTURE_FILE, Kind::Label, [128, 500, 279, 20], ""),
        c(PICTURE_PICK, Kind::Button, [413, 497, 24, 24], "..."),
        off(PICTURE_EMBED, Kind::Check, [443, 500, 85, 18], "문서에 포함"),
        c(4644, Kind::Label, [64, 527, 60, 24], "채우기 유형"),
        c(PICTURE_MODE, Kind::Combo, [128, 527, 279, 24], ""),
        // 표
        c(4800, Kind::Section, [29, 54, 521, 16], "여러 쪽 지원"),
        c(4801, Kind::Label, [44, 79, 70, 24], "쪽 경계에서"),
        c(BREAK_ROW, Kind::OwnerButton, [44, 109, 80, 64], "나눔"),
        c(BREAK_CELL, Kind::OwnerButton, [130, 109, 80, 64], "셀 단위로\n나눔"),
        c(BREAK_NONE, Kind::OwnerButton, [216, 109, 80, 64], "나누지 않음"),
        c(REPEAT, Kind::Check, [44, 179, 140, 18], "제목 줄 자동 반복"),
        c(BREAK_LINE, Kind::Check, [44, 203, 220, 18], "자동으로 나뉜 표의 경계선 설정"),
        c(4830, Kind::Label, [64, 227, 24, 24], "종류"),
        c(BREAK_KIND, Kind::Combo, [92, 227, 127, 24], ""),
        c(4832, Kind::Label, [64, 257, 24, 24], "굵기"),
        c(BREAK_WIDTH, Kind::Combo, [92, 257, 127, 24], ""),
        c(4834, Kind::Label, [64, 287, 24, 24], "색"),
        c(BREAK_COLOUR, Kind::OwnerButton, [92, 287, 127, 24], "색"),
        c(4815, Kind::Section, [29, 317, 521, 16], "모든 셀의 안 여백"),
        c(4816, Kind::Label, [44, 342, 40, 24], "왼쪽"),
        field(PAD_LEFT, [88, 345, 50, 18], "mm"),
        c(PAD_LEFT + SPIN, Kind::Spin, [165, 341, 15, 25], ""),
        c(4817, Kind::Label, [44, 372, 40, 24], "오른쪽"),
        field(PAD_RIGHT, [88, 375, 50, 18], "mm"),
        c(PAD_RIGHT + SPIN, Kind::Spin, [165, 371, 15, 25], ""),
        c(4818, Kind::Label, [194, 342, 40, 24], "위쪽"),
        field(PAD_TOP, [238, 345, 50, 18], "mm"),
        c(PAD_TOP + SPIN, Kind::Spin, [315, 341, 15, 25], ""),
        c(4819, Kind::Label, [194, 372, 40, 24], "아래쪽"),
        field(PAD_BOTTOM, [238, 375, 50, 18], "mm"),
        c(PAD_BOTTOM + SPIN, Kind::Spin, [315, 371, 15, 25], ""),
        // 셀: the cell block or the caret's cell.
        c(5000, Kind::Section, [29, 54, 521, 16], "셀 크기"),
        c(CELL_SIZE_ON, Kind::Check, [44, 79, 110, 18], "셀 크기 적용"),
        c(5002, Kind::Label, [64, 103, 40, 24], "너비"),
        field(CELL_WIDTH, [108, 106, 70, 18], "mm"),
        c(5004, Kind::Label, [214, 103, 40, 24], "높이"),
        field(CELL_HEIGHT, [258, 106, 70, 18], "mm"),
        c(5006, Kind::Section, [29, 139, 521, 16], "안 여백"),
        c(CELL_PADDING_ON, Kind::Check, [44, 164, 110, 18], "안 여백 지정"),
        c(5011, Kind::Label, [64, 188, 40, 24], "왼쪽"),
        field(CELL_PADDING[0], [108, 191, 50, 18], "mm"),
        c(CELL_PADDING[0] + SPIN, Kind::Spin, [185, 187, 15, 25], ""),
        c(5013, Kind::Label, [64, 218, 40, 24], "오른쪽"),
        field(CELL_PADDING[1], [108, 221, 50, 18], "mm"),
        c(CELL_PADDING[1] + SPIN, Kind::Spin, [185, 217, 15, 25], ""),
        c(5015, Kind::Label, [214, 188, 40, 24], "위쪽"),
        field(CELL_PADDING[2], [258, 191, 50, 18], "mm"),
        c(CELL_PADDING[2] + SPIN, Kind::Spin, [335, 187, 15, 25], ""),
        c(5017, Kind::Label, [214, 218, 40, 24], "아래쪽"),
        field(CELL_PADDING[3], [258, 221, 50, 18], "mm"),
        c(CELL_PADDING[3] + SPIN, Kind::Spin, [335, 217, 15, 25], ""),
        c(5020, Kind::Section, [29, 254, 521, 16], "속성"),
        c(CELL_SINGLE, Kind::Check, [44, 279, 110, 18], "한 줄로 입력"),
        c(CELL_PROTECT, Kind::Check, [44, 303, 110, 18], "셀 보호"),
        c(CELL_HEADER, Kind::Check, [44, 327, 110, 18], "제목 셀"),
        c(5030, Kind::Section, [29, 356, 521, 16], "세로 정렬"),
        c(CELL_VERTICAL, Kind::Radio, [44, 381, 60, 18], "위"),
        c(CELL_VERTICAL + 1, Kind::Radio, [120, 381, 70, 18], "가운데"),
        c(CELL_VERTICAL + 2, Kind::Radio, [210, 381, 60, 18], "아래"),
        c(5035, Kind::Section, [29, 410, 521, 16], "필드"),
        c(5040, Kind::Label, [44, 435, 60, 24], "필드 이름"),
        field(CELL_FIELD, [108, 438, 260, 18], ""),
        c(CELL_EDITABLE, Kind::Check, [44, 468, 190, 18], "양식 모드에서 편집 가능"),
        settings_label, settings_combo, settings_button,
    ]
};

/// The tab of a control, or `None` for controls every tab shows. Each tab owns 200 IDs: its
/// controls below 100 and their spin buttons (`SPIN` above) after.
fn tab_of(id: u16) -> Option<usize> {
    (FIRST_TAB..FIRST_TAB + 200 * TABS.len() as u16).contains(&id).then(|| usize::from((id - FIRST_TAB) / 200))
}

struct Choices {
    tab: Cell<usize>,
    /// The caption place (0 위 … 7 오른쪽 아래); `None` for 캡션 없음.
    caption: Cell<Option<u8>>,
    break_colour: Cell<[u8; 3]>,
    page_break: Cell<TablePageBreak>,
    fill: Cell<[u8; 3]>,
    /// 무늬 색 over the fill.
    pattern_colour: Cell<[u8; 3]>,
    /// 그러데이션's 시작 색, 끝 색 and 형태.
    gradient_start: Cell<[u8; 3]>,
    gradient_end: Cell<[u8; 3]>,
    gradient_kind: Cell<u8>,
    /// 본문과의 배치 chosen while the table is not 글자처럼 취급.
    wrap: Cell<u8>,
    /// 테두리 색 of the table's own border.
    border_colour: Cell<[u8; 3]>,
}

thread_local! {
    static CURRENT: RefCell<Option<(TableProperties, Choices)>> = const { RefCell::new(None) };
    static RESULT: Cell<Option<TableProperties>> = const { Cell::new(None) };
    /// 개체 설명문 as the dialog holds it; `None` when the table's cannot be changed.
    static DESCRIPTION: RefCell<Option<String>> = const { RefCell::new(None) };
    /// A picture file chosen with 그림 선택, not yet in the document.
    static PICTURE: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    /// The caption and the cells the dialog opened on, and the edits 설정 makes of them.
    static PARTS: RefCell<(Option<CaptionPlace>, Option<CellsState>)> = const { RefCell::new((None, None)) };
    static PART_EDITS: RefCell<(Option<CaptionEdit>, Vec<CellsEdit>)> = const { RefCell::new((None, Vec::new())) };
}

/// What 설정 chose: the table's settings, and what changed of 개체 설명문, the picture, the caption
/// and the cells.
pub(crate) struct Edited {
    pub(crate) properties: TableProperties,
    pub(crate) description: Option<String>,
    pub(crate) picture: Option<Vec<u8>>,
    pub(crate) caption: Option<CaptionEdit>,
    pub(crate) cells: Vec<CellsEdit>,
}

/// Shows 표/셀 속성 on `tab` (0 기본 for P, 2 테두리 for L, 3 배경 for C); returns the settings to
/// apply with the new 개체 설명문 when it changed, or None when cancelled.
/// Also gives back a picture file chosen for 그림, when 그림 stays ticked.
pub(crate) fn edit(
    owner: HWND, tab: usize, current: TableProperties, description: Option<String>, caption: Option<CaptionPlace>, cells: Option<CellsState>,
) -> Option<Edited> {
    let break_colour = cells.as_ref().and_then(|cells| cells.break_line).map_or([0; 3], |line| line.color);
    let caption_place = caption.map(|caption| caption.place);
    PARTS.set((caption, cells));
    PART_EDITS.set((None, Vec::new()));
    DESCRIPTION.set(description.clone());
    PICTURE.set(None);
    let choices = Choices {
        tab: Cell::new(tab.min(TABS.len() - 1)),
        caption: Cell::new(caption_place),
        break_colour: Cell::new(break_colour),
        page_break: Cell::new(current.pagination.map_or(TablePageBreak::None, |pagination| pagination.page_break)),
        fill: Cell::new(current.fill.unwrap_or([255, 255, 255])),
        // Hangul 2024 starts the 무늬 색 at its grey (#999999), which is what a new pattern takes (12-24).
        pattern_colour: Cell::new(current.pattern.map_or([0x99, 0x99, 0x99], |(_, colour)| colour)),
        gradient_start: Cell::new(current.gradient.unwrap_or(FIRST_GRADIENT).start),
        gradient_end: Cell::new(current.gradient.unwrap_or(FIRST_GRADIENT).end),
        gradient_kind: Cell::new(current.gradient.unwrap_or(FIRST_GRADIENT).kind),
        wrap: Cell::new(current.placement.map_or(0, |(_, wrap)| wrap)),
        border_colour: Cell::new(current.border.map_or([0, 0, 0], |(_, _, colour)| colour)),
    };
    CURRENT.set(Some((current, choices)));
    RESULT.set(None);
    let template = hd::template("표/셀 속성", &LAYOUT);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(1),
            )
        };
    }
    CURRENT.set(None);
    let edited = DESCRIPTION.take();
    let changed = edited.filter(|text| Some(text) != description.as_ref());
    let picture = PICTURE.take();
    PARTS.set((None, None));
    let (caption, cells) = PART_EDITS.take();
    RESULT.take().map(|chosen| Edited {
        properties: chosen, description: changed, picture: picture.filter(|_| chosen.picture.is_some()), caption, cells,
    })
}

/// A length in HWP units as the field shows it: millimetres to two places, as Hangul does.
pub(crate) fn mm_text(units: i16) -> String {
    format!("{:.2}", f64::from(units) * 25.4 / 7200.0)
}

/// A field's millimetres back in HWP units, within 0~100 mm.
pub(crate) fn mm_units(text: &str) -> Option<i16> {
    let length = crate::page_setup_dialog::parse_mm(text.trim().trim_end_matches("mm").trim())?;
    i16::try_from(length.0).ok().filter(|&units| units <= 28_346)
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 300];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn show_tab(window: HWND, tab: usize) {
    for control in &CONTROLS {
        let Some(owner) = tab_of(control.id) else { continue };
        if let Ok(child) = unsafe { GetDlgItem(Some(window), i32::from(control.id)) } {
            let _ = unsafe { ShowWindow(child, if owner == tab { SW_SHOW } else { SW_HIDE }) };
        }
    }
    let _ = unsafe { InvalidateRect(Some(window), None, true) };
}

fn repaint(window: HWND, ids: &[u16]) {
    for id in ids {
        if let Ok(child) = unsafe { GetDlgItem(Some(window), i32::from(*id)) } {
            let _ = unsafe { InvalidateRect(Some(child), None, true) };
        }
    }
}

/// 대화 상자 설정: the sets are saved under this dialog name.
const PRESETS: &str = "table-property";
/// What a set keeps from the five tabs, in the order a person would set them (글자처럼 취급 before
/// the placement it greys, a 유형 before the 형태 and fields it fills, 채우기 last since a 무늬 or a
/// 유형 turns it on). The table's size, 개체 설명문 and picture belong to that table and are left out;
/// the colours are kept by `preset_colours`.
pub(crate) const KEPT: [presets::Kept; 63] = [
    (SIZE_LOCK, "size_lock"), (TREAT, "treat_as_char"),
    (WRAP_FIRST, "wrap.square"), (WRAP_FIRST + 1, "wrap.top_and_bottom"), (WRAP_FIRST + 2, "wrap.in_front"), (WRAP_FIRST + 3, "wrap.behind"),
    (TEXT_FLOW, "text_flow"), (HORZ_RELATIVE, "horizontal.relative"), (HORZ_ALIGN, "horizontal.align"), (HORZ_OFFSET, "horizontal.offset"),
    (VERT_RELATIVE, "vertical.relative"), (VERT_ALIGN, "vertical.align"), (VERT_OFFSET, "vertical.offset"),
    (RESTRICT, "restrict_to_page"), (OVERLAP, "allow_overlap"), (KEEP, "keep_with_anchor"), (NUMBERING, "numbering"), (OBJECT_LOCK, "protect"),
    (OUTER_LEFT, "outer.left"), (OUTER_RIGHT, "outer.right"), (OUTER_TOP, "outer.top"), (OUTER_BOTTOM, "outer.bottom"),
    (CAPTION_NONE, "caption.none"), (CAPTION_BELOW, "caption.below"), (CAPTION_FIRST, "caption.left_top"), (CAPTION_FIRST + 1, "caption.above"),
    (CAPTION_FIRST + 2, "caption.right_top"), (CAPTION_FIRST + 3, "caption.left_middle"), (CAPTION_FIRST + 5, "caption.right_middle"),
    (CAPTION_FIRST + 6, "caption.left_bottom"), (CAPTION_FIRST + 8, "caption.right_bottom"),
    (SPACING_ON, "spacing_on"), (SPACING, "spacing"), (BORDER_KIND, "border.kind"), (BORDER_WIDTH, "border.width"),
    (PATTERN_KIND, "pattern.kind"), (GRAD_PRESET, "gradient.type"),
    (4626, "gradient.shape.stripe"), (4627, "gradient.shape.circle"), (4628, "gradient.shape.square"), (4629, "gradient.shape.cone"),
    (GRAD_CENTER_X, "gradient.center_x"), (GRAD_CENTER_Y, "gradient.center_y"), (GRAD_ANGLE, "gradient.angle"),
    (GRAD_BLUR, "gradient.blur"), (GRAD_BLUR_CENTER, "gradient.blur_center"), (PICTURE_MODE, "picture.mode"),
    (FILL_NONE, "fill.none"), (FILL_COLOUR, "fill.colour"), (FILL_GRADIENT, "fill.gradient"),
    (BREAK_ROW, "page_break.row"), (BREAK_CELL, "page_break.cell"), (BREAK_NONE, "page_break.none"), (REPEAT, "repeat_header"),
    (PAD_LEFT, "inner.left"), (PAD_RIGHT, "inner.right"), (PAD_TOP, "inner.top"), (PAD_BOTTOM, "inner.bottom"),
    (4241, "caption.size"), (4243, "caption.gap"), (4244, "caption.wide"), (4245, "caption.one_line"), (PICTURE_EMBED, "picture.embed"),
];

/// The colours a set keeps, as `RRGGBB`.
fn colour_keys(choices: &Choices) -> [(&'static str, &Cell<[u8; 3]>); 5] {
    [
        ("border.colour", &choices.border_colour), ("fill.face", &choices.fill), ("pattern.colour", &choices.pattern_colour),
        ("gradient.start", &choices.gradient_start), ("gradient.end", &choices.gradient_end),
    ]
}

pub(crate) fn colour_text([r, g, b]: [u8; 3]) -> String {
    format!("{r:02X}{g:02X}{b:02X}")
}

pub(crate) fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let value = u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6)?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// The values 구성 saves: the kept controls and the colours.
fn preset_values(window: HWND, choices: &Choices) -> presets::Values {
    let mut values = presets::capture(window, &KEPT, &|id| selected(id, choices));
    for (key, cell) in colour_keys(choices) {
        presets::put(&mut values, key, colour_text(cell.get()));
    }
    values
}

/// Fills the dialog from a set: the colours first, then the controls, whose clicks (a 유형, a
/// 무늬) may turn 채우기 on before the set's own 채우기 is shown.
fn apply_preset_values(window: HWND, values: &presets::Values, choices: &Choices) {
    for (key, cell) in colour_keys(choices) {
        if let Some(colour) = presets::value(values, key).and_then(parse_colour) {
            cell.set(colour);
        }
    }
    repaint(window, &[BORDER_COLOUR, FACE, PATTERN, GRAD_START, GRAD_END]);
    presets::restore(window, values, &KEPT, &|id| selected(id, choices));
}

fn selected(id: u16, choices: &Choices) -> bool {
    match id {
        id if (CAPTION_FIRST..CAPTION_FIRST + 9).contains(&id) => choices.caption.get() == CAPTION_PLACES[usize::from(id - CAPTION_FIRST)],
        BREAK_ROW => choices.page_break.get() == TablePageBreak::Row,
        BREAK_CELL => choices.page_break.get() == TablePageBreak::Cell,
        BREAK_NONE => choices.page_break.get() == TablePageBreak::None,
        id if (WRAP_FIRST..WRAP_FIRST + 4).contains(&id) => u16::from(choices.wrap.get()) == id - WRAP_FIRST,
        id if GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) => GRAD_SHAPES.iter().any(|&(shape, kind)| shape == id && kind == choices.gradient_kind.get()),
        _ => false,
    }
}

fn colour_ref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

/// Draws a choice button (a caption place or a page break way) or the 면 색 swatch.
fn draw(item: &DRAWITEMSTRUCT, choices: &Choices) {
    let id = item.CtlID as u16;
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    unsafe {
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(item.hDC, &item.rcItem, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
        if swatch(id) {
            let inner = RECT { left: item.rcItem.left + 3, top: item.rcItem.top + 3, right: item.rcItem.right - 3, bottom: item.rcItem.bottom - 3 };
            let colour = if disabled { [225, 225, 225] } else if id == GRAD_START { choices.gradient_start.get() } else if id == GRAD_END { choices.gradient_end.get() } else if id == PATTERN { choices.pattern_colour.get() } else if id == BORDER_COLOUR { choices.border_colour.get() } else if id == BREAK_COLOUR { choices.break_colour.get() } else { choices.fill.get() };
            let fill = CreateSolidBrush(colour_ref(colour));
            FillRect(item.hDC, &inner, fill);
            let _ = DeleteObject(HGDIOBJ(fill.0));
        } else if selected(id, choices) {
            let inner = RECT { left: item.rcItem.left + 1, top: item.rcItem.top + 1, right: item.rcItem.right - 1, bottom: item.rcItem.bottom - 1 };
            let tint = CreateSolidBrush(COLORREF(0x00FF_EFE0));
            FillRect(item.hDC, &inner, tint);
            let _ = DeleteObject(HGDIOBJ(tint.0));
        }
        let edge = CreateSolidBrush(if selected(id, choices) { COLORREF(0x00D7_7800) } else { COLORREF(0x00AD_ADAD) });
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
            draw_gradient_shape(item.hDC, item.rcItem, kind, disabled);
        } else if !swatch(id) {
            let label = CONTROLS.iter().find(|control| control.id == id).map_or("", |control| control.text);
            let mut wide: Vec<u16> = label.encode_utf16().collect();
            let mut rect = RECT { left: item.rcItem.left + 2, right: item.rcItem.right - 2, ..item.rcItem };
            SetBkMode(item.hDC, TRANSPARENT);
            SetTextColor(item.hDC, if disabled { COLORREF(0x00A0_A0A0) } else { COLORREF(0x0020_2020) });
            // Long labels such as 셀 단위로 나눔 wrap onto two centred lines.
            let mut measure = rect;
            DrawTextW(item.hDC, &mut wide, &mut measure, DT_CENTER | DT_WORDBREAK | DT_CALCRECT);
            rect.top += ((rect.bottom - rect.top) - (measure.bottom - measure.top)).max(0) / 2;
            DrawTextW(item.hDC, &mut wide, &mut rect, DT_CENTER | DT_WORDBREAK);
        }
    }
}

/// The buttons drawn as a colour swatch.
fn swatch(id: u16) -> bool {
    matches!(id, FACE | PATTERN | BORDER_COLOUR | GRAD_START | GRAD_END | BREAK_COLOUR)
}

/// A small picture of a 형태: grey steps as stripes, rings, nested squares or a fan.
pub(crate) fn draw_gradient_shape(dc: windows::Win32::Graphics::Gdi::HDC, rect: RECT, kind: u8, disabled: bool) {
    let inner = RECT { left: rect.left + 5, top: rect.top + 5, right: rect.right - 5, bottom: rect.bottom - 5 };
    let (width, height) = (inner.right - inner.left, inner.bottom - inner.top);
    for step in 0..4_i32 {
        let shade = if disabled { 0xD8 } else { 0x30 + step as u32 * 0x38 };
        let brush = unsafe { CreateSolidBrush(COLORREF(shade | (shade << 8) | (shade << 16))) };
        let part = match kind {
            1 => RECT { left: inner.left + width * step / 4, right: inner.left + width * (step + 1) / 4, ..inner },
            3 => RECT { top: inner.top + height * step / 4, bottom: inner.top + height * (step + 1) / 4, left: inner.left + width * step / 8, right: inner.right - width * step / 8 },
            // 원형 and 사각형 shade inward from the edge; 원형 rounds its rings by trimming the corners.
            _ => RECT { left: inner.left + width * step / 8, top: inner.top + height * step / 8, right: inner.right - width * step / 8, bottom: inner.bottom - height * step / 8 },
        };
        unsafe {
            FillRect(dc, &part, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
        if kind == 2 {
            let white = unsafe { CreateSolidBrush(COLORREF(0x00FF_FFFF)) };
            for (x, y) in [(part.left, part.top), (part.right - 2, part.top), (part.left, part.bottom - 2), (part.right - 2, part.bottom - 2)] {
                unsafe { FillRect(dc, &RECT { left: x, top: y, right: x + 2, bottom: y + 2 }, white) };
            }
            let _ = unsafe { DeleteObject(HGDIOBJ(white.0)) };
        }
    }
}

const OUTER: [u16; 4] = [OUTER_LEFT, OUTER_RIGHT, OUTER_TOP, OUTER_BOTTOM];
const PADDING: [u16; 4] = [PAD_LEFT, PAD_RIGHT, PAD_TOP, PAD_BOTTOM];

/// Puts four lengths in their fields, or greys the fields and their spin buttons when the table
/// cannot take them.
fn fill_lengths(window: HWND, ids: [u16; 4], lengths: Option<[i16; 4]>) {
    for (index, id) in ids.into_iter().enumerate() {
        match lengths {
            Some(lengths) => set_text(window, id, &mm_text(lengths[index])),
            None => for part in [id, id + SPIN] {
                if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(part)) } {
                    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
                }
            },
        }
    }
}

fn fill_fields(window: HWND, current: &TableProperties) {
    PARTS.with_borrow(|(caption, cells)| fill_parts(window, *caption, cells.as_ref()));
    fill_lengths(window, OUTER, current.outer);
    fill_lengths(window, PADDING, current.padding);
    let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT),
        i32::from(if current.fill.is_some() { FILL_COLOUR } else { FILL_NONE })) };
    hd::fill_combo(window, PATTERN_KIND, &PATTERN_KINDS, current.pattern.map_or(0, |(kind, _)| usize::from(kind)));
    fill_gradient(window, current.gradient);
    hd::fill_combo(window, NUMBERING, &NUMBERINGS, usize::from(current.numbering.unwrap_or(2)));
    if current.numbering.is_none() {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(NUMBERING)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
        }
    }
    let picture = if current.picture.is_some() { BST_CHECKED } else { BST_UNCHECKED };
    let _ = unsafe { CheckDlgButton(window, i32::from(PICTURE_ON), picture) };
    let _ = unsafe { CheckDlgButton(window, i32::from(PICTURE_EMBED), BST_CHECKED) };
    hd::fill_combo(window, PICTURE_MODE, &PICTURE_MODES, usize::from(current.picture.unwrap_or(5)) /* Hangul 2024 starts at 크기에 맞추어 (12-24) */);
    set_text(window, PICTURE_FILE, if current.picture.is_some() { "(문서에 들어 있는 그림)" } else { "" });
    let repeat = if current.pagination.is_some_and(|pagination| pagination.repeat_header) { BST_CHECKED } else { BST_UNCHECKED };
    let _ = unsafe { CheckDlgButton(window, i32::from(REPEAT), repeat) };
    if current.pagination.is_none() {
        for id in [BREAK_ROW, BREAK_CELL, BREAK_NONE, REPEAT] {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
            }
        }
    }
    let treat = current.placement.is_some_and(|(treat, _)| treat);
    let _ = unsafe { CheckDlgButton(window, i32::from(TREAT), if treat { BST_CHECKED } else { BST_UNCHECKED }) };
    fill_position(window, current.position);
    enable_placement(window, current.placement.is_some(), treat, current.position.is_some());
    let spaced = current.cell_spacing.is_some_and(|spacing| spacing > 0);
    let _ = unsafe { CheckDlgButton(window, i32::from(SPACING_ON), if spaced { BST_CHECKED } else { BST_UNCHECKED }) };
    set_text(window, SPACING, &mm_text(current.cell_spacing.unwrap_or(0)));
    enable_spacing(window, current.cell_spacing.is_some(), spaced, current.border.is_some());
    let (kind, width, _) = current.border.unwrap_or_default();
    hd::fill_combo(window, BORDER_KIND, &BORDER_KINDS, usize::from(kind));
    hd::fill_combo(window, BORDER_WIDTH, &BORDER_WIDTHS, usize::from(width));
    let (size_lock, object_lock) = current.protection.unwrap_or_default();
    for (id, on) in [(SIZE_LOCK, size_lock), (OBJECT_LOCK, object_lock)] {
        let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
        if current.protection.is_none() {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
            }
        }
    }
    for (id, length) in [(WIDTH, current.size.map(|size| size.0)), (HEIGHT, current.size.map(|size| size.1))] {
        match length {
            Some(length) => set_text(window, id, &length_text(length)),
            None => if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
            },
        }
    }
}

fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn is_checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn enable(window: HWND, ids: &[u16], on: bool) {
    for id in ids {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(*id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
        }
    }
}

/// 크기 is a side caption's; 간격 and 너비 확대 need a caption.
fn enable_caption(window: HWND, place: Option<u8>) {
    enable(window, &[4240, CAPTION_SIZE], place.is_some_and(|place| place >= 2));
    enable(window, &[4242, CAPTION_GAP], place.is_some());
    enable(window, &[CAPTION_WIDE], place.is_some_and(|place| place < 2));
}

fn enable_break_line(window: HWND) {
    enable(window, &[4830, BREAK_KIND, 4832, BREAK_WIDTH, 4834, BREAK_COLOUR], is_checked(window, BREAK_LINE));
}

fn enable_cells(window: HWND) {
    enable(window, &[5002, CELL_WIDTH, 5004, CELL_HEIGHT], is_checked(window, CELL_SIZE_ON));
    for id in CELL_PADDING {
        enable(window, &[id - 1, id, id + SPIN], is_checked(window, CELL_PADDING_ON));
    }
}

/// The caption, 나뉜 표의 경계선 and 셀 tab controls.
fn fill_parts(window: HWND, caption: Option<CaptionPlace>, cells: Option<&CellsState>) {
    // Hangul's first 크기 and 간격: 30 mm and 3 mm.
    let caption_or = caption.unwrap_or(CaptionPlace { place: 1, width: 8504, gap: 850, wide: false });
    set_text(window, CAPTION_SIZE, &length_text(jueony_editor_native::PageLength(caption_or.width)));
    set_text(window, CAPTION_GAP, &mm_text(caption_or.gap));
    check(window, CAPTION_WIDE, caption_or.wide);
    enable_caption(window, caption.map(|caption| caption.place));
    let Some(cells) = cells else {
        let first = FIRST_TAB + 1000;
        for control in CONTROLS.iter().filter(|control| control.id >= first && control.id < first + 200) {
            enable(window, &[control.id], false);
        }
        return enable(window, &[BREAK_LINE, 4830, BREAK_KIND, 4832, BREAK_WIDTH, 4834, BREAK_COLOUR], false);
    };
    let line = cells.break_line.unwrap_or(TableBorder { kind: 1, width: 1, color: [0; 3] });
    check(window, BREAK_LINE, cells.break_line.is_some());
    hd::fill_combo(window, BREAK_KIND, &BORDER_KINDS, usize::from(line.kind));
    hd::fill_combo(window, BREAK_WIDTH, &BORDER_WIDTHS, usize::from(line.width));
    enable_break_line(window);
    enable(window, &[BREAK_LINE], cells.break_line_known);
    let (width, height) = cells.size;
    set_text(window, CELL_WIDTH, &length_text(jueony_editor_native::PageLength(width)));
    set_text(window, CELL_HEIGHT, &length_text(jueony_editor_native::PageLength(height)));
    let own = cells.settings.padding.flatten();
    check(window, CELL_PADDING_ON, own.is_some());
    for (id, length) in CELL_PADDING.into_iter().zip(own.or(cells.margins.inner).unwrap_or_default()) {
        set_text(window, id, &mm_text(length));
    }
    let settings = &cells.settings;
    for (id, on) in [(CELL_SINGLE, settings.single_line), (CELL_PROTECT, settings.protect), (CELL_HEADER, settings.header),
        (CELL_EDITABLE, settings.editable_in_form)]
    {
        check(window, id, on.unwrap_or(false));
    }
    let vertical = u16::from(settings.vertical.unwrap_or(0).min(2));
    let _ = unsafe { CheckRadioButton(window, i32::from(CELL_VERTICAL), i32::from(CELL_VERTICAL + 2), i32::from(CELL_VERTICAL + vertical)) };
    set_text(window, CELL_FIELD, settings.field_name.as_deref().unwrap_or(""));
    enable_cells(window);
}

/// What changed of the caption and the cells; the first field that does not read is named.
fn read_parts(window: HWND, choices: &Choices) -> Result<(Option<CaptionEdit>, Vec<CellsEdit>), u16> {
    PARTS.with_borrow(|(before, cells)| {
        let caption = match (choices.caption.get(), before) {
            (None, None) => None,
            (None, Some(_)) => Some(CaptionEdit::Remove),
            (Some(place), before) => {
                let shown = before.unwrap_or(CaptionPlace { place, width: 8504, gap: 850, wide: false });
                let width = length_in(window, CAPTION_SIZE, shown.width)?;
                let gap = text(window, CAPTION_GAP);
                // 개체와의 간격 may be negative, as in Hangul.
                let gap = if gap.trim() == mm_text(shown.gap) {
                    shown.gap
                } else {
                    let (sign, size) = gap.trim().strip_prefix('-').map_or((1, gap.trim()), |size| (-1, size));
                    mm_units(size).ok_or(CAPTION_GAP)? * sign
                };
                let wanted = CaptionPlace { place, width, gap, wide: is_checked(window, CAPTION_WIDE) };
                (Some(wanted) != *before).then_some(CaptionEdit::Setting(wanted))
            }
        };
        let Some(state) = cells else { return Ok((caption, Vec::new())) };
        let mut edits = Vec::new();
        if state.break_line_known {
            let choice = |id: u16| hd::combo_selection(window, id).and_then(|index| u8::try_from(index).ok()).unwrap_or(0);
            let wanted = is_checked(window, BREAK_LINE)
                .then(|| TableBorder { kind: choice(BREAK_KIND), width: choice(BREAK_WIDTH), color: choices.break_colour.get() });
            if wanted != state.break_line {
                edits.push(CellsEdit::BreakLine(wanted));
            }
        }
        let mut settings = CellSettings::default();
        if is_checked(window, CELL_SIZE_ON) {
            let wanted = (length_in(window, CELL_WIDTH, state.size.0)?, length_in(window, CELL_HEIGHT, state.size.1)?);
            settings.width = (wanted.0 != state.size.0 || state.several).then_some(wanted.0);
            settings.height = (wanted.1 != state.size.1 || state.several).then_some(wanted.1);
        }
        let shown = state.settings.padding.flatten().or(state.margins.inner);
        let padding = if is_checked(window, CELL_PADDING_ON) {
            let mut lengths = [0; 4];
            for (index, id) in CELL_PADDING.into_iter().enumerate() {
                let typed = text(window, id);
                let same = shown.map(|shown| shown[index]).filter(|&length| mm_text(length) == typed.trim());
                lengths[index] = same.or_else(|| mm_units(&typed)).ok_or(id)?;
            }
            Some(lengths)
        } else {
            None
        };
        let now = &state.settings;
        settings.padding = (Some(padding) != now.padding).then_some(padding);
        let flag = |id: u16, now: Option<bool>| { let on = is_checked(window, id); (Some(on) != now).then_some(on) };
        settings.single_line = flag(CELL_SINGLE, now.single_line);
        settings.protect = flag(CELL_PROTECT, now.protect);
        settings.header = flag(CELL_HEADER, now.header);
        settings.editable_in_form = flag(CELL_EDITABLE, now.editable_in_form);
        let vertical = (0..3).find(|step| is_checked(window, CELL_VERTICAL + step)).map(|step| step as u8);
        settings.vertical = vertical.filter(|_| vertical != now.vertical);
        let name = text(window, CELL_FIELD).trim().to_owned();
        settings.field_name = (Some(&name) != now.field_name.as_ref()).then_some(name);
        if settings != CellSettings::default() {
            edits.push(CellsEdit::Settings(settings));
        }
        Ok((caption, edits))
    })
}

/// A length field; one left as shown keeps its exact length.
fn length_in(window: HWND, id: u16, shown: u32) -> Result<u32, u16> {
    let typed = text(window, id);
    if typed.trim() == length_text(jueony_editor_native::PageLength(shown)) {
        return Ok(shown);
    }
    crate::page_setup_dialog::parse_mm(typed.trim().trim_end_matches("mm").trim()).map(|length| length.0).ok_or(id)
}

/// A table length in millimetres to two places, as Hangul shows 너비 and 높이.
pub(crate) fn length_text(length: jueony_editor_native::PageLength) -> String {
    format!("{:.2}", f64::from(length.0) * 25.4 / 7200.0)
}

/// 셀 간격's field follows its check box; both grey when the table cannot take it.
fn enable_spacing(window: HWND, known: bool, on: bool, border: bool) {
    // As Hangul says, the table's own border shows only once it has 셀 간격.
    let lines = known && on && border;
    for (id, enabled) in [(SPACING_ON, known), (SPACING, known && on), (SPACING + SPIN, known && on),
        (BORDER_KIND, lines), (BORDER_WIDTH, lines), (BORDER_COLOUR, lines)]
    {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, enabled) };
        }
    }
}

/// 글자처럼 취급 takes the table into the line, so 본문과의 배치 only applies to a floating table.
/// 가로·세로 위치's lists, distances and the two check boxes.
fn fill_position(window: HWND, position: Option<jueony_editor_native::TablePosition>) {
    let at = position.unwrap_or_default();
    hd::fill_combo(window, HORZ_RELATIVE, &HORZ_RELATIVES, usize::from(at.horz_relative));
    hd::fill_combo(window, HORZ_ALIGN, &HORZ_ALIGNS, usize::from(at.horz_align));
    hd::fill_combo(window, VERT_RELATIVE, &VERT_RELATIVES, usize::from(at.vert_relative));
    hd::fill_combo(window, VERT_ALIGN, &VERT_ALIGNS, usize::from(at.vert_align));
    hd::fill_combo(window, TEXT_FLOW, &TEXT_FLOWS, usize::from(at.text_flow));
    set_text(window, HORZ_OFFSET, &length_text(jueony_editor_native::PageLength(at.horz_offset.max(0) as u32)));
    set_text(window, VERT_OFFSET, &length_text(jueony_editor_native::PageLength(at.vert_offset.max(0) as u32)));
    for (id, on) in [(RESTRICT, at.restrict_in_page), (OVERLAP, at.allow_overlap), (KEEP, at.keep_with_anchor)] {
        let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
    }
}

fn enable_placement(window: HWND, known: bool, treat: bool, placed: bool) {
    let floating = known && !treat;
    let position = POSITION_CONTROLS.map(|id| (id, floating && placed));
    for (id, on) in [(TREAT, known), (WRAP_FIRST, floating), (WRAP_FIRST + 1, floating), (WRAP_FIRST + 2, floating), (WRAP_FIRST + 3, floating)]
        .into_iter().chain(position)
    {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
        }
    }
}

/// Four lengths back from their fields, when the table takes them; the first field that is not
/// 0~100 mm is named.
fn read_lengths(window: HWND, ids: [u16; 4], current: Option<[i16; 4]>) -> Result<Option<[i16; 4]>, u16> {
    if current.is_none() {
        return Ok(None);
    }
    let mut lengths = [0_i16; 4];
    for (index, (slot, id)) in lengths.iter_mut().zip(ids).enumerate() {
        // A field left as shown keeps the exact length; the text rounds it to 0.01 mm
        // (141 shows as 0.50 and would come back as 142).
        let typed = text(window, id);
        let shown = current.map(|current| current[index]).filter(|&length| mm_text(length) == typed.trim().trim_end_matches("mm").trim());
        *slot = match shown {
            Some(length) => length,
            None => mm_units(&typed).ok_or(id)?,
        };
    }
    Ok(Some(lengths))
}

/// Reads the dialog back; the first field that is not 0~100 mm is named.
fn read(window: HWND, current: &TableProperties, choices: &Choices) -> Result<TableProperties, u16> {
    let outer = read_lengths(window, OUTER, current.outer)?;
    let size = match current.size {
        None => None,
        Some((width, height)) => {
            // A field left as shown keeps the exact length; the text rounds it to 0.01 mm.
            let read = |id: u16, shown: jueony_editor_native::PageLength| {
                let typed = text(window, id);
                if typed.trim() == length_text(shown) { return Ok(shown) }
                crate::page_setup_dialog::parse_mm(typed.trim().trim_end_matches("mm").trim()).ok_or(id)
            };
            Some((read(WIDTH, width)?, read(HEIGHT, height)?))
        }
    };
    let position = match current.position {
        None => None,
        Some(at) => {
            // A distance left as shown keeps its exact length.
            let offset = |id: u16, shown: i32| -> Result<i32, u16> {
                let typed = text(window, id);
                if typed.trim() == length_text(jueony_editor_native::PageLength(shown.max(0) as u32)) { return Ok(shown) }
                let length = crate::page_setup_dialog::parse_mm(typed.trim().trim_end_matches("mm").trim()).ok_or(id)?;
                i32::try_from(length.0).map_err(|_| id)
            };
            let choice = |id: u16, current: u8| hd::combo_selection(window, id).and_then(|index| u8::try_from(index).ok()).unwrap_or(current);
            let checked = |id: u16| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
            Some(jueony_editor_native::TablePosition {
                horz_relative: choice(HORZ_RELATIVE, at.horz_relative), horz_align: choice(HORZ_ALIGN, at.horz_align),
                horz_offset: offset(HORZ_OFFSET, at.horz_offset)?,
                vert_relative: choice(VERT_RELATIVE, at.vert_relative), vert_align: choice(VERT_ALIGN, at.vert_align),
                vert_offset: offset(VERT_OFFSET, at.vert_offset)?,
                restrict_in_page: checked(RESTRICT), allow_overlap: checked(OVERLAP),
                text_flow: choice(TEXT_FLOW, at.text_flow),
                keep_with_anchor: checked(KEEP),
            })
        }
    };
    let spaced = unsafe { IsDlgButtonChecked(window, i32::from(SPACING_ON)) } == BST_CHECKED.0;
    let cell_spacing = match (current.cell_spacing, spaced) {
        (None, _) => None,
        (Some(_), false) => Some(0),
        // Hangul 2024 drops the fraction of a unit here: 2 mm of 셀 간격 is 566 (12-24).
        (Some(_), true) => Some(crate::ole_property_dialog::hwp_units(&text(window, SPACING), 0, 28_346).and_then(|units| i16::try_from(units).ok()).ok_or(SPACING)?),
    };
    let padding = read_lengths(window, PADDING, current.padding)?;
    let repeat = unsafe { IsDlgButtonChecked(window, i32::from(REPEAT)) } == BST_CHECKED.0;
    let page_break = choices.page_break.get();
    // A title row to repeat: the table's own, or its first row when it has none.
    // 제목 줄 자동 반복 newly ticked makes the first row a title row. A table that already repeats
    // with no title row (Hangul 2024 makes them so, 12-22) keeps none: leaving the box alone
    // must not change the table.
    let header_rows = current.pagination.map_or(0, |pagination| {
        if repeat && !pagination.repeat_header { pagination.header_rows.max(1) } else { pagination.header_rows }
    });
    let coloured = unsafe { IsDlgButtonChecked(window, i32::from(FILL_COLOUR)) } == BST_CHECKED.0;
    // 그림 replaces a colour or gradation: a cell holds one fill.
    let picture = if unsafe { IsDlgButtonChecked(window, i32::from(PICTURE_ON)) } == BST_CHECKED.0 {
        if current.picture.is_none() && PICTURE.with_borrow(Option::is_none) {
            return Err(PICTURE_PICK);
        }
        Some(hd::combo_selection(window, PICTURE_MODE).and_then(|mode| u8::try_from(mode).ok()).unwrap_or(0))
    } else {
        None
    };
    let coloured = coloured && picture.is_none();
    Ok(TableProperties {
        outer,
        padding,
        pagination: current.pagination.map(|_| TablePagination { page_break, header_rows, repeat_header: repeat }),
        // The caption and the cells go with `read_parts`.
        caption: current.caption,
        fill: coloured.then(|| choices.fill.get()),
        pattern: hd::combo_selection(window, PATTERN_KIND).and_then(|kind| u8::try_from(kind).ok())
            .filter(|&kind| coloured && kind > 0).map(|kind| (kind, choices.pattern_colour.get())),
        numbering: current.numbering.map(|kind| hd::combo_selection(window, NUMBERING).and_then(|index| u8::try_from(index).ok()).unwrap_or(kind)),
        picture,
        gradient: if picture.is_none() && unsafe { IsDlgButtonChecked(window, i32::from(FILL_GRADIENT)) } == BST_CHECKED.0 {
            Some(jueony_editor_native::TableGradient {
                start: choices.gradient_start.get(),
                end: choices.gradient_end.get(),
                kind: choices.gradient_kind.get(),
                center_x: number(window, GRAD_CENTER_X, 0..=100)?,
                center_y: number(window, GRAD_CENTER_Y, 0..=100)?,
                angle: number(window, GRAD_ANGLE, 0..=359)?,
                blur: number(window, GRAD_BLUR, 0..=255)?,
                blur_center: number(window, GRAD_BLUR_CENTER, 0..=100)? as u8,
            })
        } else {
            None
        },
        placement: current.placement.map(|_| {
            (unsafe { IsDlgButtonChecked(window, i32::from(TREAT)) } == BST_CHECKED.0, choices.wrap.get())
        }),
        cell_spacing,
        size,
        border: current.border.map(|(kind, width, _)| {
            let choice = |id: u16, current: u8| hd::combo_selection(window, id).and_then(|index| u8::try_from(index).ok()).unwrap_or(current);
            (choice(BORDER_KIND, kind), choice(BORDER_WIDTH, width), choices.border_colour.get())
        }),
        protection: current.protection.map(|_| {
            let checked = |id: u16| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
            (checked(SIZE_LOCK), checked(OBJECT_LOCK))
        }),
        position,
    })
}

/// 테두리 색: the palette under the swatch.
fn choose_border_colour(window: HWND, choices: &Choices) {
    let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(BORDER_COLOUR)) }) else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(button, &mut rect) }.is_err() {
        return;
    }
    if let Some(colour) = crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom }) {
        choices.border_colour.set(colour);
        repaint(window, &[BORDER_COLOUR]);
    }
}

/// 그림 선택: a PNG or JPEG file for 그림; it ticks 그림 and shows the file's name.
fn choose_picture(window: HWND) {
    let Ok(Some(path)) = crate::file_dialog::open_fill_picture(window) else { return };
    let picture = std::fs::read(&path).ok().filter(|bytes| {
        bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
    });
    let Some(bytes) = picture else {
        return set_text(window, PICTURE_FILE, "PNG나 JPEG 그림만 넣을 수 있습니다.");
    };
    PICTURE.set(Some(bytes));
    set_text(window, PICTURE_FILE, &path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()));
    let _ = unsafe { CheckDlgButton(window, i32::from(PICTURE_ON), BST_CHECKED) };
}

/// The palette under a swatch button; `None` when nothing was picked.
fn pick_under(window: HWND, id: u16) -> Option<[u8; 3]> {
    let button = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(button, &mut rect) }.ok()?;
    crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom })
}

/// A whole number in `range` from a field, or the field's id to go back to.
fn number(window: HWND, id: u16, range: std::ops::RangeInclusive<i16>) -> Result<i16, u16> {
    text(window, id).trim().trim_end_matches('%').trim().parse::<i16>().ok().filter(|value| range.contains(value)).ok_or(id)
}

/// 그러데이션's fields: the table's own, or Hangul's plain 세로 start.
fn fill_gradient(window: HWND, gradient: Option<jueony_editor_native::TableGradient>) {
    if gradient.is_some() {
        let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_GRADIENT)) };
    }
    let shown = gradient.unwrap_or(FIRST_GRADIENT);
    fill_types(window, preset_of(&shown));
    show_gradient_fields(window, &shown);
}

/// Fills the 유형 list box with Hangul's entries and selects entry `selected`.
fn fill_types(window: HWND, selected: usize) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(GRAD_PRESET)) }) else { return };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (name, _) in GRAD_PRESETS {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    select_type(window, selected);
}

/// Selects 유형 entry `index` without applying it (a 형태 button shows 사용자 정의 this way).
fn select_type(window: HWND, index: usize) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(GRAD_PRESET)) }) else { return };
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
}

/// The selected 유형 entry.
fn type_selection(window: HWND) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(GRAD_PRESET)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

/// 기울임, the centres and 번짐 of a gradient in their fields.
fn show_gradient_fields(window: HWND, shown: &jueony_editor_native::TableGradient) {
    for (id, value) in [(GRAD_CENTER_X, shown.center_x), (GRAD_CENTER_Y, shown.center_y), (GRAD_ANGLE, shown.angle), (GRAD_BLUR, shown.blur),
        (GRAD_BLUR_CENTER, i16::from(shown.blur_center))]
    {
        set_text(window, id, &value.to_string());
    }
}

/// The gradient the 그러데이션 fields show now; a field that does not read keeps Hangul's first value.
fn gradient_in_fields(window: HWND, choices: &Choices) -> jueony_editor_native::TableGradient {
    let read = |id: u16, range: std::ops::RangeInclusive<i16>, or: i16| number(window, id, range).unwrap_or(or);
    jueony_editor_native::TableGradient {
        start: choices.gradient_start.get(),
        end: choices.gradient_end.get(),
        kind: choices.gradient_kind.get(),
        center_x: read(GRAD_CENTER_X, 0..=100, FIRST_GRADIENT.center_x),
        center_y: read(GRAD_CENTER_Y, 0..=100, FIRST_GRADIENT.center_y),
        angle: read(GRAD_ANGLE, 0..=359, FIRST_GRADIENT.angle),
        blur: read(GRAD_BLUR, 0..=255, FIRST_GRADIENT.blur),
        blur_center: read(GRAD_BLUR_CENTER, 0..=100, i16::from(FIRST_GRADIENT.blur_center)) as u8,
    }
}

/// 무늬 색: the palette under its swatch; it turns 색 채우기 on too.
fn choose_pattern_colour(window: HWND, choices: &Choices) {
    let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(PATTERN)) }) else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(button, &mut rect) }.is_err() {
        return;
    }
    if let Some(colour) = crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom }) {
        choices.pattern_colour.set(colour);
        let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_COLOUR)) };
        repaint(window, &[PATTERN]);
    }
}

fn choose_face(window: HWND, choices: &Choices) {
    let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(FACE)) }) else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(button, &mut rect) }.is_err() {
        return;
    }
    let Some(colour) = crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom }) else { return };
    choices.fill.set(colour);
    // A colour chosen for 면 색 turns 색 채우기 on, as in Hangul.
    let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_COLOUR)) };
    repaint(window, &[FACE]);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        presets::attach(window, PRESETS);
        CURRENT.with_borrow(|current| {
            if let Some((current, choices)) = current {
                fill_fields(window, current);
                if DESCRIPTION.with_borrow(Option::is_none) {
                    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(DESCRIBE)) } {
                        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, false) };
                    }
                }
                hd::set_active_tab(window, choices.tab.get());
                show_tab(window, choices.tab.get());
            }
        });
        return 1;
    }
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        let id = item.CtlID as u16;
        if (CAPTION_FIRST..CAPTION_FIRST + 9).contains(&id) || (WRAP_FIRST..WRAP_FIRST + 4).contains(&id) || matches!(id, BREAK_ROW | BREAK_CELL | BREAK_NONE | FACE | PATTERN | BORDER_COLOUR | GRAD_START | GRAD_END | BREAK_COLOUR)
            || GRAD_SHAPES.iter().any(|(shape, _)| *shape == id)
        {
            CURRENT.with_borrow(|current| {
                if let Some((_, choices)) = current {
                    draw(item, choices);
                }
            });
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y) {
                CURRENT.with_borrow(|current| {
                    if let Some((_, choices)) = current {
                        choices.tab.set(tab);
                    }
                });
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
            }
            1
        }
        // 대화 상자 설정: a chosen set fills the dialog; 구성 saves what it shows.
        WM_COMMAND if matches!((word.0 as u16, (word.0 >> 16) as u16), (presets::COMBO, 1) | (presets::CONFIGURE, 0)) => {
            CURRENT.with_borrow(|current| {
                let Some((_, choices)) = current else { return };
                if word.0 as u16 == presets::CONFIGURE {
                    presets::configure(window, PRESETS, &preset_values(window, choices));
                } else if let Some(values) = presets::chosen(window, PRESETS) {
                    apply_preset_values(window, &values, choices);
                }
            });
            1
        }
        // Picking a 무늬 모양 turns 색 채우기 on, as a 면 색 does.
        WM_COMMAND if (word.0 >> 16) as u16 == CBN_SELCHANGE as u16 && word.0 as u16 == PATTERN_KIND => {
            if hd::combo_selection(window, PATTERN_KIND).is_some_and(|kind| kind > 0) {
                let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_COLOUR)) };
            }
            0
        }
        // A 유형 sets the 형태, 기울임 and centres (a named one its colours and 번짐 too), and turns
        // 그러데이션 on.
        WM_COMMAND if (word.0 >> 16) as u16 == LBN_SELCHANGE as u16 && word.0 as u16 == GRAD_PRESET => {
            CURRENT.with_borrow(|current| {
                let Some((_, choices)) = current else { return };
                let Some(index) = type_selection(window) else { return };
                let Some(chosen) = apply_preset(index, gradient_in_fields(window, choices)) else { return };
                choices.gradient_kind.set(chosen.kind);
                choices.gradient_start.set(chosen.start);
                choices.gradient_end.set(chosen.end);
                show_gradient_fields(window, &chosen);
                repaint(window, &GRAD_SHAPES.map(|(shape, _)| shape));
                repaint(window, &[GRAD_START, GRAD_END]);
            });
            let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_GRADIENT)) };
            0
        }
        WM_COMMAND if (word.0 >> 16) as u16 == 0 => {
            let id = word.0 as u16;
            let handled = CURRENT.with_borrow(|current| {
                let Some((current, choices)) = current else { return false };
                match id {
                    CANCEL => {
                        let _ = unsafe { EndDialog(window, CANCEL as isize) };
                    }
                    APPLY => match read(window, current, choices).and_then(|chosen| read_parts(window, choices).map(|parts| (chosen, parts))) {
                        Ok((chosen, parts)) => {
                            PART_EDITS.set(parts);
                            RESULT.set(Some(chosen));
                            let _ = unsafe { EndDialog(window, APPLY as isize) };
                        }
                        Err(field) => {
                            // A length out of 0~100 mm: Hangul keeps the dialog open on that field.
                            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(field)) } {
                                let tab = tab_of(field).unwrap_or(0);
                                choices.tab.set(tab);
                                hd::set_active_tab(window, tab);
                                show_tab(window, tab);
                                let _ = unsafe { SetFocus(Some(control)) };
                            }
                        }
                    },
                    id if (CAPTION_FIRST..CAPTION_FIRST + 9).contains(&id) => {
                        choices.caption.set(CAPTION_PLACES[usize::from(id - CAPTION_FIRST)]);
                        repaint(window, &[0, 1, 2, 3, 4, 5, 6, 7, 8].map(|step| CAPTION_FIRST + step));
                        enable_caption(window, choices.caption.get());
                    }
                    BREAK_LINE => enable_break_line(window),
                    BREAK_COLOUR => {
                        if let Some(colour) = pick_under(window, BREAK_COLOUR) {
                            choices.break_colour.set(colour);
                            repaint(window, &[BREAK_COLOUR]);
                        }
                    }
                    CELL_SIZE_ON | CELL_PADDING_ON => enable_cells(window),
                    BREAK_ROW | BREAK_CELL | BREAK_NONE => {
                        choices.page_break.set(match id {
                            BREAK_ROW => TablePageBreak::Row,
                            BREAK_CELL => TablePageBreak::Cell,
                            _ => TablePageBreak::None,
                        });
                        repaint(window, &[BREAK_ROW, BREAK_CELL, BREAK_NONE]);
                    }
                    FACE => choose_face(window, choices),
                    BORDER_COLOUR => choose_border_colour(window, choices),
                    PATTERN => choose_pattern_colour(window, choices),
                    PICTURE_PICK => choose_picture(window),
                    // Hangul 2024 opens 그림 넣기 as soon as 그림 is ticked with no picture chosen yet (12-24).
                    PICTURE_ON if unsafe { IsDlgButtonChecked(window, i32::from(PICTURE_ON)) } == BST_CHECKED.0
                        && PICTURE.with_borrow(Option::is_none) => choose_picture(window),
                    GRAD_START | GRAD_END => {
                        let cell = if id == GRAD_START { &choices.gradient_start } else { &choices.gradient_end };
                        if let Some(colour) = pick_under(window, id) {
                            cell.set(colour);
                            let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_GRADIENT)) };
                            repaint(window, &[id]);
                        }
                    }
                    id if GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) => {
                        if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
                            choices.gradient_kind.set(kind);
                        }
                        select_type(window, GRAD_PRESETS.len() - 1);
                        let _ = unsafe { CheckRadioButton(window, i32::from(FILL_NONE), i32::from(FILL_GRADIENT), i32::from(FILL_GRADIENT)) };
                        repaint(window, &GRAD_SHAPES.map(|(shape, _)| shape));
                    }
                    DESCRIBE => {
                        let shown = DESCRIPTION.with_borrow(|text| text.clone().unwrap_or_default());
                        if let Ok(Some(text)) = crate::story_dialog::edit_single_line(window, "개체 설명문", "표를 설명하는 글 (화면 읽기 프로그램이 읽는다)", &shown) {
                            DESCRIPTION.set(Some(text.trim().to_owned()));
                        }
                    }
                    SPACING_ON => {
                        let on = unsafe { IsDlgButtonChecked(window, i32::from(SPACING_ON)) } == BST_CHECKED.0;
                        enable_spacing(window, current.cell_spacing.is_some(), on, current.border.is_some());
                    }
                    TREAT => {
                        let treat = unsafe { IsDlgButtonChecked(window, i32::from(TREAT)) } == BST_CHECKED.0;
                        enable_placement(window, current.placement.is_some(), treat, current.position.is_some());
                        repaint(window, &[WRAP_FIRST, WRAP_FIRST + 1, WRAP_FIRST + 2, WRAP_FIRST + 3]);
                    }
                    id if (WRAP_FIRST..WRAP_FIRST + 4).contains(&id) => {
                        choices.wrap.set((id - WRAP_FIRST) as u8);
                        repaint(window, &[WRAP_FIRST, WRAP_FIRST + 1, WRAP_FIRST + 2, WRAP_FIRST + 3]);
                    }
                    _ => return false,
                }
                true
            });
            isize::from(handled)
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_types_are_hanguls_list_and_stored_values() {
        // 12-13: the list Hangul's 표/셀 속성 > 배경 shows, in its order.
        let names: Vec<&str> = GRAD_PRESETS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["세로", "가로", "오른쪽 대각선", "왼쪽 대각선", "가운데에서", "클래식", "나르시스", "열광", "캐츠아이",
            "하늬바람", "노을 선", "카오스", "추락", "천국과 지옥", "물안개", "그리움", "아마겟돈", "일출", "블랙홀", "새봄",
            "가을 햇살", "사막의 빛", "사용자 정의"]);
        let own = jueony_editor_native::TableGradient {
            start: [1, 2, 3], end: [4, 5, 6], kind: 2, angle: 7, center_x: 8, center_y: 9, blur: 100, blur_center: 30,
        };
        // What Hangul saved for each direction: <hc:gradation type="LINEAR" angle=… centerX=… centerY=…>.
        let geometry = |index: usize| {
            let chosen = apply_preset(index, own).unwrap();
            (chosen.kind, chosen.angle, chosen.center_x, chosen.center_y)
        };
        assert_eq!([geometry(0), geometry(1), geometry(2), geometry(3), geometry(4)],
            [(1, 90, 0, 0), (1, 0, 0, 0), (1, 135, 50, 50), (1, 45, 50, 50), (1, 0, 50, 50)]);
        // A direction keeps the colours and puts 번짐 back to 255/50.
        let vertical = apply_preset(0, own).unwrap();
        assert_eq!((vertical.start, vertical.end, vertical.blur, vertical.blur_center), (own.start, own.end, 255, 50));
        // 클래식: <hc:gradation type="LINEAR" angle="0" centerX="50" centerY="0" step="255" stepCenter="50">
        // from #0000E1 to #000000, as in 프레젠테이션 설정.
        let classic = apply_preset(5, own).unwrap();
        assert_eq!(classic, jueony_editor_native::TableGradient {
            start: [0x00, 0x00, 0xE1], end: [0x00, 0x00, 0x00], kind: 1, angle: 0, center_x: 50, center_y: 0, blur: 255, blur_center: 50,
        });
        // 나르시스 is RADIAL (원형), 사막의 빛 SQUARE (사각형).
        assert_eq!((apply_preset(6, own).unwrap().kind, apply_preset(21, own).unwrap().kind), (2, 4));
        assert_eq!(apply_preset(22, own), None, "사용자 정의 keeps the fields");
        // 12-13: with 번짐 중심 typed to 30, Hangul saved stepCenter="50" after picking 클래식, 사막의
        // 빛 or 세로, and kept stepCenter="30" after 사용자 정의.
        for index in [5, 21, 0] {
            assert_eq!(apply_preset(index, own).unwrap().blur_center, 50, "{}", GRAD_PRESETS[index].0);
        }
        // Every entry is shown again for its own values; anything else is 사용자 정의.
        for index in 0..22 {
            assert_eq!(preset_of(&apply_preset(index, own).unwrap()), index, "{}", GRAD_PRESETS[index].0);
        }
        assert_eq!(GRAD_PRESETS[preset_of(&own)].0, "사용자 정의");
        assert_eq!(GRAD_PRESETS[preset_of(&jueony_editor_native::TableGradient { start: [1, 2, 3], ..classic })].0, "사용자 정의");
        // A named preset with other colours keeps a direction's name when its geometry is one.
        let tinted_mist = jueony_editor_native::TableGradient { start: [9, 9, 9], ..apply_preset(14, own).unwrap() };
        assert_eq!(GRAD_PRESETS[preset_of(&tinted_mist)].0, "가운데에서");
        // Hangul's first gradient.
        assert_eq!(GRAD_PRESETS[preset_of(&FIRST_GRADIENT)].0, "세로");
    }

    #[test]
    fn gradient_type_is_an_open_list_box_where_hangul_has_it() {
        // 12-13: Hangul's 유형 is a list box at 90,266 (224 x 235) in its window, the 유형 caption at
        // 65,269, rows 24 high; Jueony's captions sit 1 left and 31 up from Hangul's window places.
        let list = CONTROLS.iter().find(|control| control.id == GRAD_PRESET).unwrap();
        assert!(matches!(list.kind, Kind::List));
        assert_eq!(list.rect, [89, 235, 224, 235]);
        let caption = CONTROLS.iter().find(|control| control.id == 4624).unwrap();
        assert_eq!((caption.rect[0], caption.rect[1]), (65 - 1, 269 - 31));
        // The list stays clear of the 형태 buttons on its right and 그림 under it.
        let shapes = CONTROLS.iter().find(|control| control.id == GRAD_SHAPES[0].0).unwrap();
        let picture = CONTROLS.iter().find(|control| control.id == PICTURE_ON).unwrap();
        assert!(list.rect[0] + list.rect[2] <= shapes.rect[0]);
        assert!(list.rect[1] + list.rect[3] <= picture.rect[1]);
    }

    #[test]
    fn lengths_read_and_show_as_hanguls_millimetres() {
        assert_eq!(mm_text(283), "1.00");
        assert_eq!(mm_text(510), "1.80");
        assert_eq!(mm_units("1.00"), Some(283));
        assert_eq!(mm_units("1.8 mm"), Some(510));
        assert_eq!(mm_units("100"), Some(28_346));
        assert_eq!(mm_units("100.1"), None);
        assert_eq!(mm_units("-1"), None);
    }

    /// Hangul 2024 offers 대화 상자 설정 구성 in 표/셀 속성 (its help, 12-16).
    #[test]
    fn settings_keep_the_tabs_values_and_colours() {
        crate::dialog_presets::tests::assert_kept(&KEPT, &CONTROLS);
        assert!(!KEPT.iter().any(|(id, _)| matches!(*id, WIDTH | HEIGHT | DESCRIBE | PICTURE_FILE | PICTURE_ON)), "the table's own size, text and picture");
        let at = |id: u16| KEPT.iter().position(|(kept, _)| *kept == id).unwrap();
        assert!(at(TREAT) < at(HORZ_RELATIVE) && at(GRAD_PRESET) < at(GRAD_ANGLE) && at(PATTERN_KIND) < at(FILL_NONE) && at(GRAD_PRESET) < at(FILL_NONE));
        for colour in [[0, 0, 0], [0x12, 0xAB, 0xFF], [255, 255, 255]] {
            assert_eq!(parse_colour(&colour_text(colour)), Some(colour));
        }
        assert_eq!((parse_colour("12AB"), parse_colour("GG0000")), (None, None));
    }

    #[test]
    fn every_control_belongs_to_one_tab_and_ids_do_not_repeat() {
        assert_eq!(tab_of(OUTER_LEFT), Some(1));
        assert_eq!(tab_of(OUTER_LEFT + SPIN), Some(1));
        assert_eq!(tab_of(FACE), Some(3));
        assert_eq!(tab_of(PAD_BOTTOM + SPIN), Some(4));
        assert_eq!(tab_of(APPLY), None);
        let mut ids: Vec<u16> = CONTROLS.iter().map(|control| control.id).filter(|id| *id != 0).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "control IDs repeat");
        for control in &CONTROLS {
            let [x, y, w, h] = control.rect;
            assert!(x >= 0 && y >= 0 && x + w <= LAYOUT.width && y + h <= LAYOUT.height, "{} is outside the dialog", control.text);
        }
    }
}
