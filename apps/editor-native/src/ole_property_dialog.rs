//! Hangul 2024's 개체 속성 for an OLE object: 기본, 여백/캡션 and 선 tabs, laid out from Hangul's
//! own (670x715, measured through UI Automation). 개체 회전, 기울이기, 본문 위치 and the 가로/세로
//! 정렬 stay greyed as Hangul greys the rotation for OLE; 한 줄로 입력 stays greyed.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SW_HIDE, SW_SHOW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};
use jueony_editor_native::OleFrame;

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// 기본
const WIDTH_KIND: u16 = 3401;
const WIDTH: u16 = 3402;
const HEIGHT_KIND: u16 = 3404;
const HEIGHT: u16 = 3405;
const SIZE_PROTECT: u16 = 3406;
const TREAT: u16 = 3408;
/// 어울림, 자리 차지, 글 앞으로, 글 뒤로.
const WRAP: [u16; 4] = [3410, 3411, 3412, 3413];
const HORZ_REL: u16 = 3417;
const HORZ_OFFSET: u16 = 3421;
const VERT_REL: u16 = 3423;
const VERT_OFFSET: u16 = 3427;
const LIMIT: u16 = 3428;
const OVERLAP: u16 = 3429;
const KEEP: u16 = 3430;
const NUMBERING: u16 = 3437;
const LOCKED: u16 = 3438;
const DESCRIPTION: u16 = 3439;
const BASIC_TAB: std::ops::RangeInclusive<u16> = 3400..=3449;
// 여백/캡션: 왼쪽, 오른쪽, 위쪽, 아래쪽.
const MARGINS: [u16; 4] = [3452, 3454, 3456, 3458];
const MARGIN_TAB: std::ops::RangeInclusive<u16> = 3450..=3479;
/// 캡션 없음, then 왼쪽 위, 위, 오른쪽 위, 왼쪽 가운데, 오른쪽 가운데, 왼쪽 아래, 아래, 오른쪽 아래.
const CAPTIONS: [u16; 9] = [3462, 3463, 3464, 3465, 3466, 3467, 3468, 3469, 3470];
const CAPTION_WIDTH: u16 = 3472;
const CAPTION_GAP: u16 = 3474;
const CAPTION_FULL: u16 = 3475;
const LINE_TAB: std::ops::RangeInclusive<u16> = 3480..=3499;
// 선
const LINE_COLOUR: u16 = 3484;
const LINE_COLOUR_TEXT: u16 = 3485;
const LINE_KIND: u16 = 3486;
const LINE_WIDTH: u16 = 3488;
/// 종류, in the order of the line style codes.
const LINE_KINDS: [&str; 12] = ["선 없음", "실선", "점선", "파선", "일점 쇄선", "이점 쇄선", "긴 파선", "원형 점선", "이중선", "가는선-굵은선", "굵은선-가는선", "삼중선"];

const HORZ_RELS: [&str; 4] = ["종이", "쪽", "단", "문단"];
const VERT_RELS: [&str; 3] = ["종이", "쪽", "문단"];
const NUMBERINGS: [&str; 4] = ["없음", "그림", "표", "수식"];

static LAYOUT: Layout = Layout {
    width: 668,
    height: 684,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 16, y: 11, labels: &["기본", "여백/캡션", "선"] }, Decor::Frame([15, 40, 549, 619])],
};

