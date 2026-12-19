//! Hangul 2024's 인쇄 dialog: printer tiles, 인쇄 범위, 인쇄 방식, 역순 인쇄, 절약 인쇄 and 파일로 인쇄 on
//! 기본; 인쇄용 머리말/꼬리말, 편집 용지 표시, 바인더 구멍 and 홀짝 인쇄 on 확장; and 그림 or 글자
//! 워터마크. The choices map onto the print workflow: a contiguous page range, N-up, page order and
//! the marks drawn on each page.

use std::cell::{Cell, RefCell};
use std::mem::MaybeUninit;
use std::ops::Range;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DT_CENTER, DT_WORDBREAK, DeleteObject, DrawTextW, FillRect, GetStockObject,
    HBRUSH, HGDIOBJ, InvalidateRect, LineTo, MoveToEx, PS_SOLID, Rectangle, ScreenToClient, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT, WHITE_BRUSH, NULL_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, DRAWITEMSTRUCT, IsDlgButtonChecked};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetCursorPos, GetDlgItem, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK, MB_ICONWARNING, MessageBoxW, PostMessageW,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG,
    WM_LBUTTONDOWN,
};
use windows::core::{PCWSTR, w};

use crate::dialog_presets as presets;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::n_up::NUpMode;
use crate::print_dialog::{PrintDialogError, PrintSettings, installed_printers, printer_device_mode, printer_settings, set_copies};
use crate::print_extras::{BINDER_CHOICES, PICTURE_FILLS, PrintExtras, Watermark};
use crate::print_sink::PrintScale;
use crate::print_workflow::{PageOrder, PageParity};

const PRINT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const PREVIEW: u16 = 1420;
const PRINTERS: u16 = 1421;
const STATUS: u16 = 1422;
const SETUP: u16 = 1423;
const ALL: u16 = 1400;
const CURRENT: u16 = 1401;
const TO_CURRENT: u16 = 1402;
const FROM_CURRENT: u16 = 1403;
const SOME: u16 = 1404;
const RANGE: u16 = 1405;
const COPIES: u16 = 1406;
const SECTION: u16 = 1407;
/// 선택한 쪽만: the pages the block runs over.
const SELECTED: u16 = 1408;
/// 연결된 문서 포함: the documents 문서 연결 chains after this one.
const LINKED: u16 = 1480;
const BASIC: u16 = 1410;
const NUP: u16 = 1411;
const NUP_COUNT: u16 = 1412;
const REVERSE: u16 = 1413;
const PAPER: u16 = 1415;
const BASIC_KIND: u16 = 1416;
const COLLATE: u16 = 1417;
/// 절약 인쇄 and 파일로 인쇄.
const SAVING: u16 = 1418;
/// 소책자 모양으로 찍기.
const BOOKLET: u16 = 1419;
/// 일부분 printed in the order typed.
const USER_ORDER: u16 = 1425;
/// 쪽 번호 기준으로 인쇄: 일부분 names the numbers printed on the pages, not their places.
const BY_NUMBER: u16 = 1426;
/// 나눠 찍기: each page on four sheets, two across and two down.
const SPLIT: u16 = 1427;
/// 고급 선택: tick the pages to print.
const ADVANCED: u16 = 1409;
/// 빈 쪽 없이 이어서 인쇄 and 끊어 찍기.
const SKIP_BLANK: u16 = 1428;
const CHUNK: u16 = 1429;
/// 끊어 찍기's pages per print job.
pub(crate) const CHUNK_PAGES: usize = 10;
const TO_FILE: u16 = 1424;
/// 확장: 인쇄용 머리말/꼬리말, 편집 용지 표시 and 바인더 구멍.
/// 확대/축소: 가로, 세로 and 가로 세로 같은 비율 유지.
const ACROSS: u16 = 1432;
const DOWN: u16 = 1434;
const SAME_RATIO: u16 = 1435;
const HEADER_ON: u16 = 1437;
const HEADER_EDIT: u16 = 1438;
const HEADER_LIST: u16 = 1439;
const FOOTER_ON: u16 = 1441;
const FOOTER_EDIT: u16 = 1442;
const FOOTER_LIST: u16 = 1443;
const FRAME: u16 = 1454;
const BINDER: u16 = 1458;
/// 워터마크: 그림 (1500-1515) and 글자 (1473, 1516-1527), 위치 and 배치.
const PICTURE_ON: u16 = 1471;
const TEXT_ON: u16 = 1472;
const PICTURE_PATH: u16 = 1501;
const PICTURE_BROWSE: u16 = 1502;
const PICTURE_FILL: u16 = 1504;
const PICTURE_EFFECTS: u16 = 1534;
/// 크기: the picture's size in percent of its own.
const PICTURE_SCALE: u16 = 1539;
/// The 확장 tab's controls use 1430–1459 and the 워터마크 tab's 1460–1479.
const EXT: u16 = 1430;
const PARITY: u16 = 1440;
const EXT_LAST: u16 = 1459;
const WATERMARK: u16 = 1460;
const WATERMARK_NONE: u16 = 1470;
const WATERMARK_LAST: u16 = 1479;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const TILE: i32 = 80;

/// What 인쇄 or 미리 보기 asked for.
pub(crate) enum PrintChoice {
    /// `to_file` is 파일로 인쇄: the caller asks where the printer's output goes.
    Print { settings: PrintSettings, order: PageOrder, mode: NUpMode, extras: PrintExtras, to_file: bool, scale: PrintScale },
    Preview,
}

/// The fonts 글꼴 offers for a 글자 워터마크.
const WATERMARK_FONTS: [&str; 6] = ["맑은 고딕", "함초롬바탕", "함초롬돋움", "바탕", "돋움", "굴림"];
/// The colours 글자 색 offers, as red, green, blue.
const WATERMARK_COLOURS: [(&str, [u8; 3]); 14] = [
    ("회색", [128, 128, 128]), ("검정", [0, 0, 0]), ("빨강", [220, 0, 0]), ("파랑", [0, 70, 200]),
    ("초록", [0, 140, 60]), ("주황", [240, 130, 0]),
    ("연한 회색", [192, 192, 192]), ("진한 회색", [80, 80, 80]), ("보라", [128, 0, 160]), ("하늘색", [0, 160, 220]),
    ("남색", [0, 32, 96]), ("노랑", [230, 200, 0]), ("분홍", [230, 90, 150]), ("갈색", [130, 75, 30]),
];
/// What `&p`, `&P`, `&f` and `&d` stand for in 인쇄용 머리말/꼬리말.
const CODES: &str = "왼쪽|가운데|오른쪽 (&p 쪽 번호, &P 전체 쪽 수, &f 파일 이름, &d 날짜)";

struct State {
    page_count: u32,
    /// Zero-based page shown in the editor.
    current: u32,
    /// The pages of the caret's section, for 현재 구역.
    section: Option<Range<u32>>,
    printers: Vec<String>,
    selected: Cell<Option<usize>>,
    device_mode: RefCell<Option<Vec<MaybeUninit<u32>>>>,
    /// 프린터 용지's choices for the selected printer: DEVMODE paper number and name.
    papers: RefCell<Vec<(u16, String)>>,
    result: RefCell<Option<Result<PrintChoice, PrintDialogError>>>,
    tab: Cell<usize>,
    /// 인쇄용 머리말 and 꼬리말 as 편집 left them: 왼쪽, 가운데, 오른쪽.
    header: RefCell<[String; 3]>,
    footer: RefCell<[String; 3]>,
    /// 그림 워터마크's 효과 없음, 회색조, 흑백 or 원래 그림에서.
    effect: Cell<u8>,
    /// 글꼴's list: [`WATERMARK_FONTS`], then the other installed fonts.
    fonts: Vec<String>,
    /// The tab shown first.
    first_tab: usize,
    /// 워터마크 alone (미리 보기's and PDF로 저장하기's button): 설정 keeps the watermark, prints nothing.
    mark_only: bool,
}

