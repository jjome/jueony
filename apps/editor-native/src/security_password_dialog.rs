//! The password dialogs of 보안: 문서 암호 설정, 문서 암호 변경/해제, the password a protected file
//! asks for, 배포용 문서로 저장 and 배포용 문서 암호 변경/해제. The typed passwords are returned in
//! memory that is wiped when dropped, and are shown as `*` while typed.

use std::cell::RefCell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;
use zeroize::Zeroizing;

use jueony_editor_native::document_security::DistributionLimits;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

const ACCEPT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// The password fields, from the first one down.
const FIELDS: [u16; 4] = [2820, 2821, 2822, 2823];
static FIELD_IDS: [u16; 4] = FIELDS;
const STATUS: u16 = 2830;
const CHOICE_CHANGE: u16 = 2831;
const CHOICE_REMOVE: u16 = 2832;
const NO_PRINT: u16 = 2833;
const NO_COPY: u16 = 2834;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const EM_SETPASSWORDCHAR: u32 = 0x00CC;
const EM_LIMITTEXT: u32 = 0x00C5;
const EN_CHANGE: u16 = 0x0300;
/// Hangul takes passwords of 5 to 44 characters.
const MIN: usize = 5;
const MAX: usize = 44;

type Secret = Zeroizing<String>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// 문서 암호 설정: 열기 암호 and 쓰기 암호, each typed twice; one of them is enough.
    Set,
    /// 문서 암호 변경/해제: the current 열기 암호 and the current 쓰기 암호 the document has.
    Current { open: bool, write: bool },
    /// One password, such as the one a file was protected with.
    One(Ask),
    Distribute,
    DistributeChange,
}

/// What a single password is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// 문서 암호: opens a protected file.
    Open,
    /// 쓰기 암호: cancelling opens the document read-only.
    Write,
    /// 배포용 문서 암호: 배포용 문서 편집.
    Distribution,
    /// A recovery draft of a protected document.
    Draft,
    /// A locked PDF to convert; `again` after a password that was not its.
    Pdf { again: bool },
    /// The password of a PDF's owner, who alone may take out what is in it.
    PdfOwner,
}

const fn label(y: i32, text: &'static str) -> Control {
    c(0, Kind::LabelRight, [12, y, 118, 22], text)
}

const fn entry(index: usize, y: i32) -> Control {
    field(FIELDS[index], [140, y, 216, 20], "")
}

const fn status(y: i32) -> Control {
    c(STATUS, Kind::Status, [16, y, 440, 36], "")
}

static SET: Layout = Layout { width: 470, height: 280, controls: &SET_CONTROLS, decor: &[] };
static SET_CONTROLS: [Control; 14] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "설정(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    c(0, Kind::Section, [16, 14, 344, 16], "열기 암호"),
    label(38, "열기 암호"), entry(0, 39),
    label(66, "열기 암호 확인"), entry(1, 67),
    c(0, Kind::Section, [16, 104, 344, 16], "쓰기 암호"),
    label(128, "쓰기 암호"), entry(2, 129),
    label(156, "쓰기 암호 확인"), entry(3, 157),
    status(194),
    c(0, Kind::Status, [16, 232, 440, 40],
        "설정한 암호는 문서를 저장할 때 적용됩니다.\n암호를 잊어버리면 문서를 열 수 없으니 반드시 기억해 두세요."),
];

static CURRENT_BOTH: Layout = Layout { width: 470, height: 196, controls: &CURRENT_BOTH_CONTROLS, decor: &[] };
static CURRENT_BOTH_CONTROLS: [Control; 9] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    label(18, "현재 열기 암호"), entry(0, 19),
    label(50, "현재 쓰기 암호"), entry(1, 51),
    c(CHOICE_CHANGE, Kind::Radio, [140, 86, 110, 22], "암호 변경(&C)"),
    c(CHOICE_REMOVE, Kind::Radio, [260, 86, 100, 22], "암호 해제(&R)"),
    status(126),
];

static CURRENT_OPEN: Layout = Layout { width: 470, height: 164, controls: &CURRENT_OPEN_CONTROLS, decor: &[] };
static CURRENT_OPEN_CONTROLS: [Control; 7] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    label(18, "현재 열기 암호"), entry(0, 19),
    c(CHOICE_CHANGE, Kind::Radio, [140, 54, 110, 22], "암호 변경(&C)"),
    c(CHOICE_REMOVE, Kind::Radio, [260, 54, 100, 22], "암호 해제(&R)"),
    status(94),
];

