//! Hangul 2024's 문서 정보 dialog (Ctrl+Q,I · Ctrl+Q,D): 일반, 문서 요약 and 문서 통계 tabs, laid
//! out from Hangul's own (문서 요약 measured through UI Automation). It opens on 문서 요약 as
//! Hangul does. 태그 stays greyed: the document keeps no tag Jueony writes. 날짜 is free text, and
//! 오늘 날짜 puts in the present moment as Hangul writes it ("2026년 12월 17일 목요일 오전 8:40:19").

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::document_info::{DocumentStatistics, grouped};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// 일반: labels from 3100, values from 3110.
const GENERAL_LABEL: u16 = 3100;
const GENERAL_VALUE: u16 = 3110;
const GENERAL_TAB: std::ops::RangeInclusive<u16> = 3100..=3129;
/// 문서 요약's fields, in the engine's order: 제목, 주제, 지은이, 키워드, 설명, 날짜.
pub(crate) const SUMMARY_FIELDS: [u16; 6] = [3131, 3133, 3135, 3143, 3145, 3138];
const AUTHOR: u16 = 3136;
const TODAY: u16 = 3139;
const SUMMARY_NOTE: u16 = 3146;
const SUMMARY_TAB: std::ops::RangeInclusive<u16> = 3130..=3159;
/// 문서 통계: labels from 3161, values from 3171.
const STATISTIC_LABEL: u16 = 3161;
const STATISTIC_VALUE: u16 = 3171;
const STATISTICS_TAB: std::ops::RangeInclusive<u16> = 3160..=3189;
/// 글꼴 정보 and 그림 정보: a list each. 사용자 지정: the list, its two fields and buttons.
const FONT_LIST: u16 = 3191;
const FONT_TAB: std::ops::RangeInclusive<u16> = 3190..=3199;
const PICTURE_LIST: u16 = 3201;
const PICTURE_TAB: std::ops::RangeInclusive<u16> = 3200..=3209;
const CUSTOM_LIST: u16 = 3211;
const CUSTOM_NAME: u16 = 3213;
const CUSTOM_VALUE: u16 = 3215;
const CUSTOM_PUT: u16 = 3216;
const CUSTOM_REMOVE: u16 = 3217;
const CUSTOM_TAB: std::ops::RangeInclusive<u16> = 3210..=3219;
const TABS: [std::ops::RangeInclusive<u16>; 6] = [GENERAL_TAB, SUMMARY_TAB, STATISTICS_TAB, FONT_TAB, PICTURE_TAB, CUSTOM_TAB];
/// Which tab Hangul opens on.
const FIRST_TAB: usize = 1;

const fn general_label(row: u16, text: &'static str) -> Control {
    c(GENERAL_LABEL + row, Kind::Label, [32, 60 + row as i32 * 30, 80, 24], text)
}

const fn general_value(row: u16) -> Control {
    c(GENERAL_VALUE + row, Kind::Label, [120, 60 + row as i32 * 30, 380, 24], "")
}

const fn statistic_label(row: u16, text: &'static str) -> Control {
    c(STATISTIC_LABEL + row, Kind::Label, [48, 86 + row as i32 * 28, 200, 24], text)
}

const fn statistic_value(row: u16) -> Control {
    c(STATISTIC_VALUE + row, Kind::LabelRight, [300, 86 + row as i32 * 28, 120, 24], "")
}

/// The 일반 rows, in the order `document_info::general_rows` gives them.
pub(crate) const GENERAL_LABELS: [&str; 7] = ["종류", "위치", "크기", "만든 날짜", "수정한 날짜", "사용한 날짜", "속성"];
pub(crate) const STATISTIC_LABELS: [&str; 7] =
    ["글자(공백 포함)", "글자(공백 제외)", "글자에 포함된 한자 수", "낱말", "줄", "문단", "쪽"];

// Hangul 2024's 문서 정보 is 620 x 520 with its title bar.
static LAYOUT: Layout = Layout {
    width: 618,
    height: 489,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 11, labels: &["일반", "문서 요약", "문서 통계", "글꼴 정보", "그림 정보", "사용자 지정"] }, Decor::Frame([15, 40, 499, 433])],
};

