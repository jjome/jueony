//! 셀 테두리/배경: 각 셀마다 적용 (L) and 하나의 셀처럼 적용 (B), with the 테두리, 배경 (C) and 대각선
//! tabs. Only what was changed in the dialog is applied; the rest of each cell stays as it is.

use std::cell::{Cell, RefCell};

use jueony_editor_native::TableGradient;
use jueony_editor_native::cell_looks::{CellDiagonal, CellFill, CellLook, CellsState, TableBorder};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, FillRect, FrameRect, HGDIOBJ, InvalidateRect, LineTo, MoveToEx, PS_SOLID, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, DRAWITEMSTRUCT, IsDlgButtonChecked, ODS_DISABLED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IDCANCEL, IDOK,
    LB_ADDSTRING, LB_GETCURSEL, LB_SETCURSEL, MB_ICONWARNING, MessageBoxW, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};
use crate::page_border_dialog::{LINE_KINDS, LINE_WIDTHS};
use crate::table_property_dialog::{FIRST_GRADIENT, GRAD_PRESETS, PICTURE_MODES, apply_preset, preset_of};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const TABS: [&str; 3] = ["테두리", "배경", "대각선"];
// 테두리
const KIND: u16 = 4402;
const WIDTH: u16 = 4404;
const COLOUR: u16 = 4406;
const AT_ONCE: u16 = 4407;
const SIDES: u16 = 4410;
/// The buttons around the preview, each with the lines it puts on (왼쪽, 오른쪽, 위, 아래, 안쪽
/// 가로, 안쪽 세로).
const SIDE_BUTTONS: [(u16, &[usize]); 9] = [
    (4411, &[2]), (4412, &[3]), (4413, &[0]), (4414, &[1]), (4415, &[4]), (4416, &[5]), (4417, &[0, 1, 2, 3, 4, 5]), (4418, &[0, 1, 2, 3]),
    (4419, &[4, 5]),
];
// 배경
const FILL_NONE: u16 = 4605;
const FILL_COLOUR: u16 = 4606;
const FACE: u16 = 4608;
const PATTERN: u16 = 4610;
const PATTERN_KIND: u16 = 4612;
const FILL_GRADIENT: u16 = 4613;
const GRAD_START: u16 = 4615;
const GRAD_END: u16 = 4617;
const GRAD_PRESET: u16 = 4619;
const GRAD_SHAPES: [(u16, u8); 4] = [(4620, 1), (4621, 2), (4622, 4), (4623, 3)];
const GRAD_CENTER_X: u16 = 4625;
const GRAD_CENTER_Y: u16 = 4627;
const GRAD_ANGLE: u16 = 4629;
const GRAD_BLUR: u16 = 4631;
const GRAD_BLUR_CENTER: u16 = 4633;
const FILL_PICTURE: u16 = 4634;
const PICTURE_FILE: u16 = 4636;
const PICTURE_PICK: u16 = 4637;
const PICTURE_MODE: u16 = 4640;
const NO_FACE: u16 = 4641;
const PATTERNS: [&str; 7] = ["없음", "가로줄", "세로줄", "역대각선", "대각선", "십자", "격자"];
// 대각선
const D_KIND: u16 = 4802;
const D_WIDTH: u16 = 4804;
const D_COLOUR: u16 = 4806;
const D_DOWN: u16 = 4810;
const D_UP: u16 = 4820;
const D_CENTRE: u16 = 4830;
const D_PREVIEW: u16 = 4840;
/// The tiles of the ＼ and ／ rows from the left, by the kinds of [`CellDiagonal`]: none, straight,
/// the fans from the upper corner, the ones from the lower corner, and bent.
const D_KINDS: [u8; 9] = [0, 1, 3, 4, 5, 6, 7, 8, 2];
// Every tab
const SCOPE: u16 = 5001;
const SCOPE_LABEL: u16 = 5000;

static LAYOUT: Layout = Layout {
    width: 555,
    height: 610,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 14, labels: &TABS }, Decor::Frame([16, 40, 436, 520])],
};

const fn spin(id: u16, x: i32, y: i32) -> Control {
    c(id + SPIN, Kind::Spin, [x, y, 15, 25], "")
}

const fn tile(id: u16, index: i32, y: i32, name: &'static str) -> Control {
    c(id + index as u16, Kind::OwnerButton, [44 + index * 42, y, 36, 28], name)
}

