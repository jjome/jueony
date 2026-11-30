//! R05: 파일 메뉴의 "원본에 암호 걸기".
//!
//! The open plain original is saved as a password-protected original at the same path, inside the
//! recovery scope pinned for that original, and its plain drafts are removed. Before anything is
//! written the window explains every refusal it can already see: a draft whose original is unknown
//! or that another workspace's store holds, another workspace owning the scope, or a conversion
//! that is already recorded. It then confirms the path and what stays behind, and asks for the
//! password in the protected copy's password pair dialog. The write goes through the same
//! workspace policy as a protected original save.
//!
//! Afterwards the tab no longer holds the plain document: the view already shows an unchanged
//! blank document, the tab is closed when another tab remains, and the original is opened again
//! through the protected file prompt.
use super::*;
use crate::preview::{ConvertedDrafts, ProtectedConversion};
use jueony_editor_native::{
    PreparedFileOpen, ProtectedConversionError, RecoveryScopeError, RecoveryScopeKey, RecoveryScopePin,
};

const NOT_SAVED_ORIGINAL: &str = "원본에 암호를 걸려면 저장된 HWP 또는 HWPX 문서를 여세요.";
const CHANGED: &str = "원본에 암호를 거는 동안 문서, 탭 또는 입력 상태가 바뀌었습니다. 원본은 그대로입니다. 다시 시도하세요.";

/// What the window says when the recovery scope refuses a conversion. Nothing was written.
fn scope_refusal(error: RecoveryScopeError) -> String {
    match error {
        RecoveryScopeError::DraftsRemain(count) => format!(
            "원본을 확인할 수 없거나 다른 업무에 저장된 자동 복구본이 {count}개 있어 이 원본에 암호를 걸 수 없습니다. \
             그 복구본이 이 원본의 평문일 수 있어 막았습니다.\n\n\
             파일 > 자동 복구본 관리에서 필요한 복구본을 열어 저장하거나 지운 뒤 다시 시도하세요. \
             다른 업무 창에서 저장한 복구본은 그 업무를 연 창에서 정리하세요."
        ),
        RecoveryScopeError::Moved =>
            "이 원본의 자동 복구본은 다른 업무에서 저장합니다. 그 업무를 연 창에서 원본에 암호를 거세요.".to_owned(),
        RecoveryScopeError::Converting =>
            "이 원본은 암호 원본으로 바꾸는 중입니다. 편집기를 다시 시작하면 디스크의 원본을 확인해 전환을 마치거나 되돌립니다.".to_owned(),
        RecoveryScopeError::Protected =>
            "이 원본은 이미 암호 원본으로 바뀌었습니다. 원본을 다시 열어 암호를 입력하세요.".to_owned(),
        RecoveryScopeError::Retired =>
            "다른 창이 이 원본의 자동 복구 범위를 바꿨습니다. 원본은 그대로입니다. 다시 시도하세요.".to_owned(),
        _ => format!("{error} 평문 자동 복구본이 남지 않는지 확인할 수 없어 원본에 암호를 걸지 않았습니다."),
    }
}

/// What the window says when a conversion was refused or its outcome is unknown.
fn conversion_refusal(error: &ProtectedConversionError) -> String {
    const KEPT: &str = "원본과 자동 복구본은 그대로입니다.";
    match error {
        ProtectedConversionError::InvalidConfirmation =>
            format!("암호와 암호 확인이 같지 않거나 비어 있습니다. {KEPT}"),
        ProtectedConversionError::Scope(error) => scope_refusal(*error),
        ProtectedConversionError::File(FileError::ExternalChange | FileError::NotFound) =>
            format!("원본 파일이나 문서가 바뀌었습니다. {KEPT} 원본을 다시 열어 확인하세요."),
        ProtectedConversionError::File(FileError::Document(DocumentError::ProtectedDocument)) =>
            "읽기 전용 문서는 암호 원본으로 바꿀 수 없습니다.".to_owned(),
        ProtectedConversionError::File(error) => format!("{} {KEPT}", file_error_message(error.clone())),
        ProtectedConversionError::OutcomeUnknown => "암호 원본의 저장 결과를 확인할 수 없습니다. \
            평문 문서와 자동 복구본은 그대로 두었고, 이 원본의 자동 복구 저장은 멈췄습니다. \
            편집기를 다시 시작하면 디스크의 원본을 확인해 전환을 마치거나 되돌립니다.".to_owned(),
        ProtectedConversionError::Unsettled { .. } => error.to_string(),
    }
}