static CONTROLS: [Control; 62] = [
    c(OK, Kind::DefaultButton, [526, 11, 80, 28], "확인(&D)"),
    c(CANCEL, Kind::Button, [526, 45, 80, 28], "취소"),
    general_label(0, GENERAL_LABELS[0]), general_value(0),
    general_label(1, GENERAL_LABELS[1]), general_value(1),
    general_label(2, GENERAL_LABELS[2]), general_value(2),
    general_label(3, GENERAL_LABELS[3]), general_value(3),
    general_label(4, GENERAL_LABELS[4]), general_value(4),
    general_label(5, GENERAL_LABELS[5]), general_value(5),
    general_label(6, GENERAL_LABELS[6]), general_value(6),
    c(3130, Kind::Label, [32, 60, 22, 24], "제목"),
    field(SUMMARY_FIELDS[0], [75, 63, 418, 18], ""),
    c(3132, Kind::Label, [32, 90, 22, 24], "주제"),
    field(SUMMARY_FIELDS[1], [75, 93, 418, 18], ""),
    c(3134, Kind::Label, [32, 120, 33, 24], "지은이"),
    field(SUMMARY_FIELDS[2], [75, 123, 353, 18], ""),
    c(AUTHOR, Kind::Button, [438, 120, 59, 24], "지은이"),
    c(3137, Kind::Label, [32, 150, 22, 24], "날짜"),
    field(SUMMARY_FIELDS[5], [75, 153, 353, 18], ""),
    c(TODAY, Kind::Button, [438, 150, 59, 24], "오늘 날짜"),
    c(3140, Kind::Label, [32, 187, 22, 24], "태그"),
    Control { enabled: false, ..field(3141, [75, 190, 418, 18], "") },
    c(3142, Kind::Label, [32, 217, 33, 24], "키워드"),
    c(SUMMARY_FIELDS[3], Kind::TextArea, [75, 220, 418, 108], ""),
    c(3144, Kind::Label, [32, 336, 22, 24], "설명"),
    c(SUMMARY_FIELDS[4], Kind::TextArea, [75, 340, 418, 107], ""),
    c(SUMMARY_NOTE, Kind::Status, [75, 452, 418, 18], ""),
    c(3160, Kind::Section, [32, 60, 465, 16], "통계"),
    statistic_label(0, STATISTIC_LABELS[0]), statistic_value(0),
    statistic_label(1, STATISTIC_LABELS[1]), statistic_value(1),
    statistic_label(2, STATISTIC_LABELS[2]), statistic_value(2),
    statistic_label(3, STATISTIC_LABELS[3]), statistic_value(3),
    statistic_label(4, STATISTIC_LABELS[4]), statistic_value(4),
    statistic_label(5, STATISTIC_LABELS[5]), statistic_value(5),
    statistic_label(6, STATISTIC_LABELS[6]), statistic_value(6),
    c(3190, Kind::Section, [32, 60, 465, 16], "문서에 쓴 글꼴"),
    c(FONT_LIST, Kind::List, [32, 84, 465, 340], ""),
    c(3192, Kind::Label, [32, 432, 465, 22], ""),
    c(3200, Kind::Section, [32, 60, 465, 16], "문서에 든 그림"),
    c(PICTURE_LIST, Kind::List, [32, 84, 465, 340], ""),
    c(3202, Kind::Label, [32, 432, 465, 22], ""),
    c(3210, Kind::Section, [32, 60, 465, 16], "사용자 지정 속성"),
    c(CUSTOM_LIST, Kind::List, [32, 84, 465, 270], ""),
    c(3212, Kind::Label, [32, 366, 33, 24], "이름"),
    field(CUSTOM_NAME, [75, 369, 160, 18], ""),
    c(3214, Kind::Label, [250, 366, 22, 24], "값"),
    field(CUSTOM_VALUE, [280, 369, 213, 18], ""),
    c(CUSTOM_PUT, Kind::Button, [318, 402, 86, 24], "추가/고치기"),
    c(CUSTOM_REMOVE, Kind::Button, [411, 402, 86, 24], "지우기"),
];