static LAYOUT: Layout = Layout {
    width: 598,
    height: 774,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 11, labels: &["기본", "확장", "워터마크"] },
        Decor::Frame([16, 41, 476, 678]),
        Decor::Frame([34, 87, 440, 96]),
        Decor::Panel([292, 283, 170, 138]),
        Decor::PagePreview([298, 476, 165, 135]),
    ],
};

/// 대화 상자 설정: the sets are saved under this dialog name.
const PRESETS: &str = "print";
/// What a set keeps: 인쇄 방식, 매수 and the other choices of 기본, all of 확장 and 워터마크 (the
/// lines of 인쇄용 머리말/꼬리말 and the 그림 파일 are kept beside them, see `extra_values`). The
/// printer and 인쇄 범위 belong to this computer and this document. Each radio comes before the
/// controls it enables, and 가로 세로 같은 비율 유지 before 가로, which fills 세로.
const KEPT: [presets::Kept; 54] = [
    (BASIC, "method.basic"), (SPLIT, "method.split"), (NUP, "method.nup"), (BOOKLET, "method.booklet"),
    (BASIC_KIND, "method.basic_kind"), (NUP_COUNT, "method.nup_count"), (SKIP_BLANK, "skip_blank"), (CHUNK, "chunk"),
    (REVERSE, "reverse"), (SAVING, "saving"), (TO_FILE, "to_file"), (COPIES, "copies"), (COLLATE, "collate"), (PAPER, "paper"),
    (SAME_RATIO, "scale.same_ratio"), (ACROSS, "scale.across"), (DOWN, "scale.down"),
    (HEADER_ON, "header"), (FOOTER_ON, "footer"),
    (1446, "drawings"), (1447, "pictures"), (1448, "forms"), (1449, "field_guides"), (1450, "highlights"),
    (1451, "proofs"), (1452, "memos"), (1453, "memo_text"), (FRAME, "paper_frame"), (BINDER, "binder"), (PARITY, "parity"),
    (WATERMARK_NONE, "watermark.none"), (PICTURE_ON, "watermark.picture"), (TEXT_ON, "watermark.text"),
    (PICTURE_FILL, "picture.fill"), (1534, "picture.effect.none"), (1535, "picture.effect.grey"), (1536, "picture.effect.mono"),
    (1537, "picture.effect.original"), (1510, "picture.brightness"), (1512, "picture.contrast"), (1514, "picture.transparency"),
    (1515, "picture.washed"), (PICTURE_SCALE, "picture.scale"),
    (1473, "text"), (1518, "text.font"), (1520, "text.size"), (1522, "text.colour"), (1524, "text.angle"), (1525, "text.washed"),
    (1527, "text.transparency"),
    (1529, "position.paper"), (1530, "position.page"), (1532, "placement.behind"), (1533, "placement.in_front"),
];

static CONTROLS: [Control; 114] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(729, 498);
    [
    c(PRINT, Kind::DefaultButton, [504, 12, 82, 28], "인쇄(&D)"),
    c(CANCEL, Kind::Button, [504, 47, 82, 28], "취소"),
    c(PREVIEW, Kind::Button, [504, 95, 82, 28], "미리 보기(&V)"),
    c(0, Kind::Section, [32, 61, 66, 16], "프린터 선택"),
    c(PRINTERS, Kind::OwnerStatic, [35, 88, 438, 94], ""),
    c(0, Kind::Label, [32, 192, 30, 22], "상태"),
    Control { enabled: false, ..field(STATUS, [66, 195, 180, 18], "") },
    c(TO_FILE, Kind::Check, [262, 192, 84, 22], "파일로 인쇄"),
    c(SETUP, Kind::Button, [351, 191, 48, 24], "설정..."),
    c(ADVANCED, Kind::Button, [405, 191, 68, 24], "고급 선택..."),
    c(0, Kind::Section, [32, 231, 222, 16], "인쇄 범위"),
    c(ALL, Kind::Radio, [46, 253, 50, 20], "모두"),
    c(CURRENT, Kind::Radio, [46, 276, 100, 20], "현재 쪽"),
    c(TO_CURRENT, Kind::Radio, [165, 276, 100, 20], "현재까지"),
    c(SECTION, Kind::Radio, [46, 299, 100, 20], "현재 구역"),
    c(FROM_CURRENT, Kind::Radio, [165, 299, 100, 20], "현재부터"),
    c(SELECTED, Kind::Radio, [46, 322, 100, 20], "선택한 쪽만"),
    c(SOME, Kind::Radio, [46, 345, 80, 20], "일부분"),
    c(LINKED, Kind::Check, [104, 253, 150, 20], "연결된 문서 포함"),
    field(RANGE, [70, 377, 78, 18], ""),
    c(0, Kind::Label, [158, 375, 90, 22], "예) 3-7"),
    c(USER_ORDER, Kind::Check, [66, 398, 200, 20], "사용자가 입력한 순서대로 인쇄"),
    c(BY_NUMBER, Kind::Check, [66, 422, 200, 20], "쪽 번호 기준으로 인쇄"),
    c(0, Kind::Section, [278, 231, 196, 16], "인쇄 매수"),
    c(0, Kind::Label, [292, 256, 30, 22], "매수"),
    field(COPIES, [322, 260, 58, 18], ""),
    c(COPIES + SPIN, Kind::Spin, [386, 256, 15, 25], ""),
    c(COLLATE, Kind::Check, [292, 425, 100, 20], "한 부씩 인쇄"),
    c(0, Kind::Section, [32, 452, 440, 16], "인쇄 방식"),
    c(BASIC, Kind::Radio, [46, 476, 80, 20], "기본 인쇄"),
    c(SPLIT, Kind::Radio, [46, 505, 80, 20], "나눠 찍기"),
    c(NUP, Kind::Radio, [46, 534, 80, 20], "모아 찍기"),
    c(BOOKLET, Kind::Radio, [46, 587, 160, 20], "소책자 모양으로 찍기"),
    c(BASIC_KIND, Kind::Combo, [128, 476, 149, 23], ""),
    off(NUP_COUNT, Kind::Combo, [128, 534, 90, 23], ""),
    c(SKIP_BLANK, Kind::Check, [62, 563, 180, 20], "빈 쪽 없이 이어서 인쇄"),
    c(CHUNK, Kind::Check, [46, 624, 80, 20], "끊어 찍기"),
    c(REVERSE, Kind::Check, [46, 651, 80, 20], "역순 인쇄"),
    c(SAVING, Kind::Check, [46, 678, 80, 20], "절약 인쇄"),
    c(0, Kind::Label, [298, 626, 80, 20], "프린터 용지"),
    c(PAPER, Kind::Combo, [298, 652, 165, 23], ""),
    c(1430, Kind::Section, [32, 57, 440, 16], "확대/축소"),
    c(1431, Kind::Label, [46, 82, 24, 20], "가로"),
    field(ACROSS, [78, 83, 44, 18], "%"),
    c(1433, Kind::Label, [46, 112, 24, 20], "세로"),
    field(DOWN, [78, 113, 44, 18], "%"),
    c(SAME_RATIO, Kind::Check, [46, 139, 200, 20], "가로 세로 같은 비율 유지"),
    c(1436, Kind::Section, [32, 166, 440, 16], "인쇄용 머리말/꼬리말"),
    c(HEADER_ON, Kind::Check, [46, 191, 120, 20], "머리말 내용"),
    c(HEADER_EDIT, Kind::Button, [417, 188, 46, 24], "편집"),
    c(HEADER_LIST, Kind::List, [46, 219, 416, 116], ""),
    c(FOOTER_ON, Kind::Check, [46, 345, 120, 20], "꼬리말 내용"),
    c(FOOTER_EDIT, Kind::Button, [417, 342, 46, 24], "편집"),
    c(FOOTER_LIST, Kind::List, [46, 373, 416, 115], ""),
    c(1444, Kind::Label, [46, 497, 400, 20], "(왼쪽, 가운데, 오른쪽 순으로 머리말/꼬리말 내용을 보여줍니다.)"),
    c(1445, Kind::Section, [32, 528, 440, 16], "선택 사항"),
    c(1446, Kind::Check, [46, 550, 110, 20], "그리기 개체"),
    c(1447, Kind::Check, [161, 550, 110, 20], "그림 개체"),
    c(1448, Kind::Check, [280, 550, 110, 20], "양식 개체"),
    c(1449, Kind::Check, [46, 574, 110, 20], "누름틀 안내문"),
    c(1450, Kind::Check, [161, 574, 110, 20], "형광펜"),
    c(1451, Kind::Check, [280, 574, 110, 20], "교정 부호"),
    c(1452, Kind::Check, [46, 598, 110, 20], "메모"),
    c(1453, Kind::Check, [161, 598, 110, 20], "메모 내용"),
    c(FRAME, Kind::Check, [280, 598, 120, 20], "편집 용지 표시"),
    off(1455, Kind::Check, [46, 622, 110, 20], "바코드"),
    off(1456, Kind::Check, [161, 622, 120, 20], "한자 발음 표시"),
    c(1457, Kind::Label, [46, 649, 62, 20], "바인더 구멍"),
    c(BINDER, Kind::Combo, [109, 647, 200, 23], ""),
    c(1459, Kind::Label, [46, 679, 62, 20], "홀짝 인쇄"),
    c(PARITY, Kind::Combo, [109, 677, 200, 23], ""),
    c(WATERMARK_NONE, Kind::Radio, [33, 58, 120, 20], "워터마크 없음"),
    c(PICTURE_ON, Kind::Radio, [33, 82, 120, 20], "그림 워터마크"),
    c(1500, Kind::Label, [53, 104, 52, 20], "그림 파일"),
    Control { enabled: false, ..field(PICTURE_PATH, [117, 107, 321, 18], "") },
    c(PICTURE_BROWSE, Kind::Button, [448, 104, 24, 23], "..."),
    c(1503, Kind::Label, [53, 134, 62, 20], "채우기 유형"),
    c(PICTURE_FILL, Kind::Combo, [117, 134, 250, 23], ""),
    c(1534, Kind::OwnerButton, [53, 163, 115, 38], "효과 없음"),
    c(1535, Kind::OwnerButton, [53, 207, 115, 38], "회색조"),
    c(1536, Kind::OwnerButton, [53, 251, 115, 38], "흑백"),
    c(1537, Kind::OwnerButton, [53, 295, 115, 38], "원래 그림에서"),
    c(1509, Kind::Label, [266, 164, 36, 20], "밝기"),
    field(1510, [310, 165, 44, 18], "%"),
    c(1511, Kind::Label, [266, 194, 36, 20], "대비"),
    field(1512, [310, 195, 44, 18], "%"),
    c(1513, Kind::Label, [266, 224, 38, 20], "투명도"),
    field(1514, [310, 225, 44, 18], "%"),
    c(1515, Kind::Check, [266, 252, 120, 20], "워터마크 효과"),
    c(1538, Kind::Label, [266, 282, 36, 20], "크기"),
    field(PICTURE_SCALE, [310, 283, 44, 18], "%"),
    c(TEXT_ON, Kind::Radio, [33, 341, 120, 20], "글자 워터마크"),
    c(1516, Kind::Label, [53, 364, 52, 20], "글자 입력"),
    field(1473, [111, 366, 356, 18], ""),
    c(1517, Kind::Label, [53, 394, 30, 20], "글꼴"),
    c(1518, Kind::Combo, [106, 394, 147, 23], ""),
    c(1519, Kind::Label, [273, 394, 52, 20], "글자 크기"),
    field(1520, [331, 395, 44, 18], "pt"),
    c(1521, Kind::Label, [53, 424, 42, 20], "글자 색"),
    c(1522, Kind::Combo, [106, 424, 91, 23], ""),
    c(1523, Kind::Label, [273, 424, 30, 20], "각도"),
    field(1524, [331, 425, 44, 18], "°"),
    c(1525, Kind::Check, [106, 452, 120, 20], "워터마크 효과"),
    c(1526, Kind::Label, [53, 478, 40, 20], "투명도"),
    field(1527, [111, 479, 44, 18], "%"),
    c(1528, Kind::Section, [35, 509, 210, 16], "위치"),
    c(1529, Kind::Radio, [45, 531, 90, 20], "종이 기준"),
    c(1530, Kind::Radio, [45, 555, 90, 20], "쪽 기준"),
    c(1531, Kind::Section, [266, 509, 210, 16], "배치"),
    c(1532, Kind::Radio, [276, 531, 90, 20], "글 뒤로"),
    c(1533, Kind::Radio, [276, 555, 90, 20], "글 앞으로"),
    // Hangul 2024's row (12-08): the list at 94, 729 (346 x 24) and 구성 at 446, 729 (46 x 24).
    settings_label,
    settings_combo,
    settings_button,
    ]
};

