//! The dialogs of XML 문서 (a list to choose from, and one 필드's definition), 점자로 바꾸기 설정
//! and DAISY로 저장하기.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL,
    LB_SETCURSEL, SW_HIDE, SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::braille::BrailleSettings;
use crate::daisy::DaisySettings;
use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field};
use crate::mail_merge_dialog::{STATE, enable, run};
use crate::xml_schema::{Facets, Node, ValueType, valid_name};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// LBN_DBLCLK.
const DOUBLE_CLICK: u16 = 2;
/// LB_GETSEL.
const GET_SELECTED: u32 = 0x0187;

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

fn hide(window: HWND, id: u16) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { ShowWindow(control, SW_HIDE) };
    }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn end(window: HWND, result: u16) {
    let _ = unsafe { EndDialog(window, result as isize) };
}

/// The state `run` handed the dialog, stored when it opened.
unsafe fn state_of<'a, T>(window: HWND) -> Option<&'a T> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const T).as_ref() }
}

fn opened(window: HWND, parameter: LPARAM, layout: &'static Layout) {
    unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
    hd::place(window, unsafe { GetParent(window) }.ok(), layout);
}

// 목록에서 고르기

const LIST: u16 = 3100;
const MULTI: u16 = 3101;
const LIST_LABEL: u16 = 3102;
const LIST_NOTE: u16 = 3103;
const ACTIONS: [u16; 4] = [OK, 3111, 3112, 3113];

static CHOOSE_LAYOUT: Layout = Layout { width: 600, height: 440, controls: &CHOOSE_CONTROLS, decor: &[] };

static CHOOSE_CONTROLS: [Control; 9] = [
    c(OK, Kind::DefaultButton, [460, 14, 124, 28], ""),
    c(ACTIONS[1], Kind::Button, [460, 48, 124, 28], ""),
    c(ACTIONS[2], Kind::Button, [460, 82, 124, 28], ""),
    c(ACTIONS[3], Kind::Button, [460, 116, 124, 28], ""),
    c(CANCEL, Kind::Button, [460, 160, 124, 28], "취소"),
    c(LIST_LABEL, Kind::Label, [16, 12, 430, 22], ""),
    c(LIST, Kind::List, [16, 40, 430, 310], ""),
    c(MULTI, Kind::MultiList, [16, 40, 430, 310], ""),
    c(LIST_NOTE, Kind::Status, [16, 362, 568, 66], ""),
];

/// What [`choose`] shows.
pub(crate) struct Choice<'a> {
    pub(crate) title: &'a str,
    pub(crate) label: &'a str,
    pub(crate) rows: Vec<String>,
    /// One to four buttons; the first one is also a double click.
    pub(crate) actions: &'a [&'a str],
    /// Whether more than one row may be chosen.
    pub(crate) several: bool,
    pub(crate) note: &'a str,
}

struct ChooseState<'a> {
    choice: Choice<'a>,
    result: RefCell<Option<(usize, Vec<usize>)>>,
}

/// The button pressed and the rows chosen then (possibly none); `None` when cancelled.
pub(crate) fn choose(owner: HWND, choice: Choice<'_>) -> Option<(usize, Vec<usize>)> {
    let title = choice.title;
    let state = ChooseState { choice, result: RefCell::new(None) };
    run(owner, title, &CHOOSE_LAYOUT, &state, choose_proc);
    state.result.into_inner()
}

fn chosen_rows(window: HWND, choice: &Choice<'_>) -> Vec<usize> {
    let id = if choice.several { MULTI } else { LIST };
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return Vec::new() };
    if choice.several {
        (0..choice.rows.len()).filter(|row| unsafe { SendMessageW(list, GET_SELECTED, Some(WPARAM(*row)), None) }.0 > 0).collect()
    } else {
        usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok().into_iter().collect()
    }
}

