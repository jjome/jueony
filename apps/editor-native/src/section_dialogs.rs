//! Small 쪽 메뉴 dialogs: 줄 번호 설정, 쪽 번호 넣기, 문서 끼워 넣기's choices and 라벨 용지 만들기.

use std::cell::RefCell;

use jueony_editor_native::{DocumentInsertOptions, LineNumberRestart, PageNumberText, SectionLineNumbers};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// HWPUNIT per millimetre.
const UNITS_PER_MM: f64 = 7200.0 / 25.4;

/// One open dialog: fills its controls, and reads them for 설정 (`false` keeps it open).
struct Running<'a> {
    layout: &'static Layout,
    fill: &'a dyn Fn(HWND),
    accept: &'a dyn Fn(HWND) -> bool,
}

fn run(owner: HWND, title: &str, layout: &'static Layout, fill: &dyn Fn(HWND), accept: &dyn Fn(HWND) -> bool) {
    let running = Running { layout, fill, accept };
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&raw const running) as isize),
        )
    };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let running = unsafe { &*(parameter.0 as *const Running) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, running.layout);
        (running.fill)(window);
        return 1;
    }
    let Some(running) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Running).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    let close = |code: u16| {
        let _ = unsafe { EndDialog(window, code as isize) };
        1
    };
    match message {
        WM_CLOSE => close(CANCEL),
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (CANCEL, 0) => close(CANCEL),
            (SET, 0) if (running.accept)(window) => close(SET),
            (SET, 0) => 1,
            _ => 0,
        },
        _ => 0,
    }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 128];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read]).trim().to_owned()
}

fn set_text(window: HWND, id: u16, value: &str) {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return };
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
}

fn number(window: HWND, id: u16) -> Option<f64> {
    text(window, id).trim_end_matches("mm").trim().parse::<f64>().ok().filter(|value| value.is_finite() && *value >= 0.0)
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { Default::default() }) };
}

const SHOW: u16 = 4100;
const START: u16 = 4101;
const DISTANCE: u16 = 4102;
const INTERVAL: u16 = 4103;
const RESTART: u16 = 4110;

static LINE_NUMBERS: Layout = Layout {
    width: 372, height: 262, controls: &LINE_NUMBER_CONTROLS, decor: &[Decor::Frame([16, 11, 254, 238])],
};

