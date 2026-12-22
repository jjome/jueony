//! Hangul 2024's 개체 속성 for drawing objects, text boxes, pictures, groups and equations: 기본,
//! 여백/캡션, 선, 채우기, 글상자, 그림자, 그림, 그림 효과 and 수식 tabs, each object with the ones it has.
//! Lengths are shown in millimetres. An OLE object keeps its own dialog (`ole_property_dialog`).

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, IDCANCEL, IDOK, SW_HIDE, SW_SHOW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use crate::ole_property_dialog::{kept_or_read, mm_text};
use jueony_editor_native::{
    ObjectFill, ObjectGradient, ObjectKind, ObjectLook, ObjectPicture, PictureGlowLook, PictureReflectionLook, PictureShadowLook,
};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// One tab's page of controls. Its controls' ids start at 4000 + 200 × its number; spin buttons
/// (an id + 100) stay on the same page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Basic,
    Margin,
    Line,
    Fill,
    TextBox,
    Shadow,
    Picture,
    Effects,
    Equation,
}

const PAGES: [Page; 9] = [
    Page::Basic, Page::Margin, Page::Line, Page::Fill, Page::TextBox, Page::Shadow, Page::Picture, Page::Effects, Page::Equation,
];

const fn base(page: Page) -> u16 {
    4000 + 200 * page as u16
}

// 기본
const B: u16 = base(Page::Basic);
const WIDTH_KIND: u16 = B + 1;
const WIDTH: u16 = B + 2;
const HEIGHT_KIND: u16 = B + 3;
const HEIGHT: u16 = B + 4;
const SIZE_PROTECT: u16 = B + 5;
const TREAT: u16 = B + 6;
/// 어울림, 자리 차지, 글 앞으로, 글 뒤로.
const WRAP: [u16; 4] = [B + 10, B + 11, B + 12, B + 13];
const WRAP_SIDE: u16 = B + 14;
const HORZ_REL: u16 = B + 15;
const HORZ_ALIGN: u16 = B + 16;
const HORZ_OFFSET: u16 = B + 17;
const VERT_REL: u16 = B + 18;
const VERT_ALIGN: u16 = B + 19;
const VERT_OFFSET: u16 = B + 20;
const LIMIT: u16 = B + 21;
const OVERLAP: u16 = B + 22;
const KEEP: u16 = B + 23;
const ROTATION: u16 = B + 24;
const FLIP: [u16; 2] = [B + 25, B + 26];
const SKEW: [u16; 2] = [B + 27, B + 28];
const NUMBERING: u16 = B + 29;
const LOCKED: u16 = B + 30;
const DESCRIPTION: u16 = B + 31;
// 여백/캡션: 왼쪽, 오른쪽, 위쪽, 아래쪽.
const M: u16 = base(Page::Margin);
const MARGINS: [u16; 4] = [M + 1, M + 2, M + 3, M + 4];
const MARGIN_ALL: u16 = M + 5;
const CAPTION: u16 = M + 6;
// 선
const L: u16 = base(Page::Line);
const LINE_COLOUR: u16 = L + 1;
const LINE_KIND: u16 = L + 3;
const LINE_CAP: u16 = L + 4;
const LINE_WIDTH: u16 = L + 5;
const ARROWS: [u16; 2] = [L + 6, L + 7];
const ARROW_SIZES: [u16; 2] = [L + 8, L + 9];
const CORNER_KIND: [u16; 3] = [L + 10, L + 11, L + 12];
const CORNER: u16 = L + 13;
const ARC_KIND: [u16; 3] = [L + 14, L + 15, L + 16];
const OUTLINE: u16 = L + 17;
// 채우기
const F: u16 = base(Page::Fill);
/// 색 채우기 없음, 색, 그러데이션, 그림.
const FILL_KIND: [u16; 4] = [F + 1, F + 2, F + 3, F + 4];
const FACE: u16 = F + 5;
const PATTERN_COLOUR: u16 = F + 7;
const PATTERN: u16 = F + 9;
const GRADIENT_KIND: u16 = F + 10;
const GRADIENT_FROM: u16 = F + 11;
const GRADIENT_TO: u16 = F + 13;
const GRADIENT_ANGLE: u16 = F + 15;
const GRADIENT_X: u16 = F + 16;
const GRADIENT_Y: u16 = F + 17;
const GRADIENT_STEPS: u16 = F + 18;
const GRADIENT_STEP_CENTER: u16 = F + 19;
const GRADIENT_PRESET: u16 = F + 20;
const FILL_PICTURE: u16 = F + 21;
const FILL_PICTURE_NAME: u16 = F + 22;
const FILL_PICTURE_MODE: u16 = F + 23;
const FILL_TRANSPARENCY: u16 = F + 24;
// 글상자
const T: u16 = base(Page::TextBox);
const BOX_MARGINS: [u16; 4] = [T + 1, T + 2, T + 3, T + 4];
const BOX_ALIGN: [u16; 3] = [T + 5, T + 6, T + 7];
const BOX_DIRECTION: [u16; 3] = [T + 8, T + 9, T + 10];
const BOX_SINGLE_LINE: u16 = T + 11;
// 그림자
const S: u16 = base(Page::Shadow);
const SHADOW_KIND: [u16; 6] = [S + 1, S + 2, S + 3, S + 4, S + 5, S + 6];
const SHADOW_COLOUR: u16 = S + 7;
const SHADOW_X: u16 = S + 9;
const SHADOW_Y: u16 = S + 10;
const SHADOW_TRANSPARENCY: u16 = S + 11;
// 그림
const P: u16 = base(Page::Picture);
const SCALE: [u16; 2] = [P + 1, P + 2];
const ORIGINAL: u16 = P + 3;
const CROP: [u16; 4] = [P + 4, P + 5, P + 6, P + 7];
const PICTURE_MARGINS: [u16; 4] = [P + 8, P + 9, P + 10, P + 11];
const EFFECT: [u16; 4] = [P + 12, P + 13, P + 14, P + 15];
const BRIGHTNESS: u16 = P + 16;
const CONTRAST: u16 = P + 17;
const WATERMARK: u16 = P + 18;
const PICTURE_TRANSPARENCY: u16 = P + 19;
// 그림 효과
const X: u16 = base(Page::Effects);
const PS_KIND: [u16; 3] = [X + 1, X + 2, X + 3];
const PS_COLOUR: u16 = X + 4;
const PS_TRANSPARENCY: u16 = X + 6;
const PS_BLUR: u16 = X + 7;
const PS_DISTANCE: u16 = X + 8;
const PS_ANGLE: u16 = X + 9;
const GLOW: u16 = X + 10;
const GLOW_COLOUR: u16 = X + 11;
const GLOW_TRANSPARENCY: u16 = X + 13;
const GLOW_SIZE: u16 = X + 14;
const SOFT: u16 = X + 15;
const SOFT_SIZE: u16 = X + 16;
const MIRROR: u16 = X + 17;
const MIRROR_TRANSPARENCY: u16 = X + 18;
const MIRROR_SIZE: u16 = X + 19;
const MIRROR_DISTANCE: u16 = X + 20;
const MIRROR_BLUR: u16 = X + 21;
// 수식
const E: u16 = base(Page::Equation);
const EQ_FONT: u16 = E + 1;
const EQ_SIZE: u16 = E + 2;
const EQ_COLOUR: u16 = E + 3;
const EQ_BASELINE: u16 = E + 5;
const EQ_LINE_MODE: u16 = E + 6;

