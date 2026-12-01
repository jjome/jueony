use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;

use jueony_editor_native::business_template::form_fields::{BodyFormFields, BodyFormSuggestionInput};
use jueony_editor_native::macro_store::legacy_body_exchange::LegacyDocumentDraft;
use jueony_editor_native::macro_recipe::{BodyReplacementRecipe, MacroRecipeError, valid_variable_name};
use windows::Win32::Foundation::{E_UNEXPECTED, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN, EndDialog, GetDlgItem,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL,
    IDOK, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX, WM_CLOSE,
    WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_HSCROLL, WS_POPUP, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{Error, PCWSTR, Result as WinResult};

const NEEDLE: u16 = 590;
const REPLACEMENT: u16 = 591;
const VARIABLES: u16 = 592;
const STATUS: u16 = 593;
pub(crate) const SUGGEST_FORM: u16 = 594;
const ACCEPT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const TEMPLATE_UNITS: usize = 16 * 1024;
const VARIABLE_UNITS: usize = 64 * 1024;

pub(crate) struct MacroDialogInput {
    pub(crate) recipe: BodyReplacementRecipe,
    pub(crate) needle_template: String,
    pub(crate) replacement_template: String,
    pub(crate) variables: BTreeMap<String, String>,
}

pub(crate) struct MacroDefinitionInput {
    pub(crate) name: String,
    pub(crate) needle: String,
    pub(crate) replacement: String,
}

#[derive(Debug)]
pub(crate) enum MacroDialogError {
    InvalidOwner,
    Windows(Error),
}

impl fmt::Display for MacroDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("반복 치환 입력 창을 열 수 없습니다.")
    }
}

impl std::error::Error for MacroDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidOwner => None,
            Self::Windows(error) => Some(error),
        }
    }
}

/// Collects checked input for a document preview, which the caller owns.
pub(crate) fn read_macro_recipe(owner: HWND) -> Result<Option<MacroDialogInput>, MacroDialogError> {
    read_template_recipe(owner, None)
}

pub(crate) fn read_template_recipe(
    owner: HWND, templates: Option<(&str, &str)>,
) -> Result<Option<MacroDialogInput>, MacroDialogError> {
    match read_dialog(owner, Mode::Run(templates))? {
        Some(Input::Run(input)) => Ok(Some(input)),
        None => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
    }
}

pub(crate) fn read_basic_draft_variables(
    owner: HWND, kind: jueony_editor_native::business_template::drafts::BasicDraft,
) -> Result<Option<MacroDialogInput>, MacroDialogError> {
    match read_dialog(owner, Mode::BasicDraft(kind))? {
        Some(Input::Run(input)) => Ok(Some(input)),
        None => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
    }
}

pub(crate) fn read_macro_definition(owner: HWND) -> Result<Option<MacroDefinitionInput>, MacroDialogError> {
    match read_dialog(owner, Mode::Define)? {
        Some(Input::Definition(input)) => Ok(Some(input)),
        None => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
    }
}

pub(crate) fn read_body_form_values(
    owner: HWND, form: &BodyFormFields, previous_values: Option<&str>,
) -> Result<Option<BodyFormInput>, MacroDialogError> {
    match read_dialog(owner, Mode::BodyFormFields(form, previous_values))? {
        Some(Input::BodyFormValues(values)) => Ok(Some(values)),
        None => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
    }
}

pub(crate) enum BodyFormInput {
    Review(BTreeMap<String, String>),
    Suggest(BodyFormSuggestionInput),
}

pub(crate) fn read_legacy_draft_values(owner: HWND, draft: &LegacyDocumentDraft) -> Result<Option<Vec<String>>, MacroDialogError> {
    match read_dialog(owner, Mode::LegacyDraft(draft))? {
        Some(Input::LegacyDraft(paragraphs)) => Ok(Some(paragraphs)),
        None => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
    }
}

pub(crate) struct FinalTwoLineInput {
    pub name: String,
    pub lines: [String; 2],
}

pub(crate) fn read_final_two_line_input(owner: HWND) -> Result<Option<FinalTwoLineInput>, MacroDialogError> {
    match read_dialog(owner, Mode::FinalTwoLine)? {
        Some(Input::FinalTwoLine(input)) => Ok(Some(input)),
        None => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
    }
}