/// Shows 인쇄. `current` is the zero-based page the editor shows.
pub(crate) fn hangul_print(owner: HWND, page_count: u32, current: u32, section: Option<Range<u32>>) -> Result<Option<PrintChoice>, PrintDialogError> {
    let tab = FIRST_TAB.replace(0);
    show(owner, page_count, current, section, tab, false)
}

/// Opens the next 인쇄 on its 워터마크 tab, as 쪽 > 워터마크 does in Hangul.
pub(crate) fn open_on_watermark() {
    FIRST_TAB.set(2);
}

/// 워터마크 on its own, for 미리 보기 and PDF로 저장하기: 설정 keeps it in
/// [`crate::print_watermark`]. True when it was pressed.
pub(crate) fn watermark_settings(owner: HWND) -> bool {
    show(owner, 1, 0, None, 2, true).is_ok() && MARK_CHANGED.take()
}

fn show(
    owner: HWND, page_count: u32, current: u32, section: Option<Range<u32>>, first_tab: usize, mark_only: bool,
) -> Result<Option<PrintChoice>, PrintDialogError> {
    if owner.is_invalid() || page_count == 0 {
        return Err(PrintDialogError::InvalidRequest);
    }
    let (printers, default) = installed_printers();
    let selected = default.and_then(|name| printers.iter().position(|printer| *printer == name))
        .or_else(|| (!printers.is_empty()).then_some(0));
    let state = State {
        page_count,
        current: current.min(page_count - 1),
        section: section.filter(|pages| pages.start < pages.end && pages.end <= page_count),
        printers,
        selected: Cell::new(selected),
        device_mode: RefCell::new(None),
        papers: RefCell::new(Vec::new()),
        result: RefCell::new(None),
        tab: Cell::new(first_tab),
        header: RefCell::new(["&f".into(), String::new(), "&d".into()]),
        footer: RefCell::new([String::new(), "- &p -".into(), String::new()]),
        effect: Cell::new(0),
        fonts: {
            let mut fonts: Vec<String> = WATERMARK_FONTS.map(str::to_owned).to_vec();
            fonts.extend(crate::font_check::installed_families().into_iter().filter(|font| !WATERMARK_FONTS.contains(&font.as_str())));
            fonts
        },
        first_tab,
        mark_only,
    };
    let template = hd::template(if mark_only { "워터마크" } else { "인쇄" }, &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(PrintDialogError::Dialog)?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner().transpose()
}

/// "7" or "3-7" (one-based, inclusive) as a zero-based range; the workflow prints one span.
fn parse_range(text: &str, page_count: u32) -> Option<Range<u32>> {
    let text = text.trim();
    let (first, last) = match text.split_once('-') {
        Some((first, last)) => (first.trim().parse::<u32>().ok()?, last.trim().parse::<u32>().ok()?),
        None => {
            let page = text.parse::<u32>().ok()?;
            (page, page)
        }
    };
    (first >= 1 && first <= last && last <= page_count).then(|| (first - 1)..last)
}

/// "1,3,5-7" (one-based) as zero-based pages: in the order typed when `keep_order`, otherwise
/// sorted with repeats dropped.
pub(crate) fn parse_list(text: &str, page_count: u32, keep_order: bool) -> Option<Vec<u32>> {
    let mut pages = Vec::new();
    for part in text.split(',') {
        pages.extend(parse_range(part, page_count)?);
    }
    if !keep_order {
        pages.sort_unstable();
        pages.dedup();
    }
    (!pages.is_empty() && pages.len() <= 4096).then_some(pages)
}

thread_local! {
    /// The tab the next 인쇄 opens on.
    static FIRST_TAB: Cell<usize> = const { Cell::new(0) };
    /// Whether 설정 closed [`watermark_settings`].
    static MARK_CHANGED: Cell<bool> = const { Cell::new(false) };
}

thread_local! {
    /// The number each page prints, offered by the window before 인쇄 opens.
    static PRINTED_NUMBERS: RefCell<Option<Vec<u32>>> = const { RefCell::new(None) };
    /// 선택한 쪽만: the pages the document's block runs over, offered before 인쇄 opens.
    static SELECTED_PAGES: RefCell<Option<Range<u32>>> = const { RefCell::new(None) };
    /// 연결된 문서 포함: how many documents 문서 연결 chains after this one.
    static LINKED_DOCUMENTS: Cell<usize> = const { Cell::new(0) };
}

/// Gives 연결된 문서 포함 the number of linked documents; 0 leaves it off.
pub(crate) fn offer_linked_documents(count: usize) {
    LINKED_DOCUMENTS.set(count);
}

/// Gives 선택한 쪽만 the pages the block spans; `None` when nothing is chosen.
pub(crate) fn offer_selected_pages(pages: Option<Range<u32>>) {
    SELECTED_PAGES.set(pages);
}

fn selected_pages(page_count: u32) -> Option<Range<u32>> {
    SELECTED_PAGES.with_borrow(|pages| pages.clone()).filter(|pages| pages.start < pages.end && pages.end <= page_count)
}

/// Gives 쪽 번호 기준으로 인쇄 the number printed on each page, in page order.
pub(crate) fn offer_printed_numbers(numbers: Option<Vec<u32>>) {
    PRINTED_NUMBERS.set(numbers);
}

/// 쪽 번호 기준으로 인쇄: "3,7-9" in printed numbers as the same list in page places (one-based);
/// each number is the first page that prints it. `None` when a number is on no page.
fn printed_to_places(text: &str, printed: &[u32]) -> Option<String> {
    let place = |number: &str| -> Option<String> {
        let number = number.trim().parse::<u32>().ok()?;
        printed.iter().position(|&shown| shown == number).map(|index| (index + 1).to_string())
    };
    let parts: Option<Vec<String>> = text.split(',').map(|part| match part.split_once('-') {
        Some((from, to)) => Some(format!("{}-{}", place(from)?, place(to)?)),
        None => place(part),
    }).collect();
    parts.map(|parts| parts.join(","))
}

/// 일부분's text as page places, translated from printed numbers when 쪽 번호 기준으로 인쇄 is on.
fn typed_range(window: HWND) -> Result<String, &'static str> {
    let typed = get_text(window, RANGE);
    if !checked(window, BY_NUMBER) || !checked(window, SOME) {
        return Ok(typed);
    }
    PRINTED_NUMBERS.with_borrow(|printed| printed.as_deref().and_then(|printed| printed_to_places(&typed, printed)))
        .ok_or("일부분에 입력한 쪽 번호가 찍힌 쪽이 문서에 없습니다.")
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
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

fn get_text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn enable(window: HWND, id: u16, enabled: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, enabled) };
    }
}

