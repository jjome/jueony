use std::{cell::{Cell, RefCell}, fmt};

use crate::model_job::{provider_label, select_model};
use jueony_editor_native::model_runtime::{ApiKey, ModelSelection, NetworkConsent, ProviderId};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{EM_EMPTYUNDOBUFFER, EM_SETLIMITTEXT},
            Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_RETURN, VK_SHIFT},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                BM_GETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT,
                LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL,
                DialogBoxIndirectParamW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_PASSWORD,
                ES_READONLY, ES_WANTRETURN, EndDialog, GetDlgItem, GetWindowLongPtrW,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK,
                GW_OWNER, GetClientRect, GetWindow, GetWindowRect, MapDialogRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
                GetParent, PostMessageW, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
                WM_CHAR, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_PAINT, WM_IME_ENDCOMPOSITION,
                WM_IME_STARTCOMPOSITION, WM_INITDIALOG, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_NCDESTROY, WM_SETFOCUS,
                WS_BORDER, WS_CAPTION, WS_CHILD,
                WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{Error, PCWSTR, w},
};
use zeroize::Zeroizing;

#[cfg(test)]
#[path = "chat_model_win32_test.rs"]
pub(crate) mod chat_model_win32_test;

#[path = "model_dialog_change_outline.rs"]
mod change_outline;

const MODEL: u16 = 100;
pub(crate) const KEY: u16 = 101;
const PROMPT: u16 = 102;
pub(crate) const KEY_HINT: u16 = 103;
const INPUT_ERROR: u16 = 104;
const DISPLAY_MODEL: u16 = 105;
const DISPLAY_TEXT: u16 = 106;
const REVIEW_DESTINATION: u16 = 107;
const EDIT_BEFORE: u16 = 108;
const EDIT_AFTER: u16 = 109;
const COMPARISON_TARGET: u16 = 110;
const RESTORE_COMPARED_VERSION: u16 = 1605;
const LOCAL_PORT: u16 = 111;
pub(crate) const PASSWORD_CONFIRMATION: u16 = 112;
pub(crate) const COPY_PASSWORD: u16 = 113;
pub(crate) const OPEN_PASSWORD: u16 = 114;
pub(crate) const PROTECTED_PREVIEW_CHOICE: u16 = 115;
pub(crate) const PROTECTED_PREVIEW_SURFACE: u16 = 116;
pub(crate) const PROTECTED_PREVIEW_NUMBER: u16 = 117;
pub(crate) const PROTECTED_EDIT_COPY: u16 = 118;
pub(crate) const PROTECTED_EDIT_EXPECTED: u16 = 119;
pub(crate) const PROTECTED_EDIT_REPLACEMENT: u16 = 120;
pub(crate) const PROTECTED_SAVE_ORIGINAL: u16 = 121;
pub(crate) const PROTECTED_CHANGE_PASSWORD: u16 = 122;
pub(crate) const PROTECTED_UNPROTECTED_COPY: u16 = 123;
pub(crate) const DOCUMENT_CHANGE_BEFORE_LABEL: u16 = 124;
pub(crate) const DOCUMENT_CHANGE_AFTER_LABEL: u16 = 125;

#[cfg(test)]
thread_local! {
    pub(crate) static PROTECTED_PAGE_PAINTED: Cell<usize> = const { Cell::new(0) };
    #[cfg(feature = "native-isolated-desktop-tests")]
    pub(crate) static PROTECTED_PAGE_FONTS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    pub(crate) static TEST_DOCUMENT_CHANGE_WORK_AREA: Cell<Option<RECT>> = const { Cell::new(None) };
}
const MAX_COPY_PASSWORD_UNITS: usize = 256;
const MAX_PROTECTED_EDIT_UNITS: usize = 1024;
const ACTION: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;

const MAX_MODEL_UNITS: usize = 200;
const MAX_KEY_UNITS: usize = 4096;
const MAX_PROMPT_UNITS: usize = 64 * 1024;
const MAX_PROMPT_BYTES: usize = 128 * 1024;
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_RESPONSE_UNITS: usize = MAX_RESPONSE_BYTES * 2;
// DWLP_USER follows the dialog message result and dialog procedure in window extra data.
const DIALOG_STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const DIALOG_FAILED: isize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ModelDialogError {
    InvalidOwner,
    TextUnavailable,
    Windows(i32),
}

impl fmt::Display for ModelDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner => "현재 편집기 창에서 AI 요청을 열 수 없습니다.",
            Self::TextUnavailable => "입력 내용을 대화상자에서 확인할 수 없습니다.",
            Self::Windows(_) => "Windows에서 AI 요청 대화상자를 열 수 없습니다.",
        })
    }
}

impl std::error::Error for ModelDialogError {}

pub(crate) struct ProtectedOpenInput {
    pub(crate) password: Zeroizing<Vec<u8>>,
    pub(crate) preview: Option<std::num::NonZeroU32>,
    pub(crate) edit_copy: bool,
}

pub(crate) enum ProtectedOpenAction {
    Authenticate(ProtectedOpenInput),
    ChangePassword,
    UnprotectedCopy,
}

pub(crate) fn collect_open_password(owner: HWND) -> Result<Option<ProtectedOpenAction>, ModelDialogError> {
    let state = DialogState::new(Stage::OpenPassword);
    if !run_dialog(owner, &state, "보호 문서 정보", 152, &OPEN_PASSWORD_CONTROLS)? {
        return Ok(None);
    }
    if let Some(action) = state.protected_open_command.into_inner() {
        return Ok(Some(action));
    }
    state.open_password.into_inner().map(ProtectedOpenAction::Authenticate).map(Some)
        .ok_or(ModelDialogError::TextUnavailable)
}

pub(crate) struct ProtectedReplacement {
    pub(crate) text: [Zeroizing<String>; 2],
    pub(crate) save_original: bool,
}

pub(crate) fn collect_protected_replacement(
    owner: HWND,
) -> Result<Option<ProtectedReplacement>, ModelDialogError> {
    let state = DialogState::new(Stage::ProtectedEditCopy);
    if !run_dialog(owner, &state, "보호 문서의 사본 편집", 135, &PROTECTED_EDIT_CONTROLS)? {
        return Ok(None);
    }
    state.protected_replacement.into_inner().map(Some).ok_or(ModelDialogError::TextUnavailable)
}

pub(crate) fn reenter_protected_password(owner: HWND) -> Result<Option<Zeroizing<Vec<u8>>>, ModelDialogError> {
    collect_existing_password(owner, "보호 원본 암호 재입력", &REAUTHENTICATE_PROTECTED_CONTROLS)
}

pub(crate) fn collect_current_password(owner: HWND) -> Result<Option<Zeroizing<Vec<u8>>>, ModelDialogError> {
    collect_existing_password(owner, "보호 원본 현재 암호 확인", &CURRENT_PASSWORD_CONTROLS)
}

fn collect_existing_password(
    owner: HWND, title: &str, controls: &[Control],
) -> Result<Option<Zeroizing<Vec<u8>>>, ModelDialogError> {
    let state = DialogState::new(Stage::ReauthenticateProtected);
    if !run_dialog(owner, &state, title, 95, controls)? {
        return Ok(None);
    }
    state.open_password.into_inner().map(|input| Some(input.password)).ok_or(ModelDialogError::TextUnavailable)
}

pub(crate) fn show_protected_first_page(
    owner: HWND, page: &jueony_editor_native::ProtectedFirstPage,
) -> Result<(), jueony_editor_native::FileError> {
    let state = DialogState::new(Stage::ProtectedPage { page });
    #[cfg(test)]
    PROTECTED_PAGE_PAINTED.set(0);
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    PROTECTED_PAGE_FONTS.set((0, 0));
    let title = format!("{}쪽 텍스트 미리보기", page.page_number());
    run_dialog(owner, &state, &title, 375, &PROTECTED_PAGE_CONTROLS)
        .map_err(|_| jueony_editor_native::FileError::ReadFailed)?;
    state.page_error.get().map_or(Ok(()), Err)
}

pub(crate) fn collect_copy_password(
    owner: HWND,
) -> Result<Option<[Zeroizing<Vec<u8>>; 2]>, ModelDialogError> {
    collect_password_pair(owner, "암호 사본 저장", &COPY_PASSWORD_CONTROLS)
}

pub(crate) fn collect_updated_password(
    owner: HWND,
) -> Result<Option<[Zeroizing<Vec<u8>>; 2]>, ModelDialogError> {
    collect_password_pair(owner, "보호 원본 새 암호", &UPDATED_PASSWORD_CONTROLS)
}

/// R05: the password for saving the open plain original as a protected original in place. It is
/// the password pair dialog of the protected copy, with the original's labels.
pub(crate) fn collect_original_password(
    owner: HWND,
) -> Result<Option<[Zeroizing<Vec<u8>>; 2]>, ModelDialogError> {
    collect_password_pair(owner, "원본에 암호 걸기", &ORIGINAL_PASSWORD_CONTROLS)
}

fn collect_password_pair(
    owner: HWND, title: &str, controls: &[Control],
) -> Result<Option<[Zeroizing<Vec<u8>>; 2]>, ModelDialogError> {
    let state = DialogState::new(Stage::CopyPassword);
    if !run_dialog(owner, &state, title, 120, controls)? {
        return Ok(None);
    }
    state.copy_passwords.into_inner().map(Some).ok_or(ModelDialogError::TextUnavailable)
}

pub(crate) struct ApprovedModelRequest {
    pub(crate) selection: ModelSelection,
    pub(crate) replacement_key: Option<ApiKey>,
    pub(crate) prompt: String,
    pub(crate) consent: NetworkConsent,
}

/// Collects a session-only destination. The caller separately reviews the actual request.
pub(crate) fn choose_local_model(
    owner: HWND, previous: Option<&ModelSelection>,
) -> Result<Option<ModelSelection>, ModelDialogError> {
    let previous = previous.filter(|selection| {
        matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_))
    });
    let state = DialogState::new(Stage::LocalSelection { previous });
    if !run_dialog(owner, &state, "OpenAI 호환 로컬 모델", 126, &LOCAL_SELECTION_CONTROLS)? {
        return Ok(None);
    }
    state.local_selection.into_inner().map(Some).ok_or(ModelDialogError::TextUnavailable)
}

/// Only the credential kind is needed to explain what leaving the API key field blank will do.
#[derive(Clone, Copy)]
pub(crate) enum RequestCredential {
    Missing,
    ApiKey,
    GoogleAccount,
    ChatGptAccount,
}

impl From<Option<&ApiKey>> for RequestCredential {
    fn from(key: Option<&ApiKey>) -> Self {
        match key {
            Some(key) if key.is_chatgpt_account() => Self::ChatGptAccount,
            Some(key) if key.is_account_access() => Self::GoogleAccount,
            Some(_) => Self::ApiKey,
            None => Self::Missing,
        }
    }
}

/// Opens the request and consent stages on the owning editor window's UI thread.
pub(crate) fn confirm_model_request(
    owner: HWND,
    provider: ProviderId,
    preferred_model: Option<&str>,
    credential: RequestCredential,
    initial_prompt: Option<&str>,
) -> Result<Option<ApprovedModelRequest>, ModelDialogError> {
    confirm_scoped_model_request(owner, provider, preferred_model, credential, initial_prompt, None)
}

pub(crate) fn confirm_scoped_model_request(
    owner: HWND,
    provider: ProviderId,
    preferred_model: Option<&str>,
    credential: RequestCredential,
    initial_prompt: Option<&str>,
    local_scope: Option<&str>,
) -> Result<Option<ApprovedModelRequest>, ModelDialogError> {
    if initial_prompt.is_some_and(|prompt| {
        prompt.len() > MAX_PROMPT_BYTES || prompt.encode_utf16().count() > MAX_PROMPT_UNITS
            || prompt.as_bytes().contains(&0)
    }) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let label = provider_label(provider);
    let preferred_model = preferred_model
        .filter(|name| name.len() <= MAX_MODEL_UNITS)
        .and_then(|name| select_model(provider, name.to_owned()).ok());
    let input = DialogState::new(Stage::Input {
        provider,
        preferred_model: preferred_model.as_ref().map(ModelSelection::name),
        credential,
        initial_prompt,
    });
    let local = matches!(provider, ProviderId::OpenAiCompatibleLoopback(_));
    let controls = if local { LOCAL_PROMPT_CONTROLS.as_slice() } else { INPUT_CONTROLS.as_slice() };
    if !run_dialog(owner, &input, &format!("{label} 요청"), 226, controls)? {
        return Ok(None);
    }
    let draft = input.request.into_inner().ok_or(ModelDialogError::TextUnavailable)?;
    let review = DialogState::new(Stage::Review { draft: &draft, local_scope });
    let review_title = if local {
        format!("{label} 전송 확인")
    } else {
        format!("{label} 외부 전송 확인")
    };
    let mut review_controls = REVIEW_CONTROLS;
    if local {
        review_controls[2].text = "로컬 전송 주소";
        review_controls[8].text = "전송 승인";
    }
    if !run_dialog(owner, &review, &review_title, 246, &review_controls)? {
        return Ok(None);
    }
    let consent = NetworkConsent::from_user_approval(&draft.selection);
    Ok(Some(ApprovedModelRequest {
        selection: draft.selection,
        replacement_key: draft.replacement_key,
        prompt: draft.prompt,
        consent,
    }))
}

