//! Hangul 2024's 변경 내용 표시 설정 dialog: how insertions, deletions, changed lines and
//! format changes are marked, and the notes beside them. The choices are kept per user; the
//! page does not draw from them yet, which the caller says when they are saved.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckDlgButton, DLG_BUTTON_CHECK_STATE, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK,
    SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// Shape and colour combos, in rows: 삽입, 삭제, 변경된 부분, 서식.
const SHAPE: u16 = 2900;
const COLOUR: u16 = 2910;
const RECORD_FORMAT: u16 = 2920;
const BALLOONS: u16 = 2921;
const LINES: u16 = 2922;
const WIDTH: u16 = 2923;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const SHAPES: [&[&str]; 4] = [
    &["색만", "굵게", "기울임", "밑줄", "이중 밑줄"],
    &["취소선", "이중 취소선", "색만", "숨김"],
    &["바깥쪽 테두리", "왼쪽 테두리", "오른쪽 테두리", "없음"],
    &["없음", "색만", "굵게", "기울임", "밑줄"],
];
const COLOURS: [&str; 5] = ["만든 이별로", "빨강", "파랑", "초록", "검정"];

const fn row(index: u16, y: i32, label: &'static str) -> [Control; 4] {
    [
        c(0, Kind::Label, [42, y + 2, 62, 20], label),
        c(SHAPE + index, Kind::Combo, [106, y, 120, 23], ""),
        c(0, Kind::Label, [232, y + 2, 14, 20], "색"),
        c(COLOUR + index, Kind::Combo, [249, y, 120, 23], ""),
    ]
}

// Positions follow Hangul 2024's 변경 내용 표시 설정 (500 x 412 with its title bar).
static LAYOUT: Layout = Layout { width: 498, height: 381, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 381, 360])] };

static CONTROLS: [Control; 27] = {
    let rows = [row(0, 46, "삽입"), row(1, 76, "삭제"), row(2, 106, "변경된 부분"), row(3, 179, "서식")];
    let head = [
        c(SET, Kind::DefaultButton, [407, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [407, 45, 80, 28], "취소"),
        c(0, Kind::Section, [32, 24, 350, 16], "메모 및 변경 내용"),
    ];
    let tail = [
        c(0, Kind::Section, [32, 212, 350, 16], "서식"),
        c(RECORD_FORMAT, Kind::Check, [42, 234, 160, 20], "서식 변경 기록(&T)"),
        c(0, Kind::Section, [32, 261, 350, 16], "변경 안내문"),
        c(BALLOONS, Kind::Check, [42, 283, 240, 20], "변경 내용을 풍선 도움말로 표시(&P)"),
        c(LINES, Kind::Check, [42, 307, 220, 20], "텍스트와 연결된 선 표시(&S)"),
        c(0, Kind::Label, [42, 333, 52, 20], "너비 지정"),
        field(WIDTH, [100, 334, 44, 18], "mm"),
        c(WIDTH + SPIN, Kind::Spin, [173, 330, 15, 25], ""),
    ];
    let mut all = [c(0, Kind::Label, [0, 0, 0, 0], ""); 27];
    let mut at = 0;
    while at < 3 {
        all[at] = head[at];
        at += 1;
    }
    let mut line = 0;
    while line < 4 {
        let mut part = 0;
        while part < 4 {
            all[3 + line * 4 + part] = rows[line][part];
            part += 1;
        }
        line += 1;
    }
    let mut rest = 0;
    while rest < 8 {
        all[19 + rest] = tail[rest];
        rest += 1;
    }
    all
};

/// The saved choices: the four shapes, the four colours, the three boxes and the note width
/// in tenths of a millimetre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Display {
    pub(crate) shapes: [u8; 4],
    pub(crate) colours: [u8; 4],
    pub(crate) record_format: bool,
    pub(crate) balloons: bool,
    pub(crate) lines: bool,
    pub(crate) width: u16,
}

impl Default for Display {
    fn default() -> Self {
        Self { shapes: [0; 4], colours: [0; 4], record_format: true, balloons: true, lines: true, width: 550 }
    }
}

impl Display {
    /// One line of numbers, as kept in the profile.
    pub(crate) fn to_line(self) -> String {
        let mut parts: Vec<String> = self.shapes.iter().chain(&self.colours).map(u8::to_string).collect();
        parts.extend([self.record_format, self.balloons, self.lines].map(|on| u8::from(on).to_string()));
        parts.push(self.width.to_string());
        parts.join(",")
    }