fn warn(window: HWND, message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("인쇄"), MB_ICONWARNING) };
}

/// Loads the selected printer's defaults and shows whether it is usable.
fn choose_printer(window: HWND, state: &State, index: usize) {
    state.selected.set(Some(index));
    let mode = printer_device_mode(window, &state.printers[index], None, false).ok().flatten();
    set_text(window, STATUS, if mode.is_some() { "준비됨" } else { "사용할 수 없음" });
    *state.device_mode.borrow_mut() = mode;
    // 프린터 용지: this printer's papers after 프린터 설정에 따름.
    let papers = crate::print_dialog::printer_papers(&state.printers[index]);
    if let Some(combo) = item(window, PAPER) {
        const CB_RESETCONTENT: u32 = 0x014B;
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let mut names = vec!["프린터 설정에 따름"];
    names.extend(papers.iter().map(|(_, name)| name.as_str()));
    hd::fill_combo(window, PAPER, &names, 0);
    *state.papers.borrow_mut() = papers;
    if let Some(strip) = item(window, PRINTERS) {
        let _ = unsafe { InvalidateRect(Some(strip), None, true) };
    }
}

/// Shows the controls of tab `tab`: 0 기본, 1 확장, 2 워터마크.
fn show_tab(window: HWND, tab: usize) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, GetDlgCtrlID, GetWindow, SW_HIDE, SW_SHOW, ShowWindow};
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        let mut buffer = [0_u16; 16];
        let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
        let shared = matches!(id, PRINT | CANCEL | PREVIEW | presets::COMBO | presets::CONFIGURE)
            || String::from_utf16_lossy(&buffer[..length]) == "대화 상자 설정";
        if !shared {
            let page = match id {
                id if id == COPIES + SPIN => 0,
                EXT..=EXT_LAST => 1,
                WATERMARK..=WATERMARK_LAST | 1500..=1539 => 2,
                _ => 0,
            };
            let _ = unsafe { ShowWindow(control, if page == tab { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    hd::set_active_tab(window, tab);
}

fn initialize(window: HWND, state: &State) {
    hd::set_first_page_decor(window, 2);
    hd::fill_combo(window, PARITY, &["모두 인쇄", "홀수 쪽", "짝수 쪽"], 0);
    set_text(window, 1432, "100");
    set_text(window, 1434, "100");
    hd::fill_combo(window, BINDER, &BINDER_CHOICES, 0);
    for id in [1435_u16, 1446, 1447, 1448, 1450, 1451] {
        let _ = unsafe { CheckDlgButton(window, i32::from(id), BST_CHECKED) };
    }
    enable(window, DOWN, false);
    show_lines(window, HEADER_LIST, &state.header.borrow());
    show_lines(window, FOOTER_LIST, &state.footer.borrow());
    let _ = unsafe { CheckRadioButton(window, i32::from(WATERMARK_NONE), i32::from(WATERMARK_NONE + 2), i32::from(WATERMARK_NONE)) };
    hd::fill_combo(window, PICTURE_FILL, &PICTURE_FILLS, 0);
    let fonts: Vec<&str> = state.fonts.iter().map(String::as_str).collect();
    hd::fill_combo(window, 1518, &fonts, 0);
    let colours: Vec<&str> = WATERMARK_COLOURS.iter().map(|(name, _)| *name).collect();
    hd::fill_combo(window, 1522, &colours, 0);
    for (id, value) in [(1510_u16, "0"), (1512, "0"), (1514, "50"), (1520, "60"), (1524, "45"), (1527, "50"), (PICTURE_SCALE, "100")] {
        set_text(window, id, value);
    }
    let _ = unsafe { CheckRadioButton(window, 1529, 1530, 1529) };
    let _ = unsafe { CheckRadioButton(window, 1532, 1533, 1532) };
    restore_mark(window, state);
    show_effect(window, state);
    enable_watermark(window);
    show_tab(window, state.first_tab);
    let _ = unsafe { CheckRadioButton(window, i32::from(ALL), i32::from(SOME), i32::from(ALL)) };
    let _ = unsafe { CheckRadioButton(window, i32::from(BASIC), i32::from(NUP), i32::from(BASIC)) };
    hd::fill_combo(window, BASIC_KIND, &["자동 인쇄", "공급 용지에 맞추어"], 0);
    hd::fill_combo(window, NUP_COUNT, &["2쪽씩", "4쪽씩"], 0);
    presets::attach(window, PRESETS);
    set_text(window, COPIES, "1");
    let _ = unsafe { CheckDlgButton(window, i32::from(COLLATE), BST_CHECKED) };
    match state.selected.get() {
        Some(index) => choose_printer(window, state, index),
        None => {
            set_text(window, STATUS, "설치된 프린터 없음");
            enable(window, PRINT, false);
            enable(window, SETUP, false);
        }
    }
    enable(window, SECTION, state.section.is_some());
    enable(window, SELECTED, selected_pages(state.page_count).is_some());
    enable(window, LINKED, LINKED_DOCUMENTS.get() > 0);
    if state.mark_only {
        set_text(window, PRINT, "설정(&D)");
        enable(window, PRINT, true);
        enable(window, PREVIEW, false);
    }
    // Hangul opens with 인쇄 focused; this runs after the toolkit's first-field focus.
    if let Some(button) = item(window, PRINT) {
        const WM_NEXTDLGCTL: u32 = 0x0028;
        let _ = unsafe { PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(button.0 as usize), LPARAM(1)) };
    }
}

/// A 머리말 or 꼬리말 list: its 왼쪽, 가운데 and 오른쪽 lines.
fn show_lines(window: HWND, id: u16, lines: &[String; 3]) {
    use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
    let Some(list) = item(window, id) else { return };
    // LB_RESETCONTENT and LB_ADDSTRING
    unsafe { SendMessageW(list, 0x0184, None, None) };
    for (side, line) in ["왼쪽", "가운데", "오른쪽"].iter().zip(lines) {
        let wide: Vec<u16> = format!("{side}: {}", line.replace('&', "&&")).encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, 0x0180, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
}

/// Shows the watermark kept from the last 인쇄, 미리 보기 or 워터마크.
fn restore_mark(window: HWND, state: &State) {
    let Some(setting) = crate::print_watermark::current() else { return };
    let select = |id: u16, index: usize| {
        if let Some(combo) = item(window, id) {
            // CB_SETCURSEL
            unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, 0x014E, Some(WPARAM(index)), None) };
        }
    };
    let tick = |id: u16, on: bool| {
        let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { windows::Win32::UI::Controls::BST_UNCHECKED }) };
    };
    let behind = match &setting.mark {
        Watermark::Picture { source, fill, effect, brightness, contrast, transparency, washed, behind, .. } => {
            let _ = unsafe { CheckRadioButton(window, i32::from(WATERMARK_NONE), i32::from(TEXT_ON), i32::from(PICTURE_ON)) };
            set_text(window, PICTURE_PATH, &source.to_string_lossy());
            select(PICTURE_FILL, *fill);
            state.effect.set(*effect);
            for (id, value) in [(1510_u16, *brightness), (1512, *contrast), (1514, i32::from(*transparency)), (PICTURE_SCALE, i32::from(setting.scale))] {
                set_text(window, id, &value.to_string());
            }
            tick(1515, *washed);
            *behind
        }
        Watermark::Text { text, font, size_pt, colour, angle, transparency, washed, behind } => {
            let _ = unsafe { CheckRadioButton(window, i32::from(WATERMARK_NONE), i32::from(TEXT_ON), i32::from(TEXT_ON)) };
            set_text(window, 1473, text);
            select(1518, state.fonts.iter().position(|name| name == font).unwrap_or(0));
            select(1522, WATERMARK_COLOURS.iter().position(|(_, value)| value == colour).unwrap_or(0));
            for (id, value) in [(1520_u16, size_pt.to_string()), (1524, angle.to_string()), (1527, transparency.to_string())] {
                set_text(window, id, &value);
            }
            tick(1525, *washed);
            *behind
        }
    };
    let _ = unsafe { CheckRadioButton(window, 1529, 1530, if setting.in_body { 1530 } else { 1529 }) };
    let _ = unsafe { CheckRadioButton(window, 1532, 1533, if behind { 1532 } else { 1533 }) };
}

