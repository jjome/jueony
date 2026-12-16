//! 대화 상자 설정: named sets of a dialog's values, as the bottom row of Hangul 2024's dialogs
//! keeps them. The row's list shows 사용자 지정 and the saved sets; choosing one fills the dialog
//! with its values, and 구성… opens 대화 상자 설정 구성, which saves the dialog's current values
//! under a name, renames, removes and reorders the sets.
//!
//! Measured in Hangul 2024 on 12-15 (주석 모양, a private instance): the row's list held only
//! 사용자 지정; 구성 opened 대화 상자 설정 구성 (543 x 332 with its title bar: 대화 상자 설정 목록
//! with an 이름 column, the 추가하기, 편집하기, 삭제하기, 한 줄 위로 and 한 줄 아래로 buttons, and
//! 닫기), and 추가하기 opened 대화 상자 설정 추가하기 (350 x 132: 대화 상자 설정 이름, filled with
//! 내 대화 상자 설정 1). Hangul keeps the sets in the registry, so nothing was saved there;
//! Jueony keeps them with its other settings in `dialog-presets.tsv`, one line per set:
//! the dialog, the name, then `key=value` fields, separated by tabs.

use std::cell::RefCell;
use std::path::Path;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, FillRect, FrameRect, HDC, HGDIOBJ, LineTo, MoveToEx, PS_SOLID, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, MB_ICONWARNING, MB_OK, MessageBoxW,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};

/// The row's list and its 구성… button, as `hangul_dialog::settings_row` numbers them.
pub(crate) const COMBO: u16 = 0x73F0;
pub(crate) const CONFIGURE: u16 = 0x73F1;
/// The list's first entry: the dialog's values as they are, from no saved set.
pub(crate) const CUSTOM: &str = "사용자 지정";

const FILE: &str = "dialog-presets.tsv";
const CLOSE: u16 = IDCANCEL.0 as u16;
const SET: u16 = IDOK.0 as u16;
// 대화 상자 설정 구성 (2865..=2869 and the row's next number) and the name dialog's field.
const LIST: u16 = 2865;
const ADD: u16 = 2866;
const EDIT: u16 = 2867;
const REMOVE: u16 = 2868;
const UP: u16 = 2869;
const DOWN: u16 = 0x73F2;
const NAME: u16 = 2865;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// A dialog's values by field name.
pub(crate) type Values = Vec<(String, String)>;

/// One saved set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Preset {
    pub(crate) name: String,
    pub(crate) values: Values,
}

/// The value saved for `key`.
pub(crate) fn value<'a>(values: &'a Values, key: &str) -> Option<&'a str> {
    values.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
}

/// The value saved for `key`, read as a number or a `true`/`false`.
pub(crate) fn parsed<T: std::str::FromStr>(values: &Values, key: &str) -> Option<T> {
    value(values, key)?.parse().ok()
}

pub(crate) fn put(values: &mut Values, key: &str, value: impl ToString) {
    values.push((key.to_owned(), value.to_string()));
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\t' => escaped.push_str("\\t"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn unescape(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            plain.push(ch);
            continue;
        }
        match chars.next() {
            Some('t') => plain.push('\t'),
            Some('n') => plain.push('\n'),
            Some('r') => plain.push('\r'),
            Some(other) => plain.push(other),
            None => {}
        }
    }
    plain
}

/// Every saved set with its dialog, in file order. Lines without a dialog or a name are skipped.
pub(crate) fn parse(source: &str) -> Vec<(String, Preset)> {
    source.trim_start_matches('\u{feff}').lines().filter_map(|line| {
        let mut parts = line.trim_end_matches('\r').split('\t');
        let (dialog, name) = (unescape(parts.next()?), unescape(parts.next()?));
        let values = parts.filter_map(|part| part.split_once('=')).map(|(key, value)| (unescape(key), unescape(value))).collect();
        (!dialog.is_empty() && !name.is_empty()).then_some((dialog, Preset { name, values }))
    }).collect()
}

pub(crate) fn format(all: &[(String, Preset)]) -> String {
    all.iter().map(|(dialog, preset)| {
        let mut line = format!("{}\t{}", escape(dialog), escape(&preset.name));
        for (key, value) in &preset.values {
            line.push('\t');
            line.push_str(&escape(key).replace('=', ""));
            line.push('=');
            line.push_str(&escape(value));
        }
        line.push('\n');
        line
    }).collect()
}

/// `all` with `dialog`'s sets replaced by `presets`, where its first set was (or at the end);
/// other dialogs' sets stay as they are.
pub(crate) fn replaced(all: Vec<(String, Preset)>, dialog: &str, presets: &[Preset]) -> Vec<(String, Preset)> {
    let at = all.iter().position(|(owner, _)| owner == dialog);
    let mut kept: Vec<(String, Preset)> = Vec::with_capacity(all.len() + presets.len());
    let mut insert_at = None;
    for (index, entry) in all.into_iter().enumerate() {
        if Some(index) == at {
            insert_at = Some(kept.len());
        }
        if entry.0 != dialog {
            kept.push(entry);
        }
    }
    let insert_at = insert_at.unwrap_or(kept.len());
    kept.splice(insert_at..insert_at, presets.iter().map(|preset| (dialog.to_owned(), preset.clone())));
    kept
}