#[derive(Clone, Copy)]
enum Mode<'a> {
    BasicDraft(jueony_editor_native::business_template::drafts::BasicDraft),
    Run(Option<(&'a str, &'a str)>),
    Define,
    FinalTwoLine,
    BodyFormFields(&'a BodyFormFields, Option<&'a str>),
    LegacyDraft(&'a LegacyDocumentDraft),
}

enum Input {
    Run(MacroDialogInput),
    Definition(MacroDefinitionInput),
    FinalTwoLine(FinalTwoLineInput),
    BodyFormValues(BodyFormInput),
    LegacyDraft(Vec<String>),
}

fn read_dialog(owner: HWND, mode: Mode<'_>) -> Result<Option<Input>, MacroDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(MacroDialogError::InvalidOwner);
    }
    let state = DialogState { mode, accepted: RefCell::new(None), failure: RefCell::new(None) };
    let template = native_template(mode);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(MacroDialogError::Windows)?;
    // Both the DWORD-aligned template and the input state live through the modal loop.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const DialogState<'_>) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() {
        return Err(MacroDialogError::Windows(error));
    }
    match result {
        result if result == ACCEPT as isize => state.accepted.into_inner().map(Some)
            .ok_or_else(|| MacroDialogError::Windows(Error::from_hresult(E_UNEXPECTED))),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(MacroDialogError::Windows(Error::from_thread())),
    }
}

struct DialogState<'a> {
    mode: Mode<'a>,
    accepted: RefCell<Option<Input>>,
    failure: RefCell<Option<Error>>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const DialogState<'_>) };
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        if let Err(error) = initialize(window, state.mode) {
            fail(window, state, error);
        }
        return 1;
    }
    let command = (message == WM_COMMAND && word.0 >> 16 == 0).then_some(word.0 as u16);
    if command == Some(CANCEL) || message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if !matches!(command, Some(ACCEPT | SUGGEST_FORM)) {
        return 0;
    }
    let state = unsafe { (GetWindowLongPtrW(window, STATE) as *const DialogState<'_>).as_ref() };
    let Some(state) = state else { return 0 };
    let suggest = command == Some(SUGGEST_FORM);
    if suggest && !matches!(state.mode, Mode::BodyFormFields(..)) { return 0; }
    if let Err(error) = accept(window, state, suggest) {
        fail(window, state, error);
    }
    1
}

fn initialize(window: HWND, mode: Mode<'_>) -> WinResult<()> {
    let parameter_lines = match mode {
        Mode::BodyFormFields(form, previous_values) => Some(previous_values.map_or_else(|| form.value_lines(), str::to_owned)),
        Mode::LegacyDraft(draft) => Some(draft.variable_lines()),
        _ => None,
    };
    if let Some(lines) = parameter_lines {
        let field = unsafe { GetDlgItem(Some(window), VARIABLES.into())? };
        unsafe { SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(VARIABLE_UNITS + 1)), None) };
        let values: Vec<_> = lines.encode_utf16().chain([0]).collect();
        return unsafe { SetDlgItemTextW(window, VARIABLES.into(), PCWSTR(values.as_ptr())) };
    }
    let last_limit = if matches!(mode, Mode::Define | Mode::FinalTwoLine) { 512 } else { VARIABLE_UNITS };
    for (id, max) in [(NEEDLE, TEMPLATE_UNITS), (REPLACEMENT, TEMPLATE_UNITS), (VARIABLES, last_limit)] {
        let field = unsafe { GetDlgItem(Some(window), id.into())? };
        // A native paste cut at the edit limit must still be above the accepted size.
        unsafe { SendMessageW(field, EM_SETLIMITTEXT, Some(WPARAM(max + 1)), None) };
    }
    let templates = match mode {
        Mode::BasicDraft(kind) => Some((jueony_editor_native::business_template::drafts::BasicDraft::MARKER, kind.template())),
        Mode::Run(templates) => templates,
        Mode::Define | Mode::FinalTwoLine | Mode::BodyFormFields(..) | Mode::LegacyDraft(_) => None,
    };
    if let Some((needle, replacement)) = templates {
        for (id, value) in [(NEEDLE, needle), (REPLACEMENT, replacement)] {
            let value: Vec<_> = value.encode_utf16().chain([0]).collect();
            unsafe { SetDlgItemTextW(window, id.into(), PCWSTR(value.as_ptr()))? };
        }
    }
    Ok(())
}