/// Requests local approval of the exact before/after text on the editor UI thread.
pub(crate) fn confirm_agent_edit(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_structured_agent_edit(owner, crate::review_structure::StructureSource::Derived(None), before, after)
}

/// The same approval for a caller that knows the changed structure: its kind or its typed units.
pub(crate) fn confirm_structured_agent_edit(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, "AI 본문 변경 확인", before, after, &DOCUMENT_CHANGE_CONTROLS, source)
}

pub(crate) fn confirm_next_style(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "다음 문단 스타일 변경 확인", before, after, &AGENT_EDIT_CONTROLS)
}

pub(crate) fn confirm_style_alignment(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "문단 스타일 정의 정렬 변경 확인", before, after, &AGENT_EDIT_CONTROLS)
}

pub(crate) fn confirm_portable_style_import(
    owner: HWND, summary: &str, definitions: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "JSON 스타일 가져오기 확인", summary, definitions, &AGENT_EDIT_CONTROLS)
}

pub(crate) fn confirm_gallery_style_import(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "기관 스타일 가져오기 확인", before, after, &AGENT_EDIT_CONTROLS)
}

pub(crate) fn confirm_style_rename(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "문단 스타일 이름 변경 확인", before, after, &AGENT_EDIT_CONTROLS)
}

pub(crate) fn confirm_agent_simple_row(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str, local: bool,
) -> Result<bool, ModelDialogError> {
    let title = if local { "표에 빈 행 추가 확인" } else { "AI 빈 행 추가 확인" };
    change_outline::confirm(owner, title, before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn confirm_agent_empty_row_delete(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
    kind: crate::agent_review::agent_empty_row_delete::RowDeletion, local: bool,
) -> Result<bool, ModelDialogError> {
    use crate::agent_review::agent_empty_row_delete::RowDeletion;
    let title = match kind {
        RowDeletion::Empty => "AI 빈 행 삭제 확인",
        RowDeletion::RepeatedBody => "AI 반복 제목 표 첫 본문 행 삭제 확인",
        RowDeletion::VerticalMerge if local => "세로 병합 표 가운데 빈 행 삭제 확인",
        RowDeletion::VerticalMerge => "AI 세로 병합 표 가운데 빈 행 삭제 확인",
        RowDeletion::FirstTitle => "AI 반복 제목 표 첫 빈 제목 행 삭제 확인",
        RowDeletion::LastTitle if local => "마지막 빈 반복 제목 행 삭제 확인",
        RowDeletion::LastTitle => "AI 반복 제목 표 마지막 빈 제목 행 삭제 확인",
    };
    change_outline::confirm(owner, title, before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn confirm_agent_empty_column_delete(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, "AI 빈 열 삭제 확인", before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn confirm_agent_simple_column(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, "AI 빈 열 추가 확인", before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn confirm_agent_cell_width(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, "AI 열 너비 변경 확인", before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn confirm_agent_row_height(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, "AI 행 높이 변경 확인", before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn confirm_agent_cell_padding(
    owner: HWND, source: impl Into<crate::review_structure::StructureSource>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, "AI 셀 안 여백 변경 확인", before, after, &AGENT_EDIT_CONTROLS, source)
}

pub(crate) fn inspect_agent_candidate(
    owner: HWND, index: usize, total: usize, source: impl Into<crate::review_structure::StructureSource>,
    before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    change_outline::confirm(owner, &format!("AI 본문 후보 검토 {index}/{total}"), before, after,
        &AGENT_CANDIDATE_CONTROLS, source)
}

pub(crate) fn confirm_macro_edit(
    owner: HWND, review: jueony_editor_native::macro_recipe::MacroPreview<'_>,
) -> Result<bool, ModelDialogError> {
    let before = format!("일치한 문구 {}개\n\n{}", review.matches, review.needle);
    let after = format!("바꿀 문구 {}개\n\n{}", review.replacements, review.replacement);
    confirm_text_change(owner, "본문 반복 치환 확인", &before, &after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_cell_macro_edit(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "표 셀 반복 치환 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_section_line_numbers_macro(
    owner: HWND, section: usize, before: jueony_editor_native::SectionLineNumbers, after: jueony_editor_native::SectionLineNumbers,
) -> Result<bool, ModelDialogError> {
    confirm_section_line_numbers_target(owner, section, section, before, after)
}

pub(crate) fn confirm_manual_section_line_numbers(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "본문 줄 번호 변경 확인", before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_section_line_numbers_target(
    owner: HWND, recorded: usize, section: usize, before: jueony_editor_native::SectionLineNumbers,
    after: jueony_editor_native::SectionLineNumbers,
) -> Result<bool, ModelDialogError> {
    let describe = |settings: jueony_editor_native::SectionLineNumbers| {
        let visible = if settings.enabled { "표시" } else { "숨김" };
        let restart = match settings.restart {
            jueony_editor_native::LineNumberRestart::Page => "쪽",
            jueony_editor_native::LineNumberRestart::Section => "구역",
        };
        format!("구역 {} · 줄 번호 {visible}\n{restart}마다 다시 시작 · 시작 {} · 주기 {} · 거리 {} HWPUNIT",
            section + 1, settings.start, settings.interval, settings.distance)
    };
    let before = describe(before);
    let after = describe(after);
    if recorded == section {
        return confirm_text_change(owner, "구역 줄 번호 기록 확인", &before, &after, &POSITION_AND_ROW_BREAK_CONTROLS);
    }
    let before = format!("기록된 구역 {}\r\n선택한 {before}", recorded.saturating_add(1));
    confirm_text_change(owner, "다른 구역에 줄 번호 기록 적용 확인", &before, &after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_fixed_columns_macro(
    owner: HWND, section: usize, [before, after]: [(u8, jueony_editor_native::PageLength); 2],
) -> Result<bool, ModelDialogError> {
    let describe = |(count, gap): (u8, jueony_editor_native::PageLength)| {
        format!("구역 {} · 동일 너비 {count}단\n간격 {} HWPUNIT", section + 1, gap.0)
    };
    confirm_text_change(owner, "구역 단 전환 기록 확인", &describe(before), &describe(after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_fixed_columns_remap(
    owner: HWND, recorded: usize, selected: usize, [before, after]: [(u8, jueony_editor_native::PageLength); 2],
) -> Result<bool, ModelDialogError> {
    let describe = |(count, gap): (u8, jueony_editor_native::PageLength)| {
        format!("현재 선택한 구역 {} · 동일 너비 {count}단\n간격 {} HWPUNIT", selected + 1, gap.0)
    };
    let before = format!("기록된 구역 {}\n{}", recorded + 1, describe(before));
    confirm_text_change(owner, "다른 구역에 단 기록 적용 확인", &before, &describe(after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_section_tabs_macro(
    owner: HWND, section: usize, before: jueony_editor_native::PageLength, after: jueony_editor_native::PageLength,
) -> Result<bool, ModelDialogError> {
    let describe = |spacing: jueony_editor_native::PageLength| format!("구역 {} · 기본 탭 간격 {} HWPUNIT", section + 1, spacing.0);
    confirm_text_change(owner, "구역 기본 탭 기록 확인", &describe(before), &describe(after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_section_tabs_remap(
    owner: HWND, recorded: usize, selected: usize,
    before: jueony_editor_native::PageLength, after: jueony_editor_native::PageLength,
) -> Result<bool, ModelDialogError> {
    let describe = |spacing: jueony_editor_native::PageLength| {
        format!("현재 선택한 구역 {} · 기본 탭 간격 {} HWPUNIT", selected + 1, spacing.0)
    };
    let before = format!("기록된 구역 {}\n{}", recorded + 1, describe(before));
    confirm_text_change(owner, "다른 구역에 기본 탭 기록 적용 확인", &before, &describe(after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_section_macro_edit(
    owner: HWND, review: jueony_editor_native::macro_replay::SectionPageSetupChange,
) -> Result<bool, ModelDialogError> {
    confirm_section_macro_target(owner, review, review.section)
}

pub(crate) fn confirm_section_macro_target(
    owner: HWND, review: jueony_editor_native::macro_replay::SectionPageSetupChange, recorded: usize,
) -> Result<bool, ModelDialogError> {
    let describe = |setup: jueony_editor_native::SectionPageSetup| {
        let direction = match setup.orientation {
            jueony_editor_native::PageOrientation::Portrait => "세로",
            jueony_editor_native::PageOrientation::Landscape => "가로",
        };
        let margins = setup.margins;
        format!(
            "구역 {}\n용지 {} × {} ({direction})\n여백 왼쪽 {} / 오른쪽 {} / 위 {} / 아래 {}\n머리말 {} / 꼬리말 {} / 제본 {}\n단위: HWPUNIT",
            review.section.saturating_add(1), setup.paper_width.0, setup.paper_height.0,
            margins.left.0, margins.right.0, margins.top.0, margins.bottom.0,
            margins.header.0, margins.footer.0, margins.gutter.0,
        )
    };
    let before = describe(review.before);
    let after = describe(review.after);
    if recorded == review.section {
        return confirm_text_change(owner, "구역 용지 기록 확인", &before, &after, &MACRO_EDIT_CONTROLS);
    }
    let before = format!("기록된 구역 {}\r\n적용할 {before}", recorded.saturating_add(1));
    let mut controls = MACRO_EDIT_CONTROLS;
    controls[1].text = "기록한 구역과 현재 선택 구역의 용지";
    controls[3].text = "현재 선택 구역에 적용할 용지";
    controls[5].text = "선택 구역에 적용";
    confirm_text_change(owner, "다른 구역에 용지 기록 적용 확인", &before, &after, &controls)
}

pub(crate) fn confirm_form_copy(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "업무 양식 사본 확인", before, after, &MACRO_EDIT_CONTROLS)
}

#[derive(Clone, Copy)]
#[repr(u16)]
pub(crate) enum RegisteredFormAction {
    SaveCopy = 1601,
    OpenTab = 1602,
    Relink = 1603,
    Detach = 1604,
    ViewOriginal = 1606,
}

pub(crate) fn choose_registered_form_action(owner: HWND) -> Result<Option<RegisteredFormAction>, ModelDialogError> {
    use RegisteredFormAction::*;
    let controls = [
        control(CANCEL, BUTTON, [286, 49, 80, 17], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
        control(ViewOriginal as u16, BUTTON, [12, 49, 130, 17], WS_TABSTOP.0, "등록 원본 읽기 전용으로 열기"),
        control(SaveCopy as u16, BUTTON, [12, 19, 80, 17], WS_TABSTOP.0, "사본 저장"),
        control(OpenTab as u16, BUTTON, [98, 19, 86, 17], WS_TABSTOP.0, "새 탭에서 열기"),
        control(Relink as u16, BUTTON, [190, 19, 86, 17], WS_TABSTOP.0, "양식 변경"),
        control(Detach as u16, BUTTON, [282, 19, 84, 17], WS_TABSTOP.0, "연결 해제"),
    ];
    let template = native_template("등록 양식 관리", 76, &controls);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(native_error)?;
    let result = unsafe { DialogBoxIndirectParamW(
        Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
        Some(registered_form_action_proc), LPARAM(0),
    ) };
    match result {
        -1 => Err(native_error(Error::from_thread())),
        id if id == CANCEL as isize => Ok(None),
        id if id == SaveCopy as isize => Ok(Some(SaveCopy)),
        id if id == OpenTab as isize => Ok(Some(OpenTab)),
        id if id == Relink as isize => Ok(Some(Relink)),
        id if id == Detach as isize => Ok(Some(Detach)),
        id if id == ViewOriginal as isize => Ok(Some(ViewOriginal)),
        _ => Err(ModelDialogError::TextUnavailable),
    }
}

unsafe extern "system" fn registered_form_action_proc(window: HWND, message: u32, word: WPARAM, _: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        return 1;
    }
    if message == WM_CLOSE {
        finish_dialog(window, CANCEL as isize);
        return 1;
    }
    let id = word.0 as u16;
    if message == WM_COMMAND && word.0 >> 16 == 0
        && (id == CANCEL || id == RegisteredFormAction::ViewOriginal as u16
            || (RegisteredFormAction::SaveCopy as u16..=RegisteredFormAction::Detach as u16).contains(&id))
    {
        finish_dialog(window, id as isize);
        return 1;
    }
    0
}

pub(crate) fn confirm_local_template_binding(
    owner: HWND, definition: &str, before: Option<&std::path::Path>, after: Option<&std::path::Path>,
) -> Result<bool, ModelDialogError> {
    let describe = |path: Option<&std::path::Path>| {
        path.map_or_else(|| "연결된 양식 없음".into(), |path| display_single_line(&path.to_string_lossy()))
    };
    let before = format!("업무 정의: {}\r\n{}", display_single_line(definition), describe(before));
    let after = describe(after);
    confirm_text_change(owner, "등록 양식 연결 확인", &before, &after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) const COMMON_SNIPPETS_IMPORT_TITLE: &str = "상용구 가져오기 확인";

pub(crate) fn confirm_common_snippet_import(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    let state = text_change_review(before, after, true)?;
    let mut controls = DOCUMENT_CHANGE_CONTROLS;
    controls[1].text = "가져오기 요약";
    controls[3].text = "추가할 이름과 본문";
    controls[5].text = "상용구 추가";
    run_dialog(owner, &state, COMMON_SNIPPETS_IMPORT_TITLE, 272, &controls)
}

pub(crate) fn confirm_template_copy(
    owner: HWND, definition: &str, source: &std::path::Path, before: &str, after: &str, open_tab: bool,
) -> Result<bool, ModelDialogError> {
    let mut controls = MACRO_EDIT_CONTROLS;
    controls[1].text = "업무 정의, 원본 파일 및 찾을 문구";
    if open_tab {
        controls[5].text = "새 탭에서 열기";
    }
    let before = template_copy_heading(definition, &source.to_string_lossy(), before);
    confirm_text_change(owner, "업무 양식 사본 확인", &before, after, &controls)
}

pub(crate) fn confirm_body_form_copy(
    owner: HWND, source: &std::path::Path, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    let mut controls = MACRO_EDIT_CONTROLS;
    controls[1].text = "양식 파일 및 입력 전 본문";
    let before = format!("원본 파일: {}\r\n\r\n{before}", display_single_line(&source.to_string_lossy()));
    confirm_text_change(owner, "기관 양식 항목 확인", &before, after, &controls)
}

pub(crate) const BUSINESS_TEMPLATE_REVIEW_TITLE: &str = "기관 양식 업무 템플릿 검토";

/// Shows a template's value table and form checks beside the text the copy will contain.
pub(crate) fn confirm_business_template_copy(
    owner: HWND, summary: &str, filled: &str, open_tab: bool,
) -> Result<bool, ModelDialogError> {
    let mut controls = MACRO_EDIT_CONTROLS;
    controls[1].text = "템플릿 · 입력 항목 · 양식 검사 · 입력 전 양식";
    controls[3].text = "사본에 저장될 본문";
    controls[5].text = if open_tab { "새 탭에서 열기" } else { "사본 저장" };
    confirm_text_change(owner, BUSINESS_TEMPLATE_REVIEW_TITLE, summary, filled, &controls)
}

fn template_copy_heading(definition: &str, source: &str, before: &str) -> String {
    let definition = display_single_line(definition);
    let source = display_single_line(source);
    format!("업무 정의: {definition}\r\n원본 파일: {source}\r\n\r\n{before}")
}

#[test]
fn template_copy_heading_keeps_metadata_on_single_lines() {
    assert_eq!(
        template_copy_heading(
            "SYN-N040-001\u{202e}\u{2028}v1",
            "C:\\합성\u{2067}양식\u{2029}.hwpx",
            "붙임 1\r\nPLACEHOLDER",
        ),
        "업무 정의: SYN-N040-001��v1\r\n원본 파일: C:\\합성�양식�.hwpx\r\n\r\n붙임 1\r\nPLACEHOLDER",
    );
}

pub(crate) fn confirm_final_two_line_macro(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "두 줄 삽입 및 업무 기록 승인", before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_body_selection_macro(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "본문 선택 치환 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_legacy_body_replay(
    owner: HWND, origin: (&str, &str, &str), destination: (&str, &str),
    paragraph: Option<jueony_editor_native::Paragraph>, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    let (legacy_workspace, record, id) = origin;
    let (workspace, document) = destination;
    let before = format!("원래 업무 ID: {}\r\n기록: {} ({})\r\n\r\n{before}",
        display_single_line(legacy_workspace), display_single_line(record), display_single_line(id));
    let target = paragraph.map(|paragraph| format!("\r\n구역 {} · 문단 {}", paragraph.section + 1, paragraph.index + 1))
        .unwrap_or_default();
    let after = format!("현재 업무: {}\r\n대상 문서: {}{target}\r\n\r\n{after}",
        display_single_line(workspace), display_single_line(document));
    confirm_text_change(owner, "레거시 본문 재생 확인", &before, &after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_legacy_new_document(
    owner: HWND, origin: (&str, &str, &str), workspace: &str, paragraphs: &[String],
) -> Result<bool, ModelDialogError> {
    let (legacy_workspace, record, id) = origin;
    let before = format!("원래 업무 ID: {}\r\n기록: {} ({})\r\n\r\n새 문서의 빈 본문",
        display_single_line(legacy_workspace), display_single_line(record), display_single_line(id));
    let after = format!("현재 업무: {}\r\n제목 없는 새 탭 · 문단 {}개\r\n\r\n{}",
        display_single_line(workspace), paragraphs.len(), paragraphs.join("\r\n"));
    confirm_text_change(owner, "레거시 새 문서 재생 확인", &before, &after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_background_macro(
    owner: HWND, review: jueony_editor_native::macro_replay::SectionBackgroundChange,
) -> Result<bool, ModelDialogError> {
    confirm_background_macro_target(owner, review, review.section)
}

pub(crate) fn confirm_background_macro_target(
    owner: HWND, review: jueony_editor_native::macro_replay::SectionBackgroundChange, recorded: usize,
) -> Result<bool, ModelDialogError> {
    let describe = |color: Option<[u8; 3]>| {
        let color = color.map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"))
            .unwrap_or_else(|| "배경 없음".into());
        format!("구역 {} · 모든 쪽\n{color}", review.section.saturating_add(1))
    };
    let before = describe(review.before);
    let after = describe(review.after);
    if recorded == review.section {
        return confirm_text_change(owner, "구역 단색 배경 기록 확인", &before, &after, &MACRO_EDIT_CONTROLS);
    }
    let before = format!("기록된 구역 {}\r\n선택한 {before}", recorded.saturating_add(1));
    confirm_text_change(owner, "다른 구역에 단색 배경 기록 적용 확인", &before, &after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_blank_table_recipe(owner: HWND, detail: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "빈 표 레시피 실행 확인", "빈 본문 문단", detail, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_manual_macro_model(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "AI 응답 기록 재생 승인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_recipe_extension_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "구역·쪽·표·개체 반복 작업 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_center_paragraph(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "문단 정렬 확인", before, after, &MACRO_EDIT_CONTROLS)
}

#[allow(dead_code)] // Used by the internal Agent review until its caller is registered.
pub(crate) fn confirm_agent_master_line(owner: HWND, comparison: (Option<&str>, Option<&str>)) -> Result<bool, ModelDialogError> {
    let title = if comparison.1.is_none() { "바탕쪽 텍스트 삭제 확인" } else { "바탕쪽 텍스트 변경 확인" };
    change_outline::confirm(owner, title, comparison.0.unwrap_or("바탕쪽 없음"),
        comparison.1.unwrap_or("바탕쪽 없음"), &POSITION_AND_ROW_BREAK_CONTROLS,
        Some(crate::review_structure::StructureKind::MasterPage))
}

pub(crate) fn confirm_master_position_macro(
    owner: HWND, review: jueony_editor_native::macro_replay::MasterPositionChange,
) -> Result<bool, ModelDialogError> {
    let describe = |x: jueony_editor_native::PageLength| {
        format!("구역 {} · 가로 위치 {} HWPUNIT", review.section + 1, x.0)
    };
    confirm_text_change(owner, "바탕쪽 위치 기록 확인", &describe(review.before), &describe(review.after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_master_line_macro(
    owner: HWND, section: usize, review: (&str, Option<&str>),
) -> Result<bool, ModelDialogError> {
    let describe = |text| format!("구역 {} · 양쪽 공통 바탕쪽\n{text}", section + 1);
    let (title, after) = match review.1 {
        Some(text) => ("바탕쪽 문구 기록 확인", text),
        None => ("바탕쪽 삭제 기록 확인", "직접 설정한 바탕쪽 삭제"),
    };
    confirm_text_change(owner, title, &describe(review.0), &describe(after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_nested_caption_macro(
    owner: HWND, file: &std::path::Path, target: &str, (before, after): (&str, &str), bottom: bool,
) -> Result<bool, ModelDialogError> {
    let before = format!("{}\n{target}\n{before}", file.display());
    let title = if bottom { "중첩 표 아래쪽 캡션 기록 확인" } else { "중첩 표 위쪽 캡션 기록 확인" };
    confirm_text_change(owner, title, &before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_table_page_break_macro(
    owner: HWND, (before, after): (jueony_editor_native::TablePageBreak, jueony_editor_native::TablePageBreak),
) -> Result<bool, ModelDialogError> {
    use jueony_editor_native::TablePageBreak;
    let title = match after {
        TablePageBreak::Row => "표 행 나눔 기록 확인",
        TablePageBreak::Cell => "표 셀 나눔 기록 확인",
        TablePageBreak::None => "표 나누지 않음 기록 확인",
    };
    let describe = |mode| match mode {
        TablePageBreak::Row => "행 단위로 나눔",
        TablePageBreak::Cell => "셀 단위로 나눔",
        TablePageBreak::None => "나누지 않음",
    };
    confirm_text_change(owner, title, describe(before), describe(after), &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_business_review_bundle(
    owner: HWND, bundle: &jueony_editor_native::business_review_bundle::BusinessReviewBundle,
) -> Result<bool, ModelDialogError> {
    let mut files = vec![format!("본문: {}", bundle.document_path().display())];
    for path in bundle.attachment_paths() {
        files.push(format!("붙임: {}", path.display()));
    }
    let attachments = files.len() - 1;
    if attachments == 0 { files.push("붙임: 없음".into()); }
    let details = format!("초안 검토용 ZIP으로 저장\n붙임 {attachments}개\n검토 메모: {}", bundle.memo());
    confirm_text_change(owner, "문서 검토 묶음 확인", &files.join("\n"), &details, &REVIEW_BUNDLE_SAVE_CONTROLS)
}

pub(crate) fn confirm_open_business_review_bundle(
    owner: HWND, bundle: &jueony_editor_native::business_review_bundle::VerifiedBusinessReviewBundle,
) -> Result<bool, ModelDialogError> {
    let mut files = vec![format!("본문: {}", review_bundle_filename(bundle.document_name()))];
    files.extend(bundle.attachment_names().map(|name| format!("붙임: {}", review_bundle_filename(name))));
    let details = format!("파일 목록과 SHA-256 확인 완료\n검토 메모: {}\n본문을 제목 없는 새 탭에 열까요?", bundle.memo());
    confirm_text_change(owner, "검토 묶음 본문 열기 확인", &files.join("\n"), &details, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn choose_review_bundle_attachment(
    owner: HWND, bundle: &jueony_editor_native::business_review_bundle::VerifiedBusinessReviewBundle,
    attachments: &[(usize, &str)],
) -> Result<Option<usize>, ModelDialogError> {
    let body = review_bundle_filename(bundle.document_name());
    let labels: Vec<_> = attachments.iter().map(|(_, name)| review_bundle_filename(name)).collect();
    let targets: Vec<_> = labels.iter().map(String::as_str).collect();
    let state = DialogState::new(Stage::Comparison { before: &body, after: bundle.memo(), targets: &targets, saved: false, restorable: false });
    if !run_dialog(owner, &state, "검토 묶음 붙임 선택", 222, &REVIEW_BUNDLE_ATTACHMENT_CONTROLS)? {
        return Ok(None);
    }
    let selected = state.comparison_target.get().and_then(|index| attachments.get(index))
        .ok_or(ModelDialogError::TextUnavailable)?;
    Ok(Some(selected.0))
}

fn review_bundle_filename(name: &str) -> String {
    name.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

pub(crate) fn confirm_archive_business_review_bundle(
    owner: HWND, archive: &jueony_editor_native::business_review_bundle::BusinessReviewArchive,
) -> Result<bool, ModelDialogError> {
    let source = archive.source_path().display().to_string();
    let target = archive.target_path().display().to_string();
    confirm_text_change(owner, "문서 검토 묶음 보관 확인", &source, &target, &REVIEW_BUNDLE_ARCHIVE_CONTROLS)
}

pub(crate) fn confirm_rectangle_macro(
    owner: HWND, before: &str, after: &str, both: bool,
) -> Result<bool, ModelDialogError> {
    let title = if both { "사각형 두 축 변경 확인" } else { "사각형 한 축 변경 확인" };
    confirm_text_change(owner, title, before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_png_resize_macro(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "PNG 크기 기록 확인", before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_png_placement_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "PNG 배치 기록 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_paragraph_style_macro(
    owner: HWND, before: &str, after: &str,
) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "문단 스타일 기록 확인", before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_empty_row_delete_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "표 빈 행 삭제 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_simple_column_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "표 빈 열 기록 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_simple_row_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "표 빈 행 삽입 확인", before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_cell_bold_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "셀 굵기 기록 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_cell_vertical_alignment_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "셀 세로 정렬 기록 확인", before, after, &MACRO_EDIT_CONTROLS)
}

pub(crate) fn confirm_heading_repeat_macro(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "제목 행 반복 기록 확인", before, after, &POSITION_AND_ROW_BREAK_CONTROLS)
}

pub(crate) fn confirm_cell_alignment_macro(
    owner: HWND, before: &str, after: &str, alignment: jueony_editor_native::ParagraphAlignment,
) -> Result<bool, ModelDialogError> {
    use jueony_editor_native::ParagraphAlignment;
    let title = match alignment {
        ParagraphAlignment::Left => "셀 왼쪽 정렬 기록 확인",
        ParagraphAlignment::Center => "셀 가운데 정렬 기록 확인",
        ParagraphAlignment::Right => "셀 오른쪽 정렬 기록 확인",
        _ => return Err(ModelDialogError::TextUnavailable),
    };
    confirm_text_change(owner, title, before, after, &MACRO_EDIT_CONTROLS)
}

/// Local scope approval only. Destination and transport approval are separate.
pub(crate) fn confirm_read_seed_scope(owner: HWND, section: usize) -> Result<bool, ModelDialogError> {
    use jueony_editor_native::document_context::{MAX_PARAGRAPHS, MAX_READ_CHARACTERS};
    let section = section.checked_add(1).ok_or(ModelDialogError::TextUnavailable)?;
    let description = format!(
        "{section}구역의 본문 문단 주소를 초기 요청에 포함할까요?\r\n이 단계는 주소를 최대 {MAX_PARAGRAPHS}개 준비합니다. 이후 읽기 한도는 {MAX_READ_CHARACTERS}자입니다."
    );
    let state = DialogState::new(Stage::ReadSeedScope { description: &description });
    run_dialog(owner, &state, "본문 읽기 범위 확인", 140, &READ_SEED_CONTROLS)
}

pub(crate) fn confirm_read_seed_destination(
    owner: HWND, selection: &ModelSelection, payload: &str,
) -> Result<bool, ModelDialogError> {
    if !matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let draft = Draft { selection: selection.clone(), prompt: payload.to_owned(), replacement_key: None };
    let state = DialogState::new(Stage::Review { draft: &draft,
        local_scope: Some("본문 문단 주소와 읽기 한도만 전송합니다.") });
    let mut controls = REVIEW_CONTROLS;
    controls[2].text = "로컬 전송 주소";
    controls[6].text = "전송할 주소와 읽기 한도";
    controls[8].text = "전송 승인";
    run_dialog(owner, &state, "본문 주소 로컬 전송 확인", 246, &controls)
}

pub(crate) fn confirm_local_connection_check(
    owner: HWND, selection: &ModelSelection,
) -> Result<Option<ApprovedModelRequest>, ModelDialogError> {
    if !matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let draft = Draft {
        selection: selection.clone(),
        prompt: crate::model_job::LOCAL_CONNECTION_CHECK_PROMPT.to_owned(),
        replacement_key: None,
    };
    let state = DialogState::new(Stage::Review { draft: &draft,
        local_scope: Some("연결 확인용 문장만 전송합니다. 문서와 채팅 기록은 보내지 않습니다.") });
    let mut controls = REVIEW_CONTROLS;
    controls[2].text = "로컬 전송 주소";
    controls[6].text = "전송할 확인 문장";
    controls[8].text = "연결 확인";
    let approved = run_dialog(owner, &state, "로컬 모델 연결 전송 확인", 246, &controls)?;
    Ok(approved.then(|| ApprovedModelRequest {
        consent: NetworkConsent::from_user_approval(&draft.selection),
        selection: draft.selection,
        prompt: draft.prompt,
        replacement_key: draft.replacement_key,
    }))
}

pub(crate) fn confirm_seed_paragraph_destination(
    owner: HWND, selection: &ModelSelection, text: &str,
) -> Result<bool, ModelDialogError> {
    if !matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let draft = Draft { selection: selection.clone(), prompt: text.to_owned(), replacement_key: None };
    let state = DialogState::new(Stage::Review { draft: &draft,
        local_scope: Some("아래 본문 한 문단을 이전 주소 요청과 같은 로컬 목적지로 보냅니다.") });
    let mut controls = REVIEW_CONTROLS;
    controls[2].text = "로컬 전송 주소";
    controls[6].text = "전송할 문단 원문";
    controls[8].text = "전송 승인";
    run_dialog(owner, &state, "본문 한 문단 로컬 전송 확인", 246, &controls)
}

pub(crate) fn confirm_local_read_range_proposal(
    owner: HWND, selection: &ModelSelection, prompt: &str,
) -> Result<Option<NetworkConsent>, ModelDialogError> {
    if !matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let draft = Draft { selection: selection.clone(), prompt: prompt.to_owned(), replacement_key: None };
    let state = DialogState::new(Stage::Review { draft: &draft,
        local_scope: Some("선택 문구만 로컬 모델에 전송합니다. 편집 적용은 별도로 확인합니다.") });
    let mut controls = REVIEW_CONTROLS;
    controls[2].text = "로컬 전송 주소";
    controls[6].text = "교체 제안 요청과 선택 문구";
    controls[8].text = "전송 승인";
    let approved = run_dialog(owner, &state, "읽은 선택 구간의 로컬 전송 확인", 246, &controls)?;
    Ok(approved.then(|| NetworkConsent::from_user_approval(selection)))
}

pub(crate) fn confirm_local_layout_audit(
    owner: HWND, selection: &ModelSelection, prompt: &str, includes_selected_body: bool,
) -> Result<Option<NetworkConsent>, ModelDialogError> {
    if includes_selected_body {
        return confirm_local_observation(owner, selection, prompt, "선택 본문과 표 넘침 로컬 전송 확인",
            "전송할 선택 본문과 표 넘침 경고", "승인한 본문 범위의 원문과 같은 쪽의 표 경고 위치·좌표를 함께 보냅니다.");
    }
    confirm_local_observation(owner, selection, prompt, "표 넘침 로컬 전송 확인", "전송할 표 넘침 경고",
        "현재 쪽에서 확인한 표 경고의 위치와 좌표만 보냅니다. 원문은 전송하지 않습니다.")
}

pub(crate) fn confirm_local_cell_read(
    owner: HWND, selection: &ModelSelection, prompt: &str,
) -> Result<Option<NetworkConsent>, ModelDialogError> {
    confirm_local_observation(owner, selection, prompt, "선택 셀 문구 로컬 전송 확인", "전송할 선택 셀 문구",
        "일반 셀의 승인한 선택 문구만 보냅니다. 요약은 문서를 바꾸지 않습니다.")
}

pub(crate) fn confirm_local_form_suggestions(
    owner: HWND, selection: &ModelSelection, prompt: &str,
) -> Result<Option<NetworkConsent>, ModelDialogError> {
    confirm_local_observation(owner, selection, prompt, "빈 서술형 문구 로컬 전송 확인", "전송할 항목 이름과 작성 메모",
        "선택한 빈 서술형 항목 이름과 작성 메모만 보냅니다. 양식 원문과 수동 입력값은 전송하지 않습니다.")
}

pub(crate) fn confirm_local_body_read(
    owner: HWND, selection: &ModelSelection, prompt: &str,
) -> Result<Option<NetworkConsent>, ModelDialogError> {
    confirm_local_observation(owner, selection, prompt, "선택 본문 로컬 전송 확인", "전송할 선택 본문",
        "승인한 선택 본문만 보냅니다. 요약은 문서를 바꾸지 않습니다.")
}

fn confirm_local_observation(
    owner: HWND, selection: &ModelSelection, prompt: &str, title: &str,
    prompt_label: &'static str, scope: &str,
) -> Result<Option<NetworkConsent>, ModelDialogError> {
    if !matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let draft = Draft { selection: selection.clone(), prompt: prompt.to_owned(), replacement_key: None };
    let state = DialogState::new(Stage::Review { draft: &draft, local_scope: Some(scope) });
    let mut controls = REVIEW_CONTROLS;
    controls[2].text = "로컬 전송 주소";
    controls[6].text = prompt_label;
    controls[8].text = "전송 승인";
    let approved = run_dialog(owner, &state, title, 246, &controls)?;
    Ok(approved.then(|| NetworkConsent::from_user_approval(selection)))
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) const SYNTHETIC_CONNECTION_TITLE: &str = "N024 synthetic connection";

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) fn confirm_synthetic_connection(owner: HWND) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, SYNTHETIC_CONNECTION_TITLE, "Browser stub is idle.",
        "Allow one browser stub invocation?", &AGENT_EDIT_CONTROLS)
}

pub(crate) fn confirm_local_merged_field_text(owner: HWND, before: &str, after: &str) -> Result<bool, ModelDialogError> {
    confirm_text_change(owner, "병합 셀의 누름틀 밖 문구 교체 확인", before, after, &AGENT_EDIT_CONTROLS)
}

fn confirm_text_change(
    owner: HWND, title: &str, before: &str, after: &str, controls: &[Control],
) -> Result<bool, ModelDialogError> {
    let state = text_change_review(before, after, false)?;
    run_dialog(owner, &state, title, 272, controls)
}

fn text_change_review<'a>(
    before: &'a str, after: &'a str, fit_work_area: bool,
) -> Result<DialogState<'a>, ModelDialogError> {
    if [before, after].into_iter().any(|text| {
        text.len() > MAX_RESPONSE_BYTES || text.as_bytes().contains(&0)
    }) {
        return Err(ModelDialogError::TextUnavailable);
    }
    Ok(DialogState::new(Stage::AgentEdit { before, after, fit_work_area }))
}

pub(crate) fn show_document_comparison(
    owner: HWND, before: &str, after: &str, targets: &[&str], restorable: bool,
) -> Result<(Option<usize>, SavedComparisonAction), ModelDialogError> {
    show_comparison(owner, before, after, targets, false, restorable)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SavedComparisonAction { Close, Swap, RestoreCompared }

pub(crate) fn show_saved_document_comparison(
    owner: HWND, before_name: &str, after_name: &str, before: &str, after: &str,
) -> Result<SavedComparisonAction, ModelDialogError> {
    show_comparison(owner, &comparison_heading(before_name, before), &comparison_heading(after_name, after), &[], true, true)
        .map(|(_, action)| action)
}

pub(crate) fn comparison_heading(name: &str, text: &str) -> String {
    let name = display_single_line(name);
    format!("{name}\r\n\r\n{text}")
}

pub(crate) fn display_single_line(text: &str) -> String {
    text.chars().map(|ch| {
        if ch.is_control() || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            '\u{fffd}'
        } else {
            ch
        }
    }).collect()
}

fn show_comparison(
    owner: HWND, before: &str, after: &str, targets: &[&str], saved: bool, restorable: bool,
) -> Result<(Option<usize>, SavedComparisonAction), ModelDialogError> {
    if [before, after].into_iter().any(|text| text.len() > MAX_RESPONSE_BYTES || text.as_bytes().contains(&0)) {
        return Err(ModelDialogError::TextUnavailable);
    }
    let state = DialogState::new(Stage::Comparison { before, after, targets, saved, restorable });
    let mut controls = COMPARISON_CONTROLS.to_vec();
    let title = if saved {
        controls[1].id = 111;
        controls[1].text = "기준 저장본 · 이 저장본의 위치";
        controls[3].id = 112;
        controls[3].text = "비교 저장본 · 이 저장본의 위치";
        controls.push(control(ACTION, BUTTON, [187, 248, 105, 15], WS_TABSTOP.0, "기준·비교 바꾸기"));
        "두 저장본 비교"
    } else {
        "문서 본문·일반 표 비교"
    };
    if !targets.is_empty() {
        controls[0].geometry[1] = 330;
        controls.extend(COMPARISON_TARGET_CONTROLS);
    }
    if restorable {
        let y = if targets.is_empty() { 248 } else { 330 };
        controls.push(control(RESTORE_COMPARED_VERSION, BUTTON, [67, y, 114, 15], WS_TABSTOP.0, "비교 저장본 복원…"));
    }
    let accepted = run_dialog(owner, &state, title, if targets.is_empty() { 272 } else { 354 }, &controls)?;
    let action = if state.restore_compared.get() {
        SavedComparisonAction::RestoreCompared
    } else if saved && accepted {
        SavedComparisonAction::Swap
    } else {
        SavedComparisonAction::Close
    };
    Ok((state.comparison_target.get(), action))
}

/// Displays returned text in a read-only window on the editor UI thread.
pub(crate) fn show_model_response(
    owner: HWND, selection: &ModelSelection, text: &str,
) -> Result<(), ModelDialogError> {
    show_response_with_sources(owner, selection, text, &[], &|_| Err("선택한 자료가 없습니다.".into()))
}

pub(crate) const SOURCE_LIST: u16 = 1606;
pub(crate) const OPEN_RESPONSE_SOURCE: u16 = 1607;
pub(crate) const NAVIGATE_RESPONSE_SOURCE: u16 = 1608;

pub(crate) fn show_response_with_sources(
    owner: HWND, selection: &ModelSelection, text: &str, labels: &[String],
    read: &dyn Fn(usize) -> Result<String, String>,
) -> Result<(), ModelDialogError> {
    choose_response_source_navigation(owner, selection, text, labels, read, false).map(|_| ())
}

pub(crate) fn choose_response_source_navigation(
    owner: HWND, selection: &ModelSelection, text: &str, labels: &[String],
    read: &dyn Fn(usize) -> Result<String, String>, can_navigate: bool,
) -> Result<Option<usize>, ModelDialogError> {
    let text = response_lines(text)?;
    let state = DialogState::new(Stage::Response { model: selection.name(), text: &text, labels, read, can_navigate });
    let title = format!("{} 응답", provider_label(selection.provider()));
    let mut controls = RESPONSE_CONTROLS.to_vec();
    if !labels.is_empty() {
        controls.iter_mut().find(|c| c.id == DISPLAY_TEXT).unwrap().geometry[3] = 100;
        controls.extend([
            control(LABEL, STATIC, [12, 166, 354, 11], 0, "이 요청에 승인한 자료"),
            control(SOURCE_LIST, 0x0083, [12, 179, 354, 37], WS_TABSTOP.0 | WS_VSCROLL.0 | WS_BORDER.0, ""),
            control(OPEN_RESPONSE_SOURCE, BUTTON, [177, 223, 111, 15], WS_TABSTOP.0, "선택한 자료 원문 열기"),
        ]);
        if can_navigate {
            controls.push(control(NAVIGATE_RESPONSE_SOURCE, BUTTON, [12, 223, 110, 15], WS_TABSTOP.0, "문서에서 위치 열기"));
        }
    }
    run_dialog(owner, &state, &title, 246, &controls)?;
    Ok(state.navigation_source.get())
}

fn response_lines(text: &str) -> Result<String, ModelDialogError> {
    if text.len() > MAX_RESPONSE_BYTES {
        return Err(ModelDialogError::TextUnavailable);
    }
    append_display_lines(String::new(), text)
}

fn append_display_lines(mut output: String, text: &str) -> Result<String, ModelDialogError> {
    if text.as_bytes().contains(&0) {
        return Err(ModelDialogError::TextUnavailable);
    }
    output.reserve(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                characters.next_if_eq(&'\n');
                output.push_str("\r\n");
            }
            '\n' => output.push_str("\r\n"),
            character => output.push(character),
        }
    }
    Ok(output)
}

struct Draft {
    selection: ModelSelection,
    replacement_key: Option<ApiKey>,
    prompt: String,
}

#[derive(Clone, Copy)]
enum Stage<'a> {
    ReadSeedScope { description: &'a str },
    LocalSelection { previous: Option<&'a ModelSelection> },
    Input {
        provider: ProviderId,
        preferred_model: Option<&'a str>,
        credential: RequestCredential,
        initial_prompt: Option<&'a str>,
    },
    Review { draft: &'a Draft, local_scope: Option<&'a str> },
    AgentEdit { before: &'a str, after: &'a str, fit_work_area: bool },
    Comparison { before: &'a str, after: &'a str, targets: &'a [&'a str], saved: bool, restorable: bool },
    Response { model: &'a str, text: &'a str, labels: &'a [String],
        read: &'a dyn Fn(usize) -> Result<String, String>, can_navigate: bool },
    CopyPassword,
    OpenPassword,
    ProtectedEditCopy,
    ReauthenticateProtected,
    ProtectedPage { page: &'a jueony_editor_native::ProtectedFirstPage },
}

struct DialogState<'a> {
    stage: Stage<'a>,
    request: RefCell<Option<Draft>>,
    local_selection: RefCell<Option<ModelSelection>>,
    comparison_target: Cell<Option<usize>>,
    navigation_source: Cell<Option<usize>>,
    /// Document structures listed above the two panes of a change approval.
    outline: Option<&'a crate::review_structure::ReviewStructure>,
    restore_compared: Cell<bool>,
    failure: Cell<Option<ModelDialogError>>,
    prompt_keys: Cell<PromptKeys>,
    copy_passwords: RefCell<Option<[Zeroizing<Vec<u8>>; 2]>>,
    open_password: RefCell<Option<ProtectedOpenInput>>,
    protected_open_command: RefCell<Option<ProtectedOpenAction>>,
    protected_replacement: RefCell<Option<ProtectedReplacement>>,
    page_error: Cell<Option<jueony_editor_native::FileError>>,
}

#[derive(Clone, Copy, Default)]
struct PromptKeys {
    composing: bool,
    composition_enter: bool,
    shift_enter: Option<bool>,
}

impl<'a> DialogState<'a> {
    fn new(stage: Stage<'a>) -> Self {
        Self { stage, request: RefCell::new(None), local_selection: RefCell::new(None), comparison_target: Cell::new(None), outline: None, restore_compared: Cell::new(false),
            navigation_source: Cell::new(None), failure: Cell::new(None), prompt_keys: Cell::default(), copy_passwords: RefCell::new(None),
            open_password: RefCell::new(None), protected_open_command: RefCell::new(None),
            protected_replacement: RefCell::new(None),
            page_error: Cell::new(None) }
    }
}

fn run_dialog(
    owner: HWND, state: &DialogState<'_>, title: &str, height: u16, controls: &[Control],
) -> Result<bool, ModelDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut pid)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || pid != std::process::id() {
        return Err(ModelDialogError::InvalidOwner);
    }
    let template = native_template(title, height, controls);
    let instance = unsafe { GetModuleHandleW(None) }.map_err(native_error)?;
    // The synchronous modal call owns the lifetime of the aligned template and shared state.
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(instance.0)),
            template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc),
            LPARAM((state as *const DialogState<'_>) as isize))
    };
    if let Some(error) = state.failure.take() {
        return Err(error);
    }
    match result {
        result if result == ACTION as isize => Ok(true),
        result if result == CANCEL as isize => Ok(false),
        _ => Err(native_error(Error::from_thread())),
    }
}

fn document_change_work_area(window: HWND) -> Result<RECT, ModelDialogError> {
    #[cfg(test)]
    if let Some(area) = TEST_DOCUMENT_CHANGE_WORK_AREA.get() {
        return Ok(area);
    }
    let owner = unsafe { GetWindow(window, GW_OWNER) }.map_err(native_error)?;
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err(ModelDialogError::TextUnavailable);
    }
    Ok(info.rcWork)
}

fn fit_document_change_dialog(window: HWND) -> Result<(), ModelDialogError> {
    let area = document_change_work_area(window)?;
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }.map_err(native_error)?;
    let natural_width = frame.right - frame.left;
    let natural_height = frame.bottom - frame.top;
    let width = natural_width.min(area.right - area.left);
    let height = natural_height.min(area.bottom - area.top);
    if width <= 0 || height <= 0 {
        return Err(ModelDialogError::TextUnavailable);
    }
    let left = frame.left.clamp(area.left, area.right - width);
    let top = frame.top.clamp(area.top, area.bottom - height);
    if (left, top, width, height) == (frame.left, frame.top, natural_width, natural_height) {
        return Ok(());
    }
    unsafe { SetWindowPos(window, None, left, top, width, height, SWP_NOACTIVATE | SWP_NOZORDER) }
        .map_err(native_error)?;
    if (width, height) != (natural_width, natural_height) {
        reflow_document_change_controls(window)?;
    }
    Ok(())
}

fn reflow_document_change_controls(window: HWND) -> Result<(), ModelDialogError> {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }.map_err(native_error)?;
    let pixels = |x, y| {
        let mut rect = RECT { right: x, bottom: y, ..Default::default() };
        unsafe { MapDialogRect(window, &mut rect) }.map_err(native_error)?;
        Ok::<_, ModelDialogError>((rect.right, rect.bottom))
    };
    let (margin_x, margin_y) = pixels(12, 10)?;
    let (button_gap, label_height) = pixels(4, 11)?;
    let (button_width, button_height) = pixels(70, 16)?;
    let (min_width, min_pane_height) = pixels(100, 26)?;
    let (_, label_gap) = pixels(0, 2)?;
    let (_, row_gap) = pixels(0, 7)?;
    let (_, footer_gap) = pixels(0, 9)?;
    let (_, stack_gap) = pixels(0, 4)?;

    let content_width = client.right - 2 * margin_x;
    let stacked = content_width < 2 * button_width + button_gap;
    let footer_height = if stacked { 2 * button_height + stack_gap } else { button_height };
    let pane_space = client.bottom - 2 * margin_y - 2 * (label_height + label_gap) - row_gap - footer_gap - footer_height;
    if content_width < min_width || pane_space < 2 * min_pane_height {
        return Err(ModelDialogError::TextUnavailable);
    }
    let place = |id: u16, x, y, width, height| {
        let control = unsafe { GetDlgItem(Some(window), i32::from(id)) }.map_err(native_error)?;
        unsafe { SetWindowPos(control, None, x, y, width, height, SWP_NOACTIVATE | SWP_NOZORDER) }
            .map_err(native_error)
    };
    let mut y = margin_y;
    for (label, field, pane_height) in [
        (DOCUMENT_CHANGE_BEFORE_LABEL, EDIT_BEFORE, pane_space / 2),
        (DOCUMENT_CHANGE_AFTER_LABEL, EDIT_AFTER, pane_space - pane_space / 2),
    ] {
        place(label, margin_x, y, content_width, label_height)?;
        y += label_height + label_gap;
        place(field, margin_x, y, content_width, pane_height)?;
        y += pane_height + row_gap;
    }
    let cancel_left = client.right - margin_x - button_width;
    let cancel_top = client.bottom - margin_y - button_height;
    let (apply_left, apply_top) = if stacked {
        (cancel_left, cancel_top - button_height - stack_gap)
    } else {
        (cancel_left - button_width - button_gap, cancel_top)
    };
    place(CANCEL, cancel_left, cancel_top, button_width, button_height)?;
    place(ACTION, apply_left, apply_top, button_width, button_height)
}

unsafe extern "system" fn dialog_proc(
    window: HWND, message: u32, word: WPARAM, parameter: LPARAM,
) -> isize {
    if message == WM_INITDIALOG {
        // WM_INITDIALOG holds the pointer supplied by run_dialog for this modal invocation.
        let state = unsafe { &*(parameter.0 as *const DialogState<'_>) };
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        match initialize(window, state.stage)
            .and_then(|()| {
                if matches!(state.stage, Stage::AgentEdit { fit_work_area: true, .. }) {
                    fit_document_change_dialog(window)?;
                }
                Ok(())
            })
            .and_then(|()| change_outline::initialize(window, state))
            .and_then(|()| install_prompt_keys(window, state))
            .and_then(|()| install_protected_page_paint(window, state)) {
            Ok(()) => return 1, // Windows focuses the first tab stop, Cancel or Close.
            Err(error) => {
                fail_dialog(window, state, error);
                return 1;
            }
        }
    }
    if message == WM_CLOSE || (message == WM_COMMAND && word.0 as u16 == CANCEL) {
        finish_dialog(window, CANCEL as isize);
        return 1;
    }
    if message == WM_DESTROY {
        clear_key(window);
        return 0;
    }
    if message == WM_COMMAND && change_outline::select(window, word) {
        return 1;
    }
    if message != WM_COMMAND || word.0 >> 16 != 0
        || !matches!(word.0 as u16, ACTION | PROTECTED_CHANGE_PASSWORD | PROTECTED_UNPROTECTED_COPY | RESTORE_COMPARED_VERSION | OPEN_RESPONSE_SOURCE | NAVIGATE_RESPONSE_SOURCE)
    {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    if matches!(word.0 as u16, OPEN_RESPONSE_SOURCE | NAVIGATE_RESPONSE_SOURCE) {
        let Stage::Response { labels, read, can_navigate, .. } = state.stage else { return 0 };
        let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(SOURCE_LIST)) }) else { return 0 };
        let Ok(i) = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0) else { return 1 };
        let Some(label) = labels.get(i) else { return 1 };
        if word.0 as u16 == NAVIGATE_RESPONSE_SOURCE {
            if can_navigate {
                state.navigation_source.set(Some(i));
                finish_dialog(window, ACTION as isize);
            }
            return 1;
        }
        let original = read(i).and_then(|text| {
            let mut heading = crate::reference_selection_dialog::visible_text(label);
            heading.push_str("\r\n\r\n");
            append_display_lines(heading, &text).map_err(|error| error.to_string())
        });
        let (title, description) = match original {
            Ok(text) => ("승인 자료 원문", text),
            Err(error) => ("승인 자료를 열 수 없습니다", error),
        };
        let view = DialogState::new(Stage::ReadSeedScope { description: &description });
        let nested = run_dialog(window, &view, title, 190, &[
            control(CANCEL, BUTTON, [296, 167, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
            control(DISPLAY_TEXT, EDIT, [12, 12, 354, 145], MULTILINE | ES_READONLY as u32, ""),
        ]);
        if let Err(error) = nested { fail_dialog(window, state, error); }
        return 1;
    }
    if word.0 as u16 == RESTORE_COMPARED_VERSION {
        if !matches!(state.stage, Stage::Comparison { restorable: true, .. }) {
            return 0;
        }
        state.restore_compared.set(true);
        finish_dialog(window, ACTION as isize);
        return 1;
    }
    if word.0 as u16 != ACTION {
        if !matches!(state.stage, Stage::OpenPassword) {
            return 0;
        }
        *state.protected_open_command.borrow_mut() = Some(if word.0 as u16 == PROTECTED_CHANGE_PASSWORD {
            ProtectedOpenAction::ChangePassword
        } else {
            ProtectedOpenAction::UnprotectedCopy
        });
        finish_dialog(window, ACTION as isize);
        return 1;
    }
    match state.stage {
        Stage::ReadSeedScope { description } => {
            if let Err(error) = verify_display(window, DISPLAY_TEXT, description.encode_utf16().count(), description) {
                fail_dialog(window, state, error);
                return 1;
            }
        }
        Stage::LocalSelection { .. } => match read_local_model(window) {
            Ok(selection) => *state.local_selection.borrow_mut() = Some(selection),
            Err(error) => {
                show_input_failure(window, state, error);
                return 1;
            }
        },
        Stage::Input { provider, credential, .. } => match read_draft(window, provider, !matches!(credential, RequestCredential::Missing)) {
            Ok(draft) => *state.request.borrow_mut() = Some(draft),
            Err(error) => {
                show_input_failure(window, state, error);
                return 1;
            }
        },
        Stage::Review { draft, local_scope: _ } => {
            if let Err(error) = verify_review(window, draft) {
                fail_dialog(window, state, error);
                return 1;
            }
        }
        Stage::AgentEdit { before, after, .. } => {
            if let Err(error) = verify_agent_edit(window, before, after) {
                fail_dialog(window, state, error);
                return 1;
            }
        }
        Stage::Comparison { saved: true, .. } => {}
        Stage::Comparison { targets, .. } => {
            let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(COMPARISON_TARGET)) }) else { return 1 };
            let index = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
            let Ok(index) = usize::try_from(index) else { return 1 };
            if index >= targets.len() {
                return 1;
            }
            state.comparison_target.set(Some(index));
        }
        Stage::Response { .. } | Stage::ProtectedPage { .. } => return 0,
        Stage::OpenPassword => match read_document_password(window, OPEN_PASSWORD) {
            Ok(password) => {
                let Ok(choice) = (unsafe { GetDlgItem(Some(window), i32::from(PROTECTED_PREVIEW_CHOICE)) }) else {
                    fail_dialog(window, state, ModelDialogError::TextUnavailable);
                    return 1;
                };
                let preview = if unsafe { SendMessageW(choice, BM_GETCHECK, None, None) }.0 == 1 {
                    match read_preview_page(window) {
                        Ok(number) => Some(number),
                        Err(error) => {
                            show_input_failure(window, state, error);
                            return 1;
                        }
                    }
                } else {
                    None
                };
                let Ok(edit_choice) = (unsafe { GetDlgItem(Some(window), i32::from(PROTECTED_EDIT_COPY)) }) else {
                    fail_dialog(window, state, ModelDialogError::TextUnavailable);
                    return 1;
                };
                let edit_copy = unsafe { SendMessageW(edit_choice, BM_GETCHECK, None, None) }.0 == 1;
                if edit_copy && preview.is_some() {
                    show_input_failure(window, state, InputFailure::Field(PROTECTED_EDIT_COPY, "미리보기와 사본 편집 중 하나만 선택하세요."));
                    return 1;
                }
                *state.open_password.borrow_mut() = Some(ProtectedOpenInput { password, preview, edit_copy });
            }
            Err(error) => {
                show_input_failure(window, state, error);
                return 1;
            }
        },
        Stage::ProtectedEditCopy => match read_protected_replacement(window) {
            Ok(values) => *state.protected_replacement.borrow_mut() = Some(values),
            Err(error) => {
                show_input_failure(window, state, error);
                return 1;
            }
        },
        Stage::ReauthenticateProtected => match read_document_password(window, OPEN_PASSWORD) {
            Ok(password) => *state.open_password.borrow_mut() = Some(ProtectedOpenInput { password, preview: None, edit_copy: false }),
            Err(error) => {
                show_input_failure(window, state, error);
                return 1;
            }
        },
        Stage::CopyPassword => match read_copy_passwords(window) {
            Ok(passwords) => *state.copy_passwords.borrow_mut() = Some(passwords),
            Err(error) => {
                show_input_failure(window, state, error);
                return 1;
            }
        },
    }
    finish_dialog(window, ACTION as isize);
    1
}

fn install_protected_page_paint(window: HWND, state: &DialogState<'_>) -> Result<(), ModelDialogError> {
    if !matches!(state.stage, Stage::ProtectedPage { .. }) {
        return Ok(());
    }
    let surface = unsafe { GetDlgItem(Some(window), i32::from(PROTECTED_PREVIEW_SURFACE)) }.map_err(native_error)?;
    if !unsafe { SetWindowSubclass(surface, Some(protected_page_proc), 1, state as *const _ as usize) }.as_bool() {
        return Err(native_error(Error::from_thread()));
    }
    Ok(())
}

unsafe extern "system" fn protected_page_proc(
    surface: HWND, message: u32, word: WPARAM, parameter: LPARAM, id: usize, data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(surface, Some(protected_page_proc), id) };
        return unsafe { DefSubclassProc(surface, message, word, parameter) };
    }
    let result = unsafe { DefSubclassProc(surface, message, word, parameter) };
    if message != WM_PAINT {
        return result;
    }
    // The synchronous modal owns the state for the lifetime of the child surface.
    let state = unsafe { &*(data as *const DialogState<'_>) };
    let Stage::ProtectedPage { page } = state.stage else { return result };
    if state.page_error.get().is_none() {
        match page.paint(surface) {
            Ok(painted) => {
                #[cfg(test)]
                PROTECTED_PAGE_PAINTED.set(painted);
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                PROTECTED_PAGE_FONTS.set(page.paint_font_receipt());
                #[cfg(not(test))]
                let _ = painted;
            }
            Err(error) => {
                #[cfg(test)]
                PROTECTED_PAGE_PAINTED.set(0);
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                PROTECTED_PAGE_FONTS.set((0, 0));
                state.page_error.set(Some(error));
                if let Ok(dialog) = unsafe { GetParent(surface) } {
                    let _ = unsafe { PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }
        }
    }
    result
}

fn install_prompt_keys(window: HWND, state: &DialogState<'_>) -> Result<(), ModelDialogError> {
    if !matches!(state.stage, Stage::Input { .. }) {
        return Ok(());
    }
    let prompt = unsafe { GetDlgItem(Some(window), i32::from(PROMPT)) }.map_err(native_error)?;
    if !unsafe { SetWindowSubclass(prompt, Some(prompt_keys_proc), 1, &state.prompt_keys as *const _ as usize) }.as_bool() {
        return Err(native_error(Error::from_thread()));
    }
    Ok(())
}

unsafe extern "system" fn prompt_keys_proc(
    edit: HWND, message: u32, word: WPARAM, parameter: LPARAM, id: usize, data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe { let _ = RemoveWindowSubclass(edit, Some(prompt_keys_proc), id); }
        return unsafe { DefSubclassProc(edit, message, word, parameter) };
    }
    // The input dialog owns this state until the edit control has been destroyed.
    let keys = unsafe { &*(data as *const Cell<PromptKeys>) };
    let mut input = keys.get();
    let enter = word.0 == usize::from(VK_RETURN.0);
    match message {
        WM_IME_STARTCOMPOSITION => input.composing = true,
        WM_IME_ENDCOMPOSITION => {
            input.composing = false;
            input.composition_enter |= unsafe { GetKeyState(i32::from(VK_RETURN.0)) } < 0;
        }
        WM_KEYDOWN if enter => {
            input.composition_enter |= input.composing;
            input.shift_enter = Some(unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0);
        }
        WM_KEYUP if enter => input.composition_enter = false,
        WM_KILLFOCUS | WM_SETFOCUS => input = PromptKeys::default(),
        WM_CHAR if enter => {
            let shift = input.shift_enter.take()
                .unwrap_or_else(|| unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0);
            keys.set(input);
            if input.composing || input.composition_enter {
                return LRESULT(0);
            }
            if !shift {
                if parameter.0 & (1 << 30) == 0 {
                    if let Ok(dialog) = unsafe { GetParent(edit) } {
                        // Enter advances to review. Only its separate button can approve transfer.
                        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(ACTION))), None); }
                    }
                }
                return LRESULT(0);
            }
        }
        _ => {}
    }
    keys.set(input);
    unsafe { DefSubclassProc(edit, message, word, parameter) }
}

fn initialize(window: HWND, stage: Stage<'_>) -> Result<(), ModelDialogError> {
    match stage {
        Stage::ReadSeedScope { description } => {
            let units = description.encode_utf16().count();
            limit(window, DISPLAY_TEXT, units.max(1));
            set_text(window, DISPLAY_TEXT, description)?;
            verify_display(window, DISPLAY_TEXT, units, description)?;
        }
        Stage::LocalSelection { previous } => {
            limit(window, MODEL, MAX_MODEL_UNITS);
            // Leave room for invalid pasted input so a long port cannot silently become a valid prefix.
            limit(window, LOCAL_PORT, 32);
            if let Some(selection) = previous {
                let ProviderId::OpenAiCompatibleLoopback(port) = selection.provider() else {
                    return Err(ModelDialogError::TextUnavailable);
                };
                set_text(window, MODEL, selection.name())?;
                set_text(window, LOCAL_PORT, &port.to_string())?;
            }
        }
        Stage::Input { provider, preferred_model, credential, initial_prompt } => {
            limit(window, MODEL, MAX_MODEL_UNITS);
            limit(window, PROMPT, MAX_PROMPT_UNITS);
            if let Some(model) = preferred_model {
                set_text(window, MODEL, model)?;
            }
            if let Some(prompt) = initial_prompt {
                set_text(window, PROMPT, prompt)?;
                verify_display(window, PROMPT, MAX_PROMPT_UNITS, prompt)?;
            }
            if matches!(provider, ProviderId::OpenAiCompatibleLoopback(_)) {
                return Ok(());
            }
            limit(window, KEY, MAX_KEY_UNITS);
            let hint = match credential {
                RequestCredential::GoogleAccount => "연결한 Google 계정을 사용하려면 비워 두세요. 이번 요청에 API 키를 쓸 때 입력하세요.",
                RequestCredential::ChatGptAccount => "연결한 ChatGPT 계정을 사용하려면 비워 두세요. 도구를 쓰는 기능에는 API 키를 입력하세요.",
                RequestCredential::ApiKey => "저장된 키를 사용하려면 비워 두세요. 이번 요청에 다른 키를 쓸 때 입력하세요.",
                RequestCredential::Missing => "이번 요청에 사용할 API 키를 입력하세요.",
            };
            set_text(window, KEY_HINT, hint)?;
        }
        Stage::Review { draft, local_scope } => {
            if let Some(scope) = local_scope { set_text(window, REVIEW_LOCAL_SCOPE, scope)?; }
            let destination = draft.selection.destination();
            limit(window, REVIEW_DESTINATION, destination.len());
            set_text(window, REVIEW_DESTINATION, &destination)?;
            display_text(window, draft.selection.name(), &draft.prompt, MAX_PROMPT_UNITS)?;
            verify_review(window, draft)?;
        }
        Stage::AgentEdit { before, after, .. } | Stage::Comparison { before, after, .. } => {
            limit(window, EDIT_BEFORE, MAX_RESPONSE_UNITS);
            limit(window, EDIT_AFTER, MAX_RESPONSE_UNITS);
            set_text(window, EDIT_BEFORE, before)?;
            set_text(window, EDIT_AFTER, after)?;
            verify_agent_edit(window, before, after)?;
            if let Stage::Comparison { targets, .. } = stage {
                if !targets.is_empty() {
                    let list = unsafe { GetDlgItem(Some(window), i32::from(COMPARISON_TARGET)) }.map_err(native_error)?;
                    for (index, label) in targets.iter().enumerate() {
                        let label: Vec<u16> = label.encode_utf16().chain([0]).collect();
                        let result = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
                        if result.0 != index as isize {
                            return Err(ModelDialogError::TextUnavailable);
                        }
                    }
                }
            }
        }
        Stage::Response { model, text, labels, .. } => {
            if !labels.is_empty() {
                let list = unsafe { GetDlgItem(Some(window), i32::from(SOURCE_LIST)) }.map_err(native_error)?;
                for (i, label) in labels.iter().enumerate() {
                    let wide: Vec<u16> = crate::reference_selection_dialog::visible_text(label).encode_utf16().chain([0]).collect();
                    if unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) }.0 != i as isize {
                        return Err(ModelDialogError::TextUnavailable);
                    }
                }
                if labels.len() == 1 {
                    unsafe { SendMessageW(list, windows::Win32::UI::WindowsAndMessaging::LB_SETCURSEL, Some(WPARAM(0)), None) };
                }
            }
            display_text(window, model, text, MAX_RESPONSE_UNITS)?;
            verify_display(window, DISPLAY_MODEL, MAX_MODEL_UNITS, model)?;
            verify_display(window, DISPLAY_TEXT, MAX_RESPONSE_UNITS, text)?;
        }
        Stage::OpenPassword => {
            limit(window, OPEN_PASSWORD, MAX_COPY_PASSWORD_UNITS + 1);
            limit(window, PROTECTED_PREVIEW_NUMBER, 11);
        }
        Stage::ProtectedEditCopy => {
            limit(window, PROTECTED_EDIT_EXPECTED, MAX_PROTECTED_EDIT_UNITS + 1);
            limit(window, PROTECTED_EDIT_REPLACEMENT, MAX_PROTECTED_EDIT_UNITS + 1);
        }
        Stage::ReauthenticateProtected => limit(window, OPEN_PASSWORD, MAX_COPY_PASSWORD_UNITS + 1),
        Stage::ProtectedPage { .. } => {}
        Stage::CopyPassword => {
            limit(window, COPY_PASSWORD, MAX_COPY_PASSWORD_UNITS + 1);
            limit(window, PASSWORD_CONFIRMATION, MAX_COPY_PASSWORD_UNITS + 1);
        }
    }
    Ok(())
}

fn verify_agent_edit(window: HWND, before: &str, after: &str) -> Result<(), ModelDialogError> {
    verify_display(window, EDIT_BEFORE, MAX_RESPONSE_UNITS, before)?;
    verify_display(window, EDIT_AFTER, MAX_RESPONSE_UNITS, after)
}

fn display_text(
    window: HWND, model: &str, text: &str, maximum: usize,
) -> Result<(), ModelDialogError> {
    limit(window, DISPLAY_MODEL, MAX_MODEL_UNITS);
    limit(window, DISPLAY_TEXT, maximum);
    set_text(window, DISPLAY_MODEL, model)?;
    set_text(window, DISPLAY_TEXT, text)
}

fn verify_review(window: HWND, draft: &Draft) -> Result<(), ModelDialogError> {
    let destination = draft.selection.destination();
    for (field, limit, expected) in [
        (REVIEW_DESTINATION, destination.len(), destination.as_str()),
        (DISPLAY_MODEL, MAX_MODEL_UNITS, draft.selection.name()),
        (DISPLAY_TEXT, MAX_PROMPT_UNITS, draft.prompt.as_str()),
    ] {
        verify_display(window, field, limit, expected)?;
    }
    Ok(())
}

fn verify_display(
    window: HWND, field: u16, limit: usize, expected: &str,
) -> Result<(), ModelDialogError> {
    let displayed = read_text(window, field, limit).map_err(|_| ModelDialogError::TextUnavailable)?;
    if displayed == expected { Ok(()) } else { Err(ModelDialogError::TextUnavailable) }
}

enum InputFailure {
    Field(u16, &'static str),
    Native(ModelDialogError),
}

fn show_input_failure(window: HWND, state: &DialogState<'_>, error: InputFailure) {
    let result = match error {
        InputFailure::Field(field, hint) => {
            set_text(window, INPUT_ERROR, hint).and_then(|()| focus(window, field))
        }
        InputFailure::Native(error) => Err(error),
    };
    if let Err(error) = result {
        fail_dialog(window, state, error);
    }
}

fn read_local_model(window: HWND) -> Result<ModelSelection, InputFailure> {
    const PORT_HINT: &str = "포트 번호를 1~65535 사이의 숫자로 입력하세요.";
    const MODEL_HINT: &str = "로컬 서버의 정확한 모델 ID를 입력하세요.";
    let port = read_text(window, LOCAL_PORT, 5).map_err(|error| error.for_field(LOCAL_PORT, PORT_HINT))?;
    let port = parse_local_port(&port).ok_or(InputFailure::Field(LOCAL_PORT, PORT_HINT))?;
    let model = read_text(window, MODEL, MAX_MODEL_UNITS).map_err(|error| error.for_field(MODEL, MODEL_HINT))?;
    ModelSelection::openai_compatible_loopback(model, port)
        .map_err(|_| InputFailure::Field(MODEL, MODEL_HINT))
}

fn parse_local_port(value: &str) -> Option<std::num::NonZeroU16> {
    if value.is_empty() || value.len() > 5 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn read_draft(window: HWND, provider: ProviderId, stored_key_available: bool) -> Result<Draft, InputFailure> {
    let model = read_text(window, MODEL, MAX_MODEL_UNITS).map_err(|error| {
        error.for_field(MODEL, "선택한 공급자에 등록된 정확한 모델 ID를 입력하세요.")
    })?;
    let selection = select_model(provider, model)
        .map_err(|_| InputFailure::Field(MODEL, "선택한 공급자에 등록된 정확한 모델 ID를 입력하세요."))?;
    let prompt = read_text(window, PROMPT, MAX_PROMPT_UNITS).map_err(|error| {
        error.for_field(PROMPT, "보낼 내용의 크기와 문자를 확인하세요.")
    })?;
    if prompt.trim().is_empty() || prompt.len() > MAX_PROMPT_BYTES {
        return Err(InputFailure::Field(PROMPT, "보낼 내용을 128 KiB 이하로 입력하세요."));
    }
    let replacement_key = if matches!(provider, ProviderId::OpenAiCompatibleLoopback(_)) {
        None
    } else {
        read_key(window, stored_key_available)?
    };
    Ok(Draft { selection, replacement_key, prompt })
}

fn read_key(window: HWND, stored_key_available: bool) -> Result<Option<ApiKey>, InputFailure> {
    let invalid_key = "공백 없이 올바른 API 키를 입력하세요.";
    let units = read_units(window, KEY, MAX_KEY_UNITS)
        .map_err(|error| error.for_field(KEY, invalid_key))?;
    if units.is_empty() && stored_key_available {
        return Ok(None);
    }
    if units.is_empty() || units.iter().any(|unit| !(0x21..=0x7e).contains(unit)) {
        return Err(InputFailure::Field(KEY, invalid_key));
    }
    let mut value = String::with_capacity(units.len());
    value.extend(units.iter().map(|&unit| char::from(unit as u8)));
    ApiKey::new(value).map(Some).map_err(|_| InputFailure::Field(KEY, invalid_key))
}

enum TextFailure {
    Invalid,
    Native(ModelDialogError),
}

impl TextFailure {
    fn for_field(self, id: u16, hint: &'static str) -> InputFailure {
        match self {
            Self::Invalid => InputFailure::Field(id, hint),
            Self::Native(error) => InputFailure::Native(error),
        }
    }
}

fn read_units(
    window: HWND, id: u16, maximum: usize,
) -> Result<Zeroizing<Vec<u16>>, TextFailure> {
    let control = unsafe { GetDlgItem(Some(window), i32::from(id)) }
        .map_err(|error| TextFailure::Native(native_error(error)))?;
    let length = unsafe { GetWindowTextLengthW(control) };
    let length = usize::try_from(length).map_err(|_| TextFailure::Invalid)?;
    if length > maximum {
        return Err(TextFailure::Invalid);
    }
    let mut units = Zeroizing::new(vec![0; length + 1]);
    let read = unsafe { GetWindowTextW(control, &mut units) };
    if read as usize != length || units[length] != 0 {
        return Err(TextFailure::Invalid);
    }
    units.truncate(length);
    Ok(units)
}

fn read_text(window: HWND, id: u16, maximum: usize) -> Result<String, TextFailure> {
    String::from_utf16(&read_units(window, id, maximum)?).map_err(|_| TextFailure::Invalid)
}

fn read_preview_page(window: HWND) -> Result<std::num::NonZeroU32, InputFailure> {
    let id = PROTECTED_PREVIEW_NUMBER;
    let hint = "미리 볼 쪽 번호를 1 이상의 정수로 입력하세요.";
    let text = read_text(window, id, 10).map_err(|error| error.for_field(id, hint))?;
    parse_preview_page(&text).ok_or(InputFailure::Field(id, hint))
}

fn parse_preview_page(text: &str) -> Option<std::num::NonZeroU32> {
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn read_document_password(window: HWND, id: u16) -> Result<Zeroizing<Vec<u8>>, InputFailure> {
    let hint = "1~256 UTF-16 단위의 암호를 입력하세요.";
    let units = read_units(window, id, MAX_COPY_PASSWORD_UNITS)
        .map_err(|error| error.for_field(id, hint))?;
    if units.is_empty() {
        return Err(InputFailure::Field(id, hint));
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(units.len() * 3));
    let mut encoded = Zeroizing::new([0; 4]);
    for scalar in char::decode_utf16(units.iter().copied()) {
        let scalar = scalar.map_err(|_| InputFailure::Field(id, hint))?;
        bytes.extend_from_slice(scalar.encode_utf8(&mut *encoded).as_bytes());
    }
    Ok(bytes)
}

fn read_protected_replacement(window: HWND) -> Result<ProtectedReplacement, InputFailure> {
    let read = |id| {
        read_text(window, id, MAX_PROTECTED_EDIT_UNITS).map(Zeroizing::new)
            .map_err(|error| error.for_field(id, "한 줄에 1,024 UTF-16 단위까지 입력하세요."))
    };
    let expected = read(PROTECTED_EDIT_EXPECTED)?;
    if expected.is_empty() {
        return Err(InputFailure::Field(PROTECTED_EDIT_EXPECTED, "바꿀 원문을 입력하세요."));
    }
    let choice = unsafe { GetDlgItem(Some(window), i32::from(PROTECTED_SAVE_ORIGINAL)) }
        .map_err(|error| InputFailure::Native(native_error(error)))?;
    Ok(ProtectedReplacement {
        text: [expected, read(PROTECTED_EDIT_REPLACEMENT)?],
        save_original: unsafe { SendMessageW(choice, BM_GETCHECK, None, None) }.0 == 1,
    })
}

fn read_copy_passwords(window: HWND) -> Result<[Zeroizing<Vec<u8>>; 2], InputFailure> {
    let password = read_document_password(window, COPY_PASSWORD)?;
    let confirmation = read_document_password(window, PASSWORD_CONFIRMATION)?;
    if *password != *confirmation {
        return Err(InputFailure::Field(PASSWORD_CONFIRMATION, "두 암호가 일치해야 합니다."));
    }
    Ok([password, confirmation])
}

fn set_text(window: HWND, id: u16, text: &str) -> Result<(), ModelDialogError> {
    let utf16: Vec<_> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetDlgItemTextW(window, i32::from(id), PCWSTR(utf16.as_ptr())) }.map_err(native_error)
}

fn focus(window: HWND, id: u16) -> Result<(), ModelDialogError> {
    let control = unsafe { GetDlgItem(Some(window), i32::from(id)) }.map_err(native_error)?;
    // SetFocus returns the previous window, which may be absent when the modal opens.
    let _ = unsafe { SetFocus(Some(control)) };
    Ok(())
}

fn limit(window: HWND, id: u16, maximum: usize) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        unsafe { SendMessageW(control, EM_SETLIMITTEXT, Some(WPARAM(maximum)), None) };
    }
}

fn clear_key(window: HWND) {
    for id in [KEY, COPY_PASSWORD, PASSWORD_CONFIRMATION, OPEN_PASSWORD, PROTECTED_EDIT_EXPECTED, PROTECTED_EDIT_REPLACEMENT] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { SetDlgItemTextW(window, i32::from(id), w!("")) };
            unsafe { SendMessageW(control, EM_EMPTYUNDOBUFFER, None, None) };
        }
    }
}

fn finish_dialog(window: HWND, result: isize) {
    clear_key(window);
    let _ = unsafe { EndDialog(window, result) };
}

fn fail_dialog(window: HWND, state: &DialogState<'_>, error: ModelDialogError) {
    state.failure.set(Some(error));
    finish_dialog(window, DIALOG_FAILED);
}

fn native_error(error: Error) -> ModelDialogError {
    ModelDialogError::Windows(error.code().0)
}

const WIDTH: u16 = 378;
const STATIC: u16 = 0x0082;
const EDIT: u16 = 0x0081;
const BUTTON: u16 = 0x0080;
const LABEL: u16 = 0xffff;
const BASE_CONTROL: u32 = WS_CHILD.0 | WS_VISIBLE.0;
const SINGLE_LINE: u32 = WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
const MULTILINE: u32 =
    WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0 | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32;

#[derive(Clone, Copy)]
struct Control {
    id: u16,
    class: u16,
    geometry: [u16; 4],
    style: u32,
    text: &'static str,
}

const fn control(id: u16, class: u16, geometry: [u16; 4], style: u32, text: &'static str) -> Control {
    Control { id, class, geometry, style, text }
}

const PROTECTED_PAGE_CONTROLS: [Control; 3] = [
    control(CANCEL, BUTTON, [296, 348, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
    control(LABEL, STATIC, [12, 9, 354, 12], 0, "읽기 전용 · 선택한 쪽의 가로 텍스트만 표시합니다."),
    control(PROTECTED_PREVIEW_SURFACE, STATIC, [12, 25, 354, 315], WS_BORDER.0, ""),
];

const OPEN_PASSWORD_CONTROLS: [Control; 12] = [
    control(CANCEL, BUTTON, [296, 129, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 11, 354, 12], 0, "암호를 입력해 보호 문서 정보를 확인합니다."),
    control(LABEL, STATIC, [12, 31, 354, 11], 0, "문서 암호"),
    control(OPEN_PASSWORD, EDIT, [12, 45, 354, 14], SINGLE_LINE | ES_PASSWORD as u32, ""),
    control(INPUT_ERROR, STATIC, [12, 62, 354, 11], 0, ""),
    control(PROTECTED_PREVIEW_CHOICE, BUTTON, [12, 77, 180, 13], WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, "텍스트 미리보기"),
    control(LABEL, STATIC, [205, 78, 30, 11], 0, "쪽 번호"),
    control(PROTECTED_PREVIEW_NUMBER, EDIT, [243, 76, 55, 14], SINGLE_LINE, "1"),
    control(PROTECTED_EDIT_COPY, BUTTON, [12, 94, 180, 13], WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, "암호 사본 편집"),
    control(PROTECTED_CHANGE_PASSWORD, BUTTON, [12, 112, 100, 15], WS_TABSTOP.0, "암호 변경…"),
    control(PROTECTED_UNPROTECTED_COPY, BUTTON, [120, 112, 143, 15], WS_TABSTOP.0, "암호 없는 별도 사본…"),
    control(ACTION, BUTTON, [218, 129, 70, 15], WS_TABSTOP.0, "확인"),
];

const PROTECTED_EDIT_CONTROLS: [Control; 9] = [
    control(CANCEL, BUTTON, [296, 111, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 10, 354, 11], 0, "첫 본문 문단에 정확히 한 번 나오는 원문만 바꿉니다."),
    control(LABEL, STATIC, [12, 27, 354, 11], 0, "바꿀 원문"),
    control(PROTECTED_EDIT_EXPECTED, EDIT, [12, 39, 354, 14], SINGLE_LINE, ""),
    control(LABEL, STATIC, [12, 57, 354, 11], 0, "바꿀 내용 · 비우면 삭제"),
    control(PROTECTED_EDIT_REPLACEMENT, EDIT, [12, 69, 354, 14], SINGLE_LINE, ""),
    control(PROTECTED_SAVE_ORIGINAL, BUTTON, [12, 88, 354, 14], WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, "새 사본 대신 보호 원본에 저장"),
    control(INPUT_ERROR, STATIC, [12, 114, 194, 11], 0, ""),
    control(ACTION, BUTTON, [218, 111, 70, 15], WS_TABSTOP.0, "계속"),
];

const REAUTHENTICATE_PROTECTED_CONTROLS: [Control; 5] = [
    control(CANCEL, BUTTON, [296, 72, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 13, 354, 14], 0, "보호 원본의 현재 암호를 다시 입력하세요."),
    control(OPEN_PASSWORD, EDIT, [12, 33, 354, 14], SINGLE_LINE | ES_PASSWORD as u32, ""),
    control(INPUT_ERROR, STATIC, [12, 51, 354, 15], 0, ""),
    control(ACTION, BUTTON, [218, 72, 70, 15], WS_TABSTOP.0, "저장"),
];

const CURRENT_PASSWORD_CONTROLS: [Control; 5] = {
    let mut controls = REAUTHENTICATE_PROTECTED_CONTROLS;
    controls[4].text = "계속";
    controls
};

const COPY_PASSWORD_CONTROLS: [Control; 7] = [
    control(CANCEL, BUTTON, [296, 96, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "사본 암호"),
    control(COPY_PASSWORD, EDIT, [12, 25, 354, 14], SINGLE_LINE | ES_PASSWORD as u32, ""),
    control(LABEL, STATIC, [12, 46, 354, 11], 0, "암호 확인"),
    control(PASSWORD_CONFIRMATION, EDIT, [12, 59, 354, 14], SINGLE_LINE | ES_PASSWORD as u32, ""),
    control(INPUT_ERROR, STATIC, [12, 78, 354, 12], 0, ""),
    control(ACTION, BUTTON, [218, 96, 70, 15], WS_TABSTOP.0, "저장 위치 선택"),
];

const UPDATED_PASSWORD_CONTROLS: [Control; 7] = {
    let mut controls = COPY_PASSWORD_CONTROLS;
    controls[1].text = "새 암호";
    controls[3].text = "새 암호 확인";
    controls[6].text = "변경";
    controls
};

const ORIGINAL_PASSWORD_CONTROLS: [Control; 7] = {
    let mut controls = COPY_PASSWORD_CONTROLS;
    controls[1].text = "원본 암호";
    controls[6].text = "암호 걸기";
    controls
};

const INPUT_CONTROLS: [Control; 10] = [
    control(CANCEL, BUTTON, [296, 203, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "모델 ID"),
    control(MODEL, EDIT, [12, 25, 354, 14], SINGLE_LINE, ""),
    control(LABEL, STATIC, [12, 46, 354, 11], 0, "API 키"),
    control(KEY, EDIT, [12, 59, 354, 14], SINGLE_LINE | ES_PASSWORD as u32, ""),
    control(KEY_HINT, STATIC, [12, 75, 354, 20], 0, ""),
    control(LABEL, STATIC, [12, 98, 354, 11], 0, "보낼 내용 (Enter: 전송 확인, Shift+Enter: 줄바꿈)"),
    control(PROMPT, EDIT, [12, 112, 354, 70], MULTILINE, ""),
    control(INPUT_ERROR, STATIC, [12, 187, 354, 13], 0, ""),
    control(ACTION, BUTTON, [222, 203, 70, 15], WS_TABSTOP.0, "계속"),
];

const LOCAL_SELECTION_CONTROLS: [Control; 8] = [
    control(CANCEL, BUTTON, [296, 103, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "주소 127.0.0.1 · /v1/chat/completions"),
    control(LABEL, STATIC, [12, 29, 60, 11], 0, "포트"),
    control(LOCAL_PORT, EDIT, [12, 42, 60, 14], SINGLE_LINE, ""),
    control(LABEL, STATIC, [86, 29, 280, 11], 0, "모델 ID"),
    control(MODEL, EDIT, [86, 42, 280, 14], SINGLE_LINE, ""),
    control(INPUT_ERROR, STATIC, [12, 67, 354, 24], 0, ""),
    control(ACTION, BUTTON, [222, 103, 70, 15], WS_TABSTOP.0, "선택"),
];

const LOCAL_PROMPT_CONTROLS: [Control; 7] = [
    INPUT_CONTROLS[0],
    INPUT_CONTROLS[1],
    control(MODEL, EDIT, [12, 25, 354, 14], SINGLE_LINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 53, 354, 11], 0, "보낼 내용 (Enter: 전송 확인, Shift+Enter: 줄바꿈)"),
    control(PROMPT, EDIT, [12, 67, 354, 115], MULTILINE, ""),
    INPUT_CONTROLS[8],
    INPUT_CONTROLS[9],
];

const REVIEW_LOCAL_SCOPE: u16 = 451;

const REVIEW_CONTROLS: [Control; 9] = [
    control(REVIEW_LOCAL_SCOPE, STATIC, [12, 204, 354, 13], 0, ""),
    control(CANCEL, BUTTON, [296, 223, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "외부 전송 주소"),
    control(REVIEW_DESTINATION, EDIT, [12, 25, 354, 13], WS_TABSTOP.0 | WS_BORDER.0
        | ES_READONLY as u32 | ES_AUTOHSCROLL as u32, ""),
    control(LABEL, STATIC, [12, 44, 354, 11], 0, "모델 ID"),
    control(DISPLAY_MODEL, EDIT, [12, 57, 354, 14], SINGLE_LINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 78, 354, 11], 0, "전송할 프롬프트"),
    control(DISPLAY_TEXT, EDIT, [12, 91, 354, 111], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 223, 70, 15], WS_TABSTOP.0, "외부 전송"),
];

const RESPONSE_CONTROLS: [Control; 5] = [
    control(CANCEL, BUTTON, [296, 223, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "모델 ID"),
    control(DISPLAY_MODEL, EDIT, [12, 25, 354, 14], SINGLE_LINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 47, 354, 11], 0, "응답"),
    control(DISPLAY_TEXT, EDIT, [12, 60, 354, 152], MULTILINE | ES_READONLY as u32, ""),
];

const READ_SEED_CONTROLS: [Control; 3] = [
    control(CANCEL, BUTTON, [296, 118, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(DISPLAY_TEXT, EDIT, [12, 12, 354, 95], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 118, 70, 15], WS_TABSTOP.0, "범위 승인"),
];

const AGENT_EDIT_CONTROLS: [Control; 6] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "현재 선택 내용"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 94], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 126, 354, 11], 0, "바꿀 내용"),
    control(EDIT_AFTER, EDIT, [12, 139, 354, 95], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 248, 70, 15], WS_TABSTOP.0, "변경 적용"),
];

const DOCUMENT_CHANGE_CONTROLS: [Control; 6] = {
    let mut controls = AGENT_EDIT_CONTROLS;
    controls[1].id = DOCUMENT_CHANGE_BEFORE_LABEL;
    controls[3].id = DOCUMENT_CHANGE_AFTER_LABEL;
    controls
};

const MACRO_EDIT_CONTROLS: [Control; 6] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "본문에서 찾을 문구"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 94], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 126, 354, 11], 0, "바꿀 문구"),
    control(EDIT_AFTER, EDIT, [12, 139, 354, 95], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 248, 70, 15], WS_TABSTOP.0, "치환 적용"),
];

const POSITION_AND_ROW_BREAK_CONTROLS: [Control; 6] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "변경 전"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 94], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 126, 354, 11], 0, "변경 후"),
    control(EDIT_AFTER, EDIT, [12, 139, 354, 95], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 248, 70, 15], WS_TABSTOP.0, "변경 적용"),
];

const REVIEW_BUNDLE_SAVE_CONTROLS: [Control; 6] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "묶음에 넣을 파일"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 133], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 165, 354, 11], 0, "저장 내용"),
    control(EDIT_AFTER, EDIT, [12, 178, 354, 56], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 248, 70, 15], WS_TABSTOP.0, "저장"),
];

const REVIEW_BUNDLE_ARCHIVE_CONTROLS: [Control; 6] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "검증한 원본 ZIP"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 72], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 104, 354, 11], 0, "보관할 파일"),
    control(EDIT_AFTER, EDIT, [12, 117, 354, 117], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 248, 70, 15], WS_TABSTOP.0, "보관"),
];

const COMPARISON_CONTROLS: [Control; 5] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "닫기"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "현재 문서 본문"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 94], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 126, 354, 11], 0, "선택한 문서 본문"),
    control(EDIT_AFTER, EDIT, [12, 139, 354, 95], MULTILINE | ES_READONLY as u32, ""),
];