/// What the window says when the workspace policy refused the original before anything was written.
fn policy_refusal(error: FileError) -> &'static str {
    match error {
        FileError::ExternalChange | FileError::NotFound =>
            "원본 파일이나 업무 상태가 바뀌었습니다. 원본은 그대로입니다. 원본을 다시 열어 확인하세요.",
        FileError::PermissionDenied =>
            "업무 정책이 이 원본의 변경을 허용하지 않거나 업무 상태를 확인할 수 없습니다. 원본은 그대로입니다.",
        _ => file_error_message(error),
    }
}

impl WindowState {
    pub(crate) fn protect_original(&self, hwnd: HWND) {
        if !self.tsf.try_borrow().is_ok_and(|tsf| {
            tsf.as_ref().is_none_or(|tsf| !tsf.lock_is_active() && tsf.document_change_ready())
        }) {
            return;
        }
        if self.model_session.has_request() {
            return self.set_notice(hwnd, "현재 AI 요청이 끝난 뒤 원본에 암호를 거세요.");
        }
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        self.protect_original_in_prompt(hwnd);
        self.end_file_prompt(hwnd);
    }

    fn protect_original_in_prompt(&self, hwnd: HWND) {
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 참고 원본 탭의 원본에는 암호를 걸 수 없습니다.");
        }
        let before = match self.capture_password_copy() {
            Ok(before) => before,
            Err(FileError::NoFileBinding | FileError::FormatMismatch) => return show_file_error(hwnd, NOT_SAVED_ORIGINAL),
            Err(FileError::ExternalChange) => return show_file_error(hwnd,
                "원본 파일이나 입력 상태가 바뀌었습니다. 입력을 마치고 원본을 확인한 뒤 다시 시도하세요."),
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let Some(original) = self.preview.borrow().file_path().map(Path::to_owned) else {
            return show_file_error(hwnd, NOT_SAVED_ORIGINAL);
        };
        let Some(display_path) = original.to_str().map(str::to_owned) else {
            return show_file_error(hwnd, "원본의 정확한 경로를 표시할 수 없습니다.");
        };
        let key = match self.preview.borrow().recovery_scope_key(before.version) {
            Ok(key) => key,
            Err(FileError::ExternalChange | FileError::NotFound) =>
                return show_file_error(hwnd, "원본 파일이 바뀌었거나 없습니다. 원본을 다시 열어 확인하세요."),
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let mut scope = match self.pin_original_recovery_scope(key) {
            Ok(scope) => scope,
            Err(message) => return show_file_error(hwnd, &message),
        };
        // Explain a refusal before the password is asked; the conversion surveys again.
        let removable = match scope.conversion_check() {
            Ok(count) => count,
            Err(error) => return show_file_error(hwnd, &scope_refusal(error)),
        };
        let Ok(defaults) = self.new_document_defaults() else {
            return show_file_error(hwnd, "새 문서 기본값을 읽을 수 없어 원본에 암호를 걸지 않았습니다.");
        };
        let approval = match self.document_file_session().authorize_protected_original(&original) {
            Ok(approval) => approval,
            Err(error) => return show_file_error(hwnd, policy_refusal(error)),
        };
        let history = if approval.workspace.is_some() {
            "\n- 업무 문서 이력(Git)에 남은 이전 평문 버전은 지우지 않습니다."
        } else {
            ""
        };
        let message: Vec<_> = format!(
            "다음 원본을 같은 경로의 암호 원본으로 저장하시겠습니까?\n\n{display_path}\n\n\
             - 저장하지 않은 변경을 포함한 현재 내용을 암호로 보호해 원본을 덮어씁니다.\n\
             - 이 원본의 평문 자동 복구본 {removable}개를 지웁니다.\n\
             - 이 문서 탭을 닫고, 원본은 암호를 입력해 다시 엽니다.\n\
             - 암호를 잊으면 이 원본을 열 수 없습니다.{history}"
        ).encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("원본에 암호 걸기 확인"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) } != IDYES {
            return;
        }
        let [password, confirmation] = match crate::model_dialog::collect_original_password(hwnd) {
            Ok(Some(passwords)) => passwords,
            Ok(None) => return,
            Err(_) => return show_file_error(hwnd, "암호 입력 대화상자를 열거나 입력을 확인할 수 없습니다."),
        };
        if !self.password_copy_capture_is_current(&before) {
            return show_file_error(hwnd, CHANGED);
        }
        let mut converted = None;
        let written = self.document_file_session().write_authorized_protected_original(&original, approval, || {
            let result = self.preview.borrow_mut().convert_to_protected_original(
                before.version, password.as_slice(), confirmation.as_slice(), &mut scope, defaults,
            );
            // The workspace policy only needs to know whether the original was written.
            let status = match &result {
                Ok(_) => Ok(()),
                Err(ProtectedConversionError::File(error)) => Err(error.clone()),
                Err(ProtectedConversionError::OutcomeUnknown) => Err(FileError::OutcomeUnknown),
                Err(_) => Err(FileError::ExternalChange),
            };
            converted = Some(result);
            status
        });
        drop((password, confirmation));
        let result = match (converted, written) {
            (Some(result), _) => result,
            (None, Err(error)) => return show_file_error(hwnd, policy_refusal(error)),
            (None, Ok(())) => return show_file_error(hwnd, CHANGED),
        };
        match result {
            Ok(done) => self.reopen_protected_original(hwnd, done),
            Err(error) => {
                invalidate(hwnd);
                show_file_error(hwnd, &conversion_refusal(&error));
            }
        }
    }