static CONTROLS: [Control; 77] = [
    c(OK, Kind::DefaultButton, [576, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [576, 45, 80, 28], "취소"),
    // 기본: 크기
    c(3400, Kind::Section, [29, 51, 521, 16], "크기"),
    c(3403, Kind::Label, [44, 76, 22, 24], "너비"),
    c(WIDTH_KIND, Kind::Combo, [72, 76, 150, 160], ""),
    field(WIDTH, [228, 79, 105, 18], "mm"),
    c(3407, Kind::Label, [44, 106, 22, 24], "높이"),
    c(HEIGHT_KIND, Kind::Combo, [72, 106, 150, 160], ""),
    field(HEIGHT, [228, 109, 105, 18], "mm"),
    c(SIZE_PROTECT, Kind::Check, [44, 136, 120, 18], "크기 고정(&S)"),
    // 위치
    c(3409, Kind::Section, [29, 160, 521, 16], "위치"),
    c(TREAT, Kind::Check, [44, 185, 140, 18], "글자처럼 취급(&C)"),
    c(3414, Kind::Label, [44, 209, 90, 24], "본문과의 배치"),
    c(WRAP[0], Kind::Radio, [44, 239, 76, 24], "어울림(&R)"),
    c(WRAP[1], Kind::Radio, [122, 239, 84, 24], "자리 차지(&F)"),
    c(WRAP[2], Kind::Radio, [208, 239, 84, 24], "글 앞으로(&O)"),
    c(WRAP[3], Kind::Radio, [294, 239, 76, 24], "글 뒤로(&T)"),
    off(3415, Kind::Label, [372, 239, 56, 24], "본문 위치"),
    off(3416, Kind::Combo, [430, 239, 91, 160], ""),
    c(3418, Kind::Label, [44, 289, 22, 24], "가로"),
    c(HORZ_REL, Kind::Combo, [72, 289, 91, 160], ""),
    c(3419, Kind::Label, [169, 289, 11, 24], "의"),
    off(3420, Kind::Combo, [186, 289, 91, 160], ""),
    c(3422, Kind::Label, [283, 289, 26, 24], "기준"),
    field(HORZ_OFFSET, [313, 292, 105, 18], "mm"),
    c(3424, Kind::Label, [44, 319, 22, 24], "세로"),
    c(VERT_REL, Kind::Combo, [72, 319, 91, 160], ""),
    c(3425, Kind::Label, [169, 319, 11, 24], "의"),
    off(3426, Kind::Combo, [186, 319, 91, 160], ""),
    c(3431, Kind::Label, [283, 319, 26, 24], "기준"),
    field(VERT_OFFSET, [313, 322, 105, 18], "mm"),
    c(LIMIT, Kind::Check, [44, 353, 200, 18], "쪽 영역 안으로 제한(&B)"),
    c(OVERLAP, Kind::Check, [44, 377, 200, 18], "서로 겹침 허용(&L)"),
    c(KEEP, Kind::Check, [44, 401, 320, 18], "개체와 조판 부호를 항상 같은 쪽에 놓기(&A)"),
    // 개체 회전, 기울이기: greyed for OLE, as in Hangul.
    c(3432, Kind::Section, [29, 425, 254, 16], "개체 회전"),
    off(3433, Kind::Label, [44, 450, 40, 24], "회전각"),
    c(3434, Kind::Section, [297, 425, 253, 16], "기울이기"),
    off(3435, Kind::Label, [312, 450, 22, 24], "가로"),
    off(3436, Kind::Label, [312, 480, 22, 24], "세로"),
    // 기타
    c(3440, Kind::Section, [29, 510, 521, 16], "기타"),
    c(3441, Kind::Label, [44, 535, 50, 24], "번호 종류"),
    c(NUMBERING, Kind::Combo, [97, 535, 91, 160], ""),
    c(LOCKED, Kind::Check, [44, 565, 140, 18], "개체 보호하기(&K)"),
    c(DESCRIPTION, Kind::Button, [300, 535, 100, 24], "개체 설명문(&X)..."),
    // 여백/캡션
    c(3450, Kind::Section, [29, 51, 521, 16], "바깥 여백"),
    c(3451, Kind::Label, [44, 76, 40, 24], "왼쪽"),
    field(MARGINS[0], [92, 79, 91, 18], "mm"),
    c(3453, Kind::Label, [44, 106, 44, 24], "오른쪽"),
    field(MARGINS[1], [92, 109, 91, 18], "mm"),
    c(3455, Kind::Label, [214, 76, 40, 24], "위쪽"),
    field(MARGINS[2], [262, 79, 91, 18], "mm"),
    c(3457, Kind::Label, [214, 106, 44, 24], "아래쪽"),
    field(MARGINS[3], [262, 109, 91, 18], "mm"),
    c(3460, Kind::Section, [29, 136, 521, 16], "캡션"),
    c(CAPTIONS[1], Kind::Radio, [44, 161, 52, 44], "왼쪽 위"),
    c(CAPTIONS[2], Kind::Radio, [96, 161, 48, 44], "위(&U)"),
    c(CAPTIONS[3], Kind::Radio, [146, 161, 60, 44], "오른쪽 위"),
    c(CAPTIONS[4], Kind::Radio, [44, 211, 52, 44], "왼쪽"),
    c(CAPTIONS[0], Kind::Radio, [96, 211, 48, 44], "없음(&C)"),
    c(CAPTIONS[5], Kind::Radio, [146, 211, 60, 44], "오른쪽"),
    c(CAPTIONS[6], Kind::Radio, [44, 261, 52, 44], "왼쪽 아래"),
    c(CAPTIONS[7], Kind::Radio, [96, 261, 48, 44], "아래(&M)"),
    c(CAPTIONS[8], Kind::Radio, [146, 261, 60, 44], "오른쪽 아래"),
    c(3471, Kind::Label, [216, 161, 60, 24], "크기"),
    field(CAPTION_WIDTH, [290, 164, 105, 18], "mm"),
    c(3473, Kind::Label, [216, 191, 74, 24], "개체와의 간격"),
    field(CAPTION_GAP, [290, 194, 105, 18], "mm"),
    c(CAPTION_FULL, Kind::Check, [216, 225, 200, 18], "여백 부분까지 너비 확대(&W)"),
    off(3476, Kind::Check, [216, 249, 160, 18], "한 줄로 입력(&O)"),
    // 선
    c(3480, Kind::Section, [29, 51, 521, 16], "선"),
    c(3481, Kind::Label, [44, 76, 22, 24], "색"),
    c(LINE_COLOUR, Kind::Button, [72, 76, 91, 24], "색(&C)..."),
    c(LINE_COLOUR_TEXT, Kind::Label, [170, 76, 70, 24], ""),
    c(3482, Kind::Label, [246, 76, 30, 24], "종류"),
    c(LINE_KIND, Kind::Combo, [280, 76, 140, 240], ""),
    c(3487, Kind::Label, [44, 106, 22, 24], "굵기"),
    field(LINE_WIDTH, [72, 109, 91, 18], "mm"),
];

struct State {
    frame: OleFrame,
    line_colour: Cell<[u8; 3]>,
    description: RefCell<String>,
    tab: Cell<usize>,
    chosen: RefCell<Option<OleFrame>>,
    status: RefCell<String>,
}

/// Shows 개체 속성 for an OLE object; the edited frame when 설정 closes it.
pub(crate) fn edit(owner: HWND, frame: OleFrame) -> Option<OleFrame> {
    let state = State {
        description: RefCell::new(frame.description.clone()),
        line_colour: Cell::new(frame.line_color),
        frame, tab: Cell::new(0), chosen: RefCell::new(None), status: RefCell::new(String::new()),
    };
    let template = hd::template("개체 속성", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
}

/// HWP units (1/7200 inch) as millimetres with two decimals, as Hangul shows lengths.
pub(crate) fn mm_text(units: i64) -> String {
    format!("{:.2}", units as f64 * 25.4 / 7200.0)
}

/// The original value when `typed` still reads as it was shown, else the typed length.
pub(crate) fn kept_or_read(typed: &str, original: i64, minimum: i64, maximum: i64) -> Option<i64> {
    if typed.trim() == mm_text(original) {
        return Some(original);
    }
    hwp_units(typed, minimum, maximum)
}

/// A typed length in millimetres back to HWP units; `minimum` and `maximum` in HWP units.
pub(crate) fn hwp_units(text: &str, minimum: i64, maximum: i64) -> Option<i64> {
    let millimetres: f64 = text.trim().trim_end_matches("mm").trim().parse().ok()?;
    // Hangul 2024's 개체 속성 drops the fraction of a unit (12-24): 30 mm is 8503, 60 mm 17007.
    let exact = millimetres * 7200.0 / 25.4;
    let units = (exact.abs() + 1e-6).floor().copysign(exact);
    (units.is_finite() && units >= minimum as f64 && units <= maximum as f64).then_some(units as i64)
}

/// A colour as Hangul's colour fields name it in hex.
fn colour_text([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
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

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in [BASIC_TAB, MARGIN_TAB, LINE_TAB].into_iter().enumerate() {
        for id in ids {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(window), None, true) };
}

/// 글자처럼 취급 turns the placement controls off, as in Hangul.
fn enable_placement(window: HWND, treat: bool) {
    let ids = WRAP.iter().copied().chain([HORZ_REL, HORZ_OFFSET, VERT_REL, VERT_OFFSET, LIMIT, OVERLAP, KEEP]);
    for id in ids {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, !treat) };
        }
    }
}

