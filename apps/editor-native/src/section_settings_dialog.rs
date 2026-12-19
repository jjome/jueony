//! Hangul 2024's 구역 설정 (Ctrl+N,G) for the caret's section: 시작 쪽 번호, 개체 시작 번호
//! (그림·표·수식), the 첫 쪽에만 감추기 options, 빈 줄 감추기, 단 사이 간격, 기본 탭 간격 and
//! 적용 범위.

use std::cell::Cell;

use jueony_editor_native::{PageLength, SectionPageStart, SectionSettings, TextPosition};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckDlgButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const PAGE_KIND: u16 = 2600;
const PAGE_NUMBER: u16 = 2601;
/// 그림, 표, 수식: a 이어서/사용자 list and its number field, two ids apart.
const PICTURE_KIND: u16 = 2602;
const PICTURE_NUMBER: u16 = 2603;
const TABLE_KIND: u16 = 2604;
const TABLE_NUMBER: u16 = 2605;
const EQUATION_KIND: u16 = 2606;
const EQUATION_NUMBER: u16 = 2607;
const HIDE_HEADER: u16 = 2610;
const HIDE_FOOTER: u16 = 2611;
const HIDE_MASTER: u16 = 2612;
const HIDE_BORDER: u16 = 2613;
const HIDE_FILL: u16 = 2614;
const HIDE_EMPTY: u16 = 2615;
const COLUMN_GAP: u16 = 2620;
const TAB_SPACING: u16 = 2621;
const SCOPE: u16 = 2622;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
/// CBN_SELCHANGE
const SELECTION_CHANGED: u16 = 1;

const PAGE_KINDS: [&str; 4] = ["이어서", "홀수", "짝수", "사용자"];
const OBJECT_KINDS: [&str; 2] = ["이어서", "사용자"];

/// Where 설정 writes the values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// 현재 구역.
    Section,
    /// 문서 전체.
    Document,
    /// 새 구역으로: split at the caret and write into the new section.
    NewSection,
    /// 선택된 문자열: the block becomes a section of its own, split from what is before and after it.
    SelectedText,
    /// 선택된 구역: every section the block covers.
    SelectedSections,
}

impl Scope {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Scope::Section => "현재 구역",
            Scope::Document => "문서 전체",
            Scope::NewSection => "새 구역으로",
            Scope::SelectedText => "선택된 문자열",
            Scope::SelectedSections => "선택된 구역",
        }
    }
}

/// The 적용 범위 list, as Hangul 2024 offers it: with no block, 현재 구역, 문서 전체 and (where the
/// caret can split) 새 구역으로; with a block in one section, 선택된 문자열, 현재 구역 and 문서 전체;
/// with a block over `sections` of two or more, 선택된 구역, 선택된 문자열 and 문서 전체. The first is
/// the one shown.
pub(crate) fn offered_scopes(sections: Option<usize>, can_split: bool) -> Vec<Scope> {
    match sections {
        None if can_split => vec![Scope::Section, Scope::Document, Scope::NewSection],
        None => vec![Scope::Section, Scope::Document],
        Some(0 | 1) => vec![Scope::SelectedText, Scope::Section, Scope::Document],
        Some(_) => vec![Scope::SelectedSections, Scope::SelectedText, Scope::Document],
    }
}

/// The sections a block from `start` to `end` covers. A block that ends at a section's very start
/// does not cover that section (Hangul's 선택된 구역 leaves it alone too).
pub(crate) fn covered_sections(start: TextPosition, end: TextPosition) -> std::ops::RangeInclusive<usize> {
    let first = start.paragraph.section;
    let mut last = end.paragraph.section;
    if last > first && end.paragraph.index == 0 && end.byte == 0 {
        last -= 1;
    }
    first..=last
}

static LAYOUT: Layout = Layout {
    width: 470,
    height: 420,
    controls: &CONTROLS,
    decor: &[Decor::Frame([16, 11, 352, 398])],
};