static CONTROLS: [Control; 103] = [
    c(SET, Kind::DefaultButton, [463, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [463, 45, 80, 28], "취소"),
    c(SCOPE_LABEL, Kind::Label, [32, 570, 50, 24], "적용 범위"),
    c(SCOPE, Kind::Combo, [85, 570, 150, 24], ""),
    // 테두리
    c(4400, Kind::Section, [29, 54, 407, 16], "테두리"),
    c(4401, Kind::Label, [44, 79, 22, 24], "종류"),
    c(KIND, Kind::Combo, [72, 79, 127, 24], ""),
    c(4403, Kind::Label, [44, 109, 22, 24], "굵기"),
    c(WIDTH, Kind::Combo, [72, 109, 127, 24], ""),
    c(4405, Kind::Label, [44, 139, 14, 24], "색"),
    c(COLOUR, Kind::OwnerButton, [72, 139, 127, 24], "색(&C)"),
    c(AT_ONCE, Kind::Check, [44, 173, 140, 18], "선 모양 바로 적용(&I)"),
    c(4408, Kind::Section, [29, 203, 407, 16], "미리 보기"),
    c(SIDES, Kind::OwnerStatic, [80, 228, 260, 200], ""),
    c(4411, Kind::Button, [350, 228, 72, 24], "위"),
    c(4412, Kind::Button, [350, 256, 72, 24], "아래"),
    c(4413, Kind::Button, [350, 284, 72, 24], "왼쪽"),
    c(4414, Kind::Button, [350, 312, 72, 24], "오른쪽"),
    c(4415, Kind::Button, [350, 340, 72, 24], "안쪽 가로"),
    c(4416, Kind::Button, [350, 368, 72, 24], "안쪽 세로"),
    c(4417, Kind::Button, [80, 438, 80, 26], "모두(&A)"),
    c(4418, Kind::Button, [170, 438, 80, 26], "바깥쪽(&O)"),
    c(4419, Kind::Button, [260, 438, 80, 26], "안쪽(&S)"),
    c(4420, Kind::Label, [44, 478, 380, 24], "선을 고르고 방향 단추를 누르세요. 한 번 더 누르면 그 선을 없앱니다."),
    // 배경
    c(4604, Kind::Section, [29, 54, 407, 16], "채우기"),
    c(FILL_NONE, Kind::Radio, [44, 79, 120, 18], "색 채우기 없음(&V)"),
    c(FILL_COLOUR, Kind::Radio, [44, 103, 50, 18], "색(&O)"),
    c(FILL_GRADIENT, Kind::Radio, [44, 187, 100, 18], "그러데이션(&R)"),
    c(FILL_PICTURE, Kind::Radio, [44, 400, 60, 18], "그림(&B)"),
    c(4607, Kind::Label, [64, 124, 40, 24], "면 색"),
    c(FACE, Kind::OwnerButton, [109, 124, 90, 24], "면 색"),
    c(NO_FACE, Kind::Check, [220, 127, 100, 18], "면 색 없음"),
    c(4609, Kind::Label, [64, 154, 40, 24], "무늬 색"),
    c(PATTERN, Kind::OwnerButton, [109, 154, 90, 24], "무늬 색"),
    c(4611, Kind::Label, [220, 154, 50, 24], "무늬 모양"),
    c(PATTERN_KIND, Kind::Combo, [275, 154, 90, 24], ""),
    c(4614, Kind::Label, [64, 208, 40, 24], "시작 색"),
    c(GRAD_START, Kind::OwnerButton, [109, 208, 90, 24], "시작 색"),
    c(4616, Kind::Label, [220, 208, 30, 24], "끝 색"),
    c(GRAD_END, Kind::OwnerButton, [255, 208, 90, 24], "끝 색"),
    c(4618, Kind::Label, [64, 238, 26, 24], "유형"),
    c(GRAD_PRESET, Kind::List, [93, 238, 105, 146], ""),
    c(4620, Kind::OwnerButton, [204, 280, 30, 30], "줄무늬"),
    c(4621, Kind::OwnerButton, [240, 280, 30, 30], "원형"),
    c(4622, Kind::OwnerButton, [204, 315, 30, 30], "사각형"),
    c(4623, Kind::OwnerButton, [240, 315, 30, 30], "원뿔"),
    c(4624, Kind::Label, [275, 238, 50, 24], "가로 중심"),
    field(GRAD_CENTER_X, [332, 241, 50, 18], "%"),
    spin(GRAD_CENTER_X, 409, 237),
    c(4626, Kind::Label, [275, 268, 50, 24], "세로 중심"),
    field(GRAD_CENTER_Y, [332, 271, 50, 18], "%"),
    spin(GRAD_CENTER_Y, 409, 267),
    c(4628, Kind::Label, [275, 298, 50, 24], "기울임"),
    field(GRAD_ANGLE, [332, 301, 50, 18], ""),
    spin(GRAD_ANGLE, 409, 297),
    c(4630, Kind::Label, [275, 328, 50, 24], "번짐 정도"),
    field(GRAD_BLUR, [332, 331, 50, 18], ""),
    spin(GRAD_BLUR, 409, 327),
    c(4632, Kind::Label, [275, 358, 50, 24], "번짐 중심"),
    field(GRAD_BLUR_CENTER, [332, 361, 50, 18], ""),
    spin(GRAD_BLUR_CENTER, 409, 357),
    c(4635, Kind::Label, [64, 424, 56, 24], "그림 파일"),
    c(PICTURE_FILE, Kind::Label, [128, 427, 250, 20], ""),
    c(PICTURE_PICK, Kind::Button, [385, 424, 30, 24], "..."),
    c(4639, Kind::Label, [64, 454, 60, 24], "채우기 유형"),
    c(PICTURE_MODE, Kind::Combo, [128, 454, 200, 24], ""),
    // 대각선
    c(4800, Kind::Section, [29, 54, 407, 16], "대각선"),
    c(4801, Kind::Label, [44, 79, 22, 24], "종류"),
    c(D_KIND, Kind::Combo, [72, 79, 127, 24], ""),
    c(4803, Kind::Label, [44, 109, 22, 24], "굵기"),
    c(D_WIDTH, Kind::Combo, [72, 109, 127, 24], ""),
    c(4805, Kind::Label, [44, 139, 14, 24], "색"),
    c(D_COLOUR, Kind::OwnerButton, [72, 139, 127, 24], "색(&C)"),
    c(4807, Kind::Section, [29, 175, 407, 16], "＼ 대각선"),
    tile(D_DOWN, 0, 196, "＼ 대각선 없애기"),
    tile(D_DOWN, 1, 196, "＼ 곧은 선"),
    tile(D_DOWN, 2, 196, "＼ 부채꼴, 왼쪽 위에서 아래쪽으로"),
    tile(D_DOWN, 3, 196, "＼ 부채꼴, 왼쪽 위에서 오른쪽으로"),
    tile(D_DOWN, 4, 196, "＼ 부채꼴, 왼쪽 위에서 양쪽으로"),
    tile(D_DOWN, 5, 196, "＼ 부채꼴, 오른쪽 아래에서 위쪽으로"),
    tile(D_DOWN, 6, 196, "＼ 부채꼴, 오른쪽 아래에서 왼쪽으로"),
    tile(D_DOWN, 7, 196, "＼ 부채꼴, 오른쪽 아래에서 양쪽으로"),
    tile(D_DOWN, 8, 196, "＼ 꺾은 선"),
    c(4808, Kind::Section, [29, 231, 407, 16], "／ 대각선"),
    tile(D_UP, 0, 252, "／ 대각선 없애기"),
    tile(D_UP, 1, 252, "／ 곧은 선"),
    tile(D_UP, 2, 252, "／ 부채꼴, 오른쪽 위에서 아래쪽으로"),
    tile(D_UP, 3, 252, "／ 부채꼴, 오른쪽 위에서 왼쪽으로"),
    tile(D_UP, 4, 252, "／ 부채꼴, 오른쪽 위에서 양쪽으로"),
    tile(D_UP, 5, 252, "／ 부채꼴, 왼쪽 아래에서 위쪽으로"),
    tile(D_UP, 6, 252, "／ 부채꼴, 왼쪽 아래에서 오른쪽으로"),
    tile(D_UP, 7, 252, "／ 부채꼴, 왼쪽 아래에서 양쪽으로"),
    tile(D_UP, 8, 252, "／ 꺾은 선"),
    c(4809, Kind::Section, [29, 287, 407, 16], "＋ 중심선"),
    tile(D_CENTRE, 0, 308, "중심선 없애기"),
    tile(D_CENTRE, 1, 308, "가로 중심선"),
    tile(D_CENTRE, 2, 308, "세로 중심선"),
    tile(D_CENTRE, 3, 308, "가로세로 중심선"),
    c(4834, Kind::Section, [29, 343, 407, 16], "미리 보기"),
    c(D_PREVIEW, Kind::OwnerStatic, [44, 366, 240, 144], ""),
    c(4835, Kind::Label, [300, 366, 130, 24], "부채꼴 선은 합친 셀"),
    c(4836, Kind::Label, [300, 388, 130, 24], "옆의 셀이 나뉜 자리"),
    c(4837, Kind::Label, [300, 410, 130, 24], "마다 그어집니다."),
];

fn tab_of(id: u16) -> Option<usize> {
    (4400..5000).contains(&id).then(|| usize::from((id - 4400) / 200))
}

/// What 설정 chose: the changed parts, and whether they go to every cell of the table (모든 셀).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) look: CellLook,
    pub(crate) all: bool,
}