fn accept(window: HWND, state: &DialogState<'_>, suggest: bool) -> WinResult<()> {
    match read_input(window, state.mode, suggest) {
        Ok(input) => {
            *state.accepted.borrow_mut() = Some(input);
            unsafe { EndDialog(window, ACCEPT as isize) }
        }
        Err(InputError::Field(id, message)) => show_error(window, id, &message),
        Err(InputError::Windows(error)) => Err(error),
    }
}

fn read_input(window: HWND, mode: Mode<'_>, suggest: bool) -> Result<Input, InputError> {
    if let Mode::BodyFormFields(form, _) = mode {
        let values = read_text(window, VARIABLES, VARIABLE_UNITS)?;
        let input = if suggest {
            form.parse_suggestion_input(&values).map(BodyFormInput::Suggest)
        } else {
            form.parse_values(&values).map(BodyFormInput::Review)
        };
        return input.map(Input::BodyFormValues)
            .map_err(|error| InputError::Field(VARIABLES, error.to_string()));
    }
    if let Mode::LegacyDraft(draft) = mode {
        let values = read_text(window, VARIABLES, VARIABLE_UNITS)?;
        return draft.resolve_input(&values).map(Input::LegacyDraft)
            .map_err(|error| InputError::Field(VARIABLES, error.to_string()));
    }
    let needle = read_text(window, NEEDLE, TEMPLATE_UNITS)?;
    let replacement = read_text(window, REPLACEMENT, TEMPLATE_UNITS)?;
    match mode {
        Mode::Run(_) | Mode::BasicDraft(_) => {
            let variables = read_text(window, VARIABLES, VARIABLE_UNITS)?;
            use jueony_editor_native::business_template::drafts::BasicDraft;
            let input = build_input(&needle, &replacement, &variables)?;
            if matches!(mode, Mode::BasicDraft(BasicDraft::OfficialLetter))
                && BasicDraft::ENCLOSURE_VARIABLES.iter().any(|&name|
                    input.variables.get(name).is_some_and(|title| !BasicDraft::valid_enclosure_title(title)))
            {
                return Err(InputError::Field(VARIABLES, format!(
                    "붙임 제목은 줄 구분 문자 없이 UTF-16 기준 {}자 이내로 입력하세요.",
                    BasicDraft::ENCLOSURE_MAX_UNITS,
                )));
            }
            Ok(Input::Run(input))
        }
        Mode::FinalTwoLine => {
            for (field, line) in [(NEEDLE, &needle), (REPLACEMENT, &replacement)] {
                if line.is_empty() || line.chars().any(char::is_control) {
                    return Err(InputError::Field(field, "한 줄의 일반 텍스트를 입력하세요.".into()));
                }
            }
            let name = read_text(window, VARIABLES, 512)?;
            if name.is_empty() || name.len() > 512 || name.trim() != name || name.chars().any(char::is_control) {
                return Err(InputError::Field(VARIABLES, "양끝 공백 없이 기록 이름을 입력하세요.".into()));
            }
            Ok(Input::FinalTwoLine(FinalTwoLineInput { name, lines: [needle, replacement] }))
        }
        Mode::Define => {
            let name = read_text(window, VARIABLES, 512)?;
            if name.trim() != name || name.is_empty() || name.chars().any(char::is_control) {
                return Err(InputError::Field(VARIABLES, "양끝 공백 없이 정의 이름을 입력하세요.".into()));
            }
            BodyReplacementRecipe::new(&needle, &replacement)
                .map_err(|error| InputError::Field(NEEDLE, error.to_string()))?;
            Ok(Input::Definition(MacroDefinitionInput { name, needle, replacement }))
        }
        Mode::BodyFormFields(..) | Mode::LegacyDraft(_) => unreachable!("parameter forms use their own controls"),
    }
}

#[derive(Debug)]
enum InputError {
    Field(u16, String),
    Windows(Error),
}

fn read_text(window: HWND, id: u16, max: usize) -> Result<String, InputError> {
    let field = unsafe { GetDlgItem(Some(window), id.into()) }.map_err(InputError::Windows)?;
    let length = unsafe { GetWindowTextLengthW(field) } as usize;
    if length > max {
        return Err(InputError::Field(id, "입력값이 너무 깁니다.".into()));
    }
    let mut buffer = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(field, &mut buffer) } as usize;
    if read != length {
        return Err(InputError::Field(id, "입력 전체를 읽을 수 없습니다.".into()));
    }
    String::from_utf16(&buffer[..read]).map_err(|_| InputError::Field(id, "입력에 잘못된 문자가 있습니다.".into()))
}