const COMPARISON_TARGET_CONTROLS: [Control; 3] = [
    control(LABEL, STATIC, [12, 244, 202, 11], 0, "현재 문서의 이동 위치 (최대 256개)"),
    control(COMPARISON_TARGET, 0x0083, [12, 258, 354, 65],
        (WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0) | LBS_NOTIFY as u32, ""),
    control(ACTION, BUTTON, [202, 330, 90, 15], WS_TABSTOP.0, "현재 문서로 이동"),
];

const REVIEW_BUNDLE_ATTACHMENT_CONTROLS: [Control; 8] = [
    control(CANCEL, BUTTON, [296, 198, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "검토 묶음의 본문 이름"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 18], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 50, 354, 11], 0, "검토 메모"),
    control(EDIT_AFTER, EDIT, [12, 63, 354, 44], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 114, 354, 11], 0, "새 탭에 열 HWP·HWPX 붙임"),
    control(COMPARISON_TARGET, 0x0083, [12, 127, 354, 62],
        (WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0) | LBS_NOTIFY as u32, ""),
    control(ACTION, BUTTON, [222, 198, 70, 15], WS_TABSTOP.0, "붙임 열기"),
];

const AGENT_CANDIDATE_CONTROLS: [Control; 6] = [
    control(CANCEL, BUTTON, [296, 248, 70, 15], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "검토 취소"),
    control(LABEL, STATIC, [12, 12, 354, 11], 0, "현재 선택 문구"),
    control(EDIT_BEFORE, EDIT, [12, 25, 354, 94], MULTILINE | ES_READONLY as u32, ""),
    control(LABEL, STATIC, [12, 126, 354, 11], 0, "이 후보의 문구"),
    control(EDIT_AFTER, EDIT, [12, 139, 354, 95], MULTILINE | ES_READONLY as u32, ""),
    control(ACTION, BUTTON, [222, 248, 70, 15], WS_TABSTOP.0, "검토 계속"),
];