/// 편집: the three parts typed as 왼쪽|가운데|오른쪽.
fn edit_lines(window: HWND, title: &str, cell: &RefCell<[String; 3]>, list: u16) {
    let current = cell.borrow().join("|");
    let Ok(Some(typed)) = crate::story_dialog::edit_single_line(window, title, CODES, &current) else { return };
    let mut parts = typed.splitn(3, '|').map(|part| part.trim().to_owned());
    let lines = [parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default()];
    show_lines(window, list, &lines);
    *cell.borrow_mut() = lines;
}

/// 효과 없음, 회색조, 흑백 and 원래 그림에서 show which one is chosen.
fn show_effect(window: HWND, state: &State) {
    let _ = state;
    for index in 0..4_u16 {
        if let Some(button) = item(window, PICTURE_EFFECTS + index) {
            let _ = unsafe { InvalidateRect(Some(button), None, true) };
        }
    }
}

/// 효과 없음, 회색조, 흑백 and 원래 그림에서: a white tile with its name, grey while chosen.
fn draw_effect(draw: &DRAWITEMSTRUCT, state: &State) {
    const ODS_DISABLED: u32 = 0x0004;
    let index = draw.CtlID as u16 - PICTURE_EFFECTS;
    let chosen = state.effect.get() == index as u8;
    let disabled = draw.itemState.0 & ODS_DISABLED != 0;
    let name = ["효과 없음", "회색조", "흑백", "원래 그림에서"][usize::from(index)];
    unsafe {
        let face = CreateSolidBrush(COLORREF(if chosen { 0x00DF_DFE0 } else { 0x00FF_FFFF }));
        FillRect(draw.hDC, &draw.rcItem, face);
        let _ = DeleteObject(HGDIOBJ(face.0));
        let pen = CreatePen(PS_SOLID, 1, COLORREF(if chosen { 0x00AA_AAAA } else { 0x00CC_CCCC }));
        let old_pen = SelectObject(draw.hDC, HGDIOBJ(pen.0));
        let old_brush = SelectObject(draw.hDC, GetStockObject(NULL_BRUSH));
        let rect = draw.rcItem;
        let _ = Rectangle(draw.hDC, rect.left, rect.top, rect.right, rect.bottom);
        SelectObject(draw.hDC, old_brush);
        SelectObject(draw.hDC, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        SetBkMode(draw.hDC, TRANSPARENT);
        SetTextColor(draw.hDC, COLORREF(if disabled { 0x00A0_A0A0 } else { 0x0022_2222 }));
        let mut text: Vec<u16> = name.encode_utf16().collect();
        let mut area = rect;
        use windows::Win32::Graphics::Gdi::{DT_SINGLELINE, DT_VCENTER};
        DrawTextW(draw.hDC, &mut text, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }
}

/// The 그림 and 글자 rows can be changed while their kind of 워터마크 is chosen.
fn enable_watermark(window: HWND) {
    let picture = checked(window, PICTURE_ON);
    let text = checked(window, TEXT_ON);
    for id in [PICTURE_BROWSE, PICTURE_FILL, 1534, 1535, 1536, 1537, 1510, 1512, 1514, 1515, PICTURE_SCALE] {
        enable(window, id, picture);
    }
    for id in [1473_u16, 1518, 1520, 1522, 1524, 1525, 1527] {
        enable(window, id, text);
    }
    for id in [1529_u16, 1530, 1532, 1533] {
        enable(window, id, picture || text);
    }
}

/// Greys what the chosen 인쇄 방식, 가로 세로 같은 비율 유지 and 워터마크 leave unused.
fn enable_dependants(window: HWND) {
    enable(window, NUP_COUNT, checked(window, NUP));
    enable(window, BASIC_KIND, checked(window, BASIC));
    enable(window, DOWN, !checked(window, SAME_RATIO));
    enable_watermark(window);
}

/// 효과 없음, 회색조, 흑백 and 원래 그림에서 show pressed while chosen.
fn effect_pressed(state: &State) -> impl Fn(u16) -> bool + '_ {
    move |id| (PICTURE_EFFECTS..PICTURE_EFFECTS + 4).contains(&id) && state.effect.get() == (id - PICTURE_EFFECTS) as u8
}

const SIDES: [&str; 3] = ["left", "centre", "right"];

/// What a set keeps beside its controls: the 인쇄용 머리말/꼬리말 lines and the 그림 파일.
fn extra_values(header: &[String; 3], footer: &[String; 3], picture: &str) -> presets::Values {
    let mut values = presets::Values::new();
    for (part, lines) in [("header", header), ("footer", footer)] {
        for (side, line) in SIDES.iter().zip(lines) {
            presets::put(&mut values, &format!("{part}.{side}"), line);
        }
    }
    if !picture.is_empty() {
        presets::put(&mut values, "picture.file", picture);
    }
    values
}

/// A set's 머리말 or 꼬리말 lines; `None` unless it has all three.
fn saved_lines(values: &presets::Values, part: &str) -> Option<[String; 3]> {
    let line = |side: &str| presets::value(values, &format!("{part}.{side}")).map(str::to_owned);
    Some([line(SIDES[0])?, line(SIDES[1])?, line(SIDES[2])?])
}

/// The dialog's values for 구성's 추가하기.
fn capture_values(window: HWND, state: &State) -> presets::Values {
    let mut values = presets::capture(window, &KEPT, &effect_pressed(state));
    values.extend(extra_values(&state.header.borrow(), &state.footer.borrow(), &get_text(window, PICTURE_PATH)));
    values
}

/// Fills the dialog with a chosen set, as a person would set each control.
fn restore_values(window: HWND, state: &State, values: &presets::Values) {
    presets::restore(window, values, &KEPT, &effect_pressed(state));
    for (part, cell, list) in [("header", &state.header, HEADER_LIST), ("footer", &state.footer, FOOTER_LIST)] {
        if let Some(lines) = saved_lines(values, part) {
            show_lines(window, list, &lines);
            *cell.borrow_mut() = lines;
        }
    }
    if let Some(path) = presets::value(values, "picture.file") {
        set_text(window, PICTURE_PATH, path);
    }
    enable_dependants(window);
}

fn number(window: HWND, id: u16, range: std::ops::RangeInclusive<i32>) -> Option<i32> {
    get_text(window, id).trim().trim_end_matches(['%', '°']).trim().parse::<i32>().ok().filter(|value| range.contains(value))
}

/// 확장 and 워터마크 as chosen.
fn read_extras(window: HWND, state: &State) -> Result<PrintExtras, &'static str> {
    let behind = checked(window, 1532);
    let watermark = if checked(window, PICTURE_ON) {
        let path = get_text(window, PICTURE_PATH);
        if path.trim().is_empty() {
            return Err("그림 워터마크로 쓸 그림 파일을 고르세요.");
        }
        Some(Watermark::Picture {
            source: path.into(), width: 0, height: 0, bgra: Vec::new(),
            fill: hd::combo_selection(window, PICTURE_FILL).unwrap_or(0).min(PICTURE_FILLS.len() - 1),
            effect: if state.effect.get() == 3 { 0 } else { state.effect.get() },
            brightness: number(window, 1510, -100..=100).ok_or("밝기에 -100~100 사이의 수를 입력하세요.")?,
            contrast: number(window, 1512, -100..=100).ok_or("대비에 -100~100 사이의 수를 입력하세요.")?,
            transparency: number(window, 1514, 0..=100).ok_or("투명도에 0~100 사이의 수를 입력하세요.")? as u8,
            washed: checked(window, 1515),
            behind,
        })
    } else if checked(window, TEXT_ON) {
        let text = get_text(window, 1473);
        if text.trim().is_empty() {
            return Err("글자 워터마크로 찍을 글자를 입력하세요.");
        }
        let size = get_text(window, 1520).trim().trim_end_matches("pt").trim().parse::<f32>().ok()
            .filter(|size| (1.0..=500.0).contains(size)).ok_or("글자 크기에 1~500 사이의 수를 입력하세요.")?;
        Some(Watermark::Text {
            text,
            font: state.fonts[hd::combo_selection(window, 1518).unwrap_or(0).min(state.fonts.len() - 1)].clone(),
            size_pt: size,
            colour: WATERMARK_COLOURS[hd::combo_selection(window, 1522).unwrap_or(0).min(WATERMARK_COLOURS.len() - 1)].1,
            angle: number(window, 1524, -360..=360).ok_or("각도에 -360~360 사이의 수를 입력하세요.")?,
            transparency: number(window, 1527, 0..=100).ok_or("투명도에 0~100 사이의 수를 입력하세요.")? as u8,
            washed: checked(window, 1525),
            behind,
        })
    } else {
        None
    };
    Ok(PrintExtras {
        toner_saving: checked(window, SAVING),
        booklet: checked(window, BOOKLET),
        split: checked(window, SPLIT),
        skip_blank: checked(window, SKIP_BLANK),
        chunk: if checked(window, CHUNK) { CHUNK_PAGES } else { 0 },
        omit: [(1446_u16, 1_u8), (1447, 2), (1448, 4), (1450, 8)].iter().filter(|(id, _)| !checked(window, *id)).map(|(_, flag)| flag).sum(),
        field_guides: checked(window, 1449),
        memos: checked(window, 1452),
        memo_text: checked(window, 1453),
        proofs: checked(window, 1451),
        linked: checked(window, LINKED),
        header: checked(window, HEADER_ON).then(|| state.header.borrow().clone()),
        footer: checked(window, FOOTER_ON).then(|| state.footer.borrow().clone()),
        paper_frame: checked(window, FRAME),
        binder: hd::combo_selection(window, BINDER).unwrap_or(0).min(BINDER_CHOICES.len() - 1),
        mark_scale: if checked(window, PICTURE_ON) { number(window, PICTURE_SCALE, 1..=1000).ok_or("크기에 1~1000 사이의 수를 입력하세요.")? as u16 } else { 100 },
        mark_in_body: checked(window, 1530),
        watermark,
        ..PrintExtras::default()
    })
}

