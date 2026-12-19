//! Hangul 2024's 메모 모양 and 스킨 설정 dialogs, laid out as Hangul measures them. Choices
//! Jueony cannot keep stay greyed; 사용자 정의 skins and 스킨 그림 live in [`crate::custom_skin`].

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, SetWindowLongPtrW,
    SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::dialog_presets as presets;
use crate::phrases;
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const MEMO_WIDTH: u16 = 2970;
const MEMO_COMBO: u16 = 2972;

// Positions follow Hangul 2024's 메모 모양 (343 x 384 with its title bar).
static MEMO_LAYOUT: Layout = Layout { width: 341, height: 353, controls: &MEMO_CONTROLS, decor: &[] };

static MEMO_CONTROLS: [Control; 20] = [
    c(SET, Kind::DefaultButton, [250, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [250, 45, 80, 28], "취소"),
    c(0, Kind::Section, [30, 28, 194, 16], "크기"),
    c(0, Kind::Label, [39, 58, 30, 20], "너비"),
    field(MEMO_WIDTH, [97, 59, 86, 18], "mm"),
    c(MEMO_WIDTH + SPIN, Kind::Spin, [209, 55, 15, 25], ""),
    c(0, Kind::Section, [30, 92, 194, 16], "테두리"),
    c(0, Kind::Label, [39, 122, 30, 20], "색"),
    c(MEMO_COMBO, Kind::Combo, [92, 118, 132, 23], ""),
    c(0, Kind::Label, [39, 152, 30, 20], "종류"),
    c(MEMO_COMBO + 1, Kind::Combo, [92, 148, 132, 23], ""),
    c(0, Kind::Label, [39, 182, 30, 20], "굵기"),
    c(MEMO_COMBO + 2, Kind::Combo, [92, 178, 132, 23], ""),
    c(0, Kind::Section, [30, 216, 194, 16], "메모 색"),
    c(0, Kind::Label, [39, 246, 42, 20], "배경 색"),
    c(MEMO_COMBO + 3, Kind::Combo, [92, 242, 132, 23], ""),
    c(0, Kind::Label, [39, 276, 42, 20], "선택 색"),
    c(MEMO_COMBO + 4, Kind::Combo, [92, 272, 132, 23], ""),
    c(0, Kind::Label, [39, 306, 52, 20], "적용 범위"),
    c(MEMO_COMBO + 5, Kind::Combo, [92, 302, 132, 23], ""),
];

const SKIN_MODE: u16 = 2980;
const SKIN_FILE: u16 = 2986;
const SKIN_CUSTOM: u16 = 2990;

// Positions follow Hangul 2024's 스킨 설정 (586 x 421 with its title bar).
static SKIN_LAYOUT: Layout = Layout { width: 584, height: 390, controls: &SKIN_CONTROLS, decor: &[] };

static SKIN_CONTROLS: [Control; 18] = [
    c(SET, Kind::DefaultButton, [493, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [493, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 436, 16], "모드 선택"),
    c(SKIN_MODE, Kind::Radio, [42, 45, 80, 20], "밝게(&B)"),
    c(SKIN_MODE + 1, Kind::Radio, [42, 69, 100, 20], "연한 회색"),
    c(SKIN_MODE + 2, Kind::Radio, [42, 93, 80, 20], "어둡게"),
    c(SKIN_MODE + 3, Kind::Radio, [42, 117, 110, 20], "시스템 설정"),
    c(SKIN_MODE + 4, Kind::Radio, [42, 141, 110, 20], "사용자 정의"),
    c(SKIN_CUSTOM, Kind::Combo, [160, 139, 188, 23], ""),
    c(SKIN_CUSTOM + 1, Kind::Button, [160, 167, 60, 24], "추가(&A)"),
    c(SKIN_CUSTOM + 2, Kind::Button, [224, 167, 60, 24], "고치기(&E)"),
    c(SKIN_CUSTOM + 3, Kind::Button, [288, 167, 60, 24], "지우기(&R)"),
    c(0, Kind::Section, [32, 199, 436, 16], "스킨 그림"),
    c(0, Kind::Label, [42, 223, 140, 20], "도구 상자 배경용 그림 파일"),
    field(SKIN_FILE, [186, 224, 204, 18], ""),
    c(SKIN_FILE + 1, Kind::Button, [401, 221, 24, 24], "..."),
    c(SKIN_FILE + 2, Kind::Button, [431, 221, 24, 24], "×"),
    c(0, Kind::Label, [362, 342, 104, 20], "권장 높이: 78 픽셀"),
];

const fn password_rows(first: u16, top: i32) -> [Control; 8] {
    [
        off(first, Kind::Radio, [42, top, 90, 20], "암호 변경"),
        off(first + 1, Kind::Radio, [136, top, 90, 20], "암호 해제"),
        off(0, Kind::Label, [42, top + 27, 52, 20], "현재 암호"),
        Control { enabled: false, ..field(first + 2, [97, top + 25, 220, 18], "") },
        off(0, Kind::Label, [42, top + 57, 52, 20], "새 암호"),
        Control { enabled: false, ..field(first + 3, [97, top + 55, 220, 18], "") },
        off(0, Kind::Label, [42, top + 87, 52, 20], "암호 확인"),
        Control { enabled: false, ..field(first + 4, [97, top + 85, 220, 18], "") },
    ]
}

// Positions follow Hangul 2024's 열기/쓰기 암호 변경 및 해제 (450 x 399 with its title bar).
// Hangul shows it greyed for a document without a password, which is every document here.
static PASSWORD_LAYOUT: Layout = Layout { width: 448, height: 368, controls: &PASSWORD_CONTROLS, decor: &[] };

static PASSWORD_CONTROLS: [Control; 23] = {
    let open = password_rows(3950, 94);
    let write = password_rows(3960, 233);
    [
        off(SET, Kind::DefaultButton, [357, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [357, 45, 80, 28], "취소"),
        c(0, Kind::Section, [32, 24, 300, 16], "대상"),
        off(3940, Kind::Check, [42, 45, 90, 20], "열기 암호"),
        off(3941, Kind::Check, [136, 45, 90, 20], "쓰기 암호"),
        c(0, Kind::Section, [32, 73, 300, 16], "열기 암호"),
        open[0], open[1], open[2], open[3], open[4], open[5], open[6], open[7],
        c(0, Kind::Section, [32, 212, 300, 16], "쓰기 암호"),
        write[0], write[1], write[2], write[3], write[4], write[5], write[6], write[7],
    ]
};

/// Shows 열기/쓰기 암호 변경 및 해제, greyed as Hangul shows it for a document without a
/// password.
pub(crate) fn show_password_change(owner: HWND) {
    show(owner, "열기/쓰기 암호 변경 및 해제", &PASSWORD_LAYOUT, Which::Password);
}

const fn drop_cap_row(index: u16, top: i32, label: &'static str, enabled: bool) -> [Control; 2] {
    let (text, combo) = (c(0, Kind::Label, [42, top + 2, 72, 20], label), c(3985 + index, Kind::Combo, [117, top, 150, 23], ""));
    if enabled { [text, combo] } else { [Control { enabled: false, ..text }, Control { enabled: false, ..combo }] }
}

// Positions follow Hangul 2024's 문단 첫 글자 장식 (450 x 385 with its title bar).
static DROP_CAP_LAYOUT: Layout = Layout { width: 448, height: 354, controls: &DROP_CAP_CONTROLS, decor: &[] };

static DROP_CAP_CONTROLS: [Control; 24] = {
    let rows = [
        drop_cap_row(0, 117, "글꼴", false), drop_cap_row(1, 147, "선 종류", false), drop_cap_row(2, 177, "선 굵기", false),
        drop_cap_row(3, 207, "선 색", false), drop_cap_row(4, 237, "면 색", false),
    ];
    [
        c(SET, Kind::DefaultButton, [357, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [357, 45, 80, 28], "취소"),
        c(0, Kind::Section, [32, 24, 300, 16], "모양"),
        c(3980, Kind::Button, [42, 46, 40, 40], "없음"),
        c(3981, Kind::Button, [88, 46, 40, 40], "2줄"),
        c(3982, Kind::Button, [134, 46, 40, 40], "3줄"),
        off(3983, Kind::Button, [180, 46, 40, 40], "여백"),
        c(0, Kind::Section, [32, 95, 300, 16], "글꼴/테두리"),
        rows[0][0], rows[0][1], rows[1][0], rows[1][1], rows[2][0], rows[2][1], rows[3][0], rows[3][1], rows[4][0], rows[4][1],
        off(0, Kind::Label, [42, 269, 74, 20], "본문과의 간격"),
        Control { enabled: false, ..field(3991, [122, 270, 44, 18], "mm") },
        off(3991 + SPIN, Kind::Spin, [195, 266, 15, 25], ""),
        c(0, Kind::Label, [30, 309, 78, 20], "대화 상자 설정"),
        c(0x73F0, Kind::Combo, [110, 307, 169, 23], ""),
        off(0x73F1, Kind::Button, [285, 307, 46, 23], "구성..."),
    ]
};

thread_local! {
    /// The 모양 pressed in 문단 첫 글자 장식: 0 없음, 2 or 3 lines; kept only after 설정.
    static DROP_LINES: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static DROP_SET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 문단 첫 글자 장식's 대화 상자 설정: the sets keep the 모양 pressed (the other rows are greyed).
const DROP_CAP_PRESETS: &str = "drop-cap";
pub(crate) const DROP_CAP_KEPT: [presets::Kept; 3] = [(3980, "shape.none"), (3981, "shape.two_lines"), (3982, "shape.three_lines")];

/// Shows 문단 첫 글자 장식; returns the lines (2 or 3) chosen with 설정.
pub(crate) fn show_drop_cap(owner: HWND) -> Option<u8> {
    DROP_LINES.set(0);
    DROP_SET.set(false);
    show(owner, "문단 첫 글자 장식", &DROP_CAP_LAYOUT, Which::DropCap);
    Some(DROP_LINES.get()).filter(|lines| DROP_SET.get() && *lines != 0)
}

#[derive(Clone, Copy)]
enum Which {
    Memo,
    Skin,
    Password,
    DropCap,
}

fn show(owner: HWND, title: &str, layout: &'static Layout, which: Which) {
    let template = hd::template(title, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    let state = (layout, which);
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const (&'static Layout, Which)) as isize),
        )
    };
}

thread_local! {
    /// The look 메모 모양 opens with, and what 설정 took with its 적용 범위.
    static MEMO_ASKED: std::cell::Cell<Option<phrases::MemoLook>> = const { std::cell::Cell::new(None) };
    static MEMO_ANSWER: std::cell::Cell<Option<(phrases::MemoLook, MemoScope)>> = const { std::cell::Cell::new(None) };
}

/// 메모 모양's 적용 범위, in the order the list shows them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MemoScope {
    Document,
    Section,
    NewSection,
}

/// Shows 메모 모양 with `look`, or the way memos are drawn now; gives the look 설정 took and its
/// 적용 범위.
pub(crate) fn show_memo_shape(owner: HWND, look: Option<phrases::MemoLook>) -> Option<(phrases::MemoLook, MemoScope)> {
    MEMO_ASKED.set(look);
    MEMO_ANSWER.set(None);
    // 단위 표시: 메모 너비 takes the chosen unit.
    let _units = hd::LengthUnits::enter();
    show(owner, "메모 모양", &MEMO_LAYOUT, Which::Memo);
    MEMO_ANSWER.take()
}

/// 메모 너비 (tenths of a millimetre) as the field shows it: mm to 0.1, or 단위 표시's unit.
pub(crate) fn memo_width_text(tenths: u16) -> String {
    let mm = f64::from(tenths) / 10.0;
    if crate::phrases::shown_unit().is_some() {
        return crate::phrases::format_length(mm * 7200.0 / 25.4, "mm");
    }
    format!("{mm:.1}")
}

/// Hangul 2024 offers 대화 상자 설정 구성 in 문단 첫 글자 장식 (its help, 12-16).
#[test]
fn drop_cap_settings_keep_the_shape() {
    crate::dialog_presets::tests::assert_kept(&DROP_CAP_KEPT, &DROP_CAP_CONTROLS);
}

#[test]
fn widths_in_tenths_follow_the_chosen_unit() {
    crate::phrases::save_preference_texts(&[]);
    assert_eq!(memo_width_text(450), "45.0");
    assert_eq!(memo_width_mm("45").map(|mm| (mm * 10.0).round()), Some(450.0));
    crate::phrases::save_preference_texts(&[(crate::phrases::UNIT_SHOWN, "2".to_owned())]);
    assert_eq!(memo_width_text(450), "4.5");
    assert_eq!(memo_width_mm("4.5").map(|mm| (mm * 10.0).round()), Some(450.0));
    crate::phrases::save_preference_texts(&[]);
}

/// A typed 메모 너비 in the field's unit, as millimetres.
pub(crate) fn memo_width_mm(text: &str) -> Option<f64> {
    crate::phrases::parse_length(text, "mm").map(|hwp| hwp * 25.4 / 7200.0)
}

/// Shows 스킨 설정; returns whether a different skin, or a changed user skin, was saved.
pub(crate) fn show_skin(owner: HWND) -> bool {
    let before = (phrases::skin_choice(), crate::custom_skin::saved(), crate::custom_skin::picture_path());
    crate::custom_skin::begin_working();
    show(owner, "스킨 설정", &SKIN_LAYOUT, Which::Skin);
    crate::custom_skin::end_picture_trial(owner);
    (phrases::skin_choice(), crate::custom_skin::saved(), crate::custom_skin::picture_path()) != before
}

/// Shows the 도구 상자 배경용 그림 파일's path, or leaves the box empty without one.
fn set_picture_text(window: HWND, path: Option<&std::path::Path>) {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(SKIN_FILE)) }) else { return };
    let text = path.map(|path| path.display().to_string()).unwrap_or_default();
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
}

/// The picture path in the 스킨 그림 box, which may also be typed.
fn picture_text(window: HWND) -> Option<std::path::PathBuf> {
    let control = unsafe { GetDlgItem(Some(window), i32::from(SKIN_FILE)) }.ok()?;
    let mut buffer = [0_u16; 1024];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    let text = String::from_utf16_lossy(&buffer[..length]).trim().trim_matches('"').to_owned();
    (!text.is_empty()).then(|| std::path::PathBuf::from(text))
}

/// Lists the user skins in 스킨 설정 and greys 고치기/지우기 while there is none.
fn fill_custom_skins(window: HWND) {
    const CB_RESETCONTENT: u32 = 0x014B;
    let skins = crate::custom_skin::working();
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(SKIN_CUSTOM)) } {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let names: Vec<&str> = skins.skins.iter().map(|skin| skin.name.as_str()).collect();
    hd::fill_combo(window, SKIN_CUSTOM, &names, skins.selected);
    for id in [SKIN_CUSTOM + 2, SKIN_CUSTOM + 3] {
        if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, !skins.skins.is_empty()) };
        }
    }
}