fn fill(window: HWND, frame: &OleFrame) {
    hd::fill_combo(window, WIDTH_KIND, &["고정 값"], 0);
    hd::fill_combo(window, HEIGHT_KIND, &["고정 값"], 0);
    set_text(window, WIDTH, &mm_text(i64::from(frame.width)));
    set_text(window, HEIGHT, &mm_text(i64::from(frame.height)));
    check(window, SIZE_PROTECT, frame.size_protect);
    check(window, TREAT, frame.treat_as_char);
    let wrap = WRAP[usize::from(frame.wrap.min(3))];
    let _ = unsafe { CheckRadioButton(window, i32::from(WRAP[0]), i32::from(WRAP[3]), i32::from(wrap)) };
    hd::fill_combo(window, HORZ_REL, &HORZ_RELS, usize::from(frame.horz_rel.min(3)));
    hd::fill_combo(window, VERT_REL, &VERT_RELS, usize::from(frame.vert_rel.min(2)));
    set_text(window, HORZ_OFFSET, &mm_text(i64::from(frame.horz_offset)));
    set_text(window, VERT_OFFSET, &mm_text(i64::from(frame.vert_offset)));
    check(window, LIMIT, frame.limit_to_page);
    check(window, OVERLAP, frame.allow_overlap);
    check(window, KEEP, frame.keep_with_anchor);
    hd::fill_combo(window, NUMBERING, &NUMBERINGS, usize::from(frame.numbering.min(3)));
    check(window, LOCKED, frame.locked);
    for (id, side) in MARGINS.into_iter().zip(frame.margin) {
        set_text(window, id, &mm_text(i64::from(side)));
    }
    let caption = CAPTIONS[usize::from(frame.caption.min(8))];
    let _ = unsafe { CheckRadioButton(window, i32::from(CAPTIONS[0]), i32::from(CAPTIONS[8]), i32::from(caption)) };
    set_text(window, CAPTION_WIDTH, &mm_text(i64::from(frame.caption_width)));
    set_text(window, CAPTION_GAP, &mm_text(i64::from(frame.caption_gap)));
    check(window, CAPTION_FULL, frame.caption_full_width);
    hd::fill_combo(window, LINE_KIND, &LINE_KINDS, usize::from(frame.line_kind.min(11)));
    set_text(window, LINE_WIDTH, &mm_text(i64::from(frame.line_width)));
    set_text(window, LINE_COLOUR_TEXT, &colour_text(frame.line_color));
    enable_placement(window, frame.treat_as_char);
}