struct State {
    each: bool,
    block: bool,
    /// Whether the cells have edges between them that the dialog can draw on.
    inner: bool,
    tab: Cell<usize>,
    /// The lines shown, and the ones the dialog changed.
    shown: Cell<[TableBorder; 6]>,
    changed: Cell<[bool; 6]>,
    colour: Cell<[u8; 3]>,
    face: Cell<[u8; 3]>,
    pattern: Cell<[u8; 3]>,
    gradient_start: Cell<[u8; 3]>,
    gradient_end: Cell<[u8; 3]>,
    gradient_kind: Cell<u8>,
    had_picture: bool,
    picture: RefCell<Option<Vec<u8>>>,
    fill_changed: Cell<bool>,
    diagonal_colour: Cell<[u8; 3]>,
    /// The kinds of ＼, ／ and 중심선 shown as chosen.
    diagonals: Cell<[u8; 3]>,
    diagonal_changed: Cell<bool>,
    filling: Cell<bool>,
    start: CellLook,
    result: RefCell<Option<Choice>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

/// Shows 셀 테두리/배경 for cells in `current`, on `tab` (0 테두리, 1 배경, 2 대각선); `each` is 각
/// 셀마다 적용 and `block` whether an F5 cell block is chosen.
pub(crate) fn edit(owner: HWND, current: &CellsState, each: bool, block: bool, tab: usize) -> Option<Choice> {
    let look = current.look.clone();
    let gradient = match &look.fill {
        Some(CellFill::Gradient(gradient)) => TableGradient::from(*gradient),
        _ => FIRST_GRADIENT,
    };
    let (face, pattern) = match &look.fill {
        Some(CellFill::Colour { face, pattern }) => (*face, *pattern),
        _ => (None, None),
    };
    let state = State {
        each, block,
        inner: !each && current.several,
        tab: Cell::new(tab.min(TABS.len() - 1)),
        shown: Cell::new(look.lines.map(Option::unwrap_or_default)),
        changed: Cell::new([false; 6]),
        colour: Cell::new(look.lines.iter().flatten().find(|line| line.kind != 0).map_or([0; 3], |line| line.color)),
        face: Cell::new(face.unwrap_or([255; 3])),
        pattern: Cell::new(pattern.map_or([0x99; 3], |(_, colour)| colour)),
        gradient_start: Cell::new(gradient.start),
        gradient_end: Cell::new(gradient.end),
        gradient_kind: Cell::new(gradient.kind),
        had_picture: matches!(look.fill, Some(CellFill::Picture { .. })),
        picture: RefCell::new(None),
        fill_changed: Cell::new(false),
        diagonal_colour: Cell::new(look.diagonal.map_or([0; 3], |diagonal| diagonal.line.color)),
        diagonals: Cell::new(look.diagonal.map_or([0; 3], |diagonal| [diagonal.back_slash, diagonal.slash, diagonal.centre])),
        diagonal_changed: Cell::new(false),
        filling: Cell::new(false),
        start: look,
        result: RefCell::new(None),
    };
    let template = hd::template("셀 테두리/배경", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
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

fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

/// What a tile of the 대각선 tab stands for: its row (＼, ／, 중심선) and kind.
fn diagonal_tile(id: u16) -> Option<(usize, u8)> {
    match id {
        D_DOWN..4819 => Some((0, D_KINDS[usize::from(id - D_DOWN)])),
        D_UP..4829 => Some((1, D_KINDS[usize::from(id - D_UP)])),
        D_CENTRE..4834 => Some((2, (id - D_CENTRE) as u8)),
        _ => None,
    }
}

/// The lines of `kind` in row `row` of the 대각선 tab in a box, a fan's as in a cell merged of two
/// rows and two columns.
fn diagonal_paths(row: usize, kind: u8, [left, top, right, bottom]: [i32; 4]) -> Vec<Vec<(i32, i32)>> {
    let (x, y) = ((left + right) / 2, (top + bottom) / 2);
    if row == 2 {
        let lines = [(1, vec![(left, y), (right, y)]), (2, vec![(x, top), (x, bottom)])];
        return lines.into_iter().filter(|(bit, _)| kind & bit != 0).map(|(_, line)| line).collect();
    }
    // ＼ goes down to the right, ／ down to the left.
    let (upper, lower) = if row == 0 { (left, right) } else { (right, left) };
    if kind == 0 {
        return Vec::new();
    }
    let bend = (f64::from(bottom - top) / 2.0 / 3.0_f64.sqrt()).round() as i32;
    if kind == 2 && bend * 2 < right - left {
        let inward = if upper < lower { bend } else { -bend };
        return vec![vec![(upper, top), (upper + inward, y), (lower - inward, y), (lower, bottom)]];
    }
    let mut paths = vec![vec![(upper, top), (lower, bottom)]];
    let (corner, across, beside) = if kind >= 6 { ((lower, bottom), top, upper) } else { ((upper, top), bottom, lower) };
    if matches!(kind, 3 | 5 | 6 | 8) {
        paths.push(vec![corner, (x, across)]);
    }
    if matches!(kind, 4 | 5 | 7 | 8) {
        paths.push(vec![corner, (beside, y)]);
    }
    paths
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = item(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn repaint(window: HWND, ids: &[u16]) {
    for id in ids {
        if let Some(control) = item(window, *id) {
            let _ = unsafe { InvalidateRect(Some(control), None, true) };
        }
    }
}

fn warn(window: HWND, message: &str) {
    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("셀 테두리/배경"), MB_ICONWARNING) };
}

fn pick_under(window: HWND, id: u16) -> Option<[u8; 3]> {
    let button = item(window, id)?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(button, &mut rect) }.ok()?;
    crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom })
}