static CONTROLS: [Control; 34] = [
    c(SET, Kind::DefaultButton, [379, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [379, 45, 80, 28], "취소"),
    c(0, Kind::Section, [32, 24, 321, 16], "시작 쪽 번호"),
    c(0, Kind::Label, [44, 47, 40, 20], "종류"),
    c(PAGE_KIND, Kind::Combo, [88, 45, 90, 23], ""),
    c(0, Kind::Label, [196, 47, 54, 20], "시작 번호"),
    field(PAGE_NUMBER, [254, 48, 62, 18], ""),
    c(PAGE_NUMBER + SPIN, Kind::Spin, [323, 44, 15, 25], ""),
    c(0, Kind::Section, [32, 82, 321, 16], "개체 시작 번호"),
    c(0, Kind::Label, [44, 105, 40, 20], "그림"),
    c(PICTURE_KIND, Kind::Combo, [88, 103, 90, 23], ""),
    field(PICTURE_NUMBER, [254, 106, 62, 18], ""),
    c(PICTURE_NUMBER + SPIN, Kind::Spin, [323, 102, 15, 25], ""),
    c(0, Kind::Label, [44, 133, 40, 20], "표"),
    c(TABLE_KIND, Kind::Combo, [88, 131, 90, 23], ""),
    field(TABLE_NUMBER, [254, 134, 62, 18], ""),
    c(TABLE_NUMBER + SPIN, Kind::Spin, [323, 130, 15, 25], ""),
    c(0, Kind::Label, [44, 161, 40, 20], "수식"),
    c(EQUATION_KIND, Kind::Combo, [88, 159, 90, 23], ""),
    field(EQUATION_NUMBER, [254, 162, 62, 18], ""),
    c(EQUATION_NUMBER + SPIN, Kind::Spin, [323, 158, 15, 25], ""),
    c(0, Kind::Section, [32, 196, 321, 16], "기타"),
    c(HIDE_HEADER, Kind::Check, [44, 218, 150, 20], "첫 쪽에만 머리말 감추기"),
    c(HIDE_FOOTER, Kind::Check, [200, 218, 150, 20], "첫 쪽에만 꼬리말 감추기"),
    c(HIDE_MASTER, Kind::Check, [44, 242, 150, 20], "첫 쪽에만 바탕쪽 감추기"),
    c(HIDE_BORDER, Kind::Check, [200, 242, 150, 20], "첫 쪽에만 테두리 감추기"),
    c(HIDE_FILL, Kind::Check, [44, 266, 150, 20], "첫 쪽에만 배경 감추기"),
    c(HIDE_EMPTY, Kind::Check, [200, 266, 150, 20], "빈 줄 감추기"),
    c(0, Kind::Label, [44, 299, 80, 20], "단 사이 간격"),
    field(COLUMN_GAP, [130, 300, 62, 18], "mm"),
    c(0, Kind::Label, [44, 327, 80, 20], "기본 탭 간격"),
    field(TAB_SPACING, [130, 328, 62, 18], "pt"),
    c(0, Kind::Section, [32, 358, 321, 16], "적용 범위"),
    c(SCOPE, Kind::Combo, [44, 378, 134, 23], ""),
];

/// What the dialog starts from and returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Values {
    pub(crate) settings: SectionSettings,
    /// 기본 탭 간격 in HWPUNIT; `None` greys the field (the section's spacing cannot be read).
    pub(crate) tabs: Option<PageLength>,
}

struct State {
    start: Values,
    /// The 적용 범위 entries, in order ([`offered_scopes`]).
    offered: Vec<Scope>,
    result: Cell<Option<(Values, Scope)>>,
}

/// Shows 구역 설정 over `start` with the `offered` 적용 범위 entries; returns the values and scope on 설정.
pub(crate) fn show(owner: HWND, start: Values, offered: Vec<Scope>) -> Option<(Values, Scope)> {
    let _units = hd::LengthUnits::enter();
    let state = State { start, offered, result: Cell::new(None) };
    let template = hd::template("구역 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

/// The 시작 쪽 번호 list entry and number for a start.
pub(crate) fn page_kind(start: SectionPageStart) -> (usize, u16) {
    match start {
        SectionPageStart::Continue => (0, 1),
        SectionPageStart::Odd => (1, 1),
        SectionPageStart::Even => (2, 1),
        SectionPageStart::Number(number) => (3, number),
    }
}

/// The start a 시작 쪽 번호 entry and typed number mean; `None` for a bad number under 사용자.
pub(crate) fn page_start(kind: usize, number: &str) -> Option<SectionPageStart> {
    Some(match kind {
        1 => SectionPageStart::Odd,
        2 => SectionPageStart::Even,
        3 => SectionPageStart::Number(crate::new_number_dialog::parse_start(number)?),
        _ => SectionPageStart::Continue,
    })
}

/// An object start: 0 (이어서) or a typed number from 1 under 사용자.
pub(crate) fn object_start(kind: usize, number: &str) -> Option<u16> {
    if kind == 0 { Some(0) } else { crate::new_number_dialog::parse_start(number) }
}

/// A typed 단 사이 간격 (in the field's unit) as HWPUNIT a section can store.
pub(crate) fn parse_column_gap(text: &str) -> Option<PageLength> {
    let units = crate::phrases::parse_length(text, "mm")?.round();
    (0.0..=f64::from(i16::MAX)).contains(&units).then(|| PageLength(units as u32))
}

/// A typed 기본 탭 간격 as HWPUNIT within what `section_tabs` accepts.
pub(crate) fn parse_tab_spacing(text: &str) -> Option<PageLength> {
    let units = crate::phrases::parse_length(text, "pt")?.round();
    (10.0..=999_900.0).contains(&units).then(|| PageLength(units as u32))
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn enable(window: HWND, id: u16, on: bool) {
    for id in [id, id + SPIN] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { EnableWindow(control, on) };
        }
    }
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), DLG_BUTTON_CHECK_STATE(u32::from(on))) };
}