const SIZE_KINDS: [&str; 5] = ["종이에 따라", "쪽에 따라", "단에 따라", "문단에 따라", "고정 값"];
const HEIGHT_KINDS: [&str; 3] = ["종이에 따라", "쪽에 따라", "고정 값"];
const WRAP_SIDES: [&str; 4] = ["양쪽", "왼쪽", "오른쪽", "큰 쪽"];
const HORZ_RELS: [&str; 4] = ["종이", "쪽", "단", "문단"];
const HORZ_ALIGNS: [&str; 5] = ["왼쪽", "가운데", "오른쪽", "안쪽", "바깥쪽"];
const VERT_RELS: [&str; 3] = ["종이", "쪽", "문단"];
const VERT_ALIGNS: [&str; 5] = ["위", "가운데", "아래", "안쪽", "바깥쪽"];
const NUMBERINGS: [&str; 4] = ["없음", "그림", "표", "수식"];
pub(crate) const LINE_KINDS: [&str; 12] = [
    "선 없음", "실선", "점선", "파선", "일점 쇄선", "이점 쇄선", "긴 파선", "원형 점선", "이중선", "가는선-굵은선", "굵은선-가는선", "삼중선",
];
const LINE_CAPS: [&str; 3] = ["둥글게", "평평하게", "사각형"];
pub(crate) const ARROW_KINDS: [&str; 10] = [
    "화살표 없음", "화살 모양", "선 모양", "오목한 화살 모양", "속이 찬 다이아몬드", "속이 찬 원", "속이 찬 사각형", "빈 다이아몬드", "빈 원", "빈 사각형",
];
const ARROW_SIZE_NAMES: [&str; 9] = [
    "작은-작은", "작은-중간", "작은-큰", "중간-작은", "중간-중간", "중간-큰", "큰-작은", "큰-중간", "큰-큰",
];
const OUTLINES: [&str; 3] = ["가운데", "바깥쪽", "안쪽"];
pub(crate) const PATTERNS: [&str; 7] = ["무늬 없음", "가로줄", "세로줄", "역대각선", "대각선", "십자", "격자"];
const GRADIENT_KINDS: [&str; 4] = ["줄무늬", "원형", "원뿔형", "사각형"];
const PICTURE_MODES: [&str; 15] = [
    "바둑판식으로-모두", "바둑판식으로-가로/위", "바둑판식으로-가로/아래", "바둑판식으로-세로/왼쪽", "바둑판식으로-세로/오른쪽", "크기에 맞추어",
    "가운데로", "가운데 위로", "가운데 아래로", "왼쪽 가운데로", "왼쪽 위로", "왼쪽 아래로", "오른쪽 가운데로", "오른쪽 위로", "오른쪽 아래로",
];

const CLIENT: (i32, i32) = (668, 640);

macro_rules! layout {
    ($name:ident, $labels:expr) => {
        static $name: Layout = Layout {
            width: CLIENT.0,
            height: CLIENT.1,
            controls: &CONTROLS,
            decor: &[Decor::Tabs { x: 16, y: 11, labels: $labels }, Decor::Frame([15, 40, 549, 590])],
        };
    };
}
layout!(LINE_LAYOUT, &["기본", "여백/캡션", "선", "그림자"]);
layout!(SHAPE_LAYOUT, &["기본", "여백/캡션", "선", "채우기", "그림자"]);
layout!(BOX_LAYOUT, &["기본", "여백/캡션", "선", "채우기", "글상자", "그림자"]);
layout!(PICTURE_LAYOUT, &["기본", "여백/캡션", "선", "그림", "그림 효과"]);
layout!(PLAIN_LAYOUT, &["기본", "여백/캡션"]);
layout!(EQUATION_LAYOUT, &["기본", "여백/캡션", "수식"]);

/// The tabs an object has, with their layout.
fn pages(look: &ObjectLook) -> (&'static Layout, &'static [Page]) {
    use Page::{Basic, Equation, Fill, Line, Margin, Picture, Shadow, TextBox};
    match look.kind {
        ObjectKind::Picture => (&PICTURE_LAYOUT, &[Basic, Margin, Line, Picture, Page::Effects]),
        ObjectKind::Equation => (&EQUATION_LAYOUT, &[Basic, Margin, Equation]),
        ObjectKind::Group | ObjectKind::Chart | ObjectKind::Ole => (&PLAIN_LAYOUT, &[Basic, Margin]),
        ObjectKind::Line => (&LINE_LAYOUT, &[Basic, Margin, Line, Shadow]),
        _ if look.text_box.is_some() => (&BOX_LAYOUT, &[Basic, Margin, Line, Fill, TextBox, Shadow]),
        _ => (&SHAPE_LAYOUT, &[Basic, Margin, Line, Fill, Shadow]),
    }
}