fn pen(window: HWND, state: &State) -> TableBorder {
    let kind = hd::combo_selection(window, KIND).map_or(1, |index| index.min(11) as u8);
    let width = hd::combo_selection(window, WIDTH).map_or(0, |index| index.min(15) as u8);
    TableBorder { kind, width, color: state.colour.get() }
}

fn put(window: HWND, state: &State, which: impl Iterator<Item = usize>, line: TableBorder) {
    let (mut shown, mut changed) = (state.shown.get(), state.changed.get());
    for side in which.filter(|side| state.inner || *side < 4) {
        shown[side] = line;
        changed[side] = true;
    }
    state.shown.set(shown);
    state.changed.set(changed);
    repaint(window, &[SIDES]);
}

/// A direction button: the chosen line goes on, or off again when all of them have it.
fn toggle(window: HWND, state: &State, sides: &[usize]) {
    let pen = pen(window, state);
    let shown = state.shown.get();
    let off = pen.kind == 0 || sides.iter().filter(|side| state.inner || **side < 4).all(|&side| shown[side] == pen);
    put(window, state, sides.iter().copied(), if off { TableBorder::default() } else { pen });
}

/// With 선 모양 바로 적용, a new 종류, 굵기 or 색 goes onto every line drawn already.
fn pen_changed(window: HWND, state: &State) {
    repaint(window, &[COLOUR]);
    if state.filling.get() || !checked(window, AT_ONCE) {
        return;
    }
    let shown = state.shown.get();
    let drawn: Vec<usize> = (0..6).filter(|&side| shown[side].kind != 0).collect();
    let pen = pen(window, state);
    put(window, state, drawn.into_iter(), if pen.kind == 0 { TableBorder::default() } else { pen });
}