pub(crate) fn load_from(path: &Path, dialog: &str) -> Vec<Preset> {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    parse(&source).into_iter().filter(|(owner, _)| owner == dialog).map(|(_, preset)| preset).collect()
}

pub(crate) fn save_to(path: &Path, dialog: &str, presets: &[Preset]) -> bool {
    let all = parse(&std::fs::read_to_string(path).unwrap_or_default());
    std::fs::write(path, format(&replaced(all, dialog, presets))).is_ok()
}

/// `dialog`'s saved sets, in the order 구성 left them.
pub(crate) fn load(dialog: &str) -> Vec<Preset> {
    crate::phrases::named_file(FILE).map(|path| load_from(&path, dialog)).unwrap_or_default()
}

pub(crate) fn save(dialog: &str, presets: &[Preset]) -> bool {
    crate::phrases::named_file(FILE).is_some_and(|path| save_to(&path, dialog, presets))
}

/// The name 추가하기 starts with: Hangul's 내 대화 상자 설정 1, or the next number not in use.
pub(crate) fn default_name(presets: &[Preset]) -> String {
    (1..).map(|number| format!("내 대화 상자 설정 {number}")).find(|name| presets.iter().all(|preset| preset.name != *name))
        .unwrap_or_default()
}

/// What a typed set name becomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NameCheck {
    Take(String),
    Empty,
    /// Another set, or the list's 사용자 지정, has it.
    Taken,
}

/// Checks a name typed for a new set, or for the set at `own` being renamed.
pub(crate) fn check_name(typed: &str, presets: &[Preset], own: Option<usize>) -> NameCheck {
    let name: String = typed.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect::<String>().trim().to_owned();
    if name.is_empty() {
        NameCheck::Empty
    } else if name == CUSTOM || presets.iter().enumerate().any(|(index, preset)| Some(index) != own && preset.name == name) {
        NameCheck::Taken
    } else {
        NameCheck::Take(name)
    }
}

/// Moves the set at `index` one row up or down; returns where it went.
pub(crate) fn move_row(presets: &mut [Preset], index: usize, down: bool) -> Option<usize> {
    let target = if down { index.checked_add(1).filter(|target| *target < presets.len())? } else { index.checked_sub(1)? };
    (index < presets.len()).then(|| {
        presets.swap(index, target);
        target
    })
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn text(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

/// Empties a dropdown list before it is filled again.
pub(crate) fn reset_combo(dialog: HWND, id: u16) {
    const CB_RESETCONTENT: u32 = 0x014B;
    if let Some(combo) = item(dialog, id) {
        unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
}

fn fill_row(dialog: HWND, key: &str, shown: &str) {
    let presets = load(key);
    let mut names = vec![CUSTOM];
    names.extend(presets.iter().map(|preset| preset.name.as_str()));
    reset_combo(dialog, COMBO);
    hd::fill_combo(dialog, COMBO, &names, names.iter().position(|name| *name == shown).unwrap_or(0));
}

/// Fills a dialog's 대화 상자 설정 list with 사용자 지정 and `key`'s saved sets, and enables 구성….
pub(crate) fn attach(dialog: HWND, key: &str) {
    fill_row(dialog, key, CUSTOM);
    if let Some(button) = item(dialog, CONFIGURE) {
        let _ = unsafe { EnableWindow(button, true) };
    }
}

/// The values of the set the list shows; `None` for 사용자 지정.
pub(crate) fn chosen(dialog: HWND, key: &str) -> Option<Values> {
    let shown = text(dialog, COMBO);
    load(key).into_iter().find(|preset| preset.name == shown).map(|preset| preset.values)
}

/// Shows 사용자 지정 again, after the dialog could not take a set.
pub(crate) fn show_custom(dialog: HWND) {
    const CB_SETCURSEL: u32 = 0x014E;
    if let Some(combo) = item(dialog, COMBO) {
        unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(0)), None) };
    }
}

/// A control whose state a set keeps, and the key it is saved under. Dialogs that hold their
/// values in their controls (편집 용지, 단 설정, 문단 첫 글자 장식, 표/셀 속성) list theirs in
/// the order a person would set them, since setting one control can change the next ones.
pub(crate) type Kept = (u16, &'static str);

/// How a kept control holds its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    /// A field: its text.
    Text,
    /// A dropdown or list box: the text of its chosen row.
    Choice,
    Check,
    Radio,
    /// A button the dialog draws as pressed or not (an icon or a 모양 button).
    Press,
}