static CURRENT_WRITE: Layout = Layout { width: 470, height: 164, controls: &CURRENT_WRITE_CONTROLS, decor: &[] };
static CURRENT_WRITE_CONTROLS: [Control; 7] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    label(18, "현재 쓰기 암호"), entry(0, 19),
    c(CHOICE_CHANGE, Kind::Radio, [140, 54, 110, 22], "암호 변경(&C)"),
    c(CHOICE_REMOVE, Kind::Radio, [260, 54, 100, 22], "암호 해제(&R)"),
    status(94),
];

static ONE: Layout = Layout { width: 470, height: 120, controls: &ONE_CONTROLS, decor: &[] };
static ONE_CONTROLS: [Control; 5] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    label(18, "암호"), entry(0, 19),
    status(62),
];

static DISTRIBUTE: Layout = Layout { width: 470, height: 272, controls: &DISTRIBUTE_CONTROLS, decor: &[] };
static DISTRIBUTE_CONTROLS: [Control; 11] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "저장(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    label(18, "쓰기 암호"), entry(0, 19),
    label(50, "쓰기 암호 확인"), entry(1, 51),
    c(0, Kind::Section, [16, 90, 344, 16], "보안 설정"),
    c(NO_PRINT, Kind::Check, [32, 114, 300, 22], "인쇄 제한(&P)"),
    c(NO_COPY, Kind::Check, [32, 140, 300, 22], "복사 제한(&O)"),
    status(172),
    c(0, Kind::Status, [16, 206, 440, 58],
        "읽기 전용으로 열리는 HWP 파일(*.hwp)을 따로 만듭니다. HWPX 형식의 배포용 문서는 만들 수 없습니다.\n지금 편집하는 문서는 그대로 두며, 문서 이력은 배포용 문서에 넣지 않습니다."),
];

static DISTRIBUTE_CHANGE: Layout = Layout { width: 470, height: 290, controls: &DISTRIBUTE_CHANGE_CONTROLS, decor: &[] };
static DISTRIBUTE_CHANGE_CONTROLS: [Control; 14] = [
    c(ACCEPT, Kind::DefaultButton, [372, 14, 86, 26], "확인(&D)"),
    c(CANCEL, Kind::Button, [372, 46, 86, 26], "취소"),
    label(18, "현재 암호"), entry(0, 19),
    c(CHOICE_CHANGE, Kind::Radio, [140, 50, 110, 22], "암호 변경(&C)"),
    c(CHOICE_REMOVE, Kind::Radio, [260, 50, 100, 22], "암호 해제(&R)"),
    label(84, "새 암호"), entry(1, 85),
    label(114, "새 암호 확인"), entry(2, 115),
    c(0, Kind::Section, [16, 152, 344, 16], "보안 설정"),
    c(NO_PRINT, Kind::Check, [32, 176, 300, 22], "인쇄 제한(&P)"),
    c(NO_COPY, Kind::Check, [32, 202, 300, 22], "복사 제한(&O)"),
    status(238),
];