fn number(window: HWND, id: u16, range: std::ops::RangeInclusive<i16>) -> Option<i16> {
    text(window, id).trim().trim_end_matches('%').trim().parse::<i16>().ok().filter(|value| range.contains(value))
}

fn gradient_in_fields(window: HWND, state: &State) -> Option<TableGradient> {
    Some(TableGradient {
        start: state.gradient_start.get(),
        end: state.gradient_end.get(),
        kind: state.gradient_kind.get(),
        center_x: number(window, GRAD_CENTER_X, 0..=100)?,
        center_y: number(window, GRAD_CENTER_Y, 0..=100)?,
        angle: number(window, GRAD_ANGLE, 0..=359)?,
        blur: number(window, GRAD_BLUR, 0..=255)?,
        blur_center: number(window, GRAD_BLUR_CENTER, 0..=100)? as u8,
    })
}

fn show_gradient_fields(window: HWND, shown: &TableGradient) {
    for (id, value) in [(GRAD_CENTER_X, shown.center_x), (GRAD_CENTER_Y, shown.center_y), (GRAD_ANGLE, shown.angle), (GRAD_BLUR, shown.blur),
        (GRAD_BLUR_CENTER, i16::from(shown.blur_center))]
    {
        set_text(window, id, &value.to_string());
    }
}

fn enable_fill(window: HWND) {
    let colour = checked(window, FILL_COLOUR);
    for id in [4607, FACE, NO_FACE, 4609, PATTERN, 4611, PATTERN_KIND] {
        enable(window, id, colour);
    }
    let gradient = checked(window, FILL_GRADIENT);
    for id in [4614, GRAD_START, 4616, GRAD_END, 4618, GRAD_PRESET, 4620, 4621, 4622, 4623, 4624, 4626, 4628, 4630, 4632] {
        enable(window, id, gradient);
    }
    for id in [GRAD_CENTER_X, GRAD_CENTER_Y, GRAD_ANGLE, GRAD_BLUR, GRAD_BLUR_CENTER] {
        enable(window, id, gradient);
        enable(window, id + SPIN, gradient);
    }
    let picture = checked(window, FILL_PICTURE);
    for id in [4635, PICTURE_FILE, PICTURE_PICK, 4639, PICTURE_MODE] {
        enable(window, id, picture);
    }
}

/// The fill the 배경 tab shows; an error names what to fix.
fn read_fill(window: HWND, state: &State) -> Result<CellFill, &'static str> {
    Ok(if checked(window, FILL_COLOUR) {
        let kind = hd::combo_selection(window, PATTERN_KIND).map_or(0, |kind| kind.min(6) as u8);
        CellFill::Colour {
            face: (!checked(window, NO_FACE)).then(|| state.face.get()), pattern: (kind != 0).then(|| (kind, state.pattern.get())),
        }
    } else if checked(window, FILL_GRADIENT) {
        CellFill::Gradient(gradient_in_fields(window, state).ok_or("그러데이션의 중심·기울임·번짐 값을 확인하세요.")?.into())
    } else if checked(window, FILL_PICTURE) {
        let bytes = state.picture.borrow().clone();
        if bytes.is_none() && !state.had_picture {
            return Err("그림 파일을 고르세요.");
        }
        CellFill::Picture { bytes, mode: hd::combo_selection(window, PICTURE_MODE).map_or(5, |mode| mode.min(14) as u8) }
    } else {
        CellFill::None
    })
}

fn read_diagonal(window: HWND, state: &State) -> CellDiagonal {
    let [back_slash, slash, centre] = state.diagonals.get();
    let line = TableBorder {
        kind: hd::combo_selection(window, D_KIND).map_or(1, |index| (index + 1).min(11) as u8),
        width: hd::combo_selection(window, D_WIDTH).map_or(0, |index| index.min(15) as u8),
        color: state.diagonal_colour.get(),
    };
    let wanted = if centre != 0 {
        CellDiagonal { centre, line, ..CellDiagonal::default() }
    } else {
        CellDiagonal { back_slash, slash, centre: 0, line }
    };
    if (wanted.back_slash, wanted.slash, wanted.centre) == (0, 0, 0) { CellDiagonal::default() } else { wanted }
}

fn accept(window: HWND, state: &State) {
    let fill = if state.fill_changed.get() {
        match read_fill(window, state) {
            Ok(fill) => Some(fill),
            Err(message) => return warn(window, message),
        }
    } else {
        None
    };
    let (shown, changed) = (state.shown.get(), state.changed.get());
    let mut lines = [None; 6];
    for side in 0..6 {
        lines[side] = changed[side].then_some(shown[side]);
    }
    let look = CellLook { lines, fill, diagonal: state.diagonal_changed.get().then(|| read_diagonal(window, state)), each: state.each };
    let all = state.each && hd::combo_selection(window, SCOPE) == Some(usize::from(state.block));
    *state.result.borrow_mut() = Some(Choice { look, all });
    let _ = unsafe { EndDialog(window, SET as isize) };
}