/// What restoring a kept control does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    SetText(String),
    /// Chooses the row with this text, as a click on it would.
    Choose(String),
    /// Ticks or clears a check box or a radio; `notify` tells the dialog as a click would.
    Tick { on: bool, notify: bool },
    /// Clicks a button that is not pressed yet.
    Press,
}

fn flag(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

/// What a control holding `now` does to show `saved`; `None` when it already does, or when a
/// hand-edited file holds something the control cannot take.
pub(crate) fn step(holds: Holds, saved: &str, now: &str) -> Option<Step> {
    if saved == now {
        return None;
    }
    match holds {
        Holds::Text => Some(Step::SetText(saved.to_owned())),
        Holds::Choice => (!saved.is_empty()).then(|| Step::Choose(saved.to_owned())),
        // A radio that is cleared only follows the one that is ticked in its group.
        Holds::Check | Holds::Radio => {
            let on = saved.parse::<bool>().ok()?;
            Some(Step::Tick { on, notify: on || holds == Holds::Check })
        }
        // A pressed button is cleared by pressing another one.
        Holds::Press => (saved.parse::<bool>().ok()? && now == flag(false)).then_some(Step::Press),
    }
}

fn holds(control: HWND) -> Option<Holds> {
    use windows::Win32::UI::WindowsAndMessaging::{GWL_STYLE, GetClassNameW, GetWindowLongW};
    let mut class = [0_u16; 32];
    let length = unsafe { GetClassNameW(control, &mut class) }.max(0) as usize;
    let class = String::from_utf16_lossy(&class[..length]).to_ascii_lowercase();
    match class.as_str() {
        "edit" => Some(Holds::Text),
        "combobox" | "listbox" => Some(Holds::Choice),
        "button" => match unsafe { GetWindowLongW(control, GWL_STYLE) } & 0xF {
            // BS_CHECKBOX, BS_AUTOCHECKBOX, BS_3STATE, BS_AUTO3STATE
            0x2 | 0x3 | 0x5 | 0x6 => Some(Holds::Check),
            // BS_RADIOBUTTON, BS_AUTORADIOBUTTON
            0x4 | 0x9 => Some(Holds::Radio),
            // BS_OWNERDRAW, and push buttons the dialog marks pressed (hangul_dialog::set_pressed)
            0x0 | 0x1 | 0xB => Some(Holds::Press),
            _ => None,
        },
        _ => None,
    }
}

fn is_list(control: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut class = [0_u16; 32];
    let length = unsafe { GetClassNameW(control, &mut class) }.max(0) as usize;
    String::from_utf16_lossy(&class[..length]).eq_ignore_ascii_case("listbox")
}

/// The text of a dropdown's or list box's chosen row; empty with none chosen.
fn chosen_text(control: HWND) -> String {
    // CB_GETCURSEL, CB_GETLBTEXTLEN, CB_GETLBTEXT; LB_GETCURSEL, LB_GETTEXTLEN, LB_GETTEXT.
    let (current, length_of, text_of) = if is_list(control) { (0x0188, 0x018A, 0x0189) } else { (0x0147, 0x0149, 0x0148) };
    let Ok(row) = usize::try_from(unsafe { SendMessageW(control, current, None, None) }.0) else { return String::new() };
    let Ok(length) = usize::try_from(unsafe { SendMessageW(control, length_of, Some(WPARAM(row)), None) }.0) else { return String::new() };
    let mut buffer = vec![0_u16; length + 1];
    unsafe { SendMessageW(control, text_of, Some(WPARAM(row)), Some(LPARAM(buffer.as_mut_ptr() as isize))) };
    String::from_utf16_lossy(&buffer[..length])
}

fn now_of(control: HWND, id: u16, holds: Holds, pressed: &dyn Fn(u16) -> bool) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{BM_GETCHECK, GetWindowTextLengthW};
    match holds {
        Holds::Text => {
            let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
            let mut buffer = vec![0_u16; length + 1];
            let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
            String::from_utf16_lossy(&buffer[..read])
        }
        Holds::Choice => chosen_text(control),
        Holds::Check | Holds::Radio => flag(unsafe { SendMessageW(control, BM_GETCHECK, None, None) }.0 == 1).to_owned(),
        Holds::Press => flag(pressed(id)).to_owned(),
    }
}

/// The values of the `kept` controls as the dialog shows them. `pressed` tells whether a button
/// the dialog draws itself shows pressed.
pub(crate) fn capture(dialog: HWND, kept: &[Kept], pressed: &dyn Fn(u16) -> bool) -> Values {
    let mut values = Values::new();
    for &(id, key) in kept {
        let Some(control) = item(dialog, id) else { continue };
        let Some(holds) = holds(control) else { continue };
        let now = now_of(control, id, holds, pressed);
        // A dropdown with nothing chosen keeps nothing.
        if holds != Holds::Choice || !now.is_empty() {
            put(&mut values, key, now);
        }
    }
    values
}