static CONTROLS: [Control; 254] = [
    c(OK, Kind::DefaultButton, [576, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [576, 45, 80, 28], "취소"),
    c(0x7001, Kind::Status, [16, 606, 640, 20], ""),
    // 기본: 크기
    c(B + 40, Kind::Section, [29, 51, 521, 16], "크기"),
    c(B + 41, Kind::Label, [44, 76, 26, 24], "너비"),
    c(WIDTH_KIND, Kind::Combo, [72, 76, 150, 160], ""),
    field(WIDTH, [228, 79, 105, 18], "mm"),
    c(B + 42, Kind::Label, [44, 106, 26, 24], "높이"),
    c(HEIGHT_KIND, Kind::Combo, [72, 106, 150, 160], ""),
    field(HEIGHT, [228, 109, 105, 18], "mm"),
    c(SIZE_PROTECT, Kind::Check, [44, 136, 140, 18], "크기 고정(&S)"),
    // 기본: 위치
    c(B + 43, Kind::Section, [29, 160, 521, 16], "위치"),
    c(TREAT, Kind::Check, [44, 185, 140, 18], "글자처럼 취급(&C)"),
    c(B + 44, Kind::Label, [44, 209, 90, 24], "본문과의 배치"),
    c(WRAP[0], Kind::Radio, [44, 235, 76, 24], "어울림(&R)"),
    c(WRAP[1], Kind::Radio, [122, 235, 84, 24], "자리 차지(&F)"),
    c(WRAP[2], Kind::Radio, [208, 235, 84, 24], "글 앞으로(&O)"),
    c(WRAP[3], Kind::Radio, [294, 235, 76, 24], "글 뒤로(&T)"),
    c(B + 45, Kind::Label, [372, 235, 56, 24], "본문 위치"),
    c(WRAP_SIDE, Kind::Combo, [430, 235, 91, 160], ""),
    c(B + 46, Kind::Label, [44, 269, 26, 24], "가로"),
    c(HORZ_REL, Kind::Combo, [72, 269, 91, 160], ""),
    c(B + 47, Kind::Label, [169, 269, 14, 24], "의"),
    c(HORZ_ALIGN, Kind::Combo, [186, 269, 91, 160], ""),
    c(B + 48, Kind::Label, [283, 269, 26, 24], "기준"),
    field(HORZ_OFFSET, [313, 272, 105, 18], "mm"),
    c(B + 49, Kind::Label, [44, 299, 26, 24], "세로"),
    c(VERT_REL, Kind::Combo, [72, 299, 91, 160], ""),
    c(B + 50, Kind::Label, [169, 299, 14, 24], "의"),
    c(VERT_ALIGN, Kind::Combo, [186, 299, 91, 160], ""),
    c(B + 51, Kind::Label, [283, 299, 26, 24], "기준"),
    field(VERT_OFFSET, [313, 302, 105, 18], "mm"),
    c(LIMIT, Kind::Check, [44, 331, 200, 18], "쪽 영역 안으로 제한(&B)"),
    c(OVERLAP, Kind::Check, [44, 355, 200, 18], "서로 겹침 허용(&L)"),
    c(KEEP, Kind::Check, [44, 379, 320, 18], "개체와 조판 부호를 항상 같은 쪽에 놓기(&A)"),
    // 기본: 개체 회전, 기울이기, 기타
    c(B + 52, Kind::Section, [29, 405, 254, 16], "개체 회전"),
    c(B + 53, Kind::Label, [44, 430, 40, 24], "회전각"),
    field(ROTATION, [90, 433, 91, 18], "°"),
    c(FLIP[0], Kind::Check, [44, 462, 100, 18], "좌우 대칭(&H)"),
    c(FLIP[1], Kind::Check, [150, 462, 100, 18], "상하 대칭(&V)"),
    c(B + 54, Kind::Section, [297, 405, 253, 16], "기울이기"),
    c(B + 55, Kind::Label, [312, 430, 26, 24], "가로"),
    field(SKEW[0], [344, 433, 91, 18], "°"),
    c(B + 56, Kind::Label, [312, 460, 26, 24], "세로"),
    field(SKEW[1], [344, 463, 91, 18], "°"),
    c(B + 57, Kind::Section, [29, 492, 521, 16], "기타"),
    c(B + 58, Kind::Label, [44, 517, 52, 24], "번호 종류"),
    c(NUMBERING, Kind::Combo, [99, 517, 91, 160], ""),
    c(LOCKED, Kind::Check, [44, 549, 140, 18], "개체 보호하기(&K)"),
    c(DESCRIPTION, Kind::Button, [300, 517, 110, 24], "개체 설명문(&X)..."),
    // 여백/캡션
    c(M + 40, Kind::Section, [29, 51, 521, 16], "바깥 여백"),
    c(M + 41, Kind::Label, [44, 76, 44, 24], "왼쪽"),
    field(MARGINS[0], [92, 79, 91, 18], "mm"),
    c(M + 42, Kind::Label, [44, 106, 44, 24], "오른쪽"),
    field(MARGINS[1], [92, 109, 91, 18], "mm"),
    c(M + 43, Kind::Label, [214, 76, 44, 24], "위쪽"),
    field(MARGINS[2], [262, 79, 91, 18], "mm"),
    c(M + 44, Kind::Label, [214, 106, 44, 24], "아래쪽"),
    field(MARGINS[3], [262, 109, 91, 18], "mm"),
    c(MARGIN_ALL, Kind::Button, [384, 76, 100, 24], "모두 같게(&E)"),
    c(M + 45, Kind::Section, [29, 140, 521, 16], "캡션"),
    c(CAPTION, Kind::Check, [44, 165, 300, 18], "설정한 뒤 캡션 넣기(&M)"),
    // 선
    c(L + 40, Kind::Section, [29, 51, 521, 16], "선"),
    c(L + 41, Kind::Label, [44, 76, 26, 24], "색"),
    c(LINE_COLOUR, Kind::Button, [82, 76, 91, 24], "색(&C)..."),
    c(LINE_COLOUR + 1, Kind::Label, [180, 76, 70, 24], ""),
    c(L + 42, Kind::Label, [264, 76, 30, 24], "종류"),
    c(LINE_KIND, Kind::Combo, [300, 76, 140, 260], ""),
    c(L + 43, Kind::Label, [44, 106, 30, 24], "굵기"),
    field(LINE_WIDTH, [82, 109, 91, 18], "mm"),
    c(L + 44, Kind::Label, [264, 106, 30, 24], "끝 모양"),
    c(LINE_CAP, Kind::Combo, [318, 106, 122, 120], ""),
    c(L + 45, Kind::Label, [44, 136, 60, 24], "선 위치"),
    c(OUTLINE, Kind::Combo, [106, 136, 122, 120], ""),
    c(L + 46, Kind::Section, [29, 170, 521, 16], "화살표"),
    c(L + 47, Kind::Label, [44, 195, 60, 24], "시작 모양"),
    c(ARROWS[0], Kind::Combo, [106, 195, 150, 260], ""),
    c(L + 48, Kind::Label, [276, 195, 60, 24], "시작 크기"),
    c(ARROW_SIZES[0], Kind::Combo, [340, 195, 110, 240], ""),
    c(L + 49, Kind::Label, [44, 225, 60, 24], "끝 모양"),
    c(ARROWS[1], Kind::Combo, [106, 225, 150, 260], ""),
    c(L + 50, Kind::Label, [276, 225, 60, 24], "끝 크기"),
    c(ARROW_SIZES[1], Kind::Combo, [340, 225, 110, 240], ""),
    c(L + 51, Kind::Section, [29, 260, 521, 16], "사각형 모서리 곡률"),
    c(CORNER_KIND[0], Kind::Radio, [44, 285, 76, 24], "직각(&G)"),
    c(CORNER_KIND[1], Kind::Radio, [122, 285, 100, 24], "둥근 모양(&N)"),
    c(CORNER_KIND[2], Kind::Radio, [224, 285, 76, 24], "반원(&H)"),
    c(L + 52, Kind::Label, [312, 285, 60, 24], "곡률 지정"),
    field(CORNER, [376, 288, 80, 18], "%"),
    c(L + 53, Kind::Section, [29, 320, 521, 16], "호 테두리"),
    c(ARC_KIND[0], Kind::Radio, [44, 345, 60, 24], "호"),
    c(ARC_KIND[1], Kind::Radio, [122, 345, 76, 24], "부채꼴"),
    c(ARC_KIND[2], Kind::Radio, [224, 345, 60, 24], "활"),
    // 채우기
    c(F + 40, Kind::Section, [29, 51, 521, 16], "채우기"),
    c(FILL_KIND[0], Kind::Radio, [44, 72, 160, 24], "색 채우기 없음(&V)"),
    c(FILL_KIND[1], Kind::Radio, [44, 98, 60, 24], "색(&O)"),
    c(F + 41, Kind::Label, [62, 124, 40, 24], "면 색"),
    c(FACE, Kind::Button, [112, 124, 60, 24], "색..."),
    c(FACE + 1, Kind::Label, [176, 124, 60, 24], ""),
    c(F + 42, Kind::Label, [244, 124, 44, 24], "무늬 색"),
    c(PATTERN_COLOUR, Kind::Button, [290, 124, 60, 24], "색..."),
    c(PATTERN_COLOUR + 1, Kind::Label, [354, 124, 60, 24], ""),
    c(F + 43, Kind::Label, [62, 154, 60, 24], "무늬 모양"),
    c(PATTERN, Kind::Combo, [124, 154, 120, 200], ""),
    c(FILL_KIND[2], Kind::Radio, [44, 186, 100, 24], "그러데이션(&R)"),
    c(F + 44, Kind::Label, [62, 212, 44, 24], "시작 색"),
    c(GRADIENT_FROM, Kind::Button, [112, 212, 60, 24], "색..."),
    c(GRADIENT_FROM + 1, Kind::Label, [176, 212, 60, 24], ""),
    c(F + 45, Kind::Label, [244, 212, 44, 24], "끝 색"),
    c(GRADIENT_TO, Kind::Button, [290, 212, 60, 24], "색..."),
    c(GRADIENT_TO + 1, Kind::Label, [354, 212, 60, 24], ""),
    c(F + 46, Kind::Label, [62, 242, 44, 24], "유형"),
    c(GRADIENT_KIND, Kind::Combo, [112, 242, 110, 160], ""),
    c(F + 47, Kind::Label, [244, 242, 44, 24], "모양"),
    c(GRADIENT_PRESET, Kind::Combo, [290, 242, 150, 300], ""),
    c(F + 48, Kind::Label, [62, 272, 60, 24], "가로 중심"),
    field(GRADIENT_X, [124, 275, 80, 18], "%"),
    c(F + 49, Kind::Label, [244, 272, 60, 24], "세로 중심"),
    field(GRADIENT_Y, [310, 275, 80, 18], "%"),
    c(F + 50, Kind::Label, [62, 302, 60, 24], "기울임"),
    field(GRADIENT_ANGLE, [124, 305, 80, 18], "°"),
    c(F + 51, Kind::Label, [244, 302, 64, 24], "번짐 정도"),
    field(GRADIENT_STEPS, [310, 305, 80, 18], ""),
    c(F + 52, Kind::Label, [62, 332, 60, 24], "번짐 중심"),
    field(GRADIENT_STEP_CENTER, [124, 335, 80, 18], "%"),
    c(FILL_KIND[3], Kind::Radio, [44, 366, 60, 24], "그림(&I)"),
    c(F + 53, Kind::Label, [62, 392, 60, 24], "그림 파일"),
    c(FILL_PICTURE_NAME, Kind::Label, [124, 392, 240, 24], ""),
    c(FILL_PICTURE, Kind::Button, [370, 392, 90, 24], "그림 선택..."),
    c(F + 54, Kind::Label, [62, 422, 60, 24], "채우기 유형"),
    c(FILL_PICTURE_MODE, Kind::Combo, [134, 422, 180, 300], ""),
    c(F + 55, Kind::Section, [29, 460, 521, 16], "투명도"),
    c(F + 56, Kind::Label, [44, 485, 60, 24], "투명도"),
    field(FILL_TRANSPARENCY, [106, 488, 80, 18], "%"),
    // 글상자
    c(T + 40, Kind::Section, [29, 51, 521, 16], "글상자 안 여백"),
    c(T + 41, Kind::Label, [44, 76, 44, 24], "왼쪽"),
    field(BOX_MARGINS[0], [92, 79, 91, 18], "mm"),
    c(T + 42, Kind::Label, [44, 106, 44, 24], "오른쪽"),
    field(BOX_MARGINS[1], [92, 109, 91, 18], "mm"),
    c(T + 43, Kind::Label, [214, 76, 44, 24], "위쪽"),
    field(BOX_MARGINS[2], [262, 79, 91, 18], "mm"),
    c(T + 44, Kind::Label, [214, 106, 44, 24], "아래쪽"),
    field(BOX_MARGINS[3], [262, 109, 91, 18], "mm"),
    c(T + 45, Kind::Section, [29, 140, 521, 16], "속성"),
    c(T + 46, Kind::Label, [44, 165, 60, 24], "세로 정렬"),
    c(BOX_ALIGN[0], Kind::Radio, [112, 165, 60, 24], "위(&U)"),
    c(BOX_ALIGN[1], Kind::Radio, [178, 165, 76, 24], "가운데(&M)"),
    c(BOX_ALIGN[2], Kind::Radio, [262, 165, 70, 24], "아래(&B)"),
    c(T + 47, Kind::Label, [44, 195, 60, 24], "세로쓰기"),
    c(BOX_DIRECTION[0], Kind::Radio, [112, 195, 60, 24], "가로"),
    c(BOX_DIRECTION[1], Kind::Radio, [178, 195, 110, 24], "영문 눕힘"),
    c(BOX_DIRECTION[2], Kind::Radio, [294, 195, 110, 24], "영문 세움"),
    c(BOX_SINGLE_LINE, Kind::Check, [44, 227, 160, 18], "한 줄로 입력(&O)"),
    // 그림자
    c(S + 40, Kind::Section, [29, 51, 521, 16], "종류"),
    c(SHADOW_KIND[0], Kind::Radio, [44, 76, 70, 24], "없음(&N)"),
    c(SHADOW_KIND[1], Kind::Radio, [122, 76, 80, 24], "왼쪽 위"),
    c(SHADOW_KIND[2], Kind::Radio, [210, 76, 90, 24], "오른쪽 위"),
    c(SHADOW_KIND[3], Kind::Radio, [122, 104, 80, 24], "왼쪽 아래"),
    c(SHADOW_KIND[4], Kind::Radio, [210, 104, 90, 24], "오른쪽 아래"),
    c(SHADOW_KIND[5], Kind::Radio, [306, 76, 80, 24], "가운데"),
    c(S + 41, Kind::Section, [29, 140, 521, 16], "그림자"),
    c(S + 42, Kind::Label, [44, 165, 60, 24], "그림자 색"),
    c(SHADOW_COLOUR, Kind::Button, [132, 165, 60, 24], "색..."),
    c(SHADOW_COLOUR + 1, Kind::Label, [196, 165, 70, 24], ""),
    c(S + 43, Kind::Label, [44, 195, 84, 24], "가로 방향 이동"),
    field(SHADOW_X, [132, 198, 91, 18], "mm"),
    c(S + 44, Kind::Label, [44, 225, 84, 24], "세로 방향 이동"),
    field(SHADOW_Y, [132, 228, 91, 18], "mm"),
    c(S + 45, Kind::Label, [44, 255, 60, 24], "투명도"),
    field(SHADOW_TRANSPARENCY, [132, 258, 91, 18], "%"),
    // 그림
    c(P + 40, Kind::Section, [29, 51, 521, 16], "확대/축소 비율"),
    c(P + 41, Kind::Label, [44, 76, 44, 24], "가로"),
    field(SCALE[0], [92, 79, 91, 18], "%"),
    c(P + 42, Kind::Label, [214, 76, 44, 24], "세로"),
    field(SCALE[1], [262, 79, 91, 18], "%"),
    c(ORIGINAL, Kind::Button, [384, 76, 110, 24], "원래 그림으로(&O)"),
    c(P + 43, Kind::Section, [29, 112, 521, 16], "그림 자르기"),
    c(P + 44, Kind::Label, [44, 137, 44, 24], "왼쪽"),
    field(CROP[0], [92, 140, 91, 18], "mm"),
    c(P + 45, Kind::Label, [44, 167, 44, 24], "오른쪽"),
    field(CROP[1], [92, 170, 91, 18], "mm"),
    c(P + 46, Kind::Label, [214, 137, 44, 24], "위쪽"),
    field(CROP[2], [262, 140, 91, 18], "mm"),
    c(P + 47, Kind::Label, [214, 167, 44, 24], "아래쪽"),
    field(CROP[3], [262, 170, 91, 18], "mm"),
    c(P + 48, Kind::Section, [29, 203, 521, 16], "그림 여백"),
    c(P + 49, Kind::Label, [44, 228, 44, 24], "왼쪽"),
    field(PICTURE_MARGINS[0], [92, 231, 91, 18], "mm"),
    c(P + 50, Kind::Label, [44, 258, 44, 24], "오른쪽"),
    field(PICTURE_MARGINS[1], [92, 261, 91, 18], "mm"),
    c(P + 51, Kind::Label, [214, 228, 44, 24], "위쪽"),
    field(PICTURE_MARGINS[2], [262, 231, 91, 18], "mm"),
    c(P + 52, Kind::Label, [214, 258, 44, 24], "아래쪽"),
    field(PICTURE_MARGINS[3], [262, 261, 91, 18], "mm"),
    c(P + 53, Kind::Section, [29, 294, 521, 16], "그림 효과"),
    c(EFFECT[0], Kind::Radio, [44, 319, 110, 24], "원래 그림에서(&F)"),
    c(EFFECT[1], Kind::Radio, [160, 319, 76, 24], "회색조(&Y)"),
    c(EFFECT[2], Kind::Radio, [242, 319, 70, 24], "흑백(&W)"),
    c(EFFECT[3], Kind::Radio, [318, 319, 70, 24], "무늬"),
    c(P + 54, Kind::Label, [44, 349, 44, 24], "밝기"),
    field(BRIGHTNESS, [92, 352, 91, 18], "%"),
    c(P + 55, Kind::Label, [214, 349, 44, 24], "대비"),
    field(CONTRAST, [262, 352, 91, 18], "%"),
    c(WATERMARK, Kind::Check, [384, 352, 140, 18], "워터마크 효과(&E)"),
    c(P + 56, Kind::Label, [44, 379, 44, 24], "투명도"),
    field(PICTURE_TRANSPARENCY, [92, 382, 91, 18], "%"),
    // 그림 효과
    c(X + 40, Kind::Section, [29, 51, 521, 16], "그림자"),
    c(PS_KIND[0], Kind::Radio, [44, 76, 70, 24], "없음"),
    c(PS_KIND[1], Kind::Radio, [122, 76, 76, 24], "바깥쪽"),
    c(PS_KIND[2], Kind::Radio, [210, 76, 76, 24], "안쪽"),
    c(PS_COLOUR, Kind::Button, [300, 76, 60, 24], "색..."),
    c(PS_COLOUR + 1, Kind::Label, [364, 76, 70, 24], ""),
    c(X + 41, Kind::Label, [44, 106, 44, 24], "투명도"),
    field(PS_TRANSPARENCY, [92, 109, 91, 18], "%"),
    c(X + 42, Kind::Label, [214, 106, 44, 24], "흐리게"),
    field(PS_BLUR, [262, 109, 91, 18], "mm"),
    c(X + 43, Kind::Label, [44, 136, 44, 24], "거리"),
    field(PS_DISTANCE, [92, 139, 91, 18], "mm"),
    c(X + 44, Kind::Label, [214, 136, 44, 24], "각도"),
    field(PS_ANGLE, [262, 139, 91, 18], "°"),
    c(X + 45, Kind::Section, [29, 172, 521, 16], "네온"),
    c(GLOW, Kind::Check, [44, 200, 70, 18], "네온(&N)"),
    c(GLOW_COLOUR, Kind::Button, [122, 197, 60, 24], "색..."),
    c(GLOW_COLOUR + 1, Kind::Label, [186, 197, 70, 24], ""),
    c(X + 46, Kind::Label, [44, 227, 44, 24], "투명도"),
    field(GLOW_TRANSPARENCY, [92, 230, 91, 18], "%"),
    c(X + 47, Kind::Label, [214, 227, 44, 24], "크기"),
    field(GLOW_SIZE, [262, 230, 91, 18], "mm"),
    c(X + 48, Kind::Section, [29, 263, 521, 16], "옅은 테두리"),
    c(SOFT, Kind::Check, [44, 291, 110, 18], "옅은 테두리(&S)"),
    c(X + 49, Kind::Label, [214, 288, 44, 24], "크기"),
    field(SOFT_SIZE, [262, 291, 91, 18], "mm"),
    c(X + 50, Kind::Section, [29, 324, 521, 16], "반사"),
    c(MIRROR, Kind::Check, [44, 352, 70, 18], "반사(&R)"),
    c(X + 51, Kind::Label, [44, 379, 44, 24], "투명도"),
    field(MIRROR_TRANSPARENCY, [92, 382, 91, 18], "%"),
    c(X + 52, Kind::Label, [214, 379, 44, 24], "크기"),
    field(MIRROR_SIZE, [262, 382, 91, 18], "%"),
    c(X + 53, Kind::Label, [44, 409, 44, 24], "거리"),
    field(MIRROR_DISTANCE, [92, 412, 91, 18], "mm"),
    c(X + 54, Kind::Label, [214, 409, 44, 24], "흐리게"),
    field(MIRROR_BLUR, [262, 412, 91, 18], "mm"),
    // 수식
    c(E + 40, Kind::Section, [29, 51, 521, 16], "글자 속성"),
    c(E + 41, Kind::Label, [44, 76, 44, 24], "글꼴"),
    field(EQ_FONT, [92, 79, 200, 18], ""),
    c(E + 42, Kind::Label, [44, 106, 44, 24], "크기"),
    field(EQ_SIZE, [92, 109, 91, 18], "pt"),
    c(E + 43, Kind::Label, [214, 106, 26, 24], "색"),
    c(EQ_COLOUR, Kind::Button, [244, 106, 60, 24], "색..."),
    c(EQ_COLOUR + 1, Kind::Label, [308, 106, 70, 24], ""),
    c(E + 44, Kind::Section, [29, 140, 521, 16], "수식이 놓이는 자리"),
    c(E + 45, Kind::Label, [44, 165, 60, 24], "기준선"),
    field(EQ_BASELINE, [106, 168, 80, 18], "%"),
    c(EQ_LINE_MODE, Kind::Check, [44, 199, 200, 18], "줄 단위로 놓기(&L)"),
];

/// What the dialog was closed with.
pub(crate) struct Edited {
    pub(crate) look: ObjectLook,
    /// 캡션 넣기 after the look is set.
    pub(crate) caption: bool,
}

struct State {
    look: ObjectLook,
    layout: &'static Layout,
    pages: &'static [Page],
    colours: RefCell<Vec<(u16, [u8; 3])>>,
    description: RefCell<String>,
    picture: RefCell<Option<Vec<u8>>>,
    tab: Cell<usize>,
    first: usize,
    chosen: RefCell<Option<Edited>>,
}

/// Shows 개체 속성, on the tab of `page` when the object has it; what it was closed with by 설정.
pub(crate) fn edit(owner: HWND, look: ObjectLook, page: Option<Page>) -> Option<Edited> {
    let (layout, pages) = pages(&look);
    let first = page.and_then(|page| pages.iter().position(|known| *known == page)).unwrap_or(0);
    let state = State {
        description: RefCell::new(look.description.clone()),
        look, layout, pages, colours: RefCell::default(), picture: RefCell::default(), tab: Cell::new(first), first,
        chosen: RefCell::default(),
    };
    let template = hd::template("개체 속성", layout);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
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
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn choose_radio(window: HWND, ids: &[u16], chosen: usize) {
    for (index, id) in ids.iter().enumerate() {
        check(window, *id, index == chosen);
    }
}

fn radio(window: HWND, ids: &[u16]) -> u8 {
    ids.iter().position(|id| checked(window, *id)).unwrap_or(0) as u8
}

fn enable(window: HWND, ids: &[u16], on: bool) {
    for id in ids {
        if let Some(control) = item(window, *id) {
            let _ = unsafe { EnableWindow(control, on) };
        }
    }
}

fn set_lengths(window: HWND, ids: &[u16], values: &[i32]) {
    for (id, value) in ids.iter().zip(values) {
        set_text(window, *id, &mm_text(i64::from(*value)));
    }
}

fn set_colour(window: HWND, state: &State, id: u16, colour: [u8; 3]) {
    let mut colours = state.colours.borrow_mut();
    colours.retain(|(known, _)| *known != id);
    colours.push((id, colour));
    let [red, green, blue] = colour;
    set_text(window, id + 1, &format!("#{red:02X}{green:02X}{blue:02X}"));
}

fn colour(state: &State, id: u16, original: [u8; 3]) -> [u8; 3] {
    state.colours.borrow().iter().find(|(known, _)| *known == id).map_or(original, |(_, colour)| *colour)
}

fn show_tab(window: HWND, state: &State, tab: usize) {
    for (index, page) in PAGES.iter().enumerate() {
        let shown = state.pages.get(tab) == Some(page);
        let ids = 4000 + 200 * index as u16..4000 + 200 * (index as u16 + 1);
        for control in CONTROLS.iter().filter(|control| ids.contains(&control.id)) {
            if let Some(control) = item(window, control.id) {
                let _ = unsafe { ShowWindow(control, if shown { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(window), None, true) };
}

/// Greys what the current choices leave without meaning, as Hangul does.
fn refresh(window: HWND, state: &State) {
    let treat = checked(window, TREAT);
    enable(window, &WRAP, !treat);
    enable(window, &[HORZ_REL, HORZ_ALIGN, HORZ_OFFSET, VERT_REL, VERT_ALIGN, VERT_OFFSET, LIMIT, OVERLAP, KEEP], !treat);
    enable(window, &[WRAP_SIDE], !treat && checked(window, WRAP[0]));
    let turns = !matches!(state.look.kind, ObjectKind::Equation | ObjectKind::Chart | ObjectKind::Ole);
    enable(window, &[ROTATION, FLIP[0], FLIP[1], SKEW[0], SKEW[1]], turns);
    enable(window, &ARROWS, state.look.kind == ObjectKind::Line);
    enable(window, &ARROW_SIZES, state.look.kind == ObjectKind::Line);
    enable(window, &CORNER_KIND, state.look.corner.is_some());
    enable(window, &[CORNER], state.look.corner.is_some() && checked(window, CORNER_KIND[1]));
    enable(window, &ARC_KIND, state.look.arc.is_some());
    let kind = radio(window, &FILL_KIND);
    enable(window, &[FACE, PATTERN_COLOUR, PATTERN], kind == 1);
    enable(window, &[GRADIENT_FROM, GRADIENT_TO, GRADIENT_KIND, GRADIENT_PRESET, GRADIENT_X, GRADIENT_Y, GRADIENT_ANGLE, GRADIENT_STEPS, GRADIENT_STEP_CENTER], kind == 2);
    enable(window, &[FILL_PICTURE, FILL_PICTURE_MODE], kind == 3);
    enable(window, &[SHADOW_COLOUR, SHADOW_X, SHADOW_Y, SHADOW_TRANSPARENCY], !checked(window, SHADOW_KIND[0]));
    enable(window, &[PS_COLOUR, PS_TRANSPARENCY, PS_BLUR, PS_DISTANCE, PS_ANGLE], !checked(window, PS_KIND[0]));
    enable(window, &[GLOW_COLOUR, GLOW_TRANSPARENCY, GLOW_SIZE], checked(window, GLOW));
    enable(window, &[SOFT_SIZE], checked(window, SOFT));
    enable(window, &[MIRROR_TRANSPARENCY, MIRROR_SIZE, MIRROR_DISTANCE, MIRROR_BLUR], checked(window, MIRROR));
}

/// A size field: millimetres, or percent for a size relative to the paper, page, column or paragraph.
fn size_text(value: u32, basis: u8) -> String {
    if basis == 4 { mm_text(i64::from(value)) } else { format!("{:.2}", f64::from(value) / 100.0) }
}

pub(crate) const NEW_GRADIENT: ObjectGradient = ObjectGradient {
    kind: 1, angle: 0, center: [50, 50], steps: 255, step_center: 50, colors: Vec::new(), positions: Vec::new(),
};

/// The shadow, glow and reflection a picture first gets.
pub(crate) const NEW_SHADOW: PictureShadowLook = PictureShadowLook {
    inside: false, color: [0, 0, 0], transparency: 50, blur: 400, distance: 400, angle: 45, scale: [100, 100], skew: [0, 0],
};
pub(crate) const NEW_GLOW: PictureGlowLook = PictureGlowLook { color: [255, 192, 0], transparency: 40, size: 800 };
pub(crate) const NEW_REFLECTION: PictureReflectionLook = PictureReflectionLook { transparency: 50, size: 50, distance: 0, blur: 0 };
pub(crate) const NEW_SOFT_EDGE: i32 = 500;

/// How much of its own size the picture is shown at, in percent: across and down.
fn picture_scale(look: &ObjectLook, picture: &ObjectPicture) -> [i32; 2] {
    let part = |shown: u32, margin: i32, whole: u32, cut: i32| {
        let natural = (whole as i32 - cut).max(1);
        (f64::from(shown as i32 - margin) * 100.0 / f64::from(natural)).round().max(1.0) as i32
    };
    let margin = picture.margin.map(i32::from);
    [
        part(look.width, margin[0] + margin[1], picture.original[0], picture.crop[0] + picture.crop[1]),
        part(look.height, margin[2] + margin[3], picture.original[1], picture.crop[2] + picture.crop[3]),
    ]
}

fn fill(window: HWND, state: &State) {
    let look = &state.look;
    hd::fill_combo(window, WIDTH_KIND, &SIZE_KINDS, usize::from(look.width_basis.min(4)));
    hd::fill_combo(window, HEIGHT_KIND, &HEIGHT_KINDS, usize::from(look.height_basis.min(2)));
    set_text(window, WIDTH, &size_text(look.width, look.width_basis));
    set_text(window, HEIGHT, &size_text(look.height, look.height_basis));
    check(window, SIZE_PROTECT, look.size_protect);
    check(window, TREAT, look.treat_as_char);
    let _ = unsafe { CheckRadioButton(window, i32::from(WRAP[0]), i32::from(WRAP[3]), i32::from(WRAP[usize::from(look.wrap.min(3))])) };
    hd::fill_combo(window, WRAP_SIDE, &WRAP_SIDES, usize::from(look.wrap_side.min(3)));
    hd::fill_combo(window, HORZ_REL, &HORZ_RELS, usize::from(look.horz_rel.min(3)));
    hd::fill_combo(window, HORZ_ALIGN, &HORZ_ALIGNS, usize::from(look.horz_align.min(4)));
    hd::fill_combo(window, VERT_REL, &VERT_RELS, usize::from(look.vert_rel.min(2)));
    hd::fill_combo(window, VERT_ALIGN, &VERT_ALIGNS, usize::from(look.vert_align.min(4)));
    set_lengths(window, &[HORZ_OFFSET, VERT_OFFSET], &[look.horz_offset, look.vert_offset]);
    check(window, LIMIT, look.limit_to_page);
    check(window, OVERLAP, look.allow_overlap);
    check(window, KEEP, look.keep_with_anchor);
    set_text(window, ROTATION, &look.rotation.to_string());
    for side in 0..2 {
        check(window, FLIP[side], look.flip[side]);
        set_text(window, SKEW[side], &look.skew[side].to_string());
    }
    hd::fill_combo(window, NUMBERING, &NUMBERINGS, usize::from(look.numbering.min(3)));
    check(window, LOCKED, look.locked);
    set_lengths(window, &MARGINS, &look.margin.map(i32::from));
    if let Some(line) = look.line {
        set_colour(window, state, LINE_COLOUR, line.color);
        hd::fill_combo(window, LINE_KIND, &LINE_KINDS, usize::from(line.kind.min(11)));
        hd::fill_combo(window, LINE_CAP, &LINE_CAPS, usize::from(line.cap.min(2)));
        hd::fill_combo(window, OUTLINE, &OUTLINES, usize::from(line.outline.min(2)));
        set_text(window, LINE_WIDTH, &mm_text(i64::from(line.width)));
        for side in 0..2 {
            hd::fill_combo(window, ARROWS[side], &ARROW_KINDS, usize::from(line.arrows[side].min(9)));
            hd::fill_combo(window, ARROW_SIZES[side], &ARROW_SIZE_NAMES, usize::from(line.arrow_sizes[side].min(8)));
        }
    }
    let corner = look.corner.unwrap_or(0);
    choose_radio(window, &CORNER_KIND, match corner { 0 => 0, 50 => 2, _ => 1 });
    set_text(window, CORNER, &corner.to_string());
    choose_radio(window, &ARC_KIND, usize::from(look.arc.unwrap_or(0)));
    let face = look.fill.clone().unwrap_or(ObjectFill {
        kind: 0, color: [255; 3], pattern: 0, pattern_color: [0; 3], gradient: None, picture_mode: 5, new_picture: None, transparency: 0,
    });
    choose_radio(window, &FILL_KIND, usize::from(face.kind));
    set_colour(window, state, FACE, face.color);
    set_colour(window, state, PATTERN_COLOUR, face.pattern_color);
    hd::fill_combo(window, PATTERN, &PATTERNS, usize::from(face.pattern.min(6)));
    let gradient = face.gradient.clone().unwrap_or(NEW_GRADIENT);
    set_colour(window, state, GRADIENT_FROM, gradient.colors.first().copied().unwrap_or([255; 3]));
    set_colour(window, state, GRADIENT_TO, gradient.colors.last().copied().unwrap_or([0; 3]));
    hd::fill_combo(window, GRADIENT_KIND, &GRADIENT_KINDS, usize::from(gradient.kind.clamp(1, 4) - 1));
    let presets: Vec<&str> = std::iter::once(crate::gradient_presets::CUSTOM)
        .chain(crate::gradient_presets::NAMED.iter().map(|(name, _)| *name)).collect();
    hd::fill_combo(window, GRADIENT_PRESET, &presets, 0);
    set_gradient_numbers(window, &gradient);
    set_text(window, FILL_PICTURE_NAME, if face.kind == 3 { "문서에 든 그림" } else { "" });
    hd::fill_combo(window, FILL_PICTURE_MODE, &PICTURE_MODES, usize::from(face.picture_mode.min(14)));
    set_text(window, FILL_TRANSPARENCY, &face.transparency.to_string());
    if let Some(text_box) = look.text_box {
        set_lengths(window, &BOX_MARGINS, &text_box.margin.map(i32::from));
        choose_radio(window, &BOX_ALIGN, usize::from(text_box.align));
        choose_radio(window, &BOX_DIRECTION, usize::from(text_box.direction));
        check(window, BOX_SINGLE_LINE, text_box.single_line);
    }
    if let Some(shadow) = look.shadow {
        choose_radio(window, &SHADOW_KIND, usize::from(shadow.kind));
        set_colour(window, state, SHADOW_COLOUR, shadow.color);
        set_lengths(window, &[SHADOW_X, SHADOW_Y], &shadow.offset);
        set_text(window, SHADOW_TRANSPARENCY, &shadow.transparency.to_string());
    }
    if let Some(picture) = &look.picture {
        for (id, scale) in SCALE.into_iter().zip(picture_scale(look, picture)) {
            set_text(window, id, &scale.to_string());
        }
        set_lengths(window, &CROP, &picture.crop);
        set_lengths(window, &PICTURE_MARGINS, &picture.margin.map(i32::from));
        choose_radio(window, &EFFECT, usize::from(picture.effect));
        set_text(window, BRIGHTNESS, &picture.brightness.to_string());
        set_text(window, CONTRAST, &picture.contrast.to_string());
        check(window, WATERMARK, picture.brightness != 0 && picture.contrast != 0);
        set_text(window, PICTURE_TRANSPARENCY, &picture.transparency.to_string());
        choose_radio(window, &PS_KIND, picture.shadow.map_or(0, |shadow| if shadow.inside { 2 } else { 1 }));
        let shadow = picture.shadow.unwrap_or(NEW_SHADOW);
        set_colour(window, state, PS_COLOUR, shadow.color);
        set_text(window, PS_TRANSPARENCY, &shadow.transparency.to_string());
        set_lengths(window, &[PS_BLUR, PS_DISTANCE], &[shadow.blur, shadow.distance]);
        set_text(window, PS_ANGLE, &shadow.angle.to_string());
        check(window, GLOW, picture.glow.is_some());
        let glow = picture.glow.unwrap_or(NEW_GLOW);
        set_colour(window, state, GLOW_COLOUR, glow.color);
        set_text(window, GLOW_TRANSPARENCY, &glow.transparency.to_string());
        check(window, SOFT, picture.soft_edge.is_some());
        set_lengths(window, &[GLOW_SIZE, SOFT_SIZE], &[glow.size, picture.soft_edge.unwrap_or(NEW_SOFT_EDGE)]);
        check(window, MIRROR, picture.reflection.is_some());
        let mirror = picture.reflection.unwrap_or(NEW_REFLECTION);
        set_text(window, MIRROR_TRANSPARENCY, &mirror.transparency.to_string());
        set_text(window, MIRROR_SIZE, &mirror.size.to_string());
        set_lengths(window, &[MIRROR_DISTANCE, MIRROR_BLUR], &[mirror.distance, mirror.blur]);
    }
    if let Some(equation) = &look.equation {
        set_text(window, EQ_FONT, &equation.font);
        set_text(window, EQ_SIZE, &point_text(equation.size));
        set_colour(window, state, EQ_COLOUR, equation.color);
        set_text(window, EQ_BASELINE, &equation.baseline.to_string());
        check(window, EQ_LINE_MODE, equation.line_mode);
    }
    refresh(window, state);
}

fn set_gradient_numbers(window: HWND, gradient: &ObjectGradient) {
    set_text(window, GRADIENT_X, &gradient.center[0].to_string());
    set_text(window, GRADIENT_Y, &gradient.center[1].to_string());
    set_text(window, GRADIENT_ANGLE, &gradient.angle.to_string());
    set_text(window, GRADIENT_STEPS, &gradient.steps.to_string());
    set_text(window, GRADIENT_STEP_CENTER, &gradient.step_center.to_string());
}

fn point_text(hundredths: u32) -> String {
    if hundredths % 100 == 0 { (hundredths / 100).to_string() } else { format!("{:.1}", f64::from(hundredths) / 100.0) }
}

/// The look the controls show, or the id of the first field that does not read.
fn read(window: HWND, state: &State) -> Result<ObjectLook, u16> {
    let mut look = state.look.clone();
    // A field left as it was shown keeps its exact value; two decimals of a millimetre would round it.
    let length = |id: u16, original: i32, low: i64, high: i64| {
        kept_or_read(&text(window, id), i64::from(original), low, high).map(|value| value as i32).ok_or(id)
    };
    let number = |id: u16, low: i32, high: i32| {
        text(window, id).trim().trim_end_matches(['%', '°']).trim().parse::<i32>().ok().filter(|value| (low..=high).contains(value)).ok_or(id)
    };
    let combo = |id: u16, original: u8| hd::combo_selection(window, id).map_or(original, |index| index as u8);
    look.width_basis = combo(WIDTH_KIND, look.width_basis);
    look.height_basis = match combo(HEIGHT_KIND, look.height_basis.min(2)) { 2 => 4, basis => basis };
    let size = |id: u16, original: u32, was: u8, basis: u8| -> Result<u32, u16> {
        if basis == 4 {
            return length(id, if was == 4 { original as i32 } else { 0 }, if was == 4 && original < 28 { 0 } else { 28 }, 2_000_000).map(|value| value as u32);
        }
        let typed = text(window, id).trim().trim_end_matches('%').trim().parse::<f64>().ok().filter(|share| (0.1..=1000.0).contains(share)).ok_or(id)?;
        Ok((typed * 100.0).round() as u32)
    };
    look.width = size(WIDTH, look.width, state.look.width_basis, look.width_basis)?;
    look.height = size(HEIGHT, look.height, state.look.height_basis, look.height_basis)?;
    look.size_protect = checked(window, SIZE_PROTECT);
    look.treat_as_char = checked(window, TREAT);
    look.wrap = radio(window, &WRAP);
    look.wrap_side = combo(WRAP_SIDE, look.wrap_side);
    look.horz_rel = combo(HORZ_REL, look.horz_rel);
    look.horz_align = combo(HORZ_ALIGN, look.horz_align);
    look.vert_rel = combo(VERT_REL, look.vert_rel);
    look.vert_align = combo(VERT_ALIGN, look.vert_align);
    look.horz_offset = length(HORZ_OFFSET, look.horz_offset, -2_000_000, 2_000_000)?;
    look.vert_offset = length(VERT_OFFSET, look.vert_offset, -2_000_000, 2_000_000)?;
    look.limit_to_page = checked(window, LIMIT);
    look.allow_overlap = checked(window, OVERLAP);
    look.keep_with_anchor = checked(window, KEEP);
    look.rotation = number(ROTATION, -360, 360)?.rem_euclid(360) as i16;
    for side in 0..2 {
        look.flip[side] = checked(window, FLIP[side]);
        look.skew[side] = number(SKEW[side], -80, 80)? as i16;
    }
    look.numbering = combo(NUMBERING, look.numbering);
    look.locked = checked(window, LOCKED);
    look.description.clone_from(&state.description.borrow());
    let sides = |ids: [u16; 4], original: [i16; 4]| -> Result<[i16; 4], u16> {
        let mut read = original;
        for (side, id) in read.iter_mut().zip(ids) {
            *side = length(id, i32::from(*side), 0, i64::from(i16::MAX))? as i16;
        }
        Ok(read)
    };
    look.margin = sides(MARGINS, look.margin)?;
    if let Some(line) = look.line.as_mut() {
        line.color = colour(state, LINE_COLOUR, line.color);
        if combo(LINE_KIND, line.kind.min(11)) != line.kind.min(11) {
            line.kind = combo(LINE_KIND, line.kind);
        }
        line.cap = combo(LINE_CAP, line.cap);
        line.outline = combo(OUTLINE, line.outline);
        line.width = length(LINE_WIDTH, line.width, 0, 7200)?;
        for side in 0..2 {
            line.arrows[side] = combo(ARROWS[side], line.arrows[side]);
            line.arrow_sizes[side] = combo(ARROW_SIZES[side], line.arrow_sizes[side]);
        }
    }
    if look.corner.is_some() {
        look.corner = Some(match radio(window, &CORNER_KIND) {
            0 => 0,
            2 => 50,
            _ => match number(CORNER, 0, 100)? as u8 { 0 => 20, rate => rate },
        });
    }
    if look.arc.is_some() {
        look.arc = Some(radio(window, &ARC_KIND));
    }
    if let Some(fill) = look.fill.as_mut() {
        fill.kind = radio(window, &FILL_KIND);
        fill.transparency = number(FILL_TRANSPARENCY, 0, 100)? as u8;
        match fill.kind {
            1 => {
                fill.color = colour(state, FACE, fill.color);
                fill.pattern_color = colour(state, PATTERN_COLOUR, fill.pattern_color);
                fill.pattern = combo(PATTERN, fill.pattern);
            }
            2 => {
                let mut gradient = fill.gradient.clone().unwrap_or(NEW_GRADIENT);
                let ends = [
                    colour(state, GRADIENT_FROM, gradient.colors.first().copied().unwrap_or([255; 3])),
                    colour(state, GRADIENT_TO, gradient.colors.last().copied().unwrap_or([0; 3])),
                ];
                // More than two colours stay while the ends are as they were.
                if gradient.colors.len() < 2 || [gradient.colors[0], gradient.colors[gradient.colors.len() - 1]] != ends {
                    gradient.colors = ends.to_vec();
                    gradient.positions = Vec::new();
                }
                gradient.kind = combo(GRADIENT_KIND, gradient.kind.clamp(1, 4) - 1) + 1;
                gradient.center = [number(GRADIENT_X, 0, 100)? as i16, number(GRADIENT_Y, 0, 100)? as i16];
                gradient.angle = number(GRADIENT_ANGLE, -360, 360)? as i16;
                gradient.steps = number(GRADIENT_STEPS, 0, 255)? as i16;
                gradient.step_center = number(GRADIENT_STEP_CENTER, 0, 100)? as u8;
                fill.gradient = Some(gradient);
            }
            3 => {
                fill.new_picture.clone_from(&state.picture.borrow());
                if fill.new_picture.is_none() && state.look.fill.as_ref().is_none_or(|fill| fill.kind != 3) {
                    return Err(FILL_PICTURE);
                }
                fill.picture_mode = combo(FILL_PICTURE_MODE, fill.picture_mode);
            }
            _ => {}
        }
    }
    if let Some(text_box) = look.text_box.as_mut() {
        text_box.margin = sides(BOX_MARGINS, text_box.margin)?;
        text_box.align = radio(window, &BOX_ALIGN);
        text_box.direction = radio(window, &BOX_DIRECTION);
        text_box.single_line = checked(window, BOX_SINGLE_LINE);
    }
    if let Some(shadow) = look.shadow.as_mut() {
        shadow.kind = radio(window, &SHADOW_KIND);
        shadow.color = colour(state, SHADOW_COLOUR, shadow.color);
        shadow.offset = [length(SHADOW_X, shadow.offset[0], -100_000, 100_000)?, length(SHADOW_Y, shadow.offset[1], -100_000, 100_000)?];
        shadow.transparency = number(SHADOW_TRANSPARENCY, 0, 100)? as u8;
    }
    if let Some(picture) = look.picture.clone() {
        look.picture = Some(read_picture(window, state, &mut look, picture, &length, &number, &sides)?);
    }
    if let Some(equation) = look.equation.as_mut() {
        let font = text(window, EQ_FONT);
        equation.font = font.trim().to_owned();
        let typed = text(window, EQ_SIZE);
        if typed.trim() != point_text(equation.size) {
            let size = typed.trim().trim_end_matches("pt").trim().parse::<f64>().ok().filter(|size| (1.0..=4096.0).contains(size)).ok_or(EQ_SIZE)?;
            equation.size = (size * 100.0).round() as u32;
        }
        equation.color = colour(state, EQ_COLOUR, equation.color);
        equation.baseline = number(EQ_BASELINE, -100, 200)? as i16;
        equation.line_mode = checked(window, EQ_LINE_MODE);
    }
    Ok(look)
}

/// The 그림 and 그림 효과 tabs. A changed 확대/축소 비율 sets the object's size.
fn read_picture(
    window: HWND, state: &State, look: &mut ObjectLook, mut picture: ObjectPicture,
    length: &dyn Fn(u16, i32, i64, i64) -> Result<i32, u16>, number: &dyn Fn(u16, i32, i32) -> Result<i32, u16>,
    sides: &dyn Fn([u16; 4], [i16; 4]) -> Result<[i16; 4], u16>,
) -> Result<ObjectPicture, u16> {
    for (side, id) in picture.crop.iter_mut().zip(CROP) {
        *side = length(id, *side, 0, 2_000_000)?;
    }
    for (axis, id) in CROP.into_iter().step_by(2).enumerate() {
        if picture.crop[2 * axis].saturating_add(picture.crop[2 * axis + 1]) >= picture.original[axis] as i32 {
            return Err(id);
        }
    }
    picture.margin = sides(PICTURE_MARGINS, picture.margin)?;
    picture.effect = radio(window, &EFFECT);
    picture.brightness = number(BRIGHTNESS, -100, 100)? as i8;
    picture.contrast = number(CONTRAST, -100, 100)? as i8;
    picture.transparency = number(PICTURE_TRANSPARENCY, 0, 100)? as u8;
    let shown = picture_scale(&state.look, state.look.picture.as_ref().unwrap_or(&picture));
    let scale = [number(SCALE[0], 1, 10_000)?, number(SCALE[1], 1, 10_000)?];
    if scale != shown && look.width_basis == 4 && look.height_basis == 4 {
        let margin = picture.margin.map(i32::from);
        let sized = |axis: usize| {
            let natural = picture.original[axis] as i32 - picture.crop[2 * axis] - picture.crop[2 * axis + 1];
            ((f64::from(natural) * f64::from(scale[axis]) / 100.0).round() as i32 + margin[2 * axis] + margin[2 * axis + 1]).max(28) as u32
        };
        (look.width, look.height) = (sized(0), sized(1));
    }
    picture.shadow = match radio(window, &PS_KIND) {
        0 => None,
        kind => {
            let shadow = picture.shadow.unwrap_or(NEW_SHADOW);
            Some(PictureShadowLook {
                inside: kind == 2,
                color: colour(state, PS_COLOUR, shadow.color),
                transparency: number(PS_TRANSPARENCY, 0, 100)? as u8,
                blur: length(PS_BLUR, shadow.blur, 0, 36_000)?,
                distance: length(PS_DISTANCE, shadow.distance, 0, 36_000)?,
                angle: number(PS_ANGLE, -360, 360)?.rem_euclid(360),
                ..shadow
            })
        }
    };
    picture.glow = if checked(window, GLOW) {
        let glow = picture.glow.unwrap_or(NEW_GLOW);
        Some(PictureGlowLook {
            color: colour(state, GLOW_COLOUR, glow.color),
            transparency: number(GLOW_TRANSPARENCY, 0, 100)? as u8,
            size: length(GLOW_SIZE, glow.size, 0, 36_000)?,
        })
    } else {
        None
    };
    picture.soft_edge = if checked(window, SOFT) {
        Some(length(SOFT_SIZE, picture.soft_edge.unwrap_or(NEW_SOFT_EDGE), 0, 36_000)?)
    } else {
        None
    };
    picture.reflection = if checked(window, MIRROR) {
        let mirror = picture.reflection.unwrap_or(NEW_REFLECTION);
        Some(PictureReflectionLook {
            transparency: number(MIRROR_TRANSPARENCY, 0, 100)? as u8,
            size: number(MIRROR_SIZE, 1, 100)? as u8,
            distance: length(MIRROR_DISTANCE, mirror.distance, 0, 36_000)?,
            blur: length(MIRROR_BLUR, mirror.blur, 0, 36_000)?,
        })
    } else {
        None
    };
    Ok(picture)
}

fn pick_colour_for(window: HWND, state: &State, id: u16) {
    let Some(button) = item(window, id) else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(button, &mut rect) }.is_err() {
        return;
    }
    if let Some(chosen) = crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom }) {
        set_colour(window, state, id, chosen);
    }
}

/// Reads a picture for 그림 채우기: PNG or JPEG.
pub(crate) fn choose_fill_picture(window: HWND) -> Option<(String, Vec<u8>)> {
    let path = crate::image_file_dialog::open_picture(window).ok().flatten()?;
    if std::fs::metadata(&path).ok()?.len() > 10 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    (bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xFF, 0xD8, 0xFF]))
        .then(|| (path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(), bytes))
}

fn command(window: HWND, state: &State, id: u16, code: u16) -> bool {
    const CBN_SELCHANGE: u16 = 1;
    match (id, code) {
        (LINE_COLOUR | FACE | PATTERN_COLOUR | GRADIENT_FROM | GRADIENT_TO | SHADOW_COLOUR | PS_COLOUR | GLOW_COLOUR | EQ_COLOUR, 0) => {
            pick_colour_for(window, state, id);
        }
        (DESCRIPTION, 0) => {
            let current = state.description.borrow().clone();
            if let Ok(Some(edited)) = crate::story_dialog::edit_single_line(window, "개체 설명문", "설명", &current) {
                *state.description.borrow_mut() = edited;
            }
        }
        (id, 0) if FILL_KIND.contains(&id) => {
            // The four 채우기 choices stand apart in the layout, so Windows does not keep them as
            // one group: choosing one takes the others off here.
            choose_radio(window, &FILL_KIND, FILL_KIND.iter().position(|kind| *kind == id).unwrap_or(0));
        }
        (id, 0) if id == CORNER_KIND[1] => {
            // 둥근 모양 is 20% in Hangul 2024 (12-23); a rate typed before is kept.
            if matches!(text(window, CORNER).trim(), "" | "0" | "50") {
                set_text(window, CORNER, "20");
            }
        }
        (MARGIN_ALL, 0) => {
            let first = text(window, MARGINS[0]);
            for id in MARGINS {
                set_text(window, id, &first);
            }
        }
        (ORIGINAL, 0) => {
            // 원래 그림으로: the whole picture at its own size and colours.
            for id in CROP.into_iter().chain(PICTURE_MARGINS) {
                set_text(window, id, "0.00");
            }
            for id in SCALE {
                set_text(window, id, "100");
            }
            for id in [BRIGHTNESS, CONTRAST, PICTURE_TRANSPARENCY] {
                set_text(window, id, "0");
            }
            choose_radio(window, &EFFECT, 0);
            choose_radio(window, &PS_KIND, 0);
            for id in [WATERMARK, GLOW, SOFT, MIRROR] {
                check(window, id, false);
            }
        }
        (WATERMARK, 0) => {
            // Hangul's watermark is brightness 70 and contrast -50.
            let (brightness, contrast) = if checked(window, WATERMARK) { ("70", "-50") } else { ("0", "0") };
            set_text(window, BRIGHTNESS, brightness);
            set_text(window, CONTRAST, contrast);
        }
        (GRADIENT_PRESET, CBN_SELCHANGE) => {
            let preset = hd::combo_selection(window, GRADIENT_PRESET).and_then(|index| index.checked_sub(1))
                .and_then(|index| crate::gradient_presets::NAMED.get(index));
            if let Some((_, (kind, angle, x, y, from, to))) = preset {
                set_colour(window, state, GRADIENT_FROM, *from);
                set_colour(window, state, GRADIENT_TO, *to);
                select_combo(window, GRADIENT_KIND, usize::from(kind.clamp(&1, &4) - 1));
                let (steps, step_center) = crate::gradient_presets::PRESET_STEP;
                set_gradient_numbers(window, &ObjectGradient {
                    angle: *angle as i16, center: [*x as i16, *y as i16], steps: steps as i16, step_center, ..NEW_GRADIENT
                });
            }
        }
        (FILL_PICTURE, 0) => {
            if let Some((name, bytes)) = choose_fill_picture(window) {
                set_text(window, FILL_PICTURE_NAME, &name);
                *state.picture.borrow_mut() = Some(bytes);
            } else {
                set_text(window, 0x7001, "10 MB 이하의 PNG나 JPEG 그림을 고르세요.");
            }
        }
        _ if code == 0 => {}
        _ => return false,
    }
    refresh(window, state);
    true
}

fn select_combo(window: HWND, id: u16, index: usize) {
    const CB_SETCURSEL: u32 = 0x014E;
    if let Some(combo) = item(window, id) {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 0 };
        let owner = unsafe { GetParent(window) }.ok();
        hd::place(window, owner, state.layout);
        fill(window, state);
        hd::set_active_tab(window, state.first);
        show_tab(window, state, state.first);
        return 0;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, state, tab);
            }
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
            }
            (OK, 0) => match read(window, state) {
                Ok(look) => {
                    *state.chosen.borrow_mut() = Some(Edited { look, caption: checked(window, CAPTION) });
                    let _ = unsafe { EndDialog(window, OK as isize) };
                }
                Err(id) => {
                    // Show the tab of the field that does not read.
                    let page = PAGES.get(usize::from(id.saturating_sub(4000) / 200)).copied();
                    if let Some(tab) = state.pages.iter().position(|known| Some(*known) == page).filter(|tab| *tab != state.tab.get()) {
                        state.tab.set(tab);
                        hd::set_active_tab(window, tab);
                        show_tab(window, state, tab);
                    }
                    set_text(window, 0x7001, if id == FILL_PICTURE { "채울 그림을 고르세요." } else { "알맞은 값을 입력하세요." });
                    if let Some(control) = item(window, id) {
                        let _ = unsafe { SetFocus(Some(control)) };
                    }
                }
            },
            (id, code) => return isize::from(command(window, state, id, code)),
        },
        _ => return 0,
    }
    1
}