/// The frame the controls show, or the id of the first field that doesn't read.
fn read(window: HWND, state: &State) -> Result<OleFrame, u16> {
    let frame = &state.frame;
    // A field left as it was shown keeps its exact value; two decimals of a millimetre would round it.
    let length = |id: u16, original: i64, minimum: i64, maximum: i64| kept_or_read(&text(window, id), original, minimum, maximum).ok_or(id);
    let width = length(WIDTH, i64::from(frame.width), 28, 2_000_000)? as u32;
    let height = length(HEIGHT, i64::from(frame.height), 28, 2_000_000)? as u32;
    let horz_offset = length(HORZ_OFFSET, i64::from(frame.horz_offset), -2_000_000, 2_000_000)? as i32;
    let vert_offset = length(VERT_OFFSET, i64::from(frame.vert_offset), -2_000_000, 2_000_000)? as i32;
    let mut margin = [0_i16; 4];
    for ((slot, id), original) in margin.iter_mut().zip(MARGINS).zip(frame.margin) {
        *slot = length(id, i64::from(original), 0, i64::from(i16::MAX))? as i16;
    }
    let line_width = length(LINE_WIDTH, i64::from(frame.line_width), 0, 7200)? as i32;
    let caption_width = length(CAPTION_WIDTH, i64::from(frame.caption_width), 0, 2_000_000)? as u32;
    let caption_gap = length(CAPTION_GAP, i64::from(frame.caption_gap), 0, i64::from(i16::MAX))? as i16;
    let wrap = WRAP.iter().position(|&id| checked(window, id)).unwrap_or(0) as u8;
    Ok(OleFrame {
        width, height,
        size_protect: checked(window, SIZE_PROTECT),
        treat_as_char: checked(window, TREAT),
        wrap,
        horz_rel: hd::combo_selection(window, HORZ_REL).unwrap_or(usize::from(state.frame.horz_rel)) as u8,
        horz_offset,
        vert_rel: hd::combo_selection(window, VERT_REL).unwrap_or(usize::from(state.frame.vert_rel)) as u8,
        vert_offset,
        limit_to_page: checked(window, LIMIT),
        allow_overlap: checked(window, OVERLAP),
        keep_with_anchor: checked(window, KEEP),
        locked: checked(window, LOCKED),
        numbering: hd::combo_selection(window, NUMBERING).unwrap_or(usize::from(state.frame.numbering)) as u8,
        description: state.description.borrow().clone(),
        margin,
        line_color: state.line_colour.get(),
        line_width,
        line_kind: hd::combo_selection(window, LINE_KIND).unwrap_or(usize::from(state.frame.line_kind)) as u8,
        caption: CAPTIONS.iter().position(|&id| checked(window, id)).unwrap_or(usize::from(state.frame.caption)) as u8,
        caption_width,
        caption_gap,
        caption_full_width: checked(window, CAPTION_FULL),
    })
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 0 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        fill(window, &state.frame);
        hd::set_active_tab(window, 0);
        show_tab(window, 0);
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
                show_tab(window, tab);
            }
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
            }
            (TREAT, 0) => enable_placement(window, checked(window, TREAT)),
            (LINE_COLOUR, 0) => {
                if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(LINE_COLOUR)) } {
                    let mut rect = windows::Win32::Foundation::RECT::default();
                    if unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(button, &mut rect) }.is_ok() {
                        let anchor = windows::Win32::Foundation::POINT { x: rect.left, y: rect.bottom };
                        if let Some(colour) = crate::color_palette::pick_colour(window, anchor) {
                            state.line_colour.set(colour);
                            set_text(window, LINE_COLOUR_TEXT, &colour_text(colour));
                        }
                    }
                }
            }
            (DESCRIPTION, 0) => {
                let current = state.description.borrow().clone();
                if let Ok(Some(edited)) = crate::story_dialog::edit_single_line(window, "개체 설명문", "설명", &current) {
                    *state.description.borrow_mut() = edited;
                }
            }
            (OK, 0) => match read(window, state) {
                Ok(frame) => {
                    *state.chosen.borrow_mut() = Some(frame);
                    let _ = unsafe { EndDialog(window, OK as isize) };
                }
                Err(id) => {
                    *state.status.borrow_mut() = "0 이상의 알맞은 길이를 mm로 입력하세요.".to_owned();
                    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(control)) };
                    }
                }
            },
            _ => return 0,
        },
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_belongs_to_one_tab_or_the_buttons() {
        let tabs = [BASIC_TAB, MARGIN_TAB, LINE_TAB];
        for control in CONTROLS.iter() {
            let pages = tabs.iter().filter(|tab| tab.contains(&control.id)).count();
            assert!(pages == 1 || matches!(control.id, OK | CANCEL), "{} sits on {pages} tabs", control.id);
        }
        let mut ids: Vec<u16> = CONTROLS.iter().map(|control| control.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), CONTROLS.len(), "ids are unique");
        assert!(CONTROLS.iter().all(|control| control.rect[0] + control.rect[2] <= LAYOUT.width));
    }

    #[test]
    fn lengths_read_back_as_typed() {
        assert_eq!(mm_text(7200), "25.40");
        assert_eq!(hwp_units("25.40", 0, 100_000), Some(7200));
        assert_eq!(hwp_units("25.4 mm", 0, 100_000), Some(7200));
        assert_eq!(hwp_units("-1", 0, 100), None, "below the minimum");
        assert_eq!(hwp_units("넓게", 0, 100), None);
        assert_eq!(hwp_units(&mm_text(-1800), -10_000, 10_000), Some(-1800), "offsets may be negative");
        assert_eq!(kept_or_read(&mm_text(1200), 1200, 0, 10_000), Some(1200), "an untouched field keeps its exact units");
        assert_eq!(kept_or_read("5", 1200, 0, 10_000), Some(1417), "a typed one reads the new length");
    }
}