/// What the dialog shows.
pub(crate) struct DocumentInfo {
    /// 일반's values, in `GENERAL_LABELS` order.
    pub(crate) general: Vec<String>,
    /// 제목, 주제, 지은이, 키워드, 설명, 날짜.
    pub(crate) summary: [String; 6],
    /// False when the summary cannot be changed; the fields are then read-only.
    pub(crate) editable: bool,
    pub(crate) statistics: DocumentStatistics,
    /// 글꼴 정보's and 그림 정보's rows, each a name, a tab and what it says.
    pub(crate) fonts: Vec<String>,
    pub(crate) pictures: Vec<String>,
    /// 사용자 지정's name and value pairs.
    pub(crate) custom: Vec<(String, String)>,
    /// What 지은이 puts in the 지은이 field.
    pub(crate) author: String,
    /// What 오늘 날짜 puts in the 날짜 field (`summary_date_text`).
    pub(crate) today: String,
}

/// What 확인 closed an editable 문서 정보 with.
pub(crate) struct InfoChoice {
    pub(crate) summary: [String; 6],
    pub(crate) custom: Vec<(String, String)>,
}

struct State {
    info: DocumentInfo,
    tab: std::cell::Cell<usize>,
    custom: RefCell<Vec<(String, String)>>,
    chosen: RefCell<Option<InfoChoice>>,
}