fn ticked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == 1 }
}

fn focus(window: HWND, id: u16) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { SetFocus(Some(control)) };
    }
}

/// Greys each number field whose list says 이어서 (or 홀수/짝수 for the page).
fn refresh_numbers(window: HWND) {
    enable(window, PAGE_NUMBER, hd::combo_selection(window, PAGE_KIND) == Some(3));
    for kind in [PICTURE_KIND, TABLE_KIND, EQUATION_KIND] {
        enable(window, kind + 1, hd::combo_selection(window, kind) == Some(1));
    }
}

fn fill(window: HWND, state: &State) {
    let settings = state.start.settings;
    let (kind, number) = page_kind(settings.page_start);
    hd::fill_combo(window, PAGE_KIND, &PAGE_KINDS, kind);
    set_text(window, PAGE_NUMBER, &number.to_string());
    for (kind, start) in [
        (PICTURE_KIND, settings.picture_start), (TABLE_KIND, settings.table_start), (EQUATION_KIND, settings.equation_start),
    ] {
        hd::fill_combo(window, kind, &OBJECT_KINDS, usize::from(start != 0));
        set_text(window, kind + 1, &start.max(1).to_string());
    }
    for (id, on) in [
        (HIDE_HEADER, settings.hide_first_header), (HIDE_FOOTER, settings.hide_first_footer),
        (HIDE_MASTER, settings.hide_first_master_page), (HIDE_BORDER, settings.hide_first_border),
        (HIDE_FILL, settings.hide_first_fill), (HIDE_EMPTY, settings.hide_empty_lines),
    ] {
        tick(window, id, on);
    }
    set_text(window, COLUMN_GAP, &crate::phrases::format_length(f64::from(settings.column_spacing.0), "mm"));
    match state.start.tabs {
        Some(tabs) => set_text(window, TAB_SPACING, &crate::phrases::format_length(f64::from(tabs.0), "pt")),
        None => enable(window, TAB_SPACING, false),
    }
    let scopes: Vec<&str> = state.offered.iter().map(|scope| scope.name()).collect();
    hd::fill_combo(window, SCOPE, &scopes, 0);
    refresh_numbers(window);
}

/// Reads the fields; on a bad one, focuses it and returns `None`.
fn collect(window: HWND, state: &State) -> Option<Values> {
    let Some(page_start) = page_start(hd::combo_selection(window, PAGE_KIND).unwrap_or(0), &text(window, PAGE_NUMBER)) else {
        focus(window, PAGE_NUMBER);
        return None;
    };
    let mut objects = [0_u16; 3];
    for (slot, kind) in objects.iter_mut().zip([PICTURE_KIND, TABLE_KIND, EQUATION_KIND]) {
        let Some(start) = object_start(hd::combo_selection(window, kind).unwrap_or(0), &text(window, kind + 1)) else {
            focus(window, kind + 1);
            return None;
        };
        *slot = start;
    }
    let Some(column_spacing) = parse_column_gap(&text(window, COLUMN_GAP)) else {
        focus(window, COLUMN_GAP);
        return None;
    };
    let tabs = match state.start.tabs {
        Some(_) => {
            let Some(tabs) = parse_tab_spacing(&text(window, TAB_SPACING)) else {
                focus(window, TAB_SPACING);
                return None;
            };
            Some(tabs)
        }
        None => None,
    };
    // The fields show rounded lengths: an untouched field keeps the stored value exactly.
    let start = state.start;
    let same_length = |id: u16, stored: u32, suffix: &str| text(window, id) == crate::phrases::format_length(f64::from(stored), suffix);
    let column_spacing = if same_length(COLUMN_GAP, start.settings.column_spacing.0, "mm") { start.settings.column_spacing } else { column_spacing };
    let tabs = match (tabs, start.tabs) {
        (Some(_), Some(stored)) if same_length(TAB_SPACING, stored.0, "pt") => Some(stored),
        (tabs, _) => tabs,
    };
    Some(Values {
        settings: SectionSettings {
            page_start,
            picture_start: objects[0],
            table_start: objects[1],
            equation_start: objects[2],
            hide_first_header: ticked(window, HIDE_HEADER),
            hide_first_footer: ticked(window, HIDE_FOOTER),
            hide_first_master_page: ticked(window, HIDE_MASTER),
            hide_first_border: ticked(window, HIDE_BORDER),
            hide_first_fill: ticked(window, HIDE_FILL),
            hide_empty_lines: ticked(window, HIDE_EMPTY),
            column_spacing,
        },
        tabs,
    })
}