    /// Pins `key` to the recovery store that this window's auto recovery writes to.
    fn pin_original_recovery_scope(&self, key: RecoveryScopeKey) -> std::result::Result<RecoveryScopePin, String> {
        const UNAVAILABLE: &str =
            "자동 복구 폴더를 확인할 수 없어 원본에 암호를 걸지 않았습니다. 평문 자동 복구본이 남지 않는지 확인할 수 없습니다.";
        let location = self.recovery.borrow().as_ref().map(|recovery| recovery.location().clone())
            .or_else(|| self.recovery_catalog.borrow().clone())
            .ok_or_else(|| UNAVAILABLE.to_owned())?;
        let root = location.recovery_root().ensure().map_err(|_| UNAVAILABLE.to_owned())?;
        let store = location.ensure().map_err(|_| UNAVAILABLE.to_owned())?;
        RecoveryScopePin::pin(&root, &store, key).map_err(scope_refusal)
    }

    /// Leaves the blank successor in place of the plain document, closes the tab when another tab
    /// remains, and opens the original again as a protected file.
    fn reopen_protected_original(&self, hwnd: HWND, done: ProtectedConversion) {
        // The plain document's view state is dropped, not saved.
        self.document_view.take();
        if self.rectangle_caret.get().is_some() {
            self.clear_rectangle_caret();
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.view.set(self.startup_view.get());
        self.refresh_file_view(hwnd);
        if self.tabs.borrow().as_ref().and_then(|tabs| tabs.session.close_target()).is_some() {
            self.close_active_tab(hwnd);
        }
        self.set_notice(hwnd, match done.drafts {
            ConvertedDrafts::Removed(0) => "원본에 암호를 걸었습니다. 암호를 입력해 다시 여세요.".to_owned(),
            ConvertedDrafts::Removed(count) =>
                format!("원본에 암호를 걸고 평문 자동 복구본 {count}개를 지웠습니다. 암호를 입력해 다시 여세요."),
            ConvertedDrafts::Remaining(count) => format!(
                "원본에 암호를 걸었지만 평문 자동 복구본 정리를 마치지 못했습니다(남은 복구본 {count}개). \
                 편집기를 다시 시작하면 마저 정리합니다."
            ),
        });
        let prepared = self.preview.borrow().prepare_file_open(done.original);
        match prepared {
            Ok(PreparedFileOpen::Protected(selected)) => self.show_protected_file_metadata(hwnd, selected),
            Ok(PreparedFileOpen::Plain(_)) =>
                show_file_error(hwnd, "암호를 건 원본이 평문으로 열립니다. 원본 파일을 확인하세요."),
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }
}