fn chosen_pages(window: HWND, state: &State) -> Result<Range<u32>, &'static str> {
    let (count, current) = (state.page_count, state.current);
    if checked(window, CURRENT) {
        Ok(current..current + 1)
    } else if let (true, Some(pages)) = (checked(window, SELECTED), selected_pages(state.page_count)) {
        Ok(pages)
    } else if let (true, Some(section)) = (checked(window, SECTION), &state.section) {
        Ok(section.clone())
    } else if checked(window, TO_CURRENT) {
        Ok(0..current + 1)
    } else if checked(window, FROM_CURRENT) {
        Ok(current..count)
    } else if checked(window, SOME) {
        parse_range(&typed_range(window)?, count).ok_or("일부분에 문서에 있는 쪽 번호나 연속된 범위를 입력하세요. 예) 3-7")
    } else {
        Ok(0..count)
    }
}

fn accept(window: HWND, state: &State) {
    if state.mark_only {
        match read_extras(window, state) {
            Ok(extras) => {
                crate::print_watermark::keep(&extras);
                MARK_CHANGED.set(true);
                let _ = unsafe { EndDialog(window, PRINT as isize) };
            }
            Err(message) => warn(window, message),
        }
        return;
    }
    // 일부분 with separate pages ("1,3,5-7") or 사용자가 입력한 순서대로: the span they lie in and
    // which of its pages to print, in order.
    let typed = match typed_range(window) {
        Ok(typed) => typed,
        Err(message) => return warn(window, message),
    };
    let listed = checked(window, SOME) && (typed.contains(',') || checked(window, USER_ORDER));
    let (pages, page_list) = if listed {
        let Some(list) = parse_list(&typed, state.page_count, checked(window, USER_ORDER)) else {
            return warn(window, "일부분에 문서에 있는 쪽 번호나 범위를 쉼표로 나누어 입력하세요. 예) 1,3,5-7");
        };
        let low = list.iter().copied().min().unwrap_or(0);
        let high = list.iter().copied().max().unwrap_or(0);
        (low..high + 1, Some(list.into_iter().map(|page| page - low).collect::<Vec<_>>()))
    } else {
        match chosen_pages(window, state) {
            Ok(pages) => (pages, None),
            Err(message) => return warn(window, message),
        }
    };
    let Some(index) = state.selected.get() else { return };
    let Some(mut mode) = state.device_mode.borrow().clone() else {
        return warn(window, "선택한 프린터의 설정을 읽을 수 없습니다.");
    };
    let Some(copies) = get_text(window, COPIES).trim().parse::<u16>().ok().filter(|copies| (1..=9999).contains(copies)) else {
        return warn(window, "매수에 1~9999 사이의 수를 입력하세요.");
    };
    set_copies(&mut mode, copies, checked(window, COLLATE));
    if let Some(paper) = hd::combo_selection(window, PAPER).and_then(|chosen| chosen.checked_sub(1)).and_then(|chosen| state.papers.borrow().get(chosen).map(|(number, _)| *number)) {
        crate::print_dialog::set_paper(&mut mode, paper);
    }
    let layout = if !checked(window, NUP) {
        NUpMode::One
    } else if hd::combo_selection(window, NUP_COUNT) == Some(1) {
        NUpMode::Four
    } else {
        NUpMode::Two
    };
    let parity = match hd::combo_selection(window, PARITY) {
        Some(1) => PageParity::Odd,
        Some(2) => PageParity::Even,
        _ => PageParity::All,
    };
    let order = PageOrder { parity, reverse: checked(window, REVERSE) };
    let mut extras = match read_extras(window, state) {
        Ok(extras) => extras,
        Err(message) => return warn(window, message),
    };
    crate::print_watermark::keep(&extras);
    extras.page_list = page_list;
    let to_file = checked(window, TO_FILE);
    let (Some(across), Some(down)) = (number(window, ACROSS, 10..=400), number(window, DOWN, 10..=400)) else {
        return warn(window, "확대/축소에 10~400 사이의 수를 입력하세요.");
    };
    let scale = if checked(window, BASIC) && hd::combo_selection(window, BASIC_KIND) == Some(1) {
        // 공급 용지에 맞추어
        PrintScale::Fit
    } else if (across, down) == (100, 100) {
        PrintScale::ActualSize
    } else {
        PrintScale::Percent { across: across as u16, down: down as u16 }
    };
    let result = printer_settings(&state.printers[index], mode, pages, state.page_count)
        .map(|settings| PrintChoice::Print { settings, order, mode: layout, extras, to_file, scale });
    *state.result.borrow_mut() = Some(result);
    let _ = unsafe { EndDialog(window, PRINT as isize) };
}