/// Shows `values` in the `kept` controls, one at a time in their order, as if a person set each
/// one: the dialog hears each change (EN_CHANGE, CBN_SELCHANGE, LBN_SELCHANGE, BN_CLICKED) and
/// updates what depends on it. Greyed controls, and values the controls cannot take, stay as
/// they are.
pub(crate) fn restore(dialog: HWND, values: &Values, kept: &[Kept], pressed: &dyn Fn(u16) -> bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::BM_SETCHECK;
    for &(id, key) in kept {
        let Some(saved) = value(values, key) else { continue };
        let Some(control) = item(dialog, id) else { continue };
        let Some(holds) = holds(control) else { continue };
        if !unsafe { IsWindowEnabled(control) }.as_bool() {
            continue;
        }
        let Some(step) = step(holds, saved, &now_of(control, id, holds, pressed)) else { continue };
        let notify = |code: u16| unsafe {
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(id) | (usize::from(code) << 16))), Some(LPARAM(control.0 as isize)))
        };
        match step {
            // SetWindowText sends EN_CHANGE itself.
            Step::SetText(text) => {
                let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
            }
            Step::Choose(text) => {
                // CB_FINDSTRINGEXACT, CB_SETCURSEL; LB_FINDSTRINGEXACT, LB_SETCURSEL.
                let (find, set) = if is_list(control) { (0x01A2, 0x0186) } else { (0x0158, 0x014E) };
                let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
                let found = unsafe { SendMessageW(control, find, Some(WPARAM(usize::MAX)), Some(LPARAM(wide.as_ptr() as isize))) }.0;
                if let Ok(row) = usize::try_from(found) {
                    unsafe { SendMessageW(control, set, Some(WPARAM(row)), None) };
                    // CBN_SELCHANGE and LBN_SELCHANGE are both 1.
                    notify(1);
                }
            }
            Step::Tick { on, notify: tell } => {
                unsafe { SendMessageW(control, BM_SETCHECK, Some(WPARAM(usize::from(on))), None) };
                if tell {
                    notify(0);
                }
            }
            Step::Press => {
                notify(0);
            }
        }
    }
}

// Positions follow Hangul 2024's 대화 상자 설정 구성 (543 x 332 with its title bar).
static LAYOUT: Layout = Layout { width: 541, height: 301, controls: &CONTROLS, decor: &[Decor::Frame([16, 11, 425, 277])] };

static CONTROLS: [Control; 9] = [
    c(CLOSE, Kind::DefaultButton, [450, 11, 80, 28], "닫기(&D)"),
    c(0, Kind::Label, [30, 26, 200, 20], "대화 상자 설정 목록"),
    c(0, Kind::Label, [37, 53, 100, 20], "이름"),
    c(LIST, Kind::List, [28, 75, 398, 175], ""),
    c(ADD, Kind::OwnerButton, [30, 254, 24, 24], "대화 상자 설정 추가하기(&A)"),
    c(EDIT, Kind::OwnerButton, [60, 254, 24, 24], "대화 상자 설정 편집하기(&E)"),
    c(REMOVE, Kind::OwnerButton, [90, 254, 24, 24], "대화 상자 설정 삭제하기(&Y)"),
    c(UP, Kind::OwnerButton, [124, 254, 24, 24], "한 줄 위로 이동하기(&P)"),
    c(DOWN, Kind::OwnerButton, [154, 254, 24, 24], "한 줄 아래로 이동하기(&N)"),
];

// 대화 상자 설정 추가하기 (350 x 132 with its title bar); 편집하기 uses the same form.
static NAME_LAYOUT: Layout = Layout { width: 348, height: 101, controls: &NAME_CONTROLS, decor: &[Decor::Frame([16, 11, 231, 78])] };

static NAME_CONTROLS: [Control; 4] = [
    c(SET, Kind::DefaultButton, [257, 11, 80, 28], "설정(&D)"),
    c(CLOSE, Kind::Button, [257, 45, 80, 28], "취소"),
    c(0, Kind::Label, [30, 26, 200, 20], "대화 상자 설정 이름"),
    field(NAME, [33, 57, 195, 18], ""),
];

struct Configure<'a> {
    key: &'a str,
    /// The owning dialog's values, which 추가하기 saves.
    current: &'a Values,
    presets: RefCell<Vec<Preset>>,
}

/// 구성…: shows 대화 상자 설정 구성 for the dialog `key`, whose controls now hold `current`, and
/// fills the row's list again when it closes. Each change is saved as it is made.
pub(crate) fn configure(dialog: HWND, key: &str, current: &Values) {
    let shown = text(dialog, COMBO);
    let state = Configure { key, current, presets: RefCell::new(load(key)) };
    let template = hd::template("대화 상자 설정 구성", &LAYOUT);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(dialog),
                Some(configure_proc), LPARAM((&state as *const Configure) as isize),
            )
        };
    }
    fill_row(dialog, key, &shown);
}