impl Form {
    fn layout(self) -> &'static Layout {
        match self {
            Form::Set => &SET,
            Form::Current { open: true, write: true } => &CURRENT_BOTH,
            Form::Current { write: true, .. } => &CURRENT_WRITE,
            Form::Current { .. } => &CURRENT_OPEN,
            Form::One(_) => &ONE,
            Form::Distribute => &DISTRIBUTE,
            Form::DistributeChange => &DISTRIBUTE_CHANGE,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Form::Set => "문서 암호 설정",
            Form::Current { .. } => "문서 암호 변경 및 해제",
            Form::One(Ask::Open | Ask::Draft) => "문서 암호",
            Form::One(Ask::Write) => "쓰기 암호",
            Form::One(Ask::Distribution) => "배포용 문서 암호",
            Form::One(Ask::Pdf { .. } | Ask::PdfOwner) => "PDF 암호",
            Form::Distribute => "배포용 문서로 저장",
            Form::DistributeChange => "배포용 문서 암호 변경/해제",
        }
    }

    fn fields(self) -> &'static [u16] {
        match self {
            Form::Set => &FIELD_IDS,
            Form::Current { open: true, write: true } | Form::Distribute => &FIELD_IDS[..2],
            Form::Current { .. } | Form::One(_) => &FIELD_IDS[..1],
            Form::DistributeChange => &FIELD_IDS[..3],
        }
    }

    /// What the dialog says while nothing is wrong.
    fn hint(self) -> &'static str {
        match self {
            Form::Set => "열기 암호와 쓰기 암호 가운데 하나만 설정해도 됩니다.",
            Form::One(Ask::Open) => "암호가 걸린 문서입니다. 문서 암호를 입력하세요.",
            Form::One(Ask::Write) => "쓰기 암호가 걸린 문서입니다. 취소하면 읽기 전용으로 엽니다.",
            Form::One(Ask::Distribution) => "배포용 문서로 저장할 때 설정한 암호를 입력하세요.",
            Form::One(Ask::Draft) => "암호가 걸린 문서의 자동 복구본입니다. 그 문서의 암호를 입력하세요.",
            Form::One(Ask::Pdf { again: false }) => "암호가 걸린 PDF입니다. 여는 암호를 입력하세요.",
            Form::One(Ask::Pdf { again: true }) => "암호가 맞지 않습니다. PDF의 암호를 다시 입력하세요.",
            Form::One(Ask::PdfOwner) => "내용을 복사할 수 없게 한 PDF입니다. 만든 사람의 권한 암호를 입력하세요.",
            _ => "",
        }
    }

    /// Why the typed values cannot be accepted yet, if they cannot.
    fn problem(self, values: &[Secret], remove: bool) -> Option<&'static str> {
        let pair = |first: &Secret, second: &Secret| {
            if first.chars().count() < MIN {
                Some("암호는 5자 이상 입력하세요.")
            } else if first != second {
                Some("암호와 확인 암호가 일치하지 않습니다.")
            } else {
                None
            }
        };
        match self {
            Form::Set => {
                let typed = |index: usize| !values[index].is_empty() || !values[index + 1].is_empty();
                if !typed(0) && !typed(2) {
                    return Some("열기 암호나 쓰기 암호를 입력하세요. 암호는 5자 이상입니다.");
                }
                typed(0).then(|| pair(&values[0], &values[1])).flatten()
                    .or_else(|| typed(2).then(|| pair(&values[2], &values[3])).flatten())
            }
            Form::Current { .. } | Form::One(_) => values.iter().any(|value| value.is_empty()).then_some("암호를 입력하세요."),
            Form::Distribute => pair(&values[0], &values[1]),
            Form::DistributeChange if values[0].is_empty() => Some("현재 암호를 입력하세요."),
            Form::DistributeChange if remove => None,
            Form::DistributeChange => pair(&values[1], &values[2]),
        }
    }
}

struct State {
    form: Form,
    limits: DistributionLimits,
    result: RefCell<Option<Answer>>,
}

struct Answer {
    values: Vec<Secret>,
    remove: bool,
    limits: DistributionLimits,
}