static LINE_NUMBER_CONTROLS: [Control; 19] = [
    c(SET, Kind::DefaultButton, [280, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [280, 45, 80, 28], "취소"),
    c(SHOW, Kind::Check, [32, 24, 160, 20], "줄 번호 표시(&L)"),
    c(0, Kind::Label, [32, 56, 100, 20], "시작 번호(&S)"),
    field(START, [138, 57, 70, 18], ""),
    c(START + SPIN, Kind::Spin, [214, 53, 15, 25], ""),
    c(0, Kind::Label, [32, 86, 100, 20], "본문과의 간격(&T)"),
    field(DISTANCE, [138, 87, 70, 18], ""),
    c(DISTANCE + SPIN, Kind::Spin, [214, 83, 15, 25], ""),
    c(0, Kind::Label, [233, 86, 28, 20], "mm"),
    c(0, Kind::Label, [32, 116, 100, 20], "번호 간격(&N)"),
    field(INTERVAL, [138, 117, 70, 18], ""),
    c(INTERVAL + SPIN, Kind::Spin, [214, 113, 15, 25], ""),
    c(0, Kind::Section, [32, 148, 222, 16], "매기기 방식"),
    c(RESTART, Kind::Radio, [42, 170, 210, 20], "쪽마다 새 번호 시작(&P)"),
    c(RESTART + 1, Kind::Radio, [42, 194, 210, 20], "구역마다 새 번호 시작(&E)"),
    c(RESTART + 2, Kind::Radio, [42, 218, 210, 20], "이전 번호에 이어서 매기기(&C)"),
    c(0, Kind::Label, [280, 90, 80, 20], ""),
    c(0, Kind::Label, [280, 110, 80, 20], ""),
];

/// 줄 번호 설정: the section's numbering as 설정 leaves it.
pub(crate) fn edit_line_numbers(owner: HWND, current: SectionLineNumbers) -> Option<SectionLineNumbers> {
    let chosen = RefCell::new(None);
    run(owner, "줄 번호 설정", &LINE_NUMBERS, &|window| {
        check(window, SHOW, current.enabled);
        set_text(window, START, &current.start.to_string());
        let distance = if current.distance == 0 && !current.enabled { 5.0 } else { f64::from(current.distance) / UNITS_PER_MM };
        set_text(window, DISTANCE, &format!("{distance:.1}"));
        set_text(window, INTERVAL, &current.interval.to_string());
        let at = RESTART + current.restart as u16 - 1;
        let _ = unsafe { CheckRadioButton(window, i32::from(RESTART), i32::from(RESTART + 2), i32::from(at)) };
    }, &|window| {
        let whole = |id| text(window, id).parse::<u16>().ok().filter(|value| *value > 0);
        let (Some(start), Some(interval), Some(distance)) = (whole(START), whole(INTERVAL), number(window, DISTANCE)) else { return false };
        let distance = (distance * UNITS_PER_MM).round();
        if distance > 14_173.0 {
            return false;
        }
        let restart = if checked(window, RESTART) { LineNumberRestart::Page }
            else if checked(window, RESTART + 1) { LineNumberRestart::Section }
            else { LineNumberRestart::Continue };
        *chosen.borrow_mut() = Some(SectionLineNumbers { enabled: checked(window, SHOW), restart, start, interval, distance: distance as u16 });
        true
    });
    chosen.into_inner()
}

const WHAT: u16 = 4200;
const SHAPE: u16 = 4210;

static PAGE_NUMBER: Layout = Layout {
    width: 332, height: 180, controls: &PAGE_NUMBER_CONTROLS, decor: &[Decor::Frame([16, 11, 214, 156])],
};

static PAGE_NUMBER_CONTROLS: [Control; 8] = [
    c(SET, Kind::DefaultButton, [240, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [240, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 182, 16], "넣을 내용"),
    c(WHAT, Kind::Radio, [42, 46, 160, 20], "현재 쪽 번호(&P)"),
    c(WHAT + 1, Kind::Radio, [42, 70, 160, 20], "전체 쪽수(&T)"),
    c(WHAT + 2, Kind::Radio, [42, 94, 170, 20], "현재 쪽/전체 쪽수(&B)"),
    c(0, Kind::Label, [32, 131, 62, 20], "번호 모양"),
    c(SHAPE, Kind::Combo, [98, 130, 116, 23], ""),
];

/// The 쪽 번호 모양 list and the number shape each one stands for in the files.
pub(crate) const NUMBER_SHAPES: [(&str, u8); 9] = [
    ("1,2,3", 0), ("①,②,③", 1), ("I,II,III", 2), ("i,ii,iii", 3), ("A,B,C", 4), ("a,b,c", 5),
    ("가,나,다", 8), ("ㄱ,ㄴ,ㄷ", 10), ("一,二,三", 13),
];

thread_local! {
    /// 쪽 번호 모양 for numbers put in next: an index of `NUMBER_SHAPES`.
    static SHAPE_CHOICE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The number shape 현재 쪽 번호 and 전체 쪽수 go in with.
pub(crate) fn number_shape() -> u8 {
    NUMBER_SHAPES[SHAPE_CHOICE.get().min(NUMBER_SHAPES.len() - 1)].1
}

/// 쪽 번호 넣기: what goes in and its number shape, which later insertions keep.
pub(crate) fn choose_page_number(owner: HWND) -> Option<(PageNumberText, u8)> {
    let chosen = RefCell::new(None);
    run(owner, "쪽 번호 넣기", &PAGE_NUMBER, &|window| {
        hd::fill_combo(window, SHAPE, &NUMBER_SHAPES.map(|(name, _)| name), SHAPE_CHOICE.get());
        let _ = unsafe { CheckRadioButton(window, i32::from(WHAT), i32::from(WHAT + 2), i32::from(WHAT)) };
    }, &|window| {
        let shape = hd::combo_selection(window, SHAPE).filter(|index| *index < NUMBER_SHAPES.len()).unwrap_or(0);
        SHAPE_CHOICE.set(shape);
        let what = if checked(window, WHAT + 1) { PageNumberText::Total }
            else if checked(window, WHAT + 2) { PageNumberText::CurrentOfTotal }
            else { PageNumberText::Current };
        *chosen.borrow_mut() = Some((what, NUMBER_SHAPES[shape].1));
        true
    });
    chosen.into_inner()
}

const KEEP: u16 = 4300;

static INSERT_DOCUMENT: Layout = Layout {
    width: 388, height: 168, controls: &INSERT_DOCUMENT_CONTROLS, decor: &[Decor::Frame([16, 11, 270, 144])],
};

static INSERT_DOCUMENT_CONTROLS: [Control; 7] = [
    c(SET, Kind::DefaultButton, [296, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [296, 45, 80, 28], "취소"),
    c(KEEP, Kind::Check, [32, 24, 244, 20], "스타일의 글자 모양 유지(&C)"),
    c(KEEP + 1, Kind::Check, [32, 48, 244, 20], "스타일의 문단 모양 유지(&P)"),
    c(KEEP + 2, Kind::Check, [32, 72, 244, 20], "스타일 유지(&S)"),
    c(KEEP + 3, Kind::Check, [32, 96, 244, 20], "쪽 모양 유지(&G)"),
    c(KEEP + 4, Kind::Check, [32, 120, 244, 20], "파일 이름으로 책갈피 넣기(&B)"),
];

thread_local! {
    static KEPT: std::cell::Cell<[bool; 5]> = const { std::cell::Cell::new([true, true, false, false, false]) };
}

/// 문서 끼워 넣기's choices for the file called `name`; they stay for the next file.
pub(crate) fn choose_insert_options(owner: HWND, name: &str) -> Option<DocumentInsertOptions> {
    let chosen = RefCell::new(None);
    run(owner, "문서 끼워 넣기", &INSERT_DOCUMENT, &|window| {
        for (index, on) in KEPT.get().into_iter().enumerate() {
            check(window, KEEP + index as u16, on);
        }
    }, &|window| {
        let kept: [bool; 5] = std::array::from_fn(|index| checked(window, KEEP + index as u16));
        KEPT.set(kept);
        *chosen.borrow_mut() = Some(DocumentInsertOptions {
            keep_characters: kept[0], keep_paragraphs: kept[1], keep_styles: kept[2], keep_pages: kept[3],
            bookmark: (kept[4] && !name.trim().is_empty()).then(|| name.trim().to_owned()),
        });
        true
    });
    chosen.into_inner()
}

const NAME: u16 = 4400;
const PAPER: u16 = 4401;
/// 위쪽, 왼쪽, 폭, 길이, 칸, 줄, 상/하, 좌/우.
const VALUE: u16 = 4410;

static LABEL_PAPER: Layout = Layout {
    width: 424, height: 308, controls: &LABEL_PAPER_CONTROLS, decor: &[Decor::Frame([16, 11, 306, 284])],
};

static LABEL_PAPER_CONTROLS: [Control; 34] = [
    c(SET, Kind::DefaultButton, [332, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [332, 45, 80, 28], "취소"),
    c(0, Kind::Label, [32, 26, 60, 20], "이름"),
    field(NAME, [104, 27, 200, 18], ""),
    c(0, Kind::Label, [32, 58, 66, 20], "용지 종류"),
    c(PAPER, Kind::Combo, [102, 56, 206, 23], ""),
    c(0, Kind::Section, [32, 90, 274, 16], "용지 여백 (mm)"),
    c(0, Kind::Label, [42, 112, 34, 20], "위쪽"),
    field(VALUE, [84, 113, 60, 18], ""),
    c(VALUE + SPIN, Kind::Spin, [150, 109, 15, 25], ""),
    c(0, Kind::Label, [178, 112, 34, 20], "왼쪽"),
    field(VALUE + 1, [220, 113, 60, 18], ""),
    c(VALUE + 1 + SPIN, Kind::Spin, [286, 109, 15, 25], ""),
    c(0, Kind::Section, [32, 140, 274, 16], "이름표 크기 (mm)"),
    c(0, Kind::Label, [42, 162, 34, 20], "폭"),
    field(VALUE + 2, [84, 163, 60, 18], ""),
    c(VALUE + 2 + SPIN, Kind::Spin, [150, 159, 15, 25], ""),
    c(0, Kind::Label, [178, 162, 34, 20], "길이"),
    field(VALUE + 3, [220, 163, 60, 18], ""),
    c(VALUE + 3 + SPIN, Kind::Spin, [286, 159, 15, 25], ""),
    c(0, Kind::Section, [32, 190, 274, 16], "이름표 개수"),
    c(0, Kind::Label, [42, 212, 34, 20], "칸"),
    field(VALUE + 4, [84, 213, 60, 18], ""),
    c(VALUE + 4 + SPIN, Kind::Spin, [150, 209, 15, 25], ""),
    c(0, Kind::Label, [178, 212, 34, 20], "줄"),
    field(VALUE + 5, [220, 213, 60, 18], ""),
    c(VALUE + 5 + SPIN, Kind::Spin, [286, 209, 15, 25], ""),
    c(0, Kind::Section, [32, 240, 274, 16], "이름표 여백 (mm)"),
    c(0, Kind::Label, [42, 262, 40, 20], "상/하"),
    field(VALUE + 6, [84, 263, 60, 18], ""),
    c(VALUE + 6 + SPIN, Kind::Spin, [150, 259, 15, 25], ""),
    c(0, Kind::Label, [178, 262, 40, 20], "좌/우"),
    field(VALUE + 7, [220, 263, 60, 18], ""),
    c(VALUE + 7 + SPIN, Kind::Spin, [286, 259, 15, 25], ""),
];

const LABEL_PAPERS: [(&str, (f32, f32)); 6] = [
    ("A4 [210×297 mm]", (210.0, 297.0)), ("레터 [216×279 mm]", (215.9, 279.4)), ("A5 [148×210 mm]", (148.0, 210.0)),
    ("B5 [182×257 mm]", (182.0, 257.0)), ("B4 [257×364 mm]", (257.0, 364.0)), ("A3 [297×420 mm]", (297.0, 420.0)),
];

/// 라벨 용지 만들기: a sheet of the user's own measures. It stays open while the labels do not
/// fit on the paper.
pub(crate) fn make_label_paper(owner: HWND) -> Option<(String, crate::label_dialog::Sheet)> {
    let chosen = RefCell::new(None);
    run(owner, "라벨 용지 만들기", &LABEL_PAPER, &|window| {
        set_text(window, NAME, "새 라벨 용지");
        hd::fill_combo(window, PAPER, &LABEL_PAPERS.map(|(name, _)| name), 0);
        for (index, value) in ["10.0", "6.0", "97.0", "38.0", "2", "7", "0.0", "2.0"].into_iter().enumerate() {
            set_text(window, VALUE + index as u16, value);
        }
    }, &|window| {
        let name = text(window, NAME);
        let values: Option<Vec<f64>> = (0..8).map(|index| number(window, VALUE + index)).collect();
        let Some(values) = values.filter(|_| !name.is_empty()) else { return false };
        let paper = LABEL_PAPERS[hd::combo_selection(window, PAPER).unwrap_or(0).min(LABEL_PAPERS.len() - 1)].1;
        let sheet = crate::label_dialog::Sheet {
            name: "", paper, top: values[0] as f32, left: values[1] as f32, label: (values[2] as f32, values[3] as f32),
            columns: values[4] as u16, rows: values[5] as u16, gap: (values[7] as f32, values[6] as f32),
        };
        if !sheet.fits() {
            return false;
        }
        *chosen.borrow_mut() = Some((name, sheet));
        true
    });
    chosen.into_inner()
}
