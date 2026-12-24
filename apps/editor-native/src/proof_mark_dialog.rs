//! Hangul 2024's 교정 부호 dialog: the twenty marks in Hangul's grid, the two 자리 옮김표 with
//! their distances, and 내용 입력 for marks that carry wording. Caret
//! marks are greyed while text is selected and text marks while it is not.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FIRST: u16 = 3100;
const LAST: u16 = FIRST + 19;
const TEXT: u16 = 3130;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// Hangul's grid, row by row: the label and Jueony's engine kind (None: not placed yet).
pub(crate) const MARKS: [(&str, Option<u8>); 20] = [
    ("띄움표", Some(9)), ("넣음표", Some(10)), ("부호 넣음표", Some(11)),
    ("줄 바꿈표", Some(12)), ("줄 비움표", Some(13)), ("메모 고침표", Some(14)),
    ("고침표", Some(1)), ("뺌표", Some(0)), ("지움표", Some(2)),
    ("붙임표", Some(3)), ("줄 붙임표", Some(4)), ("줄 이음표", Some(15)),
    ("톱니표", Some(5)), ("생각표", Some(6)), ("칭찬표", Some(7)),
    ("줄표", Some(8)), ("자리 바꿈표", Some(16)), ("줄 서로 바꿈표", Some(17)),
    ("오른 자리 옮김표", Some(18)), ("왼 자리 옮김표", Some(19)),
];

/// Engine kinds that need 내용 입력.
pub(crate) fn needs_text(kind: u8) -> bool {
    matches!(kind, 1 | 10 | 11 | 14)
}

/// 자리 옮김표: their 시작 위치 and 간격 fields.
fn distance_fields(kind: u8) -> Option<[u16; 2]> {
    match kind {
        18 => Some([3140, 3141]),
        19 => Some([3142, 3143]),
        _ => None,
    }
}

/// The wording the engine keeps for a 자리 옮김표: start and distance in HWPUNIT.
fn distance_text(start: &str, distance: &str) -> Option<String> {
    let points = |text: &str| text.trim().trim_end_matches("pt").trim().parse::<f64>().ok()
        .filter(|value| (0.0..=1000.0).contains(value)).map(|value| (value * 100.0).round() as u32);
    let (start, distance) = (points(start)?, points(distance)?);
    (distance > 0).then(|| format!("{start},{distance}"))
}

const fn mark(index: u16, column: i32, row: i32) -> Control {
    c(FIRST + index, Kind::Radio, [46 + column * 124, 56 + row * 24, 118, 20], MARKS[index as usize].0)
}

static LAYOUT: Layout = Layout { width: 545, height: 373, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 40] = [
    c(INSERT, Kind::DefaultButton, [450, 14, 90, 26], "넣기(&D)"),
    c(CANCEL, Kind::Button, [450, 46, 90, 26], "취소"),
    c(0, Kind::Section, [30, 32, 396, 16], "교정 부호 선택"),
    mark(0, 0, 0), mark(1, 1, 0), mark(2, 2, 0),
    mark(3, 0, 1), mark(4, 1, 1), mark(5, 2, 1),
    mark(6, 0, 2), mark(7, 1, 2), mark(8, 2, 2),
    mark(9, 0, 3), mark(10, 1, 3), mark(11, 2, 3),
    mark(12, 0, 4), mark(13, 1, 4), mark(14, 2, 4),
    mark(15, 0, 5), mark(16, 1, 5), mark(17, 2, 5),
    c(FIRST + 18, Kind::Radio, [46, 200, 180, 20], "오른 자리 옮김표"),
    c(0, Kind::Label, [64, 226, 60, 20], "시작 위치"),
    Control { unit: "pt", ..field(3140, [122, 224, 70, 22], "") },
    c(3140 + SPIN, Kind::Spin, [194, 222, 15, 25], ""),
    c(0, Kind::Label, [214, 226, 30, 20], "부터"),
    Control { unit: "pt", ..field(3141, [246, 224, 70, 22], "") },
    c(3141 + SPIN, Kind::Spin, [318, 222, 15, 25], ""),
    c(0, Kind::Label, [338, 226, 90, 20], "간격만큼 옮김"),
    c(FIRST + 19, Kind::Radio, [46, 254, 180, 20], "왼 자리 옮김표"),
    c(0, Kind::Label, [64, 280, 60, 20], "시작 위치"),
    Control { unit: "pt", ..field(3142, [122, 278, 70, 22], "") },
    c(3142 + SPIN, Kind::Spin, [194, 276, 15, 25], ""),
    c(0, Kind::Label, [214, 280, 30, 20], "부터"),
    Control { unit: "pt", ..field(3143, [246, 278, 70, 22], "") },
    c(3143 + SPIN, Kind::Spin, [318, 276, 15, 25], ""),
    c(0, Kind::Label, [338, 280, 90, 20], "간격만큼 옮김"),
    c(0, Kind::Section, [30, 310, 396, 16], "내용 입력"),
    c(0, Kind::Label, [46, 336, 70, 20], "입력할 내용"),
    field(TEXT, [116, 334, 300, 22], ""),
];