/// 추가, 고치기 and 지우기 under 사용자 정의.
fn change_custom_skins(window: HWND, button: u16) {
    let mut skins = crate::custom_skin::working();
    if let Some(index) = hd::combo_selection(window, SKIN_CUSTOM).filter(|index| *index < skins.skins.len()) {
        skins.selected = index;
    }
    match button {
        1 => {
            let Some(skin) = crate::custom_skin::edit(window, crate::custom_skin::fresh(&skins.skins)) else { return };
            skins.skins.push(skin);
            skins.selected = skins.skins.len() - 1;
        }
        2 => {
            let Some(current) = skins.chosen().cloned() else { return };
            let Some(skin) = crate::custom_skin::edit(window, current) else { return };
            skins.skins[skins.selected] = skin;
        }
        _ => {
            if skins.selected >= skins.skins.len() {
                return;
            }
            skins.skins.remove(skins.selected);
            skins.selected = skins.selected.min(skins.skins.len().saturating_sub(1));
        }
    }
    crate::custom_skin::set_working(skins);
    fill_custom_skins(window);
    if button != 3 {
        let _ = unsafe { CheckRadioButton(window, i32::from(SKIN_MODE), i32::from(SKIN_MODE + 4), i32::from(SKIN_MODE + 4)) };
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some((layout, which)) = (unsafe { (parameter.0 as *const (&'static Layout, Which)).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, layout);
        match which {
            Which::Memo => {
                let look = MEMO_ASKED.get().unwrap_or_else(phrases::memo_look);
                if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(MEMO_WIDTH)) } {
                    let wide: Vec<u16> = memo_width_text(look.width).encode_utf16().chain([0]).collect();
                    let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
                }
                hd::fill_combo(window, MEMO_COMBO, &phrases::MEMO_EDGES.map(|(name, _)| name), usize::from(look.edge));
                hd::fill_combo(window, MEMO_COMBO + 1, &phrases::MEMO_LINES, usize::from(look.line));
                hd::fill_combo(window, MEMO_COMBO + 2, &phrases::MEMO_WEIGHTS.map(|(name, _)| name), usize::from(look.weight));
                hd::fill_combo(window, MEMO_COMBO + 3, &phrases::MEMO_FILLS.map(|(name, _)| name), usize::from(look.fill));
                hd::fill_combo(window, MEMO_COMBO + 4, &phrases::MEMO_ACTIVES.map(|(name, _)| name), usize::from(look.active));
                hd::fill_combo(window, MEMO_COMBO + 5, &["문서 전체", "현재 구역", "새 구역으로"], 0);
            }
            Which::Skin => {
                let _ = unsafe { CheckRadioButton(window, i32::from(SKIN_MODE), i32::from(SKIN_MODE + 4), i32::from(SKIN_MODE + u16::from(phrases::skin_choice()))) };
                fill_custom_skins(window);
                set_picture_text(window, crate::custom_skin::picture_path().as_deref());
            }
            Which::Password => {}
            Which::DropCap => {
                presets::attach(window, DROP_CAP_PRESETS);
                for (index, entry) in ["함초롬바탕", "없음", "0.12 mm", "검정", "없음"].iter().enumerate() {
                    hd::fill_combo(window, 3985 + index as u16, &[entry], 0);
                }
                if let Ok(control) = unsafe { GetDlgItem(Some(window), 3991) } {
                    let wide: Vec<u16> = "3.0".encode_utf16().chain([0]).collect();
                    let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
                }
            }
        }
        return 1;
    }
    if unsafe { GetWindowLongPtrW(window, STATE) } == 0 {
        return 0;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_COMMAND && matches!((word.0 as u16, (word.0 >> 16) as u16), (presets::COMBO, 1) | (presets::CONFIGURE, 0)) {
        let pressed = |id: u16| hd::pressed(window, id);
        if word.0 as u16 == presets::CONFIGURE {
            presets::configure(window, DROP_CAP_PRESETS, &presets::capture(window, &DROP_CAP_KEPT, &pressed));
        } else if let Some(values) = presets::chosen(window, DROP_CAP_PRESETS) {
            presets::restore(window, &values, &DROP_CAP_KEPT, &pressed);
        }
        return 1;
    }
    if message == WM_COMMAND && matches!(word.0 as u16, 3980..=3982) && (word.0 >> 16) as u16 == 0 {
        let pressed = word.0 as u16;
        DROP_LINES.set(match pressed { 3981 => 2, 3982 => 3, _ => 0 });
        for id in 3980..=3982 {
            hd::set_pressed(window, id, id == pressed);
        }
        return 1;
    }
    // 스킨 그림: 찾아보기 picks a picture and × takes it away; the window shows the result at once.
    if message == WM_COMMAND && matches!(word.0 as u16, 2987 | 2988) && (word.0 >> 16) as u16 == 0 {
        let picture = if word.0 as u16 == SKIN_FILE + 1 {
            match crate::file_dialog::open_skin_picture(window) {
                Ok(Some(path)) => Some(path),
                _ => return 1,
            }
        } else {
            None
        };
        set_picture_text(window, picture.as_deref());
        crate::custom_skin::try_picture(window, picture);
        return 1;
    }
    if message == WM_COMMAND && matches!(word.0 as u16, 2991..=2993) && (word.0 >> 16) as u16 == 0 {
        change_custom_skins(window, word.0 as u16 - SKIN_CUSTOM);
        return 1;
    }
    if message == WM_COMMAND && matches!(word.0 as u16, SET | CANCEL) && (word.0 >> 16) as u16 == 0 {
        let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const (&'static Layout, Which)).as_ref() };
        if word.0 as u16 == SET && matches!(state, Some((_, Which::Memo))) {
            let look = read_memo_look(window);
            phrases::save_memo_look(look);
            MEMO_ANSWER.set(Some((look, match hd::combo_selection(window, MEMO_COMBO + 5) {
                Some(1) => MemoScope::Section,
                Some(2) => MemoScope::NewSection,
                _ => MemoScope::Document,
            })));
        }
        if word.0 as u16 == SET && matches!(state, Some((_, Which::DropCap))) {
            DROP_SET.set(true);
        }
        if word.0 as u16 == SET && matches!(state, Some((_, Which::Skin))) {
            let mut skins = crate::custom_skin::working();
            if let Some(index) = hd::combo_selection(window, SKIN_CUSTOM).filter(|index| *index < skins.skins.len()) {
                skins.selected = index;
            }
            if skins != crate::custom_skin::saved() {
                crate::custom_skin::save(&skins);
            }
            let picture = picture_text(window);
            if picture != crate::custom_skin::picture_path() {
                crate::custom_skin::save_picture_path(picture.as_deref());
            }
            let chosen = (0..5u8).find(|&mode| unsafe { IsDlgButtonChecked(window, i32::from(SKIN_MODE + u16::from(mode))) } == BST_CHECKED.0);
            if let Some(mode) = chosen {
                phrases::save_skin(mode);
            }
        }
        let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
        return 1;
    }
    0
}

/// The memo look the dialog shows; a width that is not a number keeps the one in use.
fn read_memo_look(window: HWND) -> phrases::MemoLook {
    let mut look = phrases::memo_look();
    let pick = |offset: u16, fallback: u8| hd::combo_selection(window, MEMO_COMBO + offset).map_or(fallback, |index| index as u8);
    (look.edge, look.line, look.weight, look.fill, look.active) = (pick(0, look.edge), pick(1, look.line), pick(2, look.weight), pick(3, look.fill), pick(4, look.active));
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(MEMO_WIDTH)) } {
        let mut buffer = [0_u16; 16];
        let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
        if let Some(mm) = memo_width_mm(&String::from_utf16_lossy(&buffer[..length])) {
            if mm.is_finite() {
                look.width = ((mm * 10.0).round() as i64).clamp(100, 2100) as u16;
            }
        }
    }
    look
}