fn chosen_scope(window: HWND, state: &State) -> Scope {
    hd::combo_selection(window, SCOPE).and_then(|index| state.offered.get(index).copied())
        .or_else(|| state.offered.first().copied()).unwrap_or(Scope::Section)
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            fill(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (SET, 0) => {
            let Some(values) = collect(window, state) else { return 1 };
            state.result.set(Some((values, chosen_scope(window, state))));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        (PAGE_KIND | PICTURE_KIND | TABLE_KIND | EQUATION_KIND, SELECTION_CHANGED) => refresh_numbers(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_kinds_round_trip_and_reject_a_bad_user_number() {
        for start in [SectionPageStart::Continue, SectionPageStart::Odd, SectionPageStart::Even, SectionPageStart::Number(12)] {
            let (kind, number) = page_kind(start);
            assert_eq!(page_start(kind, &number.to_string()), Some(start));
        }
        assert_eq!(page_start(3, "0"), None);
        assert_eq!(page_start(3, "x"), None);
        // 이어서·홀수·짝수 ignore the number field.
        assert_eq!(page_start(1, "x"), Some(SectionPageStart::Odd));
    }

    /// The lists Hangul 2024 showed (12-12): a caret, a block inside one section, and a block over
    /// three sections.
    #[test]
    fn scopes_follow_what_hangul_offers_for_the_block() {
        let names = |scopes: Vec<Scope>| scopes.into_iter().map(Scope::name).collect::<Vec<_>>();
        assert_eq!(names(offered_scopes(None, true)), ["현재 구역", "문서 전체", "새 구역으로"]);
        assert_eq!(names(offered_scopes(None, false)), ["현재 구역", "문서 전체"]);
        assert_eq!(names(offered_scopes(Some(1), true)), ["선택된 문자열", "현재 구역", "문서 전체"]);
        assert_eq!(names(offered_scopes(Some(2), true)), ["선택된 구역", "선택된 문자열", "문서 전체"]);
    }

    #[test]
    fn a_block_ending_at_a_section_start_does_not_cover_that_section() {
        use jueony_editor_native::Paragraph;
        let at = |section: usize, index: usize, byte: usize| TextPosition { paragraph: Paragraph { section, index }, byte };
        assert_eq!(covered_sections(at(0, 0, 3), at(0, 2, 0)), 0..=0);
        assert_eq!(covered_sections(at(0, 0, 3), at(1, 0, 0)), 0..=0);
        assert_eq!(covered_sections(at(0, 0, 3), at(1, 0, 3)), 0..=1);
        assert_eq!(covered_sections(at(1, 2, 0), at(3, 1, 0)), 1..=3);
    }

    #[test]
    fn object_starts_are_zero_for_continue_and_positive_for_user() {
        assert_eq!(object_start(0, "x"), Some(0));
        assert_eq!(object_start(1, "4"), Some(4));
        assert_eq!(object_start(1, "0"), None);
    }

    #[test]
    fn lengths_stay_within_what_a_section_stores() {
        assert_eq!(parse_column_gap("0"), Some(PageLength(0)));
        assert_eq!(parse_column_gap("-1"), None);
        assert_eq!(parse_column_gap("200"), None);
        assert_eq!(parse_tab_spacing("40"), Some(PageLength(4000)));
        assert_eq!(parse_tab_spacing("0"), None);
    }
}