fn build_input(needle: &str, replacement: &str, source: &str) -> Result<MacroDialogInput, InputError> {
    let recipe = BodyReplacementRecipe::new(needle, replacement)
        .map_err(|error| InputError::Field(NEEDLE, error.to_string()))?;
    let variables = parse_variables(source)?;
    recipe.resolve(&variables).map_err(|error| {
        let field = if matches!(error, MacroRecipeError::MissingVariable(_)) { VARIABLES } else { NEEDLE };
        InputError::Field(field, error.to_string())
    })?;
    Ok(MacroDialogInput {
        recipe, variables, needle_template: needle.to_owned(), replacement_template: replacement.to_owned(),
    })
}

fn parse_variables(source: &str) -> Result<BTreeMap<String, String>, InputError> {
    let mut variables = BTreeMap::new();
    for (index, raw) in source.split_inclusive('\n').enumerate() {
        let line = raw.strip_suffix("\r\n").or_else(|| raw.strip_suffix('\n')).unwrap_or(raw);
        if line.is_empty() {
            continue;
        }
        let error = |message: &str| InputError::Field(VARIABLES, format!("변수 {}번째 줄. {message}", index + 1));
        let (name, value) = line.split_once('=').ok_or_else(|| error("이름=값 형식으로 입력하세요."))?;
        if !valid_variable_name(name) {
            return Err(error("이름은 영문자나 _로 시작하고 영문자, 숫자, _를 쓸 수 있습니다."));
        }
        if value.chars().any(char::is_control) {
            return Err(error("값에 지원하지 않는 제어 문자가 있습니다."));
        }
        if variables.insert(name.to_owned(), value.to_owned()).is_some() {
            return Err(error("이미 입력한 변수 이름입니다."));
        }
    }
    Ok(variables)
}

fn show_error(window: HWND, id: u16, message: &str) -> WinResult<()> {
    let text: Vec<_> = message.encode_utf16().chain([0]).collect();
    unsafe {
        SetDlgItemTextW(window, STATUS.into(), PCWSTR(text.as_ptr()))?;
        let field = GetDlgItem(Some(window), id.into())?;
        let _ = SetFocus(Some(field));
        if id != VARIABLES {
            SendMessageW(field, EM_SETSEL, None, Some(LPARAM(-1)));
        }
    }
    Ok(())
}