    pub(crate) fn from_line(line: &str) -> Option<Self> {
        let numbers: Vec<u16> = line.trim().split(',').map(|part| part.trim().parse().ok()).collect::<Option<_>>()?;
        let [s0, s1, s2, s3, c0, c1, c2, c3, record, balloons, lines, width] = numbers.as_slice() else { return None };
        let small = |value: &u16, limit: usize| u8::try_from(*value).ok().filter(|value| usize::from(*value) < limit);
        Some(Self {
            shapes: [small(s0, SHAPES[0].len())?, small(s1, SHAPES[1].len())?, small(s2, SHAPES[2].len())?, small(s3, SHAPES[3].len())?],
            colours: [small(c0, 5)?, small(c1, 5)?, small(c2, 5)?, small(c3, 5)?],
            record_format: *record != 0,
            balloons: *balloons != 0,
            lines: *lines != 0,
            width: (*width).clamp(100, 2000),
        })
    }
}

/// The colour a 색 choice draws with; 만든 이별로 keeps the mark's own colour.
pub(crate) fn mark_colour(choice: u8, own: [u8; 3]) -> [u8; 3] {
    match choice {
        1 => [220, 40, 40],
        2 => [30, 110, 220],
        3 => [40, 150, 70],
        4 => [0, 0, 0],
        _ => own,
    }
}

impl Display {
    /// How many lines go under inserted text: two for 이중 밑줄, otherwise one.
    pub(crate) fn inserted_lines(self) -> u8 {
        if self.shapes[0] == 4 { 2 } else { 1 }
    }

    /// 삭제 › 숨김 leaves no mark where text was removed.
    pub(crate) fn shows_deleted(self) -> bool {
        self.shapes[1] != 3
    }
}

struct State {
    start: Display,
    result: Cell<Option<Display>>,
}

/// Shows 변경 내용 표시 설정 on `start`; returns the choices when 설정 is chosen.
pub(crate) fn choose_display(owner: HWND, start: Display) -> Option<Display> {
    let state = State { start, result: Cell::new(None) };
    // 단위 표시: the balloon width takes the chosen unit.
    let _units = hd::LengthUnits::enter();
    let template = hd::template("변경 내용 표시 설정", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.get()
}

fn read(window: HWND, start: Display) -> Display {
    let pick = |id: u16, fallback: u8| hd::combo_selection(window, id).map_or(fallback, |index| index as u8);
    let checked = |id: u16| unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0;
    let mut display = start;
    for index in 0..4 {
        display.shapes[index] = pick(SHAPE + index as u16, start.shapes[index]);
        display.colours[index] = pick(COLOUR + index as u16, start.colours[index]);
    }
    display.record_format = checked(RECORD_FORMAT);
    display.balloons = checked(BALLOONS);
    display.lines = checked(LINES);
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(WIDTH)) } {
        let mut buffer = [0_u16; 16];
        let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
        if let Some(mm) = crate::look_dialogs::memo_width_mm(&String::from_utf16_lossy(&buffer[..length])) {
            if mm.is_finite() {
                display.width = ((mm * 10.0).round() as i64).clamp(100, 2000) as u16;
            }
        }
    }
    display
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() } {
            let start = state.start;
            for index in 0..4 {
                hd::fill_combo(window, SHAPE + index as u16, SHAPES[index], usize::from(start.shapes[index]));
                hd::fill_combo(window, COLOUR + index as u16, &COLOURS, usize::from(start.colours[index]));
            }
            for (id, on) in [(RECORD_FORMAT, start.record_format), (BALLOONS, start.balloons), (LINES, start.lines)] {
                let _ = unsafe { CheckDlgButton(window, i32::from(id), DLG_BUTTON_CHECK_STATE(u32::from(on))) };
            }
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(WIDTH)) } {
                let wide: Vec<u16> = crate::look_dialogs::memo_width_text(start.width).encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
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
            state.result.set(Some(read(window, state.start)));
            let _ = unsafe { EndDialog(window, SET as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::Display;

    #[test]
    fn the_choices_decide_how_marks_are_drawn() {
        let plain = Display::default();
        assert_eq!((plain.inserted_lines(), plain.shows_deleted()), (1, true));
        let chosen = Display { shapes: [4, 3, 0, 0], ..plain };
        assert_eq!((chosen.inserted_lines(), chosen.shows_deleted()), (2, false));
        assert_eq!(super::mark_colour(0, [1, 2, 3]), [1, 2, 3]);
        assert_eq!(super::mark_colour(3, [1, 2, 3]), [40, 150, 70]);
    }

    #[test]
    fn the_choices_round_trip_through_their_line() {
        let display = Display { shapes: [1, 2, 3, 4], colours: [0, 1, 2, 3], record_format: false, balloons: true, lines: false, width: 420 };
        assert_eq!(Display::from_line(&display.to_line()), Some(display));
        assert_eq!(Display::from_line(&Display::default().to_line()), Some(Display::default()));
        assert_eq!(Display::from_line("9,0,0,0,0,0,0,0,1,1,1,550"), None, "a shape the list does not have");
        assert_eq!(Display::from_line("1,2,3"), None);
    }
}