unsafe extern "system" fn choose_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        opened(window, parameter, &CHOOSE_LAYOUT);
        let Some(state) = (unsafe { state_of::<ChooseState<'_>>(window) }) else { return 1 };
        let choice = &state.choice;
        for (index, id) in ACTIONS.iter().enumerate() {
            match choice.actions.get(index) {
                Some(label) => set_text(window, *id, label),
                None => hide(window, *id),
            }
        }
        let (shown, other) = if choice.several { (MULTI, LIST) } else { (LIST, MULTI) };
        hide(window, other);
        set_text(window, LIST_LABEL, choice.label);
        set_text(window, LIST_NOTE, choice.note);
        if let Ok(list) = unsafe { GetDlgItem(Some(window), i32::from(shown)) } {
            for row in &choice.rows {
                let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
                unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
            }
            if !choice.several {
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
            }
        }
        return 1;
    }
    let Some(state) = (unsafe { state_of::<ChooseState<'_>>(window) }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        end(window, CANCEL);
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    let action = match (id, code) {
        (CANCEL, 0) => {
            end(window, CANCEL);
            return 1;
        }
        (LIST, DOUBLE_CLICK) => Some(0),
        (_, 0) => ACTIONS.iter().position(|action| *action == id).filter(|index| *index < state.choice.actions.len()),
        _ => None,
    };
    let Some(action) = action else { return 0 };
    *state.result.borrow_mut() = Some((action, chosen_rows(window, &state.choice)));
    end(window, OK);
    1
}

// 필드 정의

const FIELD_NAME: u16 = 3120;
const FIELD_PARENT: u16 = 3121;
const FIELD_TYPE: u16 = 3122;
const FIELD_REQUIRED: u16 = 3123;
const FIELD_REPEATS: u16 = 3124;
const FIELD_ATTRIBUTE: u16 = 3125;
const FIELD_CHOICES: u16 = 3126;
const FIELD_PATTERN: u16 = 3127;
const FIELD_LEAST: u16 = 3128;
const FIELD_MOST: u16 = 3129;
const FIELD_LENGTH: u16 = 3130;
const FIELD_STATUS: u16 = 3131;
const FIELD_LABEL: u16 = 3132;

static FIELD_LAYOUT: Layout = Layout { width: 560, height: 480, controls: &FIELD_CONTROLS, decor: &[] };

static FIELD_CONTROLS: [Control; 25] = [
    c(OK, Kind::DefaultButton, [460, 14, 84, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [460, 48, 84, 28], "취소"),
    c(0, Kind::Label, [16, 16, 100, 22], "필드 이름(&N):"),
    field(FIELD_NAME, [124, 16, 310, 20], ""),
    c(0, Kind::Label, [16, 50, 100, 22], "설명(&B):"),
    field(FIELD_LABEL, [124, 50, 310, 20], ""),
    c(0, Kind::Label, [16, 84, 100, 22], "들어갈 그룹(&G):"),
    c(FIELD_PARENT, Kind::Combo, [120, 82, 318, 26], ""),
    c(0, Kind::Label, [16, 118, 100, 22], "종류(&T):"),
    c(FIELD_TYPE, Kind::Combo, [120, 116, 160, 26], ""),
    c(FIELD_REQUIRED, Kind::Check, [120, 150, 100, 22], "필수(&R)"),
    c(FIELD_REPEATS, Kind::Check, [226, 150, 110, 22], "여러 번(&M)"),
    c(FIELD_ATTRIBUTE, Kind::Check, [342, 150, 110, 22], "속성으로(&A)"),
    c(0, Kind::Section, [16, 184, 528, 22], "값의 범위"),
    c(0, Kind::Label, [16, 214, 100, 22], "고를 값(&E):"),
    c(FIELD_CHOICES, Kind::TextArea, [124, 214, 410, 86], ""),
    c(0, Kind::Label, [16, 316, 100, 22], "정규식(&P):"),
    field(FIELD_PATTERN, [124, 316, 410, 20], ""),
    c(0, Kind::Label, [16, 350, 100, 22], "가장 작은 값:"),
    field(FIELD_LEAST, [124, 350, 130, 20], ""),
    c(0, Kind::Label, [280, 350, 100, 22], "가장 큰 값:"),
    field(FIELD_MOST, [390, 350, 144, 20], ""),
    c(0, Kind::Label, [16, 384, 100, 22], "최대 글자 수:"),
    field(FIELD_LENGTH, [124, 384, 130, 20], ""),
    c(FIELD_STATUS, Kind::Status, [16, 420, 528, 48], ""),
];

struct FieldState<'a> {
    parents: &'a [String],
    parent: usize,
    node: Option<&'a Node>,
    taken: &'a dyn Fn(usize, &str) -> bool,
    result: RefCell<Option<(usize, Node)>>,
}

/// 필드 생성 and 필드 종류 바꾸기: the group chosen among `parents` and the field. With `node` its
/// name, group and kind of node stay. `taken` tells whether a group already has a name.
pub(crate) fn define_field(
    owner: HWND, title: &str, parents: &[String], parent: usize, node: Option<&Node>, taken: &dyn Fn(usize, &str) -> bool,
) -> Option<(usize, Node)> {
    let state = FieldState { parents, parent, node, taken, result: RefCell::new(None) };
    run(owner, title, &FIELD_LAYOUT, &state, field_proc);
    state.result.into_inner()
}

/// The field the dialog describes, or what is wrong with it.
fn read_field(window: HWND, state: &FieldState<'_>) -> Result<(usize, Node), String> {
    let parent = hd::combo_selection(window, FIELD_PARENT).unwrap_or(state.parent);
    let kind = hd::combo_selection(window, FIELD_TYPE).and_then(|index| ValueType::ALL.get(index).copied()).unwrap_or(ValueType::Text);
    let mut node = match state.node {
        Some(node) => Node { value: Some(kind), ..node.clone() },
        None => {
            let name = text(window, FIELD_NAME).trim().to_owned();
            if !valid_name(&name) {
                return Err("필드 이름은 글자나 _로 시작하고 빈칸이 없어야 합니다.".to_owned());
            }
            let name = if checked(window, FIELD_ATTRIBUTE) { format!("@{name}") } else { name };
            if (state.taken)(parent, &name) {
                return Err("그룹에 같은 이름의 필드가 있습니다.".to_owned());
            }
            Node::leaf(&name, kind)
        }
    };
    node.label = text(window, FIELD_LABEL).trim().to_owned();
    node.min = u32::from(checked(window, FIELD_REQUIRED));
    node.max = if checked(window, FIELD_REPEATS) && !node.name.starts_with('@') { None } else { Some(1) };
    let filled = |id: u16| Some(text(window, id).trim().to_owned()).filter(|value| !value.is_empty());
    let number = |id: u16| -> Result<Option<(String, bool)>, String> {
        let Some(value) = filled(id) else { return Ok(None) };
        // The bound must be a value of the chosen type itself.
        let problems = crate::xml_schema::check_value(kind, &Facets::default(), &value);
        if problems.is_empty() && kind != ValueType::Text { Ok(Some((value, true))) } else { Err("가장 작은 값과 큰 값은 고른 종류의 값이어야 합니다.".to_owned()) }
    };
    let length = match filled(FIELD_LENGTH) {
        Some(value) => Some(value.parse::<usize>().map_err(|_| "최대 글자 수는 수로 적어야 합니다.".to_owned())?),
        None => None,
    };
    let pattern = filled(FIELD_PATTERN);
    if let Some(pattern) = &pattern {
        if crate::xml_pattern::matches(pattern, "").is_none() {
            return Err("읽을 수 없는 정규식입니다.".to_owned());
        }
    }
    node.facets = Facets {
        choices: text(window, FIELD_CHOICES).lines().map(str::trim).filter(|choice| !choice.is_empty()).map(str::to_owned).collect(),
        patterns: pattern.into_iter().collect(),
        max_length: length,
        least: number(FIELD_LEAST)?,
        most: number(FIELD_MOST)?,
        ..state.node.filter(|node| node.value == Some(kind)).map(|node| node.facets.clone()).unwrap_or_default()
    };
    Ok((parent, node))
}

unsafe extern "system" fn field_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        opened(window, parameter, &FIELD_LAYOUT);
        let Some(state) = (unsafe { state_of::<FieldState<'_>>(window) }) else { return 1 };
        let parents: Vec<&str> = state.parents.iter().map(String::as_str).collect();
        hd::fill_combo(window, FIELD_PARENT, &parents, state.parent);
        let types: Vec<&str> = ValueType::ALL.iter().map(|kind| kind.label()).collect();
        let kind = state.node.and_then(|node| node.value).unwrap_or(ValueType::Text);
        hd::fill_combo(window, FIELD_TYPE, &types, ValueType::ALL.iter().position(|known| *known == kind).unwrap_or(0));
        set_text(window, FIELD_STATUS, "고를 값은 한 줄에 하나씩 적습니다. 비워 두면 아무 값이나 넣을 수 있습니다.");
        if let Some(node) = state.node {
            set_text(window, FIELD_NAME, node.name.trim_start_matches('@'));
            set_text(window, FIELD_LABEL, &node.label);
            check(window, FIELD_REQUIRED, node.min > 0);
            check(window, FIELD_REPEATS, node.repeats());
            check(window, FIELD_ATTRIBUTE, node.name.starts_with('@'));
            set_text(window, FIELD_CHOICES, &node.facets.choices.join("\r\n"));
            set_text(window, FIELD_PATTERN, node.facets.patterns.first().map_or("", String::as_str));
            set_text(window, FIELD_LEAST, node.facets.least.as_ref().map_or("", |(bound, _)| bound));
            set_text(window, FIELD_MOST, node.facets.most.as_ref().map_or("", |(bound, _)| bound));
            set_text(window, FIELD_LENGTH, &node.facets.max_length.map(|length| length.to_string()).unwrap_or_default());
            for id in [FIELD_NAME, FIELD_PARENT, FIELD_ATTRIBUTE] {
                enable(window, id, false);
            }
            enable(window, FIELD_REPEATS, !node.name.starts_with('@'));
        }
        return 1;
    }
    let Some(state) = (unsafe { state_of::<FieldState<'_>>(window) }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        end(window, CANCEL);
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => end(window, CANCEL),
        (OK, 0) => match read_field(window, state) {
            Ok(result) => {
                *state.result.borrow_mut() = Some(result);
                end(window, OK);
            }
            Err(problem) => set_text(window, FIELD_STATUS, &problem),
        },
        _ => return 0,
    }
    1
}

// 이름과 확인 한 가지

const NAME: u16 = 3140;
const NAME_CHECK: u16 = 3141;
const NAME_LABEL: u16 = 3142;

static NAME_LAYOUT: Layout = Layout { width: 420, height: 110, controls: &NAME_CONTROLS, decor: &[] };

static NAME_CONTROLS: [Control; 5] = [
    c(OK, Kind::DefaultButton, [320, 14, 84, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [320, 48, 84, 28], "취소"),
    c(NAME_LABEL, Kind::Label, [16, 12, 290, 22], ""),
    field(NAME, [20, 40, 280, 20], ""),
    c(NAME_CHECK, Kind::Check, [16, 74, 290, 22], ""),
];

struct NameState<'a> {
    label: &'a str,
    name: &'a str,
    check: Option<(&'a str, bool)>,
    result: RefCell<Option<(String, bool)>>,
}

/// Asks for one name and, with `check`, one yes or no.
pub(crate) fn name(owner: HWND, title: &str, label: &str, name: &str, check: Option<(&str, bool)>) -> Option<(String, bool)> {
    let state = NameState { label, name, check, result: RefCell::new(None) };
    run(owner, title, &NAME_LAYOUT, &state, name_proc);
    state.result.into_inner()
}

unsafe extern "system" fn name_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        opened(window, parameter, &NAME_LAYOUT);
        let Some(state) = (unsafe { state_of::<NameState<'_>>(window) }) else { return 1 };
        set_text(window, NAME_LABEL, state.label);
        set_text(window, NAME, state.name);
        match state.check {
            Some((label, on)) => {
                set_text(window, NAME_CHECK, label);
                check(window, NAME_CHECK, on);
            }
            None => hide(window, NAME_CHECK),
        }
        return 1;
    }
    let Some(state) = (unsafe { state_of::<NameState<'_>>(window) }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        end(window, CANCEL);
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => end(window, CANCEL),
        (OK, 0) => {
            let typed = text(window, NAME).trim().to_owned();
            if !typed.is_empty() {
                *state.result.borrow_mut() = Some((typed, checked(window, NAME_CHECK)));
                end(window, OK);
            }
        }
        _ => return 0,
    }
    1
}

// 점자로 바꾸기 설정

/// Where braille goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BrailleOutput {
    #[default]
    Document,
    Brf,
    Text,
}

impl BrailleOutput {
    pub(crate) const ALL: [Self; 3] = [Self::Document, Self::Brf, Self::Text];
}

const CELLS: u16 = 3150;
const LINES: u16 = 3151;
const PAGE_NUMBERS: u16 = 3152;
const CONTRACTED: u16 = 3153;
const OUTPUT: u16 = 3154;
const BRAILLE_STATUS: u16 = 3155;

static BRAILLE_LAYOUT: Layout = Layout { width: 440, height: 270, controls: &BRAILLE_CONTROLS, decor: &[] };

static BRAILLE_CONTROLS: [Control; 15] = [
    c(OK, Kind::DefaultButton, [340, 14, 84, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [340, 48, 84, 28], "취소"),
    c(0, Kind::Section, [16, 12, 310, 22], "점자 용지"),
    c(0, Kind::Label, [28, 42, 130, 22], "한 줄의 칸 수(&C):"),
    field(CELLS, [166, 42, 60, 20], "칸"),
    c(CELLS + SPIN, Kind::Spin, [254, 42, 16, 20], ""),
    c(0, Kind::Label, [28, 76, 130, 22], "한 쪽의 줄 수(&L):"),
    field(LINES, [166, 76, 60, 20], "줄"),
    c(LINES + SPIN, Kind::Spin, [254, 76, 16, 20], ""),
    c(PAGE_NUMBERS, Kind::Check, [28, 108, 290, 22], "쪽마다 마지막 줄에 쪽 번호 넣기(&N)"),
    c(0, Kind::Section, [16, 138, 408, 22], "바꾸기"),
    c(CONTRACTED, Kind::Check, [28, 164, 390, 22], "약자와 약어 쓰기(&A)"),
    c(0, Kind::Label, [28, 194, 130, 22], "결과(&O):"),
    c(OUTPUT, Kind::Combo, [162, 192, 250, 26], ""),
    c(BRAILLE_STATUS, Kind::Status, [16, 226, 408, 36], ""),
];

struct BrailleState {
    settings: (BrailleSettings, BrailleOutput),
    result: RefCell<Option<(BrailleSettings, BrailleOutput)>>,
}

/// 점자로 바꾸기 설정.
pub(crate) fn braille(owner: HWND, settings: BrailleSettings, output: BrailleOutput) -> Option<(BrailleSettings, BrailleOutput)> {
    let state = BrailleState { settings: (settings, output), result: RefCell::new(None) };
    run(owner, "점자로 바꾸기 설정", &BRAILLE_LAYOUT, &state, braille_proc);
    state.result.into_inner()
}

unsafe extern "system" fn braille_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        opened(window, parameter, &BRAILLE_LAYOUT);
        let Some(state) = (unsafe { state_of::<BrailleState>(window) }) else { return 1 };
        let (settings, output) = state.settings;
        set_text(window, CELLS, &settings.cells.to_string());
        set_text(window, LINES, &settings.lines.to_string());
        check(window, PAGE_NUMBERS, settings.page_numbers);
        check(window, CONTRACTED, settings.contracted);
        let selected = BrailleOutput::ALL.iter().position(|known| *known == output).unwrap_or(0);
        hd::fill_combo(window, OUTPUT, &["새 문서", "점자 파일 (*.brf)", "유니코드 점자 텍스트 (*.txt)"], selected);
        return 1;
    }
    let Some(state) = (unsafe { state_of::<BrailleState>(window) }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        end(window, CANCEL);
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => end(window, CANCEL),
        (OK, 0) => {
            let cells = text(window, CELLS).trim().parse::<usize>().ok().filter(|count| BrailleSettings::CELLS.contains(count));
            let lines = text(window, LINES).trim().parse::<usize>().ok().filter(|count| BrailleSettings::LINES.contains(count));
            let (Some(cells), Some(lines)) = (cells, lines) else {
                set_text(window, BRAILLE_STATUS, "한 줄은 10~100칸, 한 쪽은 4~100줄로 정합니다.");
                return 1;
            };
            let output = hd::combo_selection(window, OUTPUT).and_then(|index| BrailleOutput::ALL.get(index).copied()).unwrap_or_default();
            let settings = BrailleSettings { cells, lines, page_numbers: checked(window, PAGE_NUMBERS), contracted: checked(window, CONTRACTED) };
            *state.result.borrow_mut() = Some((settings, output));
            end(window, OK);
        }
        _ => return 0,
    }
    1
}

// DAISY로 저장하기

const TITLE: u16 = 3160;
const AUTHOR: u16 = 3161;
const PUBLISHER: u16 = 3162;
const LANGUAGE: u16 = 3163;
const PAGES: u16 = 3164;
const PICTURES: u16 = 3165;
const NOTES: u16 = 3166;
const DEPTH: u16 = 3167;
const DAISY_STATUS: u16 = 3168;

static DAISY_LAYOUT: Layout = Layout { width: 500, height: 320, controls: &DAISY_CONTROLS, decor: &[] };

static DAISY_CONTROLS: [Control; 18] = [
    c(OK, Kind::DefaultButton, [400, 14, 84, 28], "저장(&D)"),
    c(CANCEL, Kind::Button, [400, 48, 84, 28], "취소"),
    c(0, Kind::Section, [16, 12, 370, 22], "책 정보"),
    c(0, Kind::Label, [28, 42, 90, 22], "제목(&T):"),
    field(TITLE, [126, 42, 250, 20], ""),
    c(0, Kind::Label, [28, 74, 90, 22], "지은이(&A):"),
    field(AUTHOR, [126, 74, 250, 20], ""),
    c(0, Kind::Label, [28, 106, 90, 22], "펴낸 곳(&P):"),
    field(PUBLISHER, [126, 106, 250, 20], ""),
    c(0, Kind::Label, [28, 138, 90, 22], "언어(&L):"),
    field(LANGUAGE, [126, 138, 90, 20], ""),
    c(0, Kind::Section, [16, 170, 468, 22], "넣을 내용"),
    c(PAGES, Kind::Check, [28, 196, 130, 22], "쪽 번호(&N)"),
    c(PICTURES, Kind::Check, [170, 196, 130, 22], "그림(&G)"),
    c(NOTES, Kind::Check, [312, 196, 150, 22], "각주와 미주(&F)"),
    c(0, Kind::Label, [28, 228, 130, 22], "탐색 제목 수준(&V):"),
    c(DEPTH, Kind::Combo, [166, 226, 90, 26], ""),
    c(DAISY_STATUS, Kind::Status, [16, 262, 468, 50],
        "DAISY 3(글만, 소리 없음)으로 새 폴더에 저장합니다. 제목은 개요 수준이나 'DAISY 제목' 스타일에서 읽습니다."),
];

struct DaisyState<'a> {
    settings: &'a DaisySettings,
    result: RefCell<Option<DaisySettings>>,
}

/// DAISY로 저장하기.
pub(crate) fn daisy(owner: HWND, settings: &DaisySettings) -> Option<DaisySettings> {
    let state = DaisyState { settings, result: RefCell::new(None) };
    run(owner, "DAISY로 저장하기", &DAISY_LAYOUT, &state, daisy_proc);
    state.result.into_inner()
}

unsafe extern "system" fn daisy_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        opened(window, parameter, &DAISY_LAYOUT);
        let Some(state) = (unsafe { state_of::<DaisyState<'_>>(window) }) else { return 1 };
        let settings = state.settings;
        set_text(window, TITLE, &settings.title);
        set_text(window, AUTHOR, &settings.author);
        set_text(window, PUBLISHER, &settings.publisher);
        set_text(window, LANGUAGE, &settings.language);
        check(window, PAGES, settings.pages);
        check(window, PICTURES, settings.pictures);
        check(window, NOTES, settings.notes);
        hd::fill_combo(window, DEPTH, &["1", "2", "3", "4", "5", "6"], usize::from(settings.depth.clamp(1, 6) - 1));
        return 1;
    }
    let Some(state) = (unsafe { state_of::<DaisyState<'_>>(window) }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        end(window, CANCEL);
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => end(window, CANCEL),
        (OK, 0) => {
            let read = |id: u16| text(window, id).trim().to_owned();
            let (title, language) = (read(TITLE), read(LANGUAGE));
            let tag = language.len() >= 2 && language.split('-').all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|letter| letter.is_ascii_alphanumeric()));
            if title.is_empty() || !tag {
                let problem = if title.is_empty() { "책 제목을 적어야 합니다." } else { "언어는 ko, en, ko-KR처럼 적습니다." };
                set_text(window, DAISY_STATUS, problem);
                return 1;
            }
            *state.result.borrow_mut() = Some(DaisySettings {
                title, language,
                author: read(AUTHOR),
                publisher: read(PUBLISHER),
                pages: checked(window, PAGES),
                pictures: checked(window, PICTURES),
                notes: checked(window, NOTES),
                depth: hd::combo_selection(window, DEPTH).and_then(|index| u8::try_from(index + 1).ok()).unwrap_or(6),
            });
            end(window, OK);
        }
        _ => return 0,
    }
    1
}