fn selected(window: HWND) -> Option<usize> {
    let list = item(window, LIST)?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

/// Lists the sets, selects `select` and enables the buttons that have something to act on.
fn show_presets(window: HWND, state: &Configure, select: Option<usize>) {
    let presets = state.presets.borrow();
    if let Some(list) = item(window, LIST) {
        unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
        for preset in presets.iter() {
            let wide: Vec<u16> = preset.name.encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
        }
        if let Some(index) = select.filter(|index| *index < presets.len()) {
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
        }
    }
    drop(presets);
    enable_buttons(window, state);
}

fn enable_buttons(window: HWND, state: &Configure) {
    let count = state.presets.borrow().len();
    let chosen = selected(window).filter(|index| *index < count);
    let allowed = [
        (EDIT, chosen.is_some()),
        (REMOVE, chosen.is_some()),
        (UP, chosen.is_some_and(|index| index > 0)),
        (DOWN, chosen.is_some_and(|index| index + 1 < count)),
    ];
    for (id, on) in allowed {
        if let Some(button) = item(window, id) {
            // A button that turns grey must not keep the focus.
            if !on && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() } == button {
                if let Some(list) = item(window, LIST) {
                    let _ = unsafe { SetFocus(Some(list)) };
                }
            }
            let _ = unsafe { EnableWindow(button, on) };
        }
    }
}

fn store(window: HWND, state: &Configure) {
    if !save(state.key, &state.presets.borrow()) {
        unsafe {
            MessageBoxW(Some(window), windows::core::w!("대화 상자 설정을 저장하지 못했습니다."), windows::core::w!("Jueony"), MB_OK | MB_ICONWARNING)
        };
    }
}

/// The small line drawings of the five list buttons, on a 24-unit grid.
fn draw_glyph(drawn: &DRAWITEMSTRUCT, id: u16) {
    let disabled = drawn.itemState.0 & ODS_DISABLED.0 != 0;
    let pressed = drawn.itemState.0 & ODS_SELECTED.0 != 0;
    let rect = drawn.rcItem;
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let at = |x: i32, y: i32| (rect.left + x * width / 24, rect.top + y * height / 24);
    let ink = match (disabled, id) {
        (true, _) => COLORREF(0x00D2_D2D2),
        (false, REMOVE) => COLORREF(0x0040_40E0),
        (false, EDIT) => COLORREF(0x0060_6060),
        _ => COLORREF(0x00D8_6A2B),
    };
    let strokes: &[[i32; 4]] = match id {
        ADD => &[[12, 6, 12, 19], [6, 12, 19, 12]],
        EDIT => &[[7, 17, 16, 8], [16, 8, 18, 10], [18, 10, 9, 19], [9, 19, 6, 19], [6, 19, 7, 17]],
        REMOVE => &[[7, 7, 18, 18], [17, 7, 6, 18]],
        UP => &[[12, 6, 12, 19], [12, 6, 7, 11], [12, 6, 17, 11]],
        _ => &[[12, 5, 12, 18], [12, 18, 7, 13], [12, 18, 17, 13]],
    };
    unsafe {
        let hdc: HDC = drawn.hDC;
        let back = CreateSolidBrush(if pressed { COLORREF(0x00EB_EBEB) } else { COLORREF(0x00FF_FFFF) });
        FillRect(hdc, &rect, back);
        let _ = DeleteObject(HGDIOBJ(back.0));
        let edge = CreateSolidBrush(if disabled { COLORREF(0x00E1_E1E1) } else { COLORREF(0x00AD_ADAD) });
        FrameRect(hdc, &rect, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let pen = CreatePen(PS_SOLID, (width / 16).max(1), ink);
        let old = SelectObject(hdc, HGDIOBJ(pen.0));
        for [x0, y0, x1, y1] in strokes {
            let (from, to) = (at(*x0, *y0), at(*x1, *y1));
            let _ = MoveToEx(hdc, from.0, from.1, None);
            let _ = LineTo(hdc, to.0, to.1);
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }
}

unsafe extern "system" fn configure_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const Configure).as_ref() } {
            show_presets(window, state, None);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Configure).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM {
        let drawn = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        let id = drawn.CtlID as u16;
        if matches!(id, ADD | EDIT | REMOVE | UP | DOWN) {
            draw_glyph(drawn, id);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    // LBN_SELCHANGE is 1.
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) | (SET, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        (LIST, 1) => enable_buttons(window, state),
        (ADD, 0) => {
            let start = default_name(&state.presets.borrow());
            let name = ask_name(window, "대화 상자 설정 추가하기", &start, state.presets.borrow().clone(), None);
            if let Some(name) = name {
                state.presets.borrow_mut().push(Preset { name, values: state.current.clone() });
                store(window, state);
                let last = state.presets.borrow().len() - 1;
                show_presets(window, state, Some(last));
            }
        }
        (EDIT, 0) => {
            let Some(index) = selected(window).filter(|index| *index < state.presets.borrow().len()) else { return 1 };
            let current = state.presets.borrow()[index].name.clone();
            let name = ask_name(window, "대화 상자 설정 편집하기", &current, state.presets.borrow().clone(), Some(index));
            if let Some(name) = name.filter(|name| *name != current) {
                state.presets.borrow_mut()[index].name = name;
                store(window, state);
                show_presets(window, state, Some(index));
            }
        }
        (REMOVE, 0) => {
            let Some(index) = selected(window).filter(|index| *index < state.presets.borrow().len()) else { return 1 };
            state.presets.borrow_mut().remove(index);
            store(window, state);
            let left = state.presets.borrow().len();
            show_presets(window, state, left.checked_sub(1).map(|last| index.min(last)));
        }
        (UP, 0) | (DOWN, 0) => {
            let moved = selected(window).and_then(|index| move_row(&mut state.presets.borrow_mut(), index, word.0 as u16 == DOWN));
            if let Some(index) = moved {
                store(window, state);
                show_presets(window, state, Some(index));
            }
        }
        _ => return 0,
    }
    1
}