fn fail(window: HWND, state: &DialogState<'_>, error: Error) {
    *state.failure.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn native_template(mode: Mode<'_>) -> Vec<u32> {
    const STATIC: u16 = 0x0082;
    const EDIT: u16 = 0x0081;
    const BUTTON: u16 = 0x0080;
    const LABEL: u16 = u16::MAX;
    const TAB: u32 = WS_TABSTOP.0;
    const FIELD: u32 = TAB | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
    const MULTILINE: u32 = FIELD | WS_VSCROLL.0 | WS_HSCROLL.0
        | (ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL) as u32;
    let define = matches!(mode, Mode::Define | Mode::FinalTwoLine);
    let template_field = if matches!(mode, Mode::BasicDraft(_)) { FIELD | windows::Win32::UI::WindowsAndMessaging::ES_READONLY as u32 } else { FIELD };
    let two_lines = matches!(mode, Mode::FinalTwoLine);
    let variable_hint = if matches!(mode, Mode::BasicDraft(jueony_editor_native::business_template::drafts::BasicDraft::OfficialLetter)) {
        "한 줄에 이름=값. enclosure / enclosure2: 붙임 제목 두 개까지 (선택)"
    } else {
        "변수 값 (한 줄에 이름=값, 값의 공백은 그대로 유지)"
    };
    let standard = [
        (LABEL, STATIC, [12, 14, 72, 12], 0, if two_lines { "첫째 줄" } else { "찾을 템플릿" }),
        (NEEDLE, EDIT, [86, 11, 258, 15], template_field, ""),
        (LABEL, STATIC, [12, 37, 72, 12], 0, if two_lines { "둘째 줄" } else { "바꿀 템플릿" }),
        (REPLACEMENT, EDIT, [86, 34, 258, 15], template_field, ""),
        (LABEL, STATIC, [12, 57, 332, 18], 0, if two_lines { "검토하고 승인하면 편집과 업무 기록을 함께 저장합니다." } else { "${name}은 변수 값을, $$는 $ 문자 하나를 넣습니다." }),
        (LABEL, STATIC, [12, 81, 332, 14], 0, if two_lines { "기록 이름" } else if define { "정의 이름" } else { variable_hint }),
        (VARIABLES, EDIT, [12, 97, 332, if define { 15 } else { 80 }], if define { FIELD } else { MULTILINE }, ""),
        (STATUS, STATIC, [12, if define { 119 } else { 184 }, 332, 30], 0, ""),
        (ACCEPT, BUTTON, [198, if define { 152 } else { 221 }, 68, 18], TAB | BS_DEFPUSHBUTTON as u32,
            if define && !two_lines { "정의 저장" } else { "미리보기" }),
        (CANCEL, BUTTON, [276, if define { 152 } else { 221 }, 68, 18], TAB, "취소"),
    ];
    let parameter_hint = if matches!(mode, Mode::LegacyDraft(_)) {
        "한 줄에 변수 이름=값을 입력하세요. 값의 공백은 그대로 유지됩니다."
    } else {
        "발견한 항목마다 한 줄에 항목=값으로 입력하세요."
    };
    let mut form = vec![
        (LABEL, STATIC, [12, 14, 332, 16], 0, parameter_hint),
        (VARIABLES, EDIT, [12, 34, 332, 143], MULTILINE, ""),
        (STATUS, STATIC, [12, 184, 332, 30], 0, ""),
        (ACCEPT, BUTTON, [198, 221, 68, 18], TAB | BS_DEFPUSHBUTTON as u32, "미리보기"),
        (CANCEL, BUTTON, [276, 221, 68, 18], TAB, "취소"),
    ];
    if matches!(mode, Mode::BodyFormFields(..)) {
        form.insert(3, (SUGGEST_FORM, BUTTON, [12, 221, 120, 18], TAB, "빈 서술형 문구 제안…"));
    }
    let controls: &[_] = if matches!(mode, Mode::BodyFormFields(..) | Mode::LegacyDraft(_)) { &form } else { &standard };
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 356, if define { 180 } else { 250 }, 0, 0];
    let title = match mode {
        Mode::Define => "새 반복 치환 정의",
        Mode::FinalTwoLine => "마지막 본문 문단에 두 줄 삽입",
        Mode::BasicDraft(_) => "기본 초안 변수",
        Mode::Run(_) => "본문 반복 치환",
        Mode::BodyFormFields(..) => "기관 양식 항목 입력",
        Mode::LegacyDraft(_) => "레거시 새 문서 변수",
    };
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for &(id, class, bounds, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_equal_signs_spaces_unicode_and_placeholder_like_values() {
        let input = build_input(
            "${old}", "${left} / ${right} / $$ / $${escaped} / ${empty}",
            "\r\nold=찾을 값 \r\nleft=  한글=😀  \nright=${old}\\경로\nempty=",
        ).unwrap();
        let (needle, replacement) = input.recipe.resolve(&input.variables).unwrap();
        assert_eq!(needle, "찾을 값 ");
        assert_eq!(replacement, "  한글=😀   / ${old}\\경로 / $ / ${escaped} / ");
        assert_eq!(input.variables.get("empty").map(String::as_str), Some(""));
    }

    #[test]
    fn diagnoses_assignment_errors_by_line_and_rejects_implicit_variables() {
        for (source, expected) in [
            ("ok=abc\r\n\r\nbad", "3번째 줄"),
            ("same=1\nsame=2", "이미 입력한"),
            (" bad=value", "이름"),
            ("one=two\tthree", "제어 문자"),
            ("one=two\r", "제어 문자"),
        ] {
            assert!(matches!(parse_variables(source), Err(InputError::Field(VARIABLES, message)) if message.contains(expected)));
        }
        assert!(matches!(build_input("${missing}", "", ""), Err(InputError::Field(VARIABLES, message)) if message.contains("missing")));
        assert!(matches!(build_input("${bad name}", "new", ""), Err(InputError::Field(NEEDLE, _))));
        assert!(matches!(build_input("${empty}", "", "empty="), Err(InputError::Field(NEEDLE, _))));
        let too_large = format!("value={}", "a".repeat(TEMPLATE_UNITS + 1));
        assert!(matches!(build_input("old", "${value}", &too_large), Err(InputError::Field(NEEDLE, _))));
    }

    #[test]
    fn rejects_a_missing_owner() {
        assert!(matches!(read_macro_recipe(HWND::default()), Err(MacroDialogError::InvalidOwner)));
    }
}