fn native_template(title: &str, height: u16, controls: &[Control]) -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0
        | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = Vec::new();
    append_dword(&mut units, style);
    append_dword(&mut units, 0);
    units.extend([controls.len() as u16, 0, 0, WIDTH, height, 0, 0]);
    append_string(&mut units, title);
    units.push(9);
    append_string(&mut units, "Segoe UI");

    for control in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        append_dword(&mut units, BASE_CONTROL | control.style);
        append_dword(&mut units, 0);
        units.extend(control.geometry);
        units.extend([control.id, 0xffff, control.class]);
        append_string(&mut units, control.text);
        units.push(0);
    }
    // Win32 requires the template and each control start to be DWORD-aligned.
    units.chunks(2).map(|pair| {
        u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)
    }).collect()
}

fn append_dword(units: &mut Vec<u16>, value: u32) {
    units.extend([value as u16, (value >> 16) as u16]);
}

fn append_string(units: &mut Vec<u16>, value: &str) {
    units.extend(value.encode_utf16());
    units.push(0);
}

#[cfg(test)]
#[test]
fn protected_open_input_has_its_own_empty_masked_control() {
    let password = OPEN_PASSWORD_CONTROLS.iter().find(|control| control.id == OPEN_PASSWORD).unwrap();
    assert!(password.text.is_empty());
    assert_ne!(password.style & ES_PASSWORD as u32, 0);
    assert!(OPEN_PASSWORD_CONTROLS.iter().all(|control| ![KEY, COPY_PASSWORD, PASSWORD_CONFIRMATION].contains(&control.id)));
    assert!(INPUT_CONTROLS.iter().all(|control| control.id != OPEN_PASSWORD));
    assert!(COPY_PASSWORD_CONTROLS.iter().all(|control| control.id != OPEN_PASSWORD));
}
#[cfg(test)]
#[test]
fn protected_preview_page_input_requires_a_positive_integer() {
    for invalid in ["", "0", "-1", "+1", "1.2", " 2", "２", "4294967296"] {
        assert!(parse_preview_page(invalid).is_none());
    }
    assert_eq!(parse_preview_page("1"), Some(std::num::NonZeroU32::MIN));
    assert_eq!(parse_preview_page("2").map(std::num::NonZeroU32::get), Some(2));
}