/// Shows 문서 정보; returns the summary strings and 사용자 지정 when 확인 closes an editable one.
pub(crate) fn show(owner: HWND, info: DocumentInfo) -> Option<InfoChoice> {
    let state = State { custom: RefCell::new(info.custom.clone()), info, tab: std::cell::Cell::new(FIRST_TAB), chosen: RefCell::new(None) };
    let template = hd::template("문서 정보", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
}

/// 문서 통계's values, in `STATISTIC_LABELS` order.
pub(crate) fn statistic_values(counts: &DocumentStatistics) -> [String; 7] {
    [
        counts.characters, counts.characters_without_spaces, counts.hanja, counts.words, counts.lines,
        counts.paragraphs, counts.pages,
    ].map(|count| grouped(count as u64))
}

/// 지은이: Hangul's 회사 이름, 부서 이름, 직책 이름 and 사용자 이름 from 환경 설정, the empty ones left out.
pub(crate) fn author_text(parts: &[&str]) -> String {
    parts.iter().map(|part| part.trim()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

/// 문서 요약's 날짜 as Hangul 2024 writes it for a new document, a save that finds it empty and
/// 오늘 날짜 (12-17): "2026년 12월 17일 목요일 오전 8:34:47", the hour on a 12-hour clock.
pub(crate) fn summary_date_text(time: &windows::Win32::Foundation::SYSTEMTIME) -> String {
    let weekday = ["일", "월", "화", "수", "목", "금", "토"].get(usize::from(time.wDayOfWeek)).copied().unwrap_or("일");
    let half = if time.wHour < 12 { "오전" } else { "오후" };
    let hour = match time.wHour % 12 { 0 => 12, hour => hour };
    format!("{}년 {}월 {}일 {weekday}요일 {half} {hour}:{:02}:{:02}", time.wYear, time.wMonth, time.wDay, time.wMinute, time.wSecond)
}

/// 문서 요약's 날짜 for this moment.
pub(crate) fn now_summary_date() -> String {
    windows::core::link!("kernel32.dll" "system" fn GetLocalTime(time: *mut windows::Win32::Foundation::SYSTEMTIME) -> ());
    let mut time = windows::Win32::Foundation::SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    summary_date_text(&time)
}

/// This moment as FILETIME ticks (100 ns since 1601, UTC) in whole seconds: Hangul 2024 writes
/// CreatedDate and ModifiedDate to the second ("2026-12-17T07:43:24Z").
pub(crate) fn now_file_time() -> u64 {
    windows::core::link!("kernel32.dll" "system" fn GetSystemTimeAsFileTime(time: *mut windows::Win32::Foundation::FILETIME) -> ());
    let mut time = windows::Win32::Foundation::FILETIME::default();
    unsafe { GetSystemTimeAsFileTime(&mut time) };
    whole_seconds((u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime))
}

/// FILETIME `ticks` cut to the second.
pub(crate) fn whole_seconds(ticks: u64) -> u64 {
    ticks - ticks % 10_000_000
}

/// Line breaks as an edit box shows them.
fn shown_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// The typed values, except that a field left as it was shown keeps the document's own line breaks.
pub(crate) fn kept_or_typed(original: &[String; 6], typed: [String; 6]) -> [String; 6] {
    let mut index = 0;
    typed.map(|value| {
        let before = &original[index];
        index += 1;
        if value == shown_lines(before) { before.clone() } else { value }
    })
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

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in TABS.into_iter().enumerate() {
        for id in ids {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(window), None, true) };
}

fn fill_custom(window: HWND, state: &State) {
    let rows: Vec<String> = state.custom.borrow().iter()
        .map(|(name, value)| format!("{name}\t{}", value.replace(['\r', '\n', '\t'], " "))).collect();
    crate::form_dialog::fill_list(window, CUSTOM_LIST, &rows);
}

/// Adds the typed pair, or gives the pair of that name the typed value.
fn put_custom(window: HWND, state: &State) {
    let name = text(window, CUSTOM_NAME).trim().to_owned();
    if name.is_empty() {
        return;
    }
    let value = text(window, CUSTOM_VALUE);
    let mut custom = state.custom.borrow_mut();
    match custom.iter_mut().find(|(kept, _)| *kept == name) {
        Some((_, kept)) => *kept = value,
        None => custom.push((name, value)),
    }
    drop(custom);
    fill_custom(window, state);
}

fn fill(window: HWND, state: &State) {
    let info = &state.info;
    crate::form_dialog::fill_list(window, FONT_LIST, &info.fonts);
    let missing = info.fonts.iter().filter(|row| row.contains("\t사용") && row.ends_with("없음")).count();
    set_text(window, 3192, &if missing == 0 {
        format!("글꼴 {}개", info.fonts.len())
    } else {
        format!("글꼴 {}개 · 쓰고 있지만 이 컴퓨터에 없는 글꼴 {missing}개", info.fonts.len())
    });
    crate::form_dialog::fill_list(window, PICTURE_LIST, &info.pictures);
    set_text(window, 3202, &format!("그림 {}개", info.pictures.len()));
    fill_custom(window, state);
    if !info.editable {
        for id in [CUSTOM_NAME, CUSTOM_VALUE, CUSTOM_PUT, CUSTOM_REMOVE] {
            crate::form_dialog::enable(window, id, false);
        }
    }
    for (row, value) in state.info.general.iter().enumerate().take(GENERAL_LABELS.len()) {
        set_text(window, GENERAL_VALUE + row as u16, value);
    }
    for (id, value) in SUMMARY_FIELDS.into_iter().zip(&state.info.summary) {
        set_text(window, id, &shown_lines(value));
        if !state.info.editable {
            // EM_SETREADONLY
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                unsafe { SendMessageW(control, 0x00CF, Some(WPARAM(1)), None) };
            }
        }
    }
    if !state.info.editable {
        for id in [AUTHOR, TODAY] {
            if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { EnableWindow(button, false) };
            }
        }
        set_text(window, SUMMARY_NOTE, "이 문서의 요약은 고칠 수 없습니다.");
    }
    for (row, value) in statistic_values(&state.info.statistics).iter().enumerate() {
        set_text(window, STATISTIC_VALUE + row as u16, value);
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 0 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        fill(window, state);
        hd::set_active_tab(window, FIRST_TAB);
        show_tab(window, FIRST_TAB);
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
            (AUTHOR, 0) => set_text(window, SUMMARY_FIELDS[2], &state.info.author),
            (TODAY, 0) => set_text(window, SUMMARY_FIELDS[5], &state.info.today),
            (CUSTOM_PUT, 0) => put_custom(window, state),
            (CUSTOM_REMOVE, 0) => {
                let row = crate::form_dialog::selected_row(window, CUSTOM_LIST).filter(|row| *row < state.custom.borrow().len());
                if let Some(row) = row {
                    state.custom.borrow_mut().remove(row);
                    fill_custom(window, state);
                }
            }
            (CUSTOM_LIST, 1) => {
                let pair = crate::form_dialog::selected_row(window, CUSTOM_LIST).and_then(|row| state.custom.borrow().get(row).cloned());
                if let Some((name, value)) = pair {
                    set_text(window, CUSTOM_NAME, &name);
                    set_text(window, CUSTOM_VALUE, &value);
                }
            }
            (OK, 0) => {
                if state.info.editable {
                    let typed = SUMMARY_FIELDS.map(|id| text(window, id));
                    *state.chosen.borrow_mut() = Some(InfoChoice {
                        summary: kept_or_typed(&state.info.summary, typed), custom: state.custom.borrow().clone(),
                    });
                }
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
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
        let tabs = TABS;
        for control in CONTROLS.iter() {
            let pages = tabs.iter().filter(|tab| tab.contains(&control.id)).count();
            assert!(pages == 1 || matches!(control.id, OK | CANCEL), "{} sits on {pages} tabs", control.id);
        }
        for id in SUMMARY_FIELDS {
            assert!(SUMMARY_TAB.contains(&id));
        }
        assert!(CONTROLS.iter().all(|control| control.rect[0] + control.rect[2] <= LAYOUT.width));
        assert!(CONTROLS.iter().all(|control| control.rect[1] + control.rect[3] <= LAYOUT.height));
    }

    #[test]
    fn statistics_read_with_thousands_separators() {
        let counts = DocumentStatistics {
            characters: 12_345, characters_without_spaces: 10_000, hanja: 3, words: 2_001, lines: 400, paragraphs: 120, pages: 7,
        };
        assert_eq!(statistic_values(&counts), ["12,345", "10,000", "3", "2,001", "400", "120", "7"].map(str::to_owned));
    }

    #[test]
    fn the_author_joins_the_filled_user_facts() {
        assert_eq!(author_text(&["회사", "", " 부서 ", "홍길동"]), "회사 부서 홍길동");
        assert_eq!(author_text(&["", ""]), "");
        assert_eq!(shown_lines("가\n나\r\n다"), "가\r\n나\r\n다");
    }

    #[test]
    fn untouched_fields_keep_their_line_breaks() {
        let original = ["제목", "", "", "가\n나", "설명", "날짜"].map(str::to_owned);
        let typed = ["제목", "새 주제", "", "가\r\n나", "설명\r\n더", "새 날짜"].map(str::to_owned);
        assert_eq!(kept_or_typed(&original, typed), ["제목", "새 주제", "", "가\n나", "설명\r\n더", "새 날짜"].map(str::to_owned));
    }

    #[test]
    fn the_date_reads_as_hangul_writes_it() {
        use windows::Win32::Foundation::SYSTEMTIME;
        let at = |hour, minute, second| SYSTEMTIME {
            wYear: 2026, wMonth: 12, wDayOfWeek: 4, wDay: 17, wHour: hour, wMinute: minute, wSecond: second, wMilliseconds: 0,
        };
        // Measured in Hangul 2024 on 12-17: a new document's 날짜 and 오늘 날짜.
        assert_eq!(summary_date_text(&at(8, 34, 47)), "2026년 12월 17일 목요일 오전 8:34:47");
        assert_eq!(summary_date_text(&at(23, 40, 5)), "2026년 12월 17일 목요일 오후 11:40:05");
        assert_eq!(summary_date_text(&at(0, 5, 0)), "2026년 12월 17일 목요일 오전 12:05:00");
        assert_eq!(summary_date_text(&at(12, 0, 9)), "2026년 12월 17일 목요일 오후 12:00:09");
    }
}