fn show(owner: HWND, form: Form, limits: DistributionLimits) -> Option<Answer> {
    let state = State { form, limits, result: RefCell::new(None) };
    let template = hd::template(form.title(), form.layout());
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

/// 문서 암호 설정: the 열기 암호 and the 쓰기 암호, None for one left empty.
pub(crate) fn set_passwords(owner: HWND) -> Option<[Option<Secret>; 2]> {
    let mut values = show(owner, Form::Set, DistributionLimits::default())?.values.into_iter();
    let open = values.next()?;
    let write = values.nth(1)?;
    Some([open, write].map(|value| (!value.is_empty()).then_some(value)))
}

/// 문서 암호 변경/해제's first step.
pub(crate) struct CurrentPasswords {
    pub(crate) open: Option<Secret>,
    pub(crate) write: Option<Secret>,
    pub(crate) remove: bool,
}

/// Asks for the passwords the document has now and whether they are changed or removed.
pub(crate) fn current_passwords(owner: HWND, open: bool, write: bool) -> Option<CurrentPasswords> {
    let answer = show(owner, Form::Current { open, write }, DistributionLimits::default())?;
    let remove = answer.remove;
    let mut values = answer.values.into_iter();
    let open = if open { values.next() } else { None };
    let write = if write { values.next() } else { None };
    Some(CurrentPasswords { open, write, remove })
}

pub(crate) fn one_password(owner: HWND, ask: Ask) -> Option<Secret> {
    show(owner, Form::One(ask), DistributionLimits::default())?.values.into_iter().next()
}

/// 배포용 문서로 저장: its password and limits.
pub(crate) fn distribution(owner: HWND) -> Option<(Secret, DistributionLimits)> {
    let answer = show(owner, Form::Distribute, DistributionLimits { no_copy: true, no_print: true })?;
    Some((answer.values.into_iter().next()?, answer.limits))
}

/// 배포용 문서 암호 변경/해제: the current password, and the new one with its limits (None: 해제).
pub(crate) fn change_distribution(
    owner: HWND, limits: DistributionLimits,
) -> Option<(Secret, Option<(Secret, DistributionLimits)>)> {
    let answer = show(owner, Form::DistributeChange, limits)?;
    let (remove, limits) = (answer.remove, answer.limits);
    let mut values = answer.values.into_iter();
    let current = values.next()?;
    let new = values.next()?;
    Some((current, (!remove).then_some((new, limits))))
}

fn text(window: HWND, id: u16) -> Secret {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return Zeroizing::new(String::new()) };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = Zeroizing::new(vec![0_u16; length + 1]);
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    let mut value = Zeroizing::new(String::with_capacity(length * 3));
    value.extend(char::decode_utf16(buffer[..read].iter().copied()).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)));
    value
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn set_checked(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn values(window: HWND, form: Form) -> Vec<Secret> {
    form.fields().iter().map(|id| text(window, *id)).collect()
}

/// Greys the accept button until the fields are acceptable and says what is missing.
fn refresh(window: HWND, form: Form) {
    let remove = checked(window, CHOICE_REMOVE);
    let problem = form.problem(&values(window, form), remove);
    if let Ok(button) = unsafe { GetDlgItem(Some(window), i32::from(ACCEPT)) } {
        let _ = unsafe { EnableWindow(button, problem.is_none()) };
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(button), None, true) };
    }
    if form == Form::DistributeChange {
        for id in [FIELDS[1], FIELDS[2], NO_PRINT, NO_COPY] {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { EnableWindow(control, !remove) };
            }
        }
    }
    let untouched = matches!(form, Form::One(_));
    set_text(window, STATUS, if untouched { form.hint() } else { problem.unwrap_or(form.hint()) });
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let Some(state) = (unsafe { (parameter.0 as *const State).as_ref() }) else { return 1 };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, state.form.layout());
        for id in state.form.fields() {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(*id)) } {
                unsafe { SendMessageW(control, EM_SETPASSWORDCHAR, Some(WPARAM(usize::from(b'*'))), None) };
                unsafe { SendMessageW(control, EM_LIMITTEXT, Some(WPARAM(MAX)), None) };
            }
        }
        if matches!(state.form, Form::Current { .. } | Form::DistributeChange) {
            set_checked(window, CHOICE_CHANGE, true);
        }
        if matches!(state.form, Form::Distribute | Form::DistributeChange) {
            set_checked(window, NO_PRINT, state.limits.no_print);
            set_checked(window, NO_COPY, state.limits.no_copy);
        }
        refresh(window, state.form);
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
        (ACCEPT, 0) => {
            let values = values(window, state.form);
            let remove = checked(window, CHOICE_REMOVE);
            if state.form.problem(&values, remove).is_none() {
                *state.result.borrow_mut() = Some(Answer {
                    values, remove,
                    limits: DistributionLimits { no_copy: checked(window, NO_COPY), no_print: checked(window, NO_PRINT) },
                });
                // The edit controls keep nothing that was typed.
                for id in state.form.fields() {
                    set_text(window, *id, "");
                }
                let _ = unsafe { EndDialog(window, ACCEPT as isize) };
            }
        }
        (CHOICE_CHANGE | CHOICE_REMOVE, 0) => refresh(window, state.form),
        (id, EN_CHANGE) if state.form.fields().contains(&id) && state.result.borrow().is_none() => refresh(window, state.form),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{Ask, Form, Secret};

    #[test]
    fn dialogs_accept_only_finished_fields() {
        let values = |list: &[&str]| list.iter().map(|value| Secret::new((*value).to_owned())).collect::<Vec<_>>();
        assert!(Form::Set.problem(&values(&["", "", "", ""]), false).is_some());
        assert!(Form::Set.problem(&values(&["abcde", "abcde", "", ""]), false).is_none());
        assert!(Form::Set.problem(&values(&["", "", "abcde", "abcdf"]), false).is_some());
        assert!(Form::One(Ask::Open).problem(&values(&[""]), false).is_some());
        assert!(Form::DistributeChange.problem(&values(&["old", "", ""]), true).is_none());
        assert!(Form::DistributeChange.problem(&values(&["old", "", ""]), false).is_some());
    }
}