struct NameState {
    start: String,
    presets: Vec<Preset>,
    own: Option<usize>,
    result: RefCell<Option<String>>,
}

/// 대화 상자 설정 추가하기 / 편집하기: a name no other set has, or `None` for 취소.
fn ask_name(owner: HWND, title: &str, start: &str, presets: Vec<Preset>, own: Option<usize>) -> Option<String> {
    let state = NameState { start: start.to_owned(), presets, own, result: RefCell::new(None) };
    let template = hd::template(title, &NAME_LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(name_proc), LPARAM((&state as *const NameState) as isize),
        )
    };
    state.result.into_inner()
}

unsafe extern "system" fn name_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL};
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &NAME_LAYOUT);
        if let (Some(state), Some(edit)) = (unsafe { (parameter.0 as *const NameState).as_ref() }, item(window, NAME)) {
            unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(60)), None) };
            let wide: Vec<u16> = state.start.encode_utf16().chain([0]).collect();
            let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
            // Hangul opens with the name chosen in the field.
            unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
            let _ = unsafe { SetFocus(Some(edit)) };
        }
        return 0;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const NameState).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        (SET, 0) => {
            let problem = match check_name(&text(window, NAME), &state.presets, state.own) {
                NameCheck::Take(name) => {
                    *state.result.borrow_mut() = Some(name);
                    let _ = unsafe { EndDialog(window, SET as isize) };
                    return 1;
                }
                NameCheck::Empty => windows::core::w!("대화 상자 설정 이름을 입력하세요."),
                NameCheck::Taken => windows::core::w!("같은 이름의 대화 상자 설정이 이미 있습니다.\n다른 이름으로 지정하세요."),
            };
            unsafe { MessageBoxW(Some(window), problem, windows::core::w!("Jueony"), MB_OK | MB_ICONWARNING) };
            if let Some(edit) = item(window, NAME) {
                let _ = unsafe { SetFocus(Some(edit)) };
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn preset(name: &str, values: &[(&str, &str)]) -> Preset {
        Preset { name: name.to_owned(), values: values.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect() }
    }

    #[test]
    fn sets_round_trip_through_the_file_text() {
        let all = vec![
            ("note-shape".to_owned(), preset("법률 문서", &[("foot.prefix", "("), ("foot.suffix", ")"), ("foot.above", "850")])),
            ("character-shape".to_owned(), preset("진하게/밑줄", &[("bold", "true"), ("font.0", "함초롬\t바탕"), ("note", "a\\b=c\nd")])),
            ("note-shape".to_owned(), preset("빈 값", &[("foot.prefix", "")])),
        ];
        let text = format(&all);
        assert_eq!(text.lines().count(), 3, "one line per set");
        assert_eq!(parse(&text), all);
        assert_eq!(parse(&format!("\u{feff}{}", text.replace('\n', "\r\n"))), all, "a byte-order mark and CRLF are read too");
        assert!(parse("only-a-dialog\n\t이름 없는 줄\n\n").is_empty());
        let values = &all[0].1.values;
        assert_eq!((value(values, "foot.prefix"), parsed::<i16>(values, "foot.above"), parsed::<i16>(values, "foot.suffix")), (Some("("), Some(850), None));
    }

    #[test]
    fn a_dialogs_sets_are_saved_without_touching_the_others() {
        let folder = std::env::temp_dir().join(format!("jueony-dialog-presets-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(FILE);
        let _ = std::fs::remove_file(&path);
        assert!(load_from(&path, "note-shape").is_empty(), "no file yet: only 사용자 지정");
        let notes = vec![preset("각주 괄호", &[("foot.suffix", ")")]), preset("미주 로마", &[("end.number_format", "2")])];
        assert!(save_to(&path, "note-shape", &notes));
        let characters = vec![preset("진하게", &[("bold", "true")])];
        assert!(save_to(&path, "character-shape", &characters));
        assert_eq!(load_from(&path, "note-shape"), notes);
        // Reordering one dialog's sets keeps the other's and its own place in the file.
        let reordered = vec![notes[1].clone(), notes[0].clone()];
        assert!(save_to(&path, "note-shape", &reordered));
        assert_eq!(load_from(&path, "note-shape"), reordered);
        assert_eq!(load_from(&path, "character-shape"), characters);
        let owners: Vec<String> = parse(&std::fs::read_to_string(&path).unwrap()).into_iter().map(|(dialog, _)| dialog).collect();
        assert_eq!(owners, ["note-shape", "note-shape", "character-shape"]);
        assert!(save_to(&path, "note-shape", &[]));
        assert!(load_from(&path, "note-shape").is_empty());
        assert_eq!(load_from(&path, "character-shape"), characters);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Hangul 2024's 추가하기 starts with 내 대화 상자 설정 1 (12-15).
    #[test]
    fn names_start_numbered_and_must_be_new() {
        let mut presets = Vec::new();
        assert_eq!(default_name(&presets), "내 대화 상자 설정 1");
        presets.push(preset("내 대화 상자 설정 1", &[]));
        presets.push(preset("내 대화 상자 설정 3", &[]));
        assert_eq!(default_name(&presets), "내 대화 상자 설정 2");
        assert_eq!(check_name("  새 설정 ", &presets, None), NameCheck::Take("새 설정".into()));
        assert_eq!(check_name(" \t ", &presets, None), NameCheck::Empty);
        assert_eq!(check_name("내 대화 상자 설정 3", &presets, None), NameCheck::Taken);
        assert_eq!(check_name("내 대화 상자 설정 3", &presets, Some(1)), NameCheck::Take("내 대화 상자 설정 3".into()), "its own name");
        assert_eq!(check_name(CUSTOM, &presets, None), NameCheck::Taken, "the list's first entry is not a set");
    }

    #[test]
    fn rows_move_one_step_inside_the_list() {
        let mut presets = vec![preset("가", &[]), preset("나", &[]), preset("다", &[])];
        assert_eq!(move_row(&mut presets, 0, false), None);
        assert_eq!(move_row(&mut presets, 2, true), None);
        assert_eq!(move_row(&mut presets, 0, true), Some(1));
        assert_eq!(move_row(&mut presets, 2, false), Some(1));
        assert_eq!(presets.iter().map(|preset| preset.name.as_str()).collect::<Vec<_>>(), ["나", "다", "가"]);
    }

    #[test]
    fn steps_only_change_what_differs() {
        assert_eq!(step(Holds::Text, "12.5", "12.5"), None);
        assert_eq!(step(Holds::Text, "", "3.0"), Some(Step::SetText(String::new())));
        assert_eq!(step(Holds::Choice, "A4 (국배판) [210 x 297 mm]", "B5"), Some(Step::Choose("A4 (국배판) [210 x 297 mm]".into())));
        assert_eq!(step(Holds::Choice, "", "B5"), None, "a dropdown with nothing chosen was not saved");
        assert_eq!(step(Holds::Check, "false", "true"), Some(Step::Tick { on: false, notify: true }));
        assert_eq!(step(Holds::Radio, "true", "false"), Some(Step::Tick { on: true, notify: true }));
        assert_eq!(step(Holds::Radio, "false", "true"), Some(Step::Tick { on: false, notify: false }), "the ticked radio of the group tells");
        assert_eq!(step(Holds::Check, "yes", "false"), None, "a hand-edited value is left alone");
        assert_eq!(step(Holds::Press, "true", "false"), Some(Step::Press));
        assert_eq!(step(Holds::Press, "false", "true"), None, "another button of the row is pressed instead");
    }

    pub(crate) fn assert_kept(kept: &[Kept], controls: &[Control]) {
        for (index, &(id, key)) in kept.iter().enumerate() {
            assert!(kept[..index].iter().all(|&(other, other_key)| other != id && other_key != key), "{key} is kept once");
            assert!(!key.is_empty() && !key.contains(['=', '\t', '\n']), "{key}");
            let control = controls.iter().find(|control| control.id == id).unwrap_or_else(|| panic!("{key}: no control {id}"));
            assert!(
                matches!(control.kind, Kind::Field | Kind::Combo | Kind::List | Kind::Check | Kind::Radio | Kind::SectionRadio
                    | Kind::Button | Kind::IconButton(_) | Kind::OwnerButton),
                "{key}: control {id} holds no value",
            );
        }
    }

    thread_local! {
        static HEARD: RefCell<Vec<(u16, u16)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn test_proc(window: HWND, message: u32, word: WPARAM, _parameter: LPARAM) -> isize {
        match message {
            WM_INITDIALOG => 1,
            WM_COMMAND => {
                let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
                HEARD.with_borrow_mut(|heard| heard.push((id, code)));
                if id == 106 && code == 0 {
                    hd::set_pressed(window, 106, true);
                }
                1
            }
            _ => 0,
        }
    }

    static TEST_LAYOUT: Layout = Layout { width: 300, height: 200, controls: &TEST_CONTROLS, decor: &[] };
    static TEST_CONTROLS: [Control; 7] = [
        field(101, [10, 10, 60, 18], "mm"),
        c(102, Kind::Combo, [10, 40, 100, 23], ""),
        c(103, Kind::Check, [10, 70, 100, 20], "확인"),
        c(104, Kind::Radio, [10, 95, 100, 20], "가"),
        c(105, Kind::Radio, [10, 120, 100, 20], "나"),
        c(106, Kind::Button, [120, 10, 40, 40], "2줄"),
        Control { enabled: false, ..field(107, [120, 70, 60, 18], "") },
    ];

    /// Restoring sets each control as a click or typing would and tells the dialog, so it can
    /// update what depends on it; greyed controls and values a control cannot take stay.
    #[test]
    fn kept_controls_are_captured_and_restored_as_a_person_would_set_them() {
        use windows::Win32::UI::Controls::IsDlgButtonChecked;
        use windows::Win32::UI::WindowsAndMessaging::{CreateDialogIndirectParamW, DestroyWindow};
        const KEPT_HERE: [Kept; 7] = [(101, "field"), (102, "choice"), (103, "check"), (104, "radio.a"), (105, "radio.b"), (106, "button"), (107, "greyed")];
        assert_kept(&KEPT_HERE, &TEST_CONTROLS);
        let template = hd::template("시험", &TEST_LAYOUT);
        let instance = unsafe { GetModuleHandleW(None) }.unwrap();
        let dialog = unsafe {
            CreateDialogIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), None, Some(test_proc), LPARAM(0))
        }.unwrap();
        let set = |id: u16, text: &str| {
            let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let _ = unsafe { SetWindowTextW(item(dialog, id).unwrap(), PCWSTR(wide.as_ptr())) };
        };
        hd::fill_combo(dialog, 102, &["가", "나", "다"], 0);
        set(101, "1.0");
        set(107, "4.0");
        unsafe { SendMessageW(item(dialog, 104).unwrap(), windows::Win32::UI::WindowsAndMessaging::BM_SETCHECK, Some(WPARAM(1)), None) };
        let pressed = |id: u16| hd::pressed(dialog, id);
        let shown = capture(dialog, &KEPT_HERE, &pressed);
        let expected: Values = [("field", "1.0"), ("choice", "가"), ("check", "false"), ("radio.a", "true"), ("radio.b", "false"), ("button", "false"), ("greyed", "4.0")]
            .iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect();
        assert_eq!(shown, expected);

        let saved: Values = [("field", "2.5"), ("choice", "다"), ("check", "true"), ("radio.a", "false"), ("radio.b", "true"), ("button", "true"), ("greyed", "9.0")]
            .iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect();
        HEARD.with_borrow_mut(Vec::clear);
        restore(dialog, &saved, &KEPT_HERE, &pressed);
        let heard: Vec<(u16, u16)> = HEARD.with_borrow_mut(std::mem::take).into_iter().filter(|(_, code)| *code != 0x0400).collect();
        assert_eq!(heard, [(101, 0x0300), (102, 1), (103, 0), (105, 0), (106, 0)], "EN_CHANGE, CBN_SELCHANGE and clicks, in order");
        assert_eq!(text(dialog, 101), "2.5");
        assert_eq!(hd::combo_selection(dialog, 102), Some(2));
        assert_eq!([103, 104, 105].map(|id| unsafe { IsDlgButtonChecked(dialog, i32::from(id)) }), [1, 0, 1]);
        assert!(hd::pressed(dialog, 106));
        assert_eq!(text(dialog, 107), "4.0", "a greyed control keeps its value");
        assert_eq!(capture(dialog, &KEPT_HERE[..6], &pressed), saved[..6].to_vec());

        restore(dialog, &saved, &KEPT_HERE, &pressed);
        assert!(HEARD.with_borrow(|heard| heard.iter().all(|(_, code)| *code == 0x0400)), "nothing differs, so nothing is set again");
        let unknown: Values = vec![("choice".into(), "라".into()), ("check".into(), "maybe".into())];
        restore(dialog, &unknown, &KEPT_HERE, &pressed);
        assert!(HEARD.with_borrow(|heard| heard.iter().all(|(_, code)| *code == 0x0400)));
        assert_eq!(hd::combo_selection(dialog, 102), Some(2), "a row the list does not have is not chosen");
        let _ = unsafe { DestroyWindow(dialog) };
    }

    #[test]
    fn the_dialogs_are_hanguls_size() {
        assert_eq!((LAYOUT.width + 2, LAYOUT.height + 31), (543, 332), "대화 상자 설정 구성 with its border and title bar");
        assert_eq!((NAME_LAYOUT.width + 2, NAME_LAYOUT.height + 31), (350, 132), "대화 상자 설정 추가하기");
    }
}