struct State {
    /// Text is selected: marks over text are offered, caret marks are not.
    selection: bool,
    initial: Cell<Option<u8>>,
    result: RefCell<Option<(u8, String)>>,
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn available(kind: Option<u8>, selection: bool) -> bool {
    // 오른·왼 자리 옮김표 go at a bare caret too, as in Hangul 2024 (12-24).
    kind.is_some_and(|kind| matches!(kind, 18 | 19) || !matches!(kind, 9..=13) == selection)
}

fn chosen(window: HWND) -> Option<u8> {
    (FIRST..=LAST).find(|id| (unsafe { IsDlgButtonChecked(window, i32::from(*id)) }) == BST_CHECKED.0)
        .and_then(|id| MARKS[usize::from(id - FIRST)].1)
}

fn text(window: HWND) -> String {
    field_text(window, TEXT)
}

fn field_text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn enable(window: HWND, id: u16, enabled: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, enabled) };
    }
}

/// 내용 입력 is open only for marks that carry wording.
fn refresh(window: HWND) {
    let kind = chosen(window);
    enable(window, TEXT, kind.is_some_and(needs_text));
    for (mark, ids) in [(18, [3140, 3141]), (19, [3142, 3143])] {
        ids.into_iter().for_each(|id| enable(window, id, kind == Some(mark)));
    }
}

/// Shows 교정 부호 with `initial` chosen; returns the engine kind and wording for 넣기.
pub(crate) fn choose_mark(owner: HWND, selection: bool, initial: Option<u8>) -> Option<(u8, String)> {
    let state = State { selection, initial: Cell::new(initial), result: RefCell::new(None) };
    let template = hd::template("교정 부호", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let Some(state) = state(window) else { return 1 };
        for (index, (_, kind)) in MARKS.iter().enumerate() {
            enable(window, FIRST + index as u16, available(*kind, state.selection));
        }
        let start = state.initial.get().filter(|kind| available(Some(*kind), state.selection))
            .or_else(|| MARKS.iter().find_map(|(_, kind)| kind.filter(|kind| available(Some(*kind), state.selection))));
        if let Some(index) = start.and_then(|kind| MARKS.iter().position(|(_, other)| *other == Some(kind))) {
            let _ = unsafe { CheckRadioButton(window, i32::from(FIRST), i32::from(LAST), i32::from(FIRST + index as u16)) };
        }
        // Hangul 2024 starts 시작 위치 at 0.0 pt and the distance at 10.0 pt (12-24).
        for (id, value) in [(3140_u16, "0.0"), (3141, "10.0"), (3142, "0.0"), (3143, "10.0")] {
            let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW(window, i32::from(id), windows::core::PCWSTR(wide.as_ptr()))
            };
        }
        refresh(window);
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
        (INSERT, 0) => {
            let Some(kind) = chosen(window) else { return 1 };
            if let Some([start, distance]) = distance_fields(kind) {
                if let Some(text) = distance_text(&field_text(window, start), &field_text(window, distance)) {
                    *state.result.borrow_mut() = Some((kind, text));
                    let _ = unsafe { EndDialog(window, INSERT as isize) };
                }
                return 1;
            }
            let wording = text(window).trim().to_owned();
            if needs_text(kind) && wording.is_empty() {
                return 1;
            }
            // 부호 넣음표 takes a full stop or a comma only, as Hangul 2024 says in these words (12-24).
            if kind == 11 && !matches!(wording.as_str(), "." | ",") {
                let wide: Vec<u16> = "부호 넣음표는 마침표(.)와 쉼표(,)만 넣을 수 있습니다.".encode_utf16().chain([0]).collect();
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        Some(window), windows::core::PCWSTR(wide.as_ptr()), windows::core::w!("교정 부호"),
                        windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
                    )
                };
                return 1;
            }
            *state.result.borrow_mut() = Some((kind, if needs_text(kind) { wording } else { String::new() }));
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        (id, 0) if (FIRST..=LAST).contains(&id) => refresh(window),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{MARKS, available};

    #[test]
    fn the_grid_offers_each_placed_mark_once_and_by_selection() {
        let mut kinds: Vec<u8> = MARKS.iter().filter_map(|(_, kind)| *kind).collect();
        kinds.sort_unstable();
        assert_eq!(kinds, (0..20).collect::<Vec<u8>>());
        assert_eq!(super::distance_text("10", "5.5 pt").as_deref(), Some("1000,550"));
        assert!(available(Some(0), true) && !available(Some(0), false));
        assert!(available(Some(9), false) && !available(Some(9), true));
        assert!(!available(None, true));
    }
}