fn fill_controls(window: HWND, state: &State) {
    state.filling.set(true);
    let first = state.shown.get().into_iter().find(|line| line.kind != 0).unwrap_or(TableBorder { kind: 1, width: 1, color: [0; 3] });
    hd::fill_combo(window, KIND, &LINE_KINDS, usize::from(first.kind.min(11)));
    hd::fill_combo(window, WIDTH, &LINE_WIDTHS, usize::from(first.width.min(15)));
    for id in [4415, 4416, 4419] {
        enable(window, id, state.inner);
    }
    let pattern = match &state.start.fill {
        Some(CellFill::Colour { pattern: Some((kind, _)), .. }) => usize::from(*kind),
        _ => 0,
    };
    hd::fill_combo(window, PATTERN_KIND, &PATTERNS, pattern);
    tick(window, NO_FACE, matches!(state.start.fill, Some(CellFill::Colour { face: None, .. })));
    let mode = match &state.start.fill {
        Some(CellFill::Picture { mode, .. }) => usize::from(*mode),
        _ => 5,
    };
    hd::fill_combo(window, PICTURE_MODE, &PICTURE_MODES, mode);
    set_text(window, PICTURE_FILE, if state.had_picture { "(문서에 들어 있는 그림)" } else { "" });
    let radio = match &state.start.fill {
        Some(CellFill::Colour { .. }) => FILL_COLOUR,
        Some(CellFill::Gradient(_)) => FILL_GRADIENT,
        Some(CellFill::Picture { .. }) => FILL_PICTURE,
        _ => FILL_NONE,
    };
    for id in [FILL_NONE, FILL_COLOUR, FILL_GRADIENT, FILL_PICTURE] {
        tick(window, id, id == radio && state.start.fill.is_some());
    }
    let gradient = match &state.start.fill {
        Some(CellFill::Gradient(gradient)) => TableGradient::from(*gradient),
        _ => FIRST_GRADIENT,
    };
    if let Some(list) = item(window, GRAD_PRESET) {
        for (name, _) in GRAD_PRESETS {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(preset_of(&gradient))), None) };
    }
    show_gradient_fields(window, &gradient);
    enable_fill(window);
    let diagonal = state.start.diagonal.unwrap_or_default();
    hd::fill_combo(window, D_KIND, &LINE_KINDS[1..], usize::from(diagonal.line.kind.clamp(1, 11) - 1));
    hd::fill_combo(window, D_WIDTH, &LINE_WIDTHS, usize::from(diagonal.line.width.min(15)));
    let scopes: &[&str] = if state.block { &["선택된 셀", "모든 셀"] } else { &["모든 셀", "현재 셀"] };
    // Without a cell block Hangul offers 모든 셀 only; Jueony starts on the caret's own cell.
    hd::fill_combo(window, SCOPE, scopes, usize::from(!state.block));
    state.filling.set(false);
}

fn show_tab(window: HWND, state: &State) {
    let tab = state.tab.get();
    for control in &CONTROLS {
        let show = match control.id {
            SCOPE | SCOPE_LABEL => state.each,
            id => match tab_of(id) {
                Some(page) => page == tab,
                None => continue,
            },
        };
        if let Some(handle) = item(window, control.id) {
            let _ = unsafe { ShowWindow(handle, if show { SW_SHOW } else { SW_HIDE }) };
        }
    }
    hd::set_active_tab(window, tab);
}

fn colour_ref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

