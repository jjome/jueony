//! 보안: the passwords of the open document, protected files, 배포용 문서 and the security levels.
//!
//! 문서 암호 설정 and 변경/해제 act on the document in view and reach its file with the next 저장,
//! as in Hangul. Plain recovery drafts of the document are removed when it gets an 열기 암호; its
//! later drafts are encrypted under that password. Drafts of other documents are left alone and
//! never stand in the way.
use super::*;
use crate::security_level::{self, Act, Decision};
use crate::security_password_dialog::{self as passwords, Ask};
use jueony_editor_native::document_security::DistributionLimits;
use zeroize::Zeroizing;

const WRONG_PASSWORD: &str = "암호가 맞지 않습니다.";

fn bytes(password: &str) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(password.as_bytes().to_vec())
}

/// What 복사 제한 forbids besides the clipboard: commands that remember the text of the document
/// for another one, keep it in a list of this program, or show it in a box it can be copied from.
fn takes_content(command: MenuCommand) -> bool {
    use MenuCommand::*;
    matches!(command,
        Copy | Cut | CopyPage | CaptureBodyPageText | CaptureInlinePng | CapturePngBodyPage | RegisterCommonSnippet | ExpandPhrase
            | InputHelperPhrases | InputHelperRomanRegister | RegisterHanjaWord | SpellingCheck | ReadSelection | ReadDeepNestedCell
            | EditFootnote | EditEndnote | ViewBodyEndnote | ViewDirectCellEndnote | ViewCellFootnote | NextCellFootnote
            | ViewTextBoxFootnote | ViewTextBoxParagraphs | InspectEquation | EditEquation | EditTextBox | EditHeader | EditFooter
            | EditBodyMemo | EditObjectCaption | EditFirstTableCaption | EditMergedPrimaryParagraph | EditMergedPrimaryFieldText
            | EditBodyInputField | EditStoredTableFormula)
        || format!("{command:?}").starts_with("Model")
}

/// The commands that make another file or document of the one in view, which a 배포용 문서 never
/// becomes.
fn makes_another_document(command: MenuCommand) -> bool {
    use MenuCommand::*;
    matches!(command,
        SavePagesAsPictures | SavePicture | SaveAllPictures | SaveObjectAsPicture | RegisterDrawingPiece | SaveNotes | XmlDocumentSave
            | BrailleDocument | BrailleSelection | DaisySave | ExportPdf | SaveBlock | SaveHangul97 | SavePhoneCopy | ConvertPdf
            | ConvertPictures | SavePasswordCopy | SaveHwpSumCopy | ExportReviewBundle | MakeMailMerge | MakeContents
            | ExportParagraphStyle | ExportPortableParagraphStyles | ExportPortableParagraphStyleBundle | ExportParagraphOutlineBinding
            | TranslateDocument | DocumentVersions)
}