fn tile_under_cursor(window: HWND, state: &State) -> Option<usize> {
    let strip = item(window, PRINTERS)?;
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.ok()?;
    let _ = unsafe { ScreenToClient(strip, &mut point) };
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let index = (point.x / (TILE * dpi / 96)) as usize;
    (point.x >= 0 && index < state.printers.len()).then_some(index)
}

/// Printer tiles: a simple printer drawing over the printer's name, the chosen one shaded.
fn draw_printers(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let shade = CreateSolidBrush(COLORREF(0x00E5_E5E5));
        let ink = CreatePen(PS_SOLID, s(1).max(1), COLORREF(0x0050_5050));
        let accent = CreatePen(PS_SOLID, s(1).max(1), COLORREF(0x00EA_9314));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x0022_2222));
        let old_pen = SelectObject(hdc, HGDIOBJ(ink.0));
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        if state.printers.is_empty() {
            let mut text: Vec<u16> = "설치된 프린터가 없습니다.".encode_utf16().collect();
            let mut area = RECT { top: rect.top + s(36), ..rect };
            DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_WORDBREAK);
        }
        for (index, name) in state.printers.iter().enumerate() {
            let left = rect.left + index as i32 * s(TILE);
            if left >= rect.right {
                break;
            }
            if state.selected.get() == Some(index) {
                FillRect(hdc, &RECT { left, top: rect.top, right: left + s(TILE), bottom: rect.bottom }, shade);
            }
            // Printer: paper tray, body and output slot.
            let cx = left + s(TILE) / 2;
            SelectObject(hdc, HGDIOBJ(ink.0));
            let _ = Rectangle(hdc, cx - s(7), rect.top + s(8), cx + s(7), rect.top + s(16));
            let _ = Rectangle(hdc, cx - s(12), rect.top + s(16), cx + s(12), rect.top + s(28));
            let _ = MoveToEx(hdc, cx - s(7), rect.top + s(24), None);
            let _ = LineTo(hdc, cx + s(7), rect.top + s(24));
            SelectObject(hdc, HGDIOBJ(accent.0));
            let _ = MoveToEx(hdc, cx + s(6), rect.top + s(31), None);
            let _ = LineTo(hdc, cx + s(14), rect.top + s(31));
            let mut text: Vec<u16> = name.encode_utf16().collect();
            let mut area = RECT { left: left + s(4), top: rect.top + s(40), right: left + s(TILE) - s(4), bottom: rect.bottom };
            DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_WORDBREAK);
        }
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        let _ = DeleteObject(HGDIOBJ(shade.0));
        let _ = DeleteObject(HGDIOBJ(ink.0));
        let _ = DeleteObject(HGDIOBJ(accent.0));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            initialize(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let draw = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw.CtlID as u16 == PRINTERS {
            draw_printers(window, draw, state);
            return 1;
        }
        if (PICTURE_EFFECTS..PICTURE_EFFECTS + 4).contains(&(draw.CtlID as u16)) {
            draw_effect(draw, state);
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
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get() && !state.mark_only) {
                state.tab.set(tab);
                show_tab(window, tab);
            }
            1
        }
        WM_COMMAND => {
            let id = word.0 as u16;
            let code = (word.0 >> 16) as u16;
            match (id, code) {
                (CANCEL, 0) => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                }
                // 대화 상자 설정: a chosen set fills the dialog; 구성 saves what it shows.
                (presets::COMBO, 1) => {
                    if let Some(values) = presets::chosen(window, PRESETS) {
                        restore_values(window, state, &values);
                    }
                }
                (presets::CONFIGURE, 0) => presets::configure(window, PRESETS, &capture_values(window, state)),
                (PRINT, 0) => accept(window, state),
                (PREVIEW, 0) => {
                    // 미리 보기 shows what this dialog adds to the pages.
                    match read_extras(window, state) {
                        Ok(extras) => {
                            crate::print_watermark::keep(&extras);
                            crate::print_watermark::offer_preview(extras);
                        }
                        Err(message) => {
                            warn(window, message);
                            return 1;
                        }
                    }
                    *state.result.borrow_mut() = Some(Ok(PrintChoice::Preview));
                    let _ = unsafe { EndDialog(window, PREVIEW as isize) };
                }
                (SETUP, 0) => {
                    if let Some(index) = state.selected.get() {
                        let current = state.device_mode.borrow().clone();
                        match printer_device_mode(window, &state.printers[index], current.as_deref(), true) {
                            Ok(Some(mode)) => *state.device_mode.borrow_mut() = Some(mode),
                            Ok(None) => {}
                            Err(error) => warn(window, &error.to_string()),
                        }
                    }
                }
                (PRINTERS, 0) => {
                    if let Some(index) = tile_under_cursor(window, state) {
                        choose_printer(window, state, index);
                    }
                }
                (ADVANCED, 0) => {
                    // 고급 선택: the ticked pages become 일부분, in page order.
                    let typed = get_text(window, RANGE);
                    let chosen = parse_list(&typed, state.page_count, false).unwrap_or_default();
                    if let Some(pages) = crate::print_page_picker::choose(window, state.page_count, &chosen) {
                        set_text(window, RANGE, &crate::print_page_picker::range_text(&pages));
                        let _ = unsafe { CheckRadioButton(window, i32::from(ALL), i32::from(SOME), i32::from(SOME)) };
                        // 현재 구역 and 선택한 쪽만 sit outside that id run.
                        for other in [SECTION, SELECTED] {
                            let _ = unsafe { CheckDlgButton(window, i32::from(other), windows::Win32::UI::Controls::BST_UNCHECKED) };
                        }
                        let _ = unsafe { CheckDlgButton(window, i32::from(USER_ORDER), windows::Win32::UI::Controls::BST_UNCHECKED) };
                    }
                }
                // Typing a range chooses 일부분, as in Hangul.
                (RANGE, 0x0300) if !get_text(window, RANGE).is_empty() => {
                    let _ = unsafe { CheckRadioButton(window, i32::from(ALL), i32::from(SOME), i32::from(SOME)) };
                    // 현재 구역 and 선택한 쪽만 sit outside that id run.
                    for other in [SECTION, SELECTED] {
                        let _ = unsafe { CheckDlgButton(window, i32::from(other), windows::Win32::UI::Controls::BST_UNCHECKED) };
                    }
                }
                (BASIC | SPLIT | NUP | BOOKLET, 0) => {
                    enable(window, NUP_COUNT, checked(window, NUP));
                    enable(window, BASIC_KIND, checked(window, BASIC));
                }
                // 가로 세로 같은 비율 유지 keeps 세로 the same as 가로.
                (ACROSS, 0x0300) if checked(window, SAME_RATIO) => {
                    let across = get_text(window, ACROSS);
                    if get_text(window, DOWN) != across {
                        set_text(window, DOWN, &across);
                    }
                }
                (SAME_RATIO, 0) => enable(window, DOWN, !checked(window, SAME_RATIO)),
                (HEADER_EDIT, 0) => edit_lines(window, "인쇄용 머리말", &state.header, HEADER_LIST),
                (FOOTER_EDIT, 0) => edit_lines(window, "인쇄용 꼬리말", &state.footer, FOOTER_LIST),
                (WATERMARK_NONE | PICTURE_ON | TEXT_ON, 0) => {
                    // 그림 and 글자 rows sit between the radios, so they are kept to one choice here.
                    let _ = unsafe { CheckRadioButton(window, i32::from(WATERMARK_NONE), i32::from(TEXT_ON), i32::from(id)) };
                    enable_watermark(window);
                }
                (PICTURE_BROWSE, 0) => {
                    if let Ok(Some(path)) = crate::image_file_dialog::open_picture(window) {
                        set_text(window, PICTURE_PATH, &path.to_string_lossy());
                    }
                }
                (id, 0) if (PICTURE_EFFECTS..PICTURE_EFFECTS + 4).contains(&id) => {
                    state.effect.set((id - PICTURE_EFFECTS) as u8);
                    show_effect(window, state);
                }
                _ => return 0,
            }
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ranges_are_one_based_inclusive_and_inside_the_document() {
        assert_eq!(parse_range("3-7", 10), Some(2..7));
        assert_eq!(parse_range(" 4 ", 10), Some(3..4));
        assert_eq!(parse_range("2 - 2", 2), Some(1..2));
        for invalid in ["", "0", "5-3", "1-11", "1,3", "a", "-2"] {
            assert_eq!(parse_range(invalid, 10), None, "{invalid}");
        }
    }

    #[test]
    fn printed_numbers_become_page_places() {
        // Pages print 1, then 7, 8, 9 after 새 번호; the second section starts again at 1.
        let printed = [1, 7, 8, 9, 1, 2];
        assert_eq!(printed_to_places("8", &printed).as_deref(), Some("3"));
        assert_eq!(printed_to_places("7-9", &printed).as_deref(), Some("2-4"));
        assert_eq!(printed_to_places(" 9 , 2", &printed).as_deref(), Some("4,6"));
        assert_eq!(printed_to_places("1", &printed).as_deref(), Some("1"));
        for missing in ["3", "5-7", "x", ""] {
            assert_eq!(printed_to_places(missing, &printed), None, "{missing:?}");
        }
    }

    #[test]
    fn page_lists_keep_the_typed_order_only_when_asked() {
        assert_eq!(parse_list("5,1-3,2", 10, false), Some(vec![0, 1, 2, 4]));
        assert_eq!(parse_list("5,1-3,2", 10, true), Some(vec![4, 0, 1, 2, 1]));
        assert_eq!(parse_list("3, 9", 10, true), Some(vec![2, 8]));
        for invalid in ["", "1,,2", "1,11", "0", "a,1"] {
            assert_eq!(parse_list(invalid, 10, false), None, "{invalid}");
        }
    }

    /// Hangul 2024's 인쇄 (12-08 accessibility dump): 대화 상자 설정 list at 94, 729 and 구성 at
    /// 446, 729 (46 x 24) in client units, below the tabs' frame.
    #[test]
    fn settings_row_sits_where_hanguls_does() {
        let find = |id: u16| CONTROLS.iter().find(|control| control.id == id).unwrap();
        assert_eq!(find(presets::CONFIGURE).rect, [446, 729, 46, 23]);
        let list = find(presets::COMBO).rect;
        assert_eq!((list[0], list[1], list[0] + list[2]), (95, 729, 438));
        assert!(!CONTROLS.iter().any(|control| control.id == 1414), "the old greyed list is gone");
    }

    #[test]
    fn settings_keep_the_print_choices_in_the_order_a_person_sets_them() {
        crate::dialog_presets::tests::assert_kept(&KEPT, &CONTROLS);
        let at = |id: u16| KEPT.iter().position(|(kept, _)| *kept == id).unwrap_or_else(|| panic!("{id} kept"));
        for range in [ALL, CURRENT, TO_CURRENT, FROM_CURRENT, SOME, RANGE, SECTION, SELECTED, LINKED, USER_ORDER, BY_NUMBER, PICTURE_PATH] {
            assert!(!KEPT.iter().any(|(id, _)| *id == range), "{range} belongs to the document or is kept beside the controls");
        }
        assert!(at(NUP) < at(NUP_COUNT) && at(BASIC) < at(BASIC_KIND), "the method enables its list");
        assert!(at(SAME_RATIO) < at(ACROSS) && at(ACROSS) < at(DOWN), "같은 비율 fills 세로 from 가로");
        for id in [PICTURE_FILL, 1534, 1510, 1515, 1529, 1532] {
            assert!(at(PICTURE_ON) < at(id), "{id} is enabled by 그림 워터마크");
        }
        for id in [1473_u16, 1518, 1520, 1527, 1530, 1533] {
            assert!(at(TEXT_ON) < at(id), "{id} is enabled by 글자 워터마크");
        }
    }

    #[test]
    fn header_footer_lines_and_the_picture_are_kept_beside_the_controls() {
        let header = ["&f".to_owned(), String::new(), "&d".to_owned()];
        let footer = [String::new(), "- &p -".to_owned(), "a\tb".to_owned()];
        let values = extra_values(&header, &footer, "C:\\그림\\로고.png");
        let saved = presets::parse(&presets::format(&[("print".to_owned(), presets::Preset { name: "보고서".into(), values })]));
        let values = &saved[0].1.values;
        assert_eq!(saved_lines(values, "header"), Some(header));
        assert_eq!(saved_lines(values, "footer"), Some(footer));
        assert_eq!(presets::value(values, "picture.file"), Some("C:\\그림\\로고.png"));
        assert!(presets::value(&extra_values(&Default::default(), &Default::default(), ""), "picture.file").is_none());
        let partial: presets::Values = vec![("header.left".into(), "x".into())];
        assert_eq!(saved_lines(&partial, "header"), None, "a hand-edited set missing a side leaves the lines alone");
    }

    #[test]
    fn rejects_a_missing_owner() {
        assert!(matches!(hangul_print(HWND::default(), 3, 0, None), Err(PrintDialogError::InvalidRequest)));
    }
}