fn clear(item: &DRAWITEMSTRUCT) {
    unsafe {
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(item.hDC, &item.rcItem, white);
        let _ = DeleteObject(HGDIOBJ(white.0));
        let edge = CreateSolidBrush(COLORREF(0x00D0_D0D0));
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

fn draw_sides(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    clear(item);
    let area = item.rcItem;
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    let inset = (16.0 * scale) as i32;
    let (left, top, right, bottom) = (area.left + inset, area.top + inset, area.right - inset, area.bottom - inset);
    let (x, y) = ((left + right) / 2, (top + bottom) / 2);
    let lines = state.shown.get();
    let side = |line: TableBorder| (line.kind, line.width, line.color);
    let draw = crate::paragraph_shape_dialog::draw_side;
    if state.inner {
        draw(item.hDC, (left, y), (right, y), side(lines[4]), scale);
        draw(item.hDC, (x, top), (x, bottom), side(lines[5]), scale);
    }
    draw(item.hDC, (left, top), (right, top), side(lines[2]), scale);
    draw(item.hDC, (left, bottom), (right, bottom), side(lines[3]), scale);
    draw(item.hDC, (left, top), (left, bottom), side(lines[0]), scale);
    draw(item.hDC, (right, top), (right, bottom), side(lines[1]), scale);
}

fn draw_diagonals(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    clear(item);
    let wanted = read_diagonal(window, state);
    let kinds = [wanted.back_slash, wanted.slash, wanted.centre];
    let paths = (0..3).flat_map(|row| diagonal_paths(row, kinds[row], inside(item, 12))).collect();
    draw_paths(item, paths, 1 + i32::from(wanted.line.width) / 4, wanted.line.color);
}

fn inside(item: &DRAWITEMSTRUCT, by: i32) -> [i32; 4] {
    [item.rcItem.left + by, item.rcItem.top + by, item.rcItem.right - by - 1, item.rcItem.bottom - by - 1]
}

fn draw_tile(item: &DRAWITEMSTRUCT, row: usize, kind: u8, chosen: bool) {
    clear(item);
    let [left, top, right, bottom] = inside(item, 5);
    unsafe {
        let edge = CreateSolidBrush(COLORREF(0x00C0_C0C0));
        FrameRect(item.hDC, &RECT { left, top, right: right + 1, bottom: bottom + 1 }, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        if chosen {
            let edge = CreateSolidBrush(COLORREF(0x00D7_7800));
            FrameRect(item.hDC, &item.rcItem, edge);
            let _ = DeleteObject(HGDIOBJ(edge.0));
        }
    }
    draw_paths(item, diagonal_paths(row, kind, [left, top, right, bottom]), 1, [40; 3]);
}

fn draw_paths(item: &DRAWITEMSTRUCT, paths: Vec<Vec<(i32, i32)>>, width: i32, colour: [u8; 3]) {
    unsafe {
        let pen = CreatePen(PS_SOLID, width, colour_ref(colour));
        let old = SelectObject(item.hDC, HGDIOBJ(pen.0));
        for path in paths {
            if let Some((&(x, y), rest)) = path.split_first() {
                let _ = MoveToEx(item.hDC, x, y, None);
                for &(x, y) in rest {
                    let _ = LineTo(item.hDC, x, y);
                }
            }
        }
        SelectObject(item.hDC, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

fn draw(window: HWND, item: &DRAWITEMSTRUCT, state: &State) -> bool {
    let id = item.CtlID as u16;
    let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
    match id {
        SIDES => draw_sides(window, item, state),
        D_PREVIEW => draw_diagonals(window, item, state),
        id if diagonal_tile(id).is_some() => {
            if let Some((row, kind)) = diagonal_tile(id) {
                draw_tile(item, row, kind, state.diagonals.get()[row] == kind);
            }
        }
        id if GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) => {
            clear(item);
            if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
                if !disabled && kind == state.gradient_kind.get() {
                    unsafe {
                        let edge = CreateSolidBrush(COLORREF(0x00D7_7800));
                        FrameRect(item.hDC, &item.rcItem, edge);
                        let _ = DeleteObject(HGDIOBJ(edge.0));
                    }
                }
                crate::table_property_dialog::draw_gradient_shape(item.hDC, item.rcItem, kind, disabled);
            }
        }
        COLOUR | FACE | PATTERN | GRAD_START | GRAD_END | D_COLOUR => {
            clear(item);
            let colour = match id {
                COLOUR => state.colour.get(),
                FACE => state.face.get(),
                PATTERN => state.pattern.get(),
                GRAD_START => state.gradient_start.get(),
                GRAD_END => state.gradient_end.get(),
                _ => state.diagonal_colour.get(),
            };
            let inner = RECT { left: item.rcItem.left + 3, top: item.rcItem.top + 3, right: item.rcItem.right - 3, bottom: item.rcItem.bottom - 3 };
            unsafe {
                let fill = CreateSolidBrush(colour_ref(if disabled { [225; 3] } else { colour }));
                FillRect(item.hDC, &inner, fill);
                let _ = DeleteObject(HGDIOBJ(fill.0));
            }
        }
        _ => return false,
    }
    true
}

fn choose_picture(window: HWND, state: &State) {
    let Ok(Some(path)) = crate::file_dialog::open_fill_picture(window) else { return };
    let picture = std::fs::read(&path).ok().filter(|bytes| {
        bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
    });
    let Some(bytes) = picture else {
        return set_text(window, PICTURE_FILE, "PNG나 JPEG 그림만 넣을 수 있습니다.");
    };
    *state.picture.borrow_mut() = Some(bytes);
    state.fill_changed.set(true);
    set_text(window, PICTURE_FILE, &path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()));
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            fill_controls(window, state);
            show_tab(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let drawn = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw(window, drawn, state) {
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
        if let Some(tab) = hd::tab_at(window, x, y) {
            state.tab.set(tab);
            show_tab(window, state);
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    match (id, code) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (SET, 0) => accept(window, state),
        (KIND | WIDTH, 1) => pen_changed(window, state),
        (COLOUR, 0) => {
            if let Some(colour) = pick_under(window, COLOUR) {
                state.colour.set(colour);
                pen_changed(window, state);
            }
        }
        (id, 0) if SIDE_BUTTONS.iter().any(|(button, _)| *button == id) => {
            if let Some((_, sides)) = SIDE_BUTTONS.iter().find(|(button, _)| *button == id) {
                toggle(window, state, sides);
            }
        }
        (FILL_NONE | FILL_COLOUR | FILL_GRADIENT | FILL_PICTURE, 0) => {
            for radio in [FILL_NONE, FILL_COLOUR, FILL_GRADIENT, FILL_PICTURE] {
                tick(window, radio, radio == id);
            }
            state.fill_changed.set(true);
            enable_fill(window);
        }
        (NO_FACE, 0) | (PATTERN_KIND | PICTURE_MODE, 1) => state.fill_changed.set(true),
        (FACE | PATTERN | GRAD_START | GRAD_END, 0) => {
            if let Some(colour) = pick_under(window, id) {
                match id {
                    FACE => {
                        state.face.set(colour);
                        tick(window, NO_FACE, false);
                    }
                    PATTERN => state.pattern.set(colour),
                    GRAD_START => state.gradient_start.set(colour),
                    _ => state.gradient_end.set(colour),
                }
                state.fill_changed.set(true);
                repaint(window, &[id]);
            }
        }
        (id, 0) if GRAD_SHAPES.iter().any(|(shape, _)| *shape == id) => {
            if let Some(&(_, kind)) = GRAD_SHAPES.iter().find(|(shape, _)| *shape == id) {
                state.gradient_kind.set(kind);
            }
            if let Some(list) = item(window, GRAD_PRESET) {
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(GRAD_PRESETS.len() - 1)), None) };
            }
            state.fill_changed.set(true);
            repaint(window, &GRAD_SHAPES.map(|(shape, _)| shape));
        }
        (GRAD_PRESET, 1) => {
            let Some(list) = item(window, GRAD_PRESET) else { return 0 };
            let Ok(index) = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0) else { return 0 };
            let base = gradient_in_fields(window, state).unwrap_or(FIRST_GRADIENT);
            if let Some(chosen) = apply_preset(index, TableGradient { start: state.gradient_start.get(), end: state.gradient_end.get(), ..base }) {
                state.gradient_kind.set(chosen.kind);
                state.gradient_start.set(chosen.start);
                state.gradient_end.set(chosen.end);
                show_gradient_fields(window, &chosen);
                repaint(window, &GRAD_SHAPES.map(|(shape, _)| shape));
                repaint(window, &[GRAD_START, GRAD_END]);
            }
            state.fill_changed.set(true);
        }
        // EN_CHANGE in the gradation's fields.
        (GRAD_CENTER_X | GRAD_CENTER_Y | GRAD_ANGLE | GRAD_BLUR | GRAD_BLUR_CENTER, 0x0300) => {
            if !state.filling.get() && checked(window, FILL_GRADIENT) {
                state.fill_changed.set(true);
            }
        }
        (PICTURE_PICK, 0) => choose_picture(window, state),
        (D_KIND | D_WIDTH, 1) => {
            state.diagonal_changed.set(true);
            repaint(window, &[D_PREVIEW]);
        }
        (D_COLOUR, 0) => {
            if let Some(colour) = pick_under(window, D_COLOUR) {
                state.diagonal_colour.set(colour);
                state.diagonal_changed.set(true);
                repaint(window, &[D_COLOUR, D_PREVIEW]);
            }
        }
        (id, 0) if diagonal_tile(id).is_some() => {
            let Some((row, kind)) = diagonal_tile(id) else { return 0 };
            let mut kinds = state.diagonals.get();
            kinds[row] = kind;
            // A 중심선 and diagonals take each other's place.
            if kind != 0 {
                match row {
                    2 => (kinds[0], kinds[1]) = (0, 0),
                    _ => kinds[2] = 0,
                }
            }
            state.diagonals.set(kinds);
            state.diagonal_changed.set(true);
            repaint(window, &[D_PREVIEW]);
            for control in CONTROLS.iter().filter(|control| diagonal_tile(control.id).is_some()) {
                repaint(window, &[control.id]);
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{CONTROLS, D_CENTRE, D_DOWN, D_UP, diagonal_paths, diagonal_tile};

    #[test]
    fn every_kind_of_diagonal_has_one_tile() {
        for (first, count, row) in [(D_DOWN, 9, 0), (D_UP, 9, 1), (D_CENTRE, 4, 2)] {
            let mut kinds: Vec<u8> = (first..first + count).map(|id| {
                assert!(CONTROLS.iter().any(|control| control.id == id));
                let (at, kind) = diagonal_tile(id).unwrap();
                assert_eq!(at, row);
                kind
            }).collect();
            kinds.sort_unstable();
            assert_eq!(kinds, (0..count as u8).collect::<Vec<_>>());
            assert_ne!(diagonal_tile(first + count).map(|(at, _)| at), Some(row));
        }
    }

    #[test]
    fn a_fan_leaves_the_corner_of_its_kind() {
        let area = [0, 0, 100, 60];
        assert!(diagonal_paths(0, 0, area).is_empty());
        assert_eq!(diagonal_paths(0, 5, area), [vec![(0, 0), (100, 60)], vec![(0, 0), (50, 60)], vec![(0, 0), (100, 30)]]);
        assert_eq!(diagonal_paths(0, 8, area), [vec![(0, 0), (100, 60)], vec![(100, 60), (50, 0)], vec![(100, 60), (0, 30)]]);
        assert_eq!(diagonal_paths(1, 3, area), [vec![(100, 0), (0, 60)], vec![(100, 0), (50, 60)]]);
        assert_eq!(diagonal_paths(1, 7, area), [vec![(100, 0), (0, 60)], vec![(0, 60), (100, 30)]]);
        assert_eq!(diagonal_paths(1, 2, area), [vec![(100, 0), (83, 30), (17, 30), (0, 60)]]);
        assert_eq!(diagonal_paths(2, 3, area).len(), 2);
    }
}