impl WindowState {
    /// What a 배포용 문서 says to `command`, or None when it may run. It also sets whether the
    /// clipboard takes anything from this document.
    pub(super) fn refused_by_distribution(&self, command: MenuCommand) -> Option<&'static str> {
        let limits = match self.preview.try_borrow() {
            Ok(preview) => preview.protection().distribution,
            // A document that cannot be asked now gives nothing away.
            Err(_) => Some(DistributionLimits { no_copy: true, no_print: true }),
        };
        let no_copy = limits.is_some_and(|limits| limits.no_copy);
        crate::clipboard::set_copy_blocked(no_copy);
        if no_copy && takes_content(command) {
            return Some(if format!("{command:?}").starts_with("Model") || command == MenuCommand::SpellingCheck {
                "복사를 제한한 배포용 문서의 내용은 AI에 보낼 수 없습니다."
            } else {
                "복사를 제한한 배포용 문서입니다."
            });
        }
        (limits.is_some() && makes_another_document(command)).then_some("배포용 문서는 다른 파일로 저장할 수 없습니다.")
    }

    /// Whether text of the document may be shown in a box, where it could be selected and copied.
    pub(super) fn text_view_allowed(&self, hwnd: HWND) -> bool {
        let allowed = self.preview.try_borrow().is_ok_and(|preview| preview.copy_allowed());
        if !allowed {
            self.set_notice(hwnd, "복사를 제한한 배포용 문서입니다. 이 내용은 쪽에서 읽으세요.");
        }
        allowed
    }

    fn security_busy(&self, hwnd: HWND) -> bool {
        self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false)
    }

    /// Runs a modal security dialog with the window's own commands held back.
    fn with_security_prompt<T>(&self, hwnd: HWND, show: impl FnOnce() -> T) -> T {
        let nested = self.file_prompt.replace(true);
        let answer = show();
        self.file_prompt.set(nested);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        answer
    }

    /// 문서 암호 설정: an 열기 암호, a 쓰기 암호 or both for the document in view.
    pub(super) fn set_document_password(&self, hwnd: HWND) {
        if self.security_busy(hwnd) {
            return;
        }
        let protection = self.preview.borrow().protection();
        if protection.distribution.is_some() {
            return self.set_notice(hwnd, "배포용 문서에는 문서 암호를 설정할 수 없습니다.");
        }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서에는 암호를 설정할 수 없습니다.");
        }
        if protection.open_password || protection.write_password {
            return self.change_document_password(hwnd);
        }
        let Some([open, write]) = self.with_security_prompt(hwnd, || passwords::set_passwords(hwnd)) else { return };
        self.apply_document_passwords(
            hwnd, open.as_ref().map(|password| Some(bytes(password))), write.as_ref().map(|password| Some(password.as_str())),
            "문서 암호를 설정했습니다. 문서를 저장하면 적용됩니다.",
        );
    }

    /// 문서 암호 변경/해제 of the document in view, after its current passwords were given.
    pub(super) fn change_document_password(&self, hwnd: HWND) {
        if self.security_busy(hwnd) {
            return;
        }
        let protection = self.preview.borrow().protection();
        if protection.write_locked {
            return self.set_notice(hwnd, "읽기 전용으로 연 문서입니다. 보안 › 쓰기 암호 입력으로 쓰기 암호를 먼저 입력하세요.");
        }
        if !protection.open_password && !protection.write_password {
            return self.set_notice(hwnd, "이 문서에는 암호가 없습니다. 암호는 보안 › 문서 암호 설정으로 겁니다.");
        }
        let asked = self.with_security_prompt(hwnd, || {
            passwords::current_passwords(hwnd, protection.open_password, protection.write_password)
        });
        let Some(current) = asked else { return };
        let right = {
            let preview = self.preview.borrow();
            current.open.as_ref().is_none_or(|password| preview.check_open_password(password.as_bytes()))
                && current.write.as_ref().is_none_or(|password| preview.check_write_password(password))
        };
        if !right {
            return show_file_error(hwnd, WRONG_PASSWORD);
        }
        if current.remove {
            return self.apply_document_passwords(hwnd, Some(None), Some(None), "문서 암호를 해제했습니다. 문서를 저장하면 적용됩니다.");
        }
        let Some([open, write]) = self.with_security_prompt(hwnd, || passwords::set_passwords(hwnd)) else { return };
        // What is left empty in 암호 변경 is taken off, so the dialog shows all the document will have.
        self.apply_document_passwords(
            hwnd, Some(open.as_ref().map(|password| bytes(password))), Some(write.as_ref().map(|password| password.as_str())),
            "문서 암호를 변경했습니다. 문서를 저장하면 적용됩니다.",
        );
    }

    fn apply_document_passwords(
        &self, hwnd: HWND, open: Option<Option<Zeroizing<Vec<u8>>>>, write: Option<Option<&str>>, done: &str,
    ) {
        let encrypts = matches!(open, Some(Some(_)));
        let result = self.preview.borrow_mut().set_document_passwords(open, write);
        match result {
            Ok(()) => {
                if encrypts {
                    self.remove_plain_drafts();
                }
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, done);
            }
            Err(_) => show_file_error(hwnd, "문서 암호를 바꿀 수 없습니다. 문서는 그대로입니다."),
        }
    }

    /// Removes the plain recovery drafts of the document in view: the one this window made and any
    /// that names the document's file. Drafts of other or unknown documents stay as they are.
    fn remove_plain_drafts(&self) {
        use jueony_editor_native::DraftRecovery;
        if let Some(recovery) = self.recovery.borrow_mut().as_mut() {
            recovery.discard_published();
        }
        let key = {
            let preview = self.preview.borrow();
            preview.recovery_scope_key(preview.document_version())
        };
        let Ok(key) = key else { return };
        let location = self.recovery.borrow().as_ref().map(|recovery| recovery.location().clone())
            .or_else(|| self.recovery_catalog.borrow().clone());
        let Some(Ok(Some(directory))) = location.map(|location| location.existing()) else { return };
        let Ok(store) = DraftRecovery::open(&directory) else { return };
        for id in store.drafts().unwrap_or_default() {
            if let Ok(Some(draft)) = store.read(&id) {
                if draft.source_scope() == Some(key) && !draft.needs_password() {
                    let _ = store.discard(&id);
                }
            }
        }
    }

    /// A document that could not be changed when it opened had no recovery; it needs one now.
    fn start_document_recovery(&self) {
        if self.recovery.borrow().is_none() {
            let location = self.recovery_catalog.borrow().clone();
            if let Some(location) = location {
                self.recovery.replace(Some(AutoRecovery::new(location)));
            }
        }
    }

    /// Opens the selected protected file for editing when `password` is its own.
    pub(super) fn open_protected_file(
        &self, hwnd: HWND, selected: jueony_editor_native::ProtectedFileOpen, password: Zeroizing<Vec<u8>>,
    ) {
        match selected.verify_current_password(&password) {
            Ok(()) => {}
            Err(FileError::Document(DocumentError::ProtectedDocument)) =>
                return show_file_error(hwnd, "암호를 확인할 수 없거나 보호 문서가 손상되었습니다."),
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        }
        if crate::phrases::open_target(crate::phrases::OPEN_TARGET) != 0 {
            match Preview::new_protected_file(selected, &password) {
                Ok(preview) => {
                    if self.drain_tsf(hwnd, true) {
                        self.persist_document_view_before_transition(hwnd);
                        if self.publish_document_tab(hwnd, preview) {
                            self.record_recent_document(hwnd);
                            self.after_protected_open(hwnd);
                        }
                    }
                }
                Err(error) => show_file_error(hwnd, file_error_message(error)),
            }
            return;
        }
        let tab = self.active_document_tab();
        if !self.confirm_document_change(hwnd) {
            return;
        }
        if self.active_document_tab() != tab {
            return self.set_notice(hwnd, "열기 확인 중 현재 문서가 바뀌었습니다. 파일을 다시 선택하세요.");
        }
        let result = self.document_file_session().attach_protected_file(selected, &password, self.document_viewport(hwnd));
        self.finish_open_document(hwnd, result);
    }

    /// The protected file at `path` as the document of a new tab, once its password was typed.
    pub(super) fn protected_file_for_tab(&self, hwnd: HWND, path: PathBuf) -> Option<Preview> {
        let selected = match self.preview.borrow().prepare_file_open(path) {
            Ok(jueony_editor_native::PreparedFileOpen::Protected(selected)) => selected,
            _ => {
                show_file_error(hwnd, file_error_message(FileError::Document(DocumentError::ProtectedDocument)));
                return None;
            }
        };
        let password = self.with_security_prompt(hwnd, || passwords::one_password(hwnd, Ask::Open))?;
        match Preview::new_protected_file(selected, password.as_bytes()) {
            Ok(preview) => Some(preview),
            Err(FileError::Document(DocumentError::ProtectedDocument)) => {
                show_file_error(hwnd, WRONG_PASSWORD);
                None
            }
            Err(error) => {
                show_file_error(hwnd, file_error_message(error));
                None
            }
        }
    }

    /// What a document just opened asks for: its 쓰기 암호, or a word on what a 배포용 문서 forbids.
    pub(super) fn after_protected_open(&self, hwnd: HWND) {
        let protection = self.preview.borrow().protection();
        if let Some(limits) = protection.distribution {
            self.set_notice(hwnd, match (limits.no_copy, limits.no_print) {
                (true, true) => "배포용 문서입니다. 읽기 전용이며 복사와 인쇄가 제한됩니다.",
                (true, false) => "배포용 문서입니다. 읽기 전용이며 복사가 제한됩니다.",
                (false, true) => "배포용 문서입니다. 읽기 전용이며 인쇄가 제한됩니다.",
                (false, false) => "배포용 문서입니다. 읽기 전용입니다.",
            });
        } else if protection.write_locked {
            self.ask_write_password(hwnd);
        }
    }

    /// 쓰기 암호 입력: the document opened without its 쓰기 암호 becomes editable with it.
    pub(super) fn ask_write_password(&self, hwnd: HWND) {
        if !self.preview.borrow().protection().write_locked {
            return self.set_notice(hwnd, "쓰기 암호가 필요하지 않은 문서입니다.");
        }
        let Some(password) = self.with_security_prompt(hwnd, || passwords::one_password(hwnd, Ask::Write)) else {
            return self.set_notice(hwnd, "쓰기 암호가 걸린 문서를 읽기 전용으로 열었습니다.");
        };
        let unlocked = self.preview.borrow_mut().unlock_writing(&password);
        if !unlocked {
            return show_file_error(hwnd, "쓰기 암호가 맞지 않아 읽기 전용으로 열었습니다.");
        }
        self.start_document_recovery();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        self.set_notice(hwnd, "쓰기 암호를 확인했습니다. 문서를 편집하고 저장할 수 있습니다.");
    }

    /// The typed password of an encrypted recovery draft; None for a plain draft or 취소.
    pub(super) fn draft_password(
        &self, hwnd: HWND, snapshot: &jueony_editor_native::DraftSnapshot,
    ) -> Option<Zeroizing<Vec<u8>>> {
        if !snapshot.needs_password() {
            return None;
        }
        self.with_security_prompt(hwnd, || passwords::one_password(hwnd, Ask::Draft)).map(|password| bytes(&password))
    }

    /// Asks for the password of an encrypted recovery draft and hands it to `preview` for the
    /// restore that follows; false when the user cancelled.
    pub(super) fn ask_draft_password(
        &self, hwnd: HWND, snapshot: &jueony_editor_native::DraftSnapshot, preview: &mut Preview,
    ) -> bool {
        if !snapshot.needs_password() {
            return true;
        }
        let Some(password) = self.draft_password(hwnd, snapshot) else { return false };
        preview.give_draft_password(password);
        true
    }

    /// 배포용 문서로 저장: a view-only HWP file beside the document, which stays as it is.
    pub(super) fn save_distribution_document(&self, hwnd: HWND) {
        if self.security_busy(hwnd) {
            return;
        }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서는 배포용 문서로 저장할 수 없습니다.");
        }
        self.with_security_prompt(hwnd, || {
            let version = self.preview.borrow().document_version();
            let Some((password, limits)) = passwords::distribution(hwnd) else { return };
            let target = match file_dialog::save_distribution_copy(hwnd) {
                Ok(Some(target)) => target,
                Ok(None) => return,
                Err(error) => return show_file_error(hwnd, &error.to_string()),
            };
            if !self.preview.borrow().is_current_version(version) {
                return show_file_error(hwnd, "저장하는 동안 문서가 바뀌었습니다. 다시 시도하세요.");
            }
            match self.document_file_session().publish_distribution_copy(&target, &password, limits) {
                Ok(()) => self.set_notice(hwnd, "배포용 문서를 HWP 파일로 저장했습니다. 편집 중인 문서는 원래 파일에 그대로 연결되어 있습니다."),
                Err(error) => show_file_error(hwnd, file_error_message(error)),
            }
        });
    }

    /// 배포용 문서 편집: with its password the 배포용 문서 in view becomes an ordinary document.
    pub(super) fn edit_distribution_document(&self, hwnd: HWND) {
        if self.security_busy(hwnd) {
            return;
        }
        if self.preview.borrow().protection().distribution.is_none() {
            return self.set_notice(hwnd, "지금 문서는 배포용 문서가 아닙니다.");
        }
        let Some(password) = self.with_security_prompt(hwnd, || passwords::one_password(hwnd, Ask::Distribution)) else { return };
        self.release_distribution_document(hwnd, &password, "배포용 문서를 편집할 수 있습니다. 저장하면 일반 문서로 저장됩니다.");
    }

    /// 배포용 문서 암호 변경/해제, only with its current password.
    pub(super) fn change_distribution_password(&self, hwnd: HWND) {
        if self.security_busy(hwnd) {
            return;
        }
        let Some(limits) = self.preview.borrow().protection().distribution else {
            return self.set_notice(hwnd, "지금 문서는 배포용 문서가 아닙니다.");
        };
        let Some((current, new)) = self.with_security_prompt(hwnd, || passwords::change_distribution(hwnd, limits)) else { return };
        let Some((new, limits)) = new else {
            return self.release_distribution_document(hwnd, &current, "배포용 문서 암호를 해제했습니다. 저장하면 일반 문서로 저장됩니다.");
        };
        let result = self.preview.borrow_mut().change_distribution_password(&current, &new, limits);
        match result {
            Ok(()) => {
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, "배포용 문서의 암호와 보안 설정을 변경해 저장했습니다.");
            }
            Err(FileError::Document(DocumentError::ProtectedDocument)) => show_file_error(hwnd, WRONG_PASSWORD),
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }

    fn release_distribution_document(&self, hwnd: HWND, password: &str, done: &str) {
        self.persist_document_view_before_transition(hwnd);
        let result = self.preview.borrow_mut().release_distribution(password);
        match result {
            Ok(()) => {
                self.document_view.take();
                self.start_document_recovery();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, done);
            }
            Err(FileError::Document(DocumentError::ProtectedDocument)) => show_file_error(hwnd, WRONG_PASSWORD),
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }

    /// 문서 보안 설정 and (`macros`) 스크립트 매크로 보안 설정.
    pub(super) fn change_security_level(&self, hwnd: HWND, macros: bool) {
        if self.security_busy(hwnd) {
            return;
        }
        let mut levels = security_level::levels();
        let current = if macros { levels.macros } else { levels.document };
        let Some(level) = self.with_security_prompt(hwnd, || security_level::ask(hwnd, macros, current)) else { return };
        if macros { levels.macros = level } else { levels.document = level }
        self.set_notice(hwnd, if security_level::save(levels) {
            "보안 수준을 바꿨습니다. 지금 열린 문서에도 바로 적용됩니다."
        } else {
            "보안 수준을 저장하지 못했습니다. 이전 수준을 그대로 씁니다."
        });
    }

    /// Whether the security level lets the document do `act` with `what`; at 보통 the user is asked.
    pub(super) fn security_allows(&self, hwnd: HWND, act: Act, what: &str) -> bool {
        // 환경 설정 › 스크립트 실행 확인 asks where the level would let a macro run.
        let confirms = matches!(act, Act::OwnMacro | Act::DocumentScript) && crate::phrases::preference(crate::phrases::SCRIPT_CONFIRM);
        let decision = match security_level::levels().decide(act) {
            Decision::Allow if confirms => Decision::Ask,
            decision => decision,
        };
        match decision {
            Decision::Allow => true,
            Decision::Block => {
                self.set_notice(hwnd, match act {
                    Act::OwnMacro => "매크로 보안 수준이 높음이어서 매크로를 실행하지 않습니다. 도구 › 스크립트 매크로 보안 설정에서 바꿀 수 있습니다.",
                    Act::DocumentScript => "보안 수준이 높아 문서에 든 매크로를 실행하지 않습니다.",
                    _ => "문서 보안 수준이 높아 막았습니다. 보안 › 문서 보안 설정에서 바꿀 수 있습니다.",
                });
                false
            }
            Decision::Ask => {
                let question = match act {
                    Act::WebLink => "문서의 웹 주소를 엽니다.",
                    Act::FileLink => "문서가 다른 파일을 열려고 합니다.",
                    Act::OutsideObject => "문서가 연결된 외부 파일을 읽거나 열려고 합니다.",
                    Act::DocumentScript => "문서에 든 매크로를 실행하려고 합니다.",
                    Act::OwnMacro => "매크로를 실행하려고 합니다.",
                };
                let text: Vec<u16> = format!("{question}\n\n{what}\n\n출처를 믿을 수 있을 때만 허용하세요. 이번 한 번만 허용할까요?")
                    .encode_utf16().chain([0]).collect();
                self.with_security_prompt(hwnd, || unsafe {
                    MessageBoxW(Some(hwnd), PCWSTR(text.as_ptr()), w!("문서 보안"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
                }) == IDYES
            }
        }
    }

    /// Opens the file a document's link names in its own program when the security level allows it.
    /// Programs and scripts are never opened.
    pub(super) fn open_linked_outside_file(&self, hwnd: HWND, uri: &str, folder: Option<&Path>) {
        windows::core::link!("shell32.dll" "system" fn ShellExecuteW(
            owner: HWND, operation: PCWSTR, file: PCWSTR, parameters: PCWSTR, directory: PCWSTR, show: i32
        ) -> isize);
        const SW_SHOWNORMAL: i32 = 1;
        let file = uri.split_once('?').map_or(uri, |(file, _)| file).trim();
        if file.is_empty() || security_level::runs_when_opened(file) {
            return self.set_notice(hwnd, super::window_hyperlink_history::unfollowed_link_notice(uri));
        }
        let path = match folder {
            Some(folder) if Path::new(file).is_relative() => folder.join(file),
            _ => PathBuf::from(file),
        };
        if !path.is_absolute() {
            return self.set_notice(hwnd, super::window_hyperlink_history::unfollowed_link_notice(uri));
        }
        if !self.security_allows(hwnd, Act::FileLink, &path.display().to_string()) {
            return;
        }
        if !path.is_file() {
            return self.set_notice(hwnd, format!("연결된 파일 {}을(를) 찾을 수 없습니다.", path.display()));
        }
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let opened = unsafe { ShellExecuteW(hwnd, w!("open"), PCWSTR(wide.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
        // ShellExecute reports success with a value above 32.
        self.set_notice(hwnd, if opened > 32 { "연결된 파일을 열었습니다." } else { "연결된 파일을 열지 못했습니다." });
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;

    #[test]
    fn a_limited_document_keeps_its_content_from_every_kind_of_copy() {
        for command in [MenuCommand::Copy, MenuCommand::CopyPage, MenuCommand::RegisterCommonSnippet, MenuCommand::ModelRewrite, MenuCommand::EditFootnote] {
            assert!(takes_content(command), "{command:?}");
        }
        for command in [MenuCommand::ExportPdf, MenuCommand::SaveBlock, MenuCommand::ConvertPictures, MenuCommand::MakeMailMerge] {
            assert!(makes_another_document(command), "{command:?}");
        }
        // What opens it with its password, moves in it or looks things up in it stays.
        for command in [MenuCommand::EditDistribution, MenuCommand::ChangeDistributionPassword, MenuCommand::Find, MenuCommand::NextPage, MenuCommand::Print] {
            assert!(!takes_content(command) && !makes_another_document(command), "{command:?}");
        }
    }
}
