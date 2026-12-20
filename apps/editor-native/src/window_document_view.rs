use jueony_editor_native::view_preferences::{DocumentViewState, VersionedViewPreferences, ViewPreferencesStore};
use jueony_editor_native::{BodyObjectAddress, DocumentFormat, DocumentVersion};
use jueony_editor_native::note_editing::BodyNoteAddress;
use jueony_editor_native::field_editing::BodyField;
use jueony_editor_native::view_preferences::{
    CellDocumentFingerprint, ViewPreferencesError,
    cell_endnote_selection::{CellEndnoteSelection, CellEndnoteSelectionSnapshot}, footnote_view::BodyNoteViewSnapshot,
    input_field_view::{CellInputFieldView, CellInputFieldViewSnapshot, InputFieldViewSnapshot},
    text_box_view::{DirectGroupFocus, GroupTextBoxView, TextBoxView, TextBoxViewSnapshot},
};
use std::io::{self, Write};
use std::sync::Arc;
use crate::preview::CellInputFieldFocus;

use super::*;

#[path = "window_rectangle_set_view.rs"]
mod rectangle_set_view;
#[path = "window_cell_text_box_view.rs"]
mod cell_text_box_view;

#[path = "window_nested_group_edit.rs"]
mod nested_group_edit;
#[path = "window_deep_group_view.rs"]
mod deep_group_view;

use jueony_editor_native::workspaces::{LinkedFileIdentity, ProtectedOriginalSaveApproval};

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(super) static PROTECTED_ORIGINAL_UNVERIFIED_RESPONSE: Cell<bool> = const { Cell::new(false) };
}

/// The cell footnote a window last opened, so the next-note command steps
/// through one cell's notes. It counts only for the same window, tab,
/// document version and page.
#[derive(Clone, Copy, PartialEq)]
struct CellFootnoteCursor {
    owner: isize,
    tab: Option<crate::document_tabs::DocumentTabId>,
    version: DocumentVersion,
    page: u32,
    cell: jueony_editor_native::CellParagraph,
    control: usize,
}

thread_local! {
    static CELL_FOOTNOTE_CURSOR: Cell<Option<CellFootnoteCursor>> = const { Cell::new(None) };
}

fn restore_story_owner_focus(owner: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, IsWindowEnabled};
    // The modal loop normally restores focus. Fill an empty focus only while
    // the editor still owns the active window, without reclaiming a peer.
    unsafe {
        if GetActiveWindow() == owner && GetFocus().0.is_null() && IsWindowEnabled(owner).as_bool() {
            let _ = SetFocus(Some(owner));
        }
    }
}

fn protected_original_error(error: FileError) -> &'static str {
    match error {
        FileError::Document(DocumentError::ProtectedDocument) =>
            "보호 원본의 현재 암호를 확인할 수 없습니다.",
        FileError::ExternalChange | FileError::NotFound =>
            "선택한 보호 문서가 변경되었습니다. 원본과 업무 소유를 다시 확인하세요.",
        FileError::PermissionDenied | FileError::WriteFailed =>
            "보호 원본을 저장하지 못했습니다. 파일 잠금과 쓰기 권한을 확인하세요.",
        FileError::OutcomeUnknown =>
            "보호 원본의 저장 결과를 확인할 수 없습니다. 원본을 다시 열어 변경 내용을 확인하세요.",
        _ => file_error_message(error),
    }
}

struct ProtectedOriginalAuthorization {
    canonical: PathBuf,
    policy_directory: Option<(PathBuf, LinkedFileIdentity)>,
    workspace: Option<ProtectedOriginalSaveApproval>,
}

struct UnprotectedCopyWorkspace {
    directory: PathBuf,
    active: Option<u64>,
    revision: u64,
}

fn canonical_copy_destination(path: &Path) -> std::result::Result<PathBuf, FileError> {
    let parent = path.parent().ok_or(FileError::InvalidTarget)?;
    let name = path.file_name().ok_or(FileError::InvalidTarget)?;
    Ok(parent.canonicalize().map_err(|_| FileError::InvalidTarget)?.join(name))
}

#[derive(PartialEq, Eq)]
pub(super) struct CellEndnoteReadRequest {
    pub(super) expected: Option<jueony_editor_native::CellParagraph>,
    tab: crate::document_tabs::DocumentTabId,
    version: DocumentVersion,
    page: u32,
    workspace: WorkspaceId,
    workspace_revision: u64,
    generation: jueony_editor_native::view_preferences::ViewSourceGeneration,
    fingerprint: jueony_editor_native::view_preferences::CellDocumentFingerprint,
}

pub(super) struct DocumentViewBinding {
    store: ViewPreferencesStore,
    snapshot: VersionedViewPreferences,
    source: PathBuf,
    canonical: PathBuf,
    workspace: WorkspaceId,
    restore_direct_group_focus: Cell<bool>,
    /// N015: the tab, workspace and file generation of an order restored on open, rechecked
    /// once the first frame has painted.
    ordered_restore: RefCell<Option<(Option<crate::document_tabs::DocumentTabId>, WorkspaceId,
        jueony_editor_native::view_preferences::VerifiedViewSource)>>,
}

pub(super) enum FileSaveOutcome {
    Unchanged,
    Written,
}

pub(super) struct OpenBodyNoteView {
    owner: Arc<()>,
    fingerprint: CellDocumentFingerprint,
    generation: jueony_editor_native::view_preferences::ViewSourceGeneration,
    snapshot: BodyNoteViewSnapshot,
    pub(super) range: Option<(usize, usize)>,
}
pub(super) struct OpenInputFieldView {
    owner: Arc<()>,
    fingerprint: CellDocumentFingerprint,
    generation: jueony_editor_native::view_preferences::ViewSourceGeneration,
    snapshot: InputFieldViewSnapshot,
    pub(super) range: Option<(usize, usize)>,
}

pub(super) struct OpenCellInputFieldView {
    owner: Arc<()>,
    fingerprint: CellDocumentFingerprint,
    generation: jueony_editor_native::view_preferences::ViewSourceGeneration,
    snapshot: CellInputFieldViewSnapshot,
    pub(super) range: Option<(usize, usize)>,
}

pub(super) struct OpenTextBoxView {
    fingerprint: CellDocumentFingerprint,
    snapshot: TextBoxViewSnapshot,
    pub(super) range: Option<(usize, usize)>,
}

pub(super) struct DocumentFileSession<'a> {
    preview: &'a RefCell<Preview>,
    view: &'a Cell<View>,
    startup_view: &'a Cell<View>,
    profile: &'a RefCell<Option<ProfileDirectory>>,
    binding: &'a RefCell<Option<DocumentViewBinding>>,
    tab: Option<crate::document_tabs::DocumentTabId>,
}

pub(super) struct PasswordCopyCapture {
    tab: Option<crate::document_tabs::DocumentTabId>,
    tab_generation: u64,
    owner: Arc<()>,
    version: DocumentVersion,
    format: DocumentFormat,
    source: (PathBuf, jueony_editor_native::view_preferences::DocumentContentFingerprint),
    composition: Option<u64>,
}

impl WindowState {
    pub(super) fn remember_direct_group_focus(&self, selection: Option<&GroupTextHighlight>) {
        let preview = self.preview.borrow();
        let selection = selection.filter(|selected| {
            selected.frame.page == 0 && matches!(&selected.hit, GroupTextHit::Direct(_))
        });
        let binding = self.document_view.borrow();
        let Some(current) = binding.as_ref() else { return };
        current.restore_direct_group_focus.set(false);
        if preview.has_unsaved_changes() { return; }
        let Ok(snapshot) = current.store.load_direct_group_focus() else { return; };
        if selection.is_none() && !snapshot.value().is_some_and(DirectGroupFocus::has_target) {
            return;
        }
        let expected_workspace = current.workspace;
        drop(binding);
        let Some((tab, workspace, source)) = self.mixed_restore_frame_scope(&preview) else { return; };
        if workspace != expected_workspace { return; }
        let binding = self.document_view.borrow();
        let Some(binding) = binding.as_ref() else { return; };
        let Ok(fingerprint) = binding.store.cell_fingerprint_for_content(source.content) else { return; };
        let record = if let Some(selected) = selection {
            let GroupTextHit::Direct(hit) = &selected.hit else { return; };
            if Some(selected.frame.tab) != tab || selected.frame.page != 0
                || selected.frame.version != preview.document_version()
            {
                return;
            }
            let Some(record) = DirectGroupFocus::capture(
                fingerprint, source.generation, selected.point, hit, selected.root_selected,
            )
                else { return; };
            record
        } else {
            DirectGroupFocus::cleared(fingerprint, source.generation)
        };
        let _ = binding.store.save_direct_group_focus(&snapshot, record);
    }

    pub(super) fn restore_direct_group_focus_after_paint(
        &self, preview: &Preview, frame: GroupPaintFrame,
    ) -> Option<GroupTextHighlight> {
        let binding = self.document_view.borrow();
        let current = binding.as_ref()?;
        if !current.restore_direct_group_focus.replace(false) || frame.page != 0
            || preview.has_unsaved_changes() || preview.has_ordered_object_selection()
            || preview.picture_selection_bounds().is_some() || preview.selected_equation().is_some()
            || preview.visible_selected_text_box().is_some() || preview.has_body_span()
            || self.model_session.has_request() || self.model_session.has_review()
        {
            return None;
        }
        let saved = current.store.load_direct_group_focus().ok()?.value()?;
        drop(binding);
        let (tab, workspace, source) = self.mixed_restore_frame_scope(preview)?;
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        if Some(frame.tab) != tab || frame.version != preview.document_version() || workspace != binding.workspace {
            return None;
        }
        let fingerprint = binding.store.cell_fingerprint_for_content(source.content).ok()?;
        let point = saved.point(fingerprint, source.generation)?;
        let GroupTextHit::Direct(hit) = preview.group_text_hit(point.0, point.1)? else { return None; };
        let root_selected = saved.selects_root();
        let bounds = if root_selected { hit.root_bounds? } else { hit.bounds };
        if DirectGroupFocus::capture(fingerprint, source.generation, point, &hit, root_selected)? != saved
            || !frame.keeps_direct_group_visible(frame, preview, bounds)
        {
            return None;
        }
        Some(GroupTextHighlight { frame, point, hit: GroupTextHit::Direct(hit), root_selected })
    }

    pub(super) fn document_file_session(&self) -> DocumentFileSession<'_> {
        DocumentFileSession {
            preview: &self.preview,
            view: &self.view,
            startup_view: &self.startup_view,
            profile: &self.view_profile,
            binding: &self.document_view,
            tab: self.active_document_tab(),
        }
    }

    pub(super) fn capture_password_copy(&self) -> std::result::Result<PasswordCopyCapture, FileError> {
        let tsf = self.tsf.try_borrow().map_err(|_| FileError::ExternalChange)?;
        if tsf.as_ref().is_some_and(|tsf| tsf.lock_is_active() || !tsf.document_change_ready()) {
            return Err(FileError::ExternalChange);
        }
        let preview = self.preview.borrow();
        Ok(PasswordCopyCapture {
            tab: self.active_document_tab(),
            tab_generation: self.manual_model_tab_epoch.get(),
            owner: preview.story_view_owner(),
            version: preview.document_version(),
            format: preview.preferred_format(),
            source: preview.view_source()?,
            composition: tsf.as_ref().map(|tsf| tsf.composition_generation()),
        })
    }

    pub(super) fn password_copy_capture_is_current(&self, before: &PasswordCopyCapture) -> bool {
        self.capture_password_copy().is_ok_and(|current| before.tab == current.tab
            && before.tab_generation == current.tab_generation
            && Arc::ptr_eq(&before.owner, &current.owner)
            && before.version == current.version
            && before.format == current.format
            && before.source == current.source
            && before.composition == current.composition)
    }

    pub(super) fn save_password_copy(&self, hwnd: HWND) {
        let before = match self.capture_password_copy() {
            Ok(before) => before,
            Err(FileError::NoFileBinding | FileError::FormatMismatch) => {
                return show_file_error(hwnd, "암호 사본을 만들려면 저장된 HWP 또는 HWPX 문서를 여세요.");
            }
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let [password, confirmation] = match crate::model_dialog::collect_copy_password(hwnd) {
            Ok(Some(passwords)) => passwords,
            Ok(None) => return,
            Err(_) => return show_file_error(hwnd, "암호 입력 대화상자를 열거나 입력을 확인할 수 없습니다."),
        };
        let changed = "암호 사본 저장 중 문서, 탭 또는 입력 상태가 변경되었습니다. 다시 시도하세요.";
        if !self.password_copy_capture_is_current(&before) {
            return show_file_error(hwnd, changed);
        }
        let target = match file_dialog::save_password_copy(hwnd, before.format) {
            Ok(Some(target)) => target,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if !self.password_copy_capture_is_current(&before) {
            return show_file_error(hwnd, changed);
        }
        let result = self.document_file_session().publish_password_copy(&target, password.as_slice(), confirmation.as_slice());
        drop((password, confirmation));
        match result {
            Ok(()) => self.set_notice(hwnd, "별도 암호 사본을 저장했습니다."),
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }

    pub(super) fn edit_protected_file_copy(
        &self, hwnd: HWND, selected: jueony_editor_native::ProtectedFileOpen,
        password: zeroize::Zeroizing<Vec<u8>>,
    ) {
        let mut edit = match selected.authenticate_for_copy(&password) {
            Ok(edit) => edit,
            Err(FileError::Document(DocumentError::ProtectedDocument)) => {
                drop(password);
                return show_file_error(hwnd, "암호를 확인할 수 없거나 보호 문서가 손상되었습니다.");
            }
            Err(FileError::ExternalChange) => {
                drop(password);
                return show_file_error(hwnd, "선택한 보호 문서가 변경되었습니다. 원본을 다시 선택하세요.");
            }
            Err(error) => {
                drop(password);
                return show_file_error(hwnd, file_error_message(error));
            }
        };
        let replacement = match crate::model_dialog::collect_protected_replacement(hwnd) {
            Ok(Some(values)) => values,
            Ok(None) => return,
            Err(_) => {
                drop(password);
                return show_file_error(hwnd, "사본 편집 입력 창을 열 수 없습니다.");
            }
        };
        let save_original = replacement.save_original;
        let revision = edit.replace_unique_first_paragraph_text(
            edit.revision(), replacement.text[0].as_str(), replacement.text[1].as_str(),
        );
        drop(replacement);
        let revision = match revision {
            Ok(revision) => revision,
            Err(error) => {
                drop(password);
                return show_file_error(hwnd, match error {
                    FileError::Document(DocumentError::InvalidRange) =>
                        "바꿀 원문이 첫 본문 문단에 정확히 한 번 나오는지 확인하세요.",
                    FileError::ExternalChange =>
                        "선택한 보호 문서가 변경되었습니다. 원본을 다시 선택하세요.",
                    _ => file_error_message(error),
                });
            }
        };
        if save_original {
            drop(password);
            self.confirm_protected_original_save(hwnd, &mut edit, revision);
            return;
        }
        let target = match file_dialog::save_password_copy(hwnd, edit.format()) {
            Ok(Some(target)) => target,
            Ok(None) => return,
            Err(error) => {
                drop(password);
                return show_file_error(hwnd, &error.to_string());
            }
        };
        let result = self.document_file_session().publish_new_copy(&target, |target| {
            edit.save_new_copy(revision, target.to_owned(), &password).map(|_| ())
        });
        drop(password);
        drop(edit);
        match result {
            Ok(()) => self.set_notice(hwnd, "편집한 별도 암호 사본을 저장했습니다."),
            Err(FileError::ExternalChange) =>
                show_file_error(hwnd, "선택한 보호 문서가 변경되었습니다. 원본을 다시 선택하세요."),
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }

    fn confirm_protected_original_save(
        &self, hwnd: HWND, edit: &mut jueony_editor_native::ProtectedCopyEditSession, revision: u64,
    ) {
        let original = edit.original_path().to_owned();
        let Some(display_path) = original.to_str() else {
            return show_file_error(hwnd, "보호 원본의 정확한 경로를 표시할 수 없습니다.");
        };
        let approval = match self.document_file_session().authorize_protected_original(&original) {
            Ok(prepared) => prepared,
            Err(error) => return show_file_error(hwnd, protected_original_error(error)),
        };
        let message: Vec<_> = format!("다음 보호 원본에 변경을 저장하시겠습니까? 기존 암호를 유지합니다.\n\n{display_path}")
            .encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("보호 원본 저장 확인"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) } != IDYES {
            return;
        }
        let password = match crate::model_dialog::reenter_protected_password(hwnd) {
            Ok(Some(password)) => password,
            Ok(None) => return,
            Err(_) => return show_file_error(hwnd, "보호 원본의 암호 재입력 창을 열 수 없습니다."),
        };
        let result = self.document_file_session().write_authorized_protected_original(&original, approval, || {
            edit.save_original(revision, &password)
        });
        drop(password);
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        let result = if result.is_ok() && PROTECTED_ORIGINAL_UNVERIFIED_RESPONSE.replace(false) {
            // The real post-commit readback failure is exercised in the file-port test.
            Err(FileError::OutcomeUnknown)
        } else {
            result
        };
        match result {
            Ok(()) => self.set_notice(hwnd, "기존 암호를 유지하고 보호 원본을 저장했습니다."),
            Err(error) => show_file_error(hwnd, protected_original_error(error)),
        }
    }

    pub(super) fn change_protected_original_password(
        &self, hwnd: HWND, mut selected: jueony_editor_native::ProtectedFileOpen,
    ) {
        use jueony_editor_native::PasswordChangeError;
        let original = selected.original_path().to_owned();
        let Some(display_path) = original.to_str() else {
            return show_file_error(hwnd, "보호 원본의 정확한 경로를 표시할 수 없습니다.");
        };
        let approval = match self.document_file_session().authorize_protected_original(&original) {
            Ok(approval) => approval,
            Err(error) => return show_file_error(hwnd, protected_original_error(error)),
        };
        let prompt: Vec<_> = format!("다음 보호 원본의 암호를 변경하시겠습니까?\n\n{display_path}")
            .encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("보호 원본 암호 변경 확인"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) } != IDYES {
            return;
        }
        let old = match crate::model_dialog::collect_current_password(hwnd) {
            Ok(Some(password)) => password,
            Ok(None) => return,
            Err(_) => return show_file_error(hwnd, "현재 암호 확인 창을 열 수 없습니다."),
        };
        if let Err(error) = selected.verify_current_password(&old) {
            drop(old);
            return show_file_error(hwnd, protected_original_error(error));
        }
        let [new, confirmation] = match crate::model_dialog::collect_updated_password(hwnd) {
            Ok(Some(passwords)) => passwords,
            Ok(None) => return,
            Err(_) => {
                drop(old);
                return show_file_error(hwnd, "새 암호 입력 창을 열 수 없습니다.");
            }
        };
        let mut password_error = None;
        let result = self.document_file_session().write_authorized_protected_original(&original, approval, || {
            match selected.change_password(&old, &new, &confirmation) {
                Err(PasswordChangeError::File(error)) => Err(error),
                Err(error) => {
                    password_error = Some(error);
                    Ok(())
                }
                Ok(()) => Ok(()),
            }
        });
        drop((old, new, confirmation));
        match (result, password_error) {
            (Err(FileError::Document(DocumentError::ContentLoss)), _) =>
                show_file_error(hwnd, "문서 내용의 보존을 확인할 수 없어 암호 변경을 중단했습니다."),
            (Err(error), _) => show_file_error(hwnd, protected_original_error(error)),
            (Ok(()), Some(PasswordChangeError::InvalidNewPassword)) =>
                show_file_error(hwnd, "현재 암호와 다른 새 암호를 입력하세요."),
            (Ok(()), Some(PasswordChangeError::InvalidConfirmation)) =>
                show_file_error(hwnd, "새 암호와 확인 입력이 일치해야 합니다."),
            (Ok(()), Some(PasswordChangeError::File(error))) =>
                show_file_error(hwnd, protected_original_error(error)),
            (Ok(()), None) => self.set_notice(hwnd, "보호 원본의 암호를 변경했습니다."),
        }
    }

    pub(super) fn save_unprotected_copy(
        &self, hwnd: HWND, selected: jueony_editor_native::ProtectedFileOpen,
    ) {
        let policy = self.document_file_session();
        let scope = match policy.unprotected_copy_workspace() {
            Ok(scope) => scope,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let destination = match file_dialog::save_unprotected_copy(hwnd, selected.format()) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let copy = match canonical_copy_destination(&destination)
            .and_then(|destination| selected.prepare_unprotected_copy(destination))
        {
            Ok(copy) => copy,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let (Some(source), Some(target)) = (copy.source_path().to_str(), copy.destination_path().to_str()) else {
            return show_file_error(hwnd, "원본과 사본의 정확한 경로를 표시할 수 없습니다.");
        };
        let prompt: Vec<_> = format!(
            "새 사본에 암호가 설정되지 않습니다. 이 경로에 저장하시겠습니까?\n\n원본: {source}\n사본: {target}",
        ).encode_utf16().chain([0]).collect();
        if unsafe { MessageBoxW(Some(hwnd), PCWSTR(prompt.as_ptr()), w!("암호 없는 별도 사본 확인"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) } != IDYES
        {
            return;
        }
        let password = match crate::model_dialog::collect_current_password(hwnd) {
            Ok(Some(password)) => password,
            Ok(None) => return,
            Err(_) => return show_file_error(hwnd, "현재 암호 확인 창을 열 수 없습니다."),
        };
        let _workspace_guard = match policy.guard_unprotected_copy_workspace(scope) {
            Ok(guard) => guard,
            Err(_) => {
                drop(password);
                return show_file_error(hwnd, "사본 승인 중 업무 상태가 변경되었습니다. 다시 시도하세요.");
            }
        };
        let destination = copy.destination_path().to_owned();
        if destination.symlink_metadata().is_ok() {
            drop(password);
            drop(_workspace_guard);
            return show_file_error(hwnd, file_error_message(FileError::TargetExists));
        }
        let copy = Cell::new(Some(copy));
        let result = policy.publish_new_copy(&destination, |authorized_path| {
            if canonical_copy_destination(authorized_path)? != destination {
                return Err(FileError::InvalidTarget);
            }
            copy.take().ok_or(FileError::InvalidTarget)?.publish_approved(&password).map(|_| ())
        });
        drop(password);
        drop(_workspace_guard);
        match result {
            Ok(()) => self.set_notice(hwnd, "암호 없는 별도 사본을 저장했습니다."),
            Err(FileError::ExternalChange) =>
                show_file_error(hwnd, "선택한 보호 문서가 변경되었습니다. 원본을 다시 선택하세요."),
            Err(FileError::OutcomeUnknown) =>
                show_file_error(hwnd, "사본의 저장 결과를 확인할 수 없습니다. 선택한 사본 경로를 다시 확인하세요."),
            Err(error) => show_file_error(hwnd, protected_original_error(error)),
        }
    }

    pub(super) fn open_text_box_view(&self, owner: BodyObjectAddress, text: &str) -> Option<OpenTextBoxView> {
        self.open_text_box_selection(false, owner, text)
    }

    pub(super) fn open_text_box_selection(&self, two_paragraphs: bool, owner: BodyObjectAddress, text: &str) -> Option<OpenTextBoxView> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        let fingerprint = binding.story_fingerprint(&self.preview.borrow())?;
        let snapshot = binding.store.load_text_box_selection(two_paragraphs).ok()?;
        let range = snapshot.selection.and_then(|saved| saved.restore(fingerprint, owner, text));
        Some(OpenTextBoxView { fingerprint, snapshot, range })
    }

    pub(super) fn persist_text_box_view(
        &self, opened: OpenTextBoxView, owner: BodyObjectAddress, text: &str, range: (usize, usize),
    ) {
        self.persist_text_box_selection(false, opened, owner, text, range);
    }

    pub(super) fn persist_text_box_selection(
        &self, two_paragraphs: bool, opened: OpenTextBoxView, owner: BodyObjectAddress, text: &str, range: (usize, usize),
    ) {
        let binding = self.document_view.borrow();
        let Some(binding) = binding.as_ref() else { return };
        if binding.story_fingerprint(&self.preview.borrow()) != Some(opened.fingerprint) {
            return;
        }
        let Some(selection) = TextBoxView::capture(opened.fingerprint, owner, text, range) else { return };
        let _ = binding.store.save_text_box_selection(two_paragraphs, &opened.snapshot, selection);
    }

    pub(super) fn text_box_read_context_menu(&self, hwnd: HWND, input: WPARAM, position: LPARAM) -> bool {
        if input.0 != hwnd.0 as usize || self.file_prompt.get() || !self.canvas_context_ready(hwnd) {
            return false;
        }
        let target = || {
            let preview = self.preview.try_borrow().ok()?;
            let (capture, _) = preview.selected_text_box_paragraphs()?;
            let page = preview.page()?;
            let bounds = page.text_boxes.iter().find(|item| item.owner == capture.owner())?.bounds;
            Some((page.index, capture, bounds))
        };
        let Some((page, capture, bounds)) = target() else { return false; };
        let point = if position.0 == -1 {
            let Ok(preview) = self.preview.try_borrow() else { return false; };
            let Some(size) = self.document_client_size(hwnd) else { return false; };
            let scale = dpi(hwnd);
            let tabs = self.tab_height.get();
            let Some(viewport) = viewport_in_screen(hwnd, size, scale, self.document_client_left(hwnd)) else { return false; };
            let Some(height) = size.height.checked_sub(tabs) else { return false; };
            let center = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
            let Some(point) = ClientPoint::visible_page_point((size.width, height), scale, self.view.get(), preview.sheet(), center)
                else { return false; };
            let Some(x) = viewport.left.checked_add(point.x) else { return false; };
            let Some(y) = i32::try_from(tabs).ok().and_then(|tabs| viewport.top.checked_add(tabs))
                .and_then(|top| top.checked_add(point.y)) else { return false; };
            POINT { x, y }
        } else {
            let Some(point) = self.canvas_context_anchor(hwnd, input, position) else { return false; };
            let Ok(preview) = self.preview.try_borrow() else { return false; };
            let Some((x, y)) = self.canvas_context_page_point(hwnd, point, &preview) else { return false; };
            if !(bounds.x..bounds.x + bounds.width).contains(&x) || !(bounds.y..bounds.y + bounds.height).contains(&y) {
                return false;
            }
            point
        };
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        self.file_prompt.set(true);
        let choice = super::window_equation_context::choose_canvas_context_action(
            hwnd, point, MenuCommand::ViewTextBoxParagraphs, w!("글상자 문단 보기…"),
        );
        self.end_file_prompt(hwnd);
        match choice {
            Ok(true) if self.canvas_context_ready(hwnd) && self.active_document_tab() == tab
                && self.manual_model_tab_epoch.get() == epoch
                && target().is_some_and(|current| current == (page, capture, bounds)) =>
            {
                self.view_text_box_paragraphs(hwnd);
            }
            Ok(true) => self.set_notice(hwnd, "메뉴를 연 뒤 글상자나 문서 위치가 바뀌었습니다."),
            Ok(false) => (),
            Err(_) => self.set_notice(hwnd, "글상자 문맥 메뉴를 열 수 없습니다."),
        }
        true
    }

    pub(super) fn view_text_box_paragraphs(&self, hwnd: HWND) {
        if !self.text_view_allowed(hwnd) || self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let group_is_selected = self.group_text_highlight.borrow().is_some();
        if group_is_selected {
            return self.view_group_text_box(hwnd);
        }
        if self.view_cell_text_box(hwnd) {
            return;
        }
        if self.view_deep_group_text_box(hwnd) {
            return;
        }
        let Some((capture, text)) = self.preview.borrow().selected_text_box_paragraphs() else {
            return self.set_notice(hwnd, "평문 두 문단에서 여덟 문단까지 있는 본문 글상자를 선택하세요.");
        };
        let tab = self.active_document_tab();
        let owner = self.preview.borrow().story_view_owner();
        let opened = self.open_text_box_selection(true, capture.owner(), &text);
        let initial = opened.as_ref().and_then(|value| value.range);
        self.file_prompt.set(true);
        let result = crate::story_dialog::view_text_box_paragraph_selection(hwnd, &text, initial);
        self.file_prompt.set(false);
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let preview = self.preview.borrow();
        let address = capture.owner();
        if tab != self.active_document_tab() || !Arc::ptr_eq(&owner, &preview.story_view_owner())
            || !preview.selected_text_box_paragraphs()
                .is_some_and(|(current, displayed)| current == capture && displayed == text)
        {
            return;
        }
        drop(preview);
        if let Some(opened) = opened {
            self.persist_text_box_selection(true, opened, address, &text, range);
        }
    }

    fn view_group_text_box(&self, hwnd: HWND) {
        let nested = self.selected_nested_group_text_box_view(hwnd, &self.preview.borrow());
        if let Some(text) = nested {
            use jueony_editor_native::view_preferences::text_box_view::NestedGroupTextBoxView;
            let Some(selected) = self.current_group_text_box_highlight(hwnd, &self.preview.borrow()) else { return };
            let GroupTextHit::Nested(hit) = &selected.hit else { return };
            let scope = self.verified_story_view_source();
            let opened = scope.as_ref().and_then(|(_, source, fingerprint)| {
                let binding = self.document_view.borrow();
                let snapshot = binding.as_ref()?.store.load_nested_group_text_box_view().ok()?;
                let range = snapshot.value().and_then(|saved|
                    saved.restore(*fingerprint, source.generation, selected.frame.page, hit, &text));
                Some((snapshot, range))
            });
            self.clear_group_text_highlight();
            invalidate(hwnd);
            self.file_prompt.set(true);
            let result = crate::story_dialog::inspect_nested_group_text_box(hwnd, &text,
                opened.as_ref().and_then(|(_, range)| *range));
            self.file_prompt.set(false);
            restore_story_owner_focus(hwnd);
            let range = match result {
                Ok(Some(range)) => range,
                Ok(None) => return,
                Err(error) => return self.set_notice(hwnd, error.to_string()),
            };
            let (Some((_, source, fingerprint)), Some((snapshot, _))) = (&scope, opened) else { return };
            let preview = self.preview.borrow();
            let same_frame = self.current_group_frame(hwnd, &preview) == Some(selected.frame)
                && preview.nested_group_text_view(selected.point.0, selected.point.1)
                    .is_some_and(|(current, displayed)| &current == hit && displayed == text);
            drop(preview);
            if same_frame && self.verified_story_view_source() == scope
                && let Some(selection) = NestedGroupTextBoxView::capture(
                    *fingerprint, source.generation, selected.frame.page, hit, &text, range)
                && let Some(binding) = self.document_view.borrow().as_ref()
            {
                let _ = binding.store.save_nested_group_text_box_view(&snapshot, selection);
            }
            return;
        }
        let Some((selected, hit, text)) = self.selected_group_text_box_view(hwnd, &self.preview.borrow()) else {
            return self.set_notice(hwnd, "한 줄의 평문이 보이는 그룹 글상자를 선택하세요.");
        };
        let scope = self.verified_story_view_source();
        let opened = scope.as_ref().and_then(|(_, source, fingerprint)| {
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_group_text_box_view().ok()?;
            let range = snapshot.value().and_then(|saved| {
                saved.restore(*fingerprint, source.generation, selected.frame.page, &hit, &text)
            });
            Some((snapshot, range))
        });
        self.clear_group_text_highlight();
        invalidate(hwnd);
        self.file_prompt.set(true);
        let result = crate::story_dialog::inspect_group_text_box(hwnd, &text, opened.as_ref().and_then(|(_, range)| *range));
        self.file_prompt.set(false);
        restore_story_owner_focus(hwnd);
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let (Some((_, source, fingerprint)), Some((snapshot, _))) = (&scope, opened) else { return; };
        let preview = self.preview.borrow();
        let same_frame = self.current_group_frame(hwnd, &preview) == Some(selected.frame)
            && preview.direct_group_text_view(selected.point.0, selected.point.1)
                .is_some_and(|(current, displayed)| current == hit && displayed == text);
        drop(preview);
        if !same_frame || self.verified_story_view_source() != scope {
            return;
        }
        if let Some(selection) = GroupTextBoxView::capture(*fingerprint, source.generation, selected.frame.page, &hit, &text, range) {
            if let Some(binding) = self.document_view.borrow().as_ref() {
                let _ = binding.store.save_group_text_box_view(&snapshot, selection);
            }
        }
    }

    fn cell_endnote_read_workspace(&self) -> Option<WorkspaceStore> {
        let profile = self.view_profile.borrow();
        crate::workspace_session::WorkspaceSession::existing_store(profile.as_ref()?)
    }

    fn cell_endnote_read_request(&self, preview: &Preview, workspace: &WorkspaceStore) -> Option<CellEndnoteReadRequest> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        if workspace.state().active_workspace() != Some(binding.workspace) {
            return None;
        }
        let page = preview.page()?;
        if page.index != 0 || page.table_cells.is_empty() {
            return None;
        }
        if preview.has_unsaved_changes() || preview.file_path() != Some(binding.source.as_path()) {
            return None;
        }
        let source = preview.verified_view_source().ok()?;
        if source.path != binding.canonical {
            return None;
        }
        Some(CellEndnoteReadRequest {
            expected: None,
            tab: self.active_document_tab()?, version: preview.text_snapshot().ok()?.version,
            page: page.index, workspace: binding.workspace, workspace_revision: workspace.state().revision(),
            generation: source.generation,
            fingerprint: binding.store.cell_fingerprint_for_content(source.content).ok()?,
        })
    }

    pub(super) fn arm_cell_endnote_read(&self, hwnd: HWND) {
        let request = self.cell_endnote_read_workspace().and_then(|workspace| {
            let preview = self.preview.borrow();
            self.cell_endnote_read_request(&preview, &workspace)
        });
        let armed = request.is_some();
        self.cell_endnote_read.replace(request);
        self.set_notice(hwnd, if armed { "미주를 읽을 표 셀을 클릭하세요." }
            else { "현재 업무에서 저장된 표 문서를 열어 주세요." });
    }

    fn load_cell_endnote_selection(&self) -> Option<CellEndnoteSelectionSnapshot> {
        self.document_view.borrow().as_ref()?.store.load_cell_endnote_selection().ok()
    }

    fn persist_cell_endnote_selection(
        &self, request: &CellEndnoteReadRequest, snapshot: Option<&CellEndnoteSelectionSnapshot>,
        source: jueony_editor_native::DirectCellEndnoteText<'_>, range: (usize, usize),
    ) -> bool {
        snapshot.zip(CellEndnoteSelection::capture(request.fingerprint, request.generation, source, range))
            .is_some_and(|(snapshot, selection)| self.document_view.borrow().as_ref().is_some_and(|binding| {
                binding.store.save_cell_endnote_selection(snapshot, selection).is_ok()
            }))
    }

    fn save_cell_endnote_as(
        &self, hwnd: HWND, dialog: HWND, owner: &CellEndnoteReadRequest,
        current_owner: impl Fn() -> Option<CellEndnoteReadRequest>,
    ) -> std::result::Result<Option<CellEndnoteReadRequest>, String> {
        const STALE: &str = "표 셀 미주 또는 원본이 바뀌었습니다. 문서를 다시 확인하세요.";
        if current_owner().as_ref() != Some(owner) {
            return Err(STALE.into());
        }
        let format = self.preview.borrow().preferred_format();
        let selected = file_dialog::save_cell_endnote_document(dialog, format).map_err(|error| error.to_string())?;
        if current_owner().as_ref() != Some(owner) {
            return Err(STALE.into());
        }
        let Some(path) = selected else { return Ok(None) };
        self.document_file_session().save(Some(path)).map_err(|error| file_error_message(error).to_owned())?;
        self.refresh_file_view(hwnd);
        self.record_recent_document(hwnd);
        current_owner().filter(|current| {
            current.tab == owner.tab && current.version == owner.version && current.page == owner.page
                && current.workspace == owner.workspace && current.workspace_revision == owner.workspace_revision
                && current.generation != owner.generation
        }).map(Some).ok_or_else(|| "문서를 저장했지만 새 파일에서 미주 선택 범위를 확인할 수 없습니다.".into())
    }

    /// Returns false when the armed request no longer owns the active workspace, tab, or document version.
    pub(super) fn read_cell_endnote_at(&self, hwnd: HWND, at: LPARAM, mut request: CellEndnoteReadRequest) -> bool {
        let expected = request.expected.take();
        let mut stale_owner = false;
        let value = self.update_pointer(hwnd, at, |preview, x, y| {
            let workspace = self.cell_endnote_read_workspace();
            stale_owner = self.active_document_tab() != Some(request.tab)
                || preview.document_version() != request.version
                || workspace.as_ref().and_then(|store| store.state().active_workspace())
                    .is_some_and(|active| active != request.workspace);
            if stale_owner || workspace.as_ref()
                .and_then(|store| self.cell_endnote_read_request(preview, store)).as_ref() != Some(&request)
            {
                return None;
            }
            if let Some(expected) = expected {
                return preview.read_cell_endnote_at(x, y, expected).map(|source| Ok((expected, x, y, source)));
            }
            preview.cell_endnote_read_cell(x, y).map(Err)
        });
        if stale_owner {
            return false;
        }
        let value = match value {
            Some(Err(cell)) => {
                request.expected = Some(cell);
                self.cell_endnote_read.replace(Some(request));
                self.set_notice(hwnd, "선택한 셀의 미주 본문을 클릭하세요.");
                return true;
            }
            Some(Ok(text)) => Some(text),
            None => None,
        };
        let Some((expected, x, y, (address, text))) = value else {
            self.set_notice(hwnd, "현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다.");
            return true;
        };
        let source = jueony_editor_native::DirectCellEndnoteText { address, text: &text };
        let snapshot = self.load_cell_endnote_selection();
        let initial = snapshot.as_ref().and_then(|snapshot| snapshot.value())
            .and_then(|saved| saved.restore(request.fingerprint, request.generation, source));
        let current_owner = || {
            let preview = self.preview.borrow();
            let workspace = self.cell_endnote_read_workspace()?;
            let current = self.cell_endnote_read_request(&preview, &workspace)?;
            preview.read_cell_endnote_at(x, y, expected).is_some_and(|(owner, displayed)| {
                owner == address && displayed == text
            }).then_some(current)
        };
        let context = RefCell::new((request, snapshot));
        let save_as = |dialog, range: (usize, usize)| {
            let Ok(mut context) = context.try_borrow_mut() else { return String::new() };
            if !source.contains_selection(range.0, range.1) {
                return "표 셀 미주의 선택 범위를 확인할 수 없습니다.".into();
            }
            match self.save_cell_endnote_as(hwnd, dialog, &context.0, &current_owner) {
                Ok(Some(saved)) => {
                    context.0 = saved;
                    let snapshot = self.load_cell_endnote_selection();
                    let stored = self.persist_cell_endnote_selection(&context.0, snapshot.as_ref(), source, range);
                    context.1 = if stored { self.load_cell_endnote_selection() } else { snapshot };
                    if stored { "다른 이름으로 저장하고 미주 선택 범위를 기억했습니다.".into() }
                    else { "문서를 저장했지만 미주 선택 범위를 저장할 수 없습니다.".into() }
                }
                Ok(None) => "다른 이름으로 저장을 취소했습니다.".into(),
                Err(message) => message,
            }
        };
        self.file_prompt.set(true);
        let result = crate::story_dialog::confirm_cell_endnote_selection(hwnd, &text, initial, &save_as);
        self.file_prompt.set(false);
        restore_story_owner_focus(hwnd);
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return true,
            Err(_) => {
                self.set_notice(hwnd, "표 셀 미주 읽기 창을 열 수 없습니다.");
                return true;
            }
        };
        let (request, snapshot) = context.into_inner();
        if !source.contains_selection(range.0, range.1) || current_owner().as_ref() != Some(&request) {
            return true;
        }
        let stored = self.persist_cell_endnote_selection(&request, snapshot.as_ref(), source, range);
        self.set_notice(hwnd, if stored { "표 셀 미주 선택 범위를 확인했습니다." }
            else { "표 셀 미주 선택 범위를 저장할 수 없습니다." });
        true
    }

    pub(super) fn open_body_note_view(&self, version: DocumentVersion, address: BodyNoteAddress) -> Option<OpenBodyNoteView> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        let preview = self.preview.borrow();
        let (fingerprint, generation) = self.cell_input_field_source(binding, &preview)?;
        preview.capture_body_note_view(fingerprint, version, address, (0, 0))?;
        let snapshot = binding.store.load_body_note_view_for(address).ok()?;
        let range = snapshot.value().and_then(|stored| {
            let stored = if address.kind == BodyNoteKind::Endnote { stored.for_generation(generation)? } else { stored };
            preview.restore_body_note_view(stored, fingerprint, version, address)
        });
        Some(OpenBodyNoteView { owner: preview.story_view_owner(), fingerprint, generation, snapshot, range })
    }

    pub(super) fn persist_body_note_view(
        &self, opened: OpenBodyNoteView, version: DocumentVersion, address: BodyNoteAddress, range: (usize, usize),
    ) {
        let binding = self.document_view.borrow();
        let Some(binding) = binding.as_ref() else { return };
        let preview = self.preview.borrow();
        if !Arc::ptr_eq(&opened.owner, &preview.story_view_owner())
            || self.cell_input_field_source(binding, &preview) != Some((opened.fingerprint, opened.generation))
        {
            return;
        }
        let Some(selection) = preview.capture_body_note_view(opened.fingerprint, version, address, range) else { return };
        let selection = if address.kind == BodyNoteKind::Endnote {
            selection.bind_generation(opened.generation)
        } else { selection };
        let _ = binding.store.save_body_note_view_for(address, &opened.snapshot, selection);
    }

    pub(super) fn open_input_field_view(&self, version: DocumentVersion, field: &BodyField) -> Option<OpenInputFieldView> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        let preview = self.preview.borrow();
        let (fingerprint, generation) = binding.bound_story_fingerprint(&preview)?;
        preview.capture_input_field_view(fingerprint, version, field, (0, 0))?;
        let snapshot = binding.store.load_input_field_view().ok()?;
        let range = snapshot.value().and_then(|stored| preview.restore_input_field_view(stored, fingerprint, generation, version, field));
        Some(OpenInputFieldView { owner: preview.story_view_owner(), fingerprint, generation, snapshot, range })
    }

    pub(super) fn open_cell_input_field_view(&self, focus: &CellInputFieldFocus) -> Option<OpenCellInputFieldView> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        let preview = self.preview.borrow();
        let (fingerprint, generation) = self.cell_input_field_source(binding, &preview)?;
        let field = preview.selected_cell_input_field(focus)?;
        let path = preview.cell_input_field_path()?;
        let snapshot = binding.store.load_cell_input_field_view()
            .map_err(|error| report_view_preferences_error("N016 cell input field view", "load", &error)).ok()?;
        let range = snapshot.value().and_then(|saved| saved.restore_bound(fingerprint, generation, &field, path));
        Some(OpenCellInputFieldView { owner: preview.story_view_owner(), fingerprint, generation, snapshot, range })
    }

    pub(super) fn persist_cell_input_field_view(
        &self, opened: OpenCellInputFieldView, focus: &CellInputFieldFocus, range: (usize, usize),
    ) -> std::result::Result<(), ViewPreferencesError> {
        let binding = self.document_view.borrow();
        let Some(binding) = binding.as_ref() else { return Ok(()) };
        let preview = self.preview.borrow();
        if !Arc::ptr_eq(&opened.owner, &preview.story_view_owner())
            || self.cell_input_field_source(binding, &preview) != Some((opened.fingerprint, opened.generation))
        {
            return Ok(());
        }
        let Some(field) = preview.selected_cell_input_field(focus) else { return Ok(()) };
        let Some(path) = preview.cell_input_field_path() else { return Ok(()) };
        let Some(selection) = CellInputFieldView::capture_bound(opened.fingerprint, opened.generation, &field, path, range) else {
            return Ok(());
        };
        cell_input_field_publication_result(binding.store.save_cell_input_field_view(&opened.snapshot, selection))
    }

    fn cell_input_field_source(
        &self, binding: &DocumentViewBinding, preview: &Preview,
    ) -> Option<(CellDocumentFingerprint, jueony_editor_native::view_preferences::ViewSourceGeneration)> {
        let profile = self.view_profile.borrow();
        let active = crate::workspace_session::WorkspaceSession::ensured_active_workspace(profile.as_ref()?)?;
        if active != Some(binding.workspace) || preview.has_unsaved_changes()
            || preview.file_path() != Some(binding.source.as_path())
        {
            return None;
        }
        let source = preview.verified_view_source().ok()?;
        if source.path != binding.canonical { return None; }
        Some((binding.store.cell_fingerprint_for_content(source.content).ok()?, source.generation))
    }

    pub(super) fn persist_input_field_view(
        &self, opened: OpenInputFieldView, version: DocumentVersion, field: &BodyField, range: (usize, usize),
    ) {
        let binding = self.document_view.borrow();
        let Some(binding) = binding.as_ref() else { return };
        let preview = self.preview.borrow();
        if !Arc::ptr_eq(&opened.owner, &preview.story_view_owner())
            || binding.bound_story_fingerprint(&preview) != Some((opened.fingerprint, opened.generation))
        {
            return;
        }
        let Some(selection) = preview.capture_input_field_view(opened.fingerprint, version, field, range) else { return };
        let _ = binding.store.save_input_field_view(&opened.snapshot, selection.bind_generation(opened.generation));
    }

    pub(super) fn restored_story_selection(
        &self, owner: jueony_editor_native::HeaderFooterAddress,
    ) -> Option<jueony_editor_native::view_preferences::RestoredHeaderFooterSelection> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        let preview = self.preview.borrow();
        let fingerprint = binding.story_fingerprint(&preview)?;
        preview.restore_story_view(fingerprint, binding.snapshot.story_selection()?, owner)
    }

    fn verified_story_view_source(
        &self,
    ) -> Option<(WorkspaceId, jueony_editor_native::view_preferences::VerifiedViewSource, CellDocumentFingerprint)> {
        let binding = self.document_view.borrow();
        let binding = binding.as_ref()?;
        let preview = self.preview.borrow();
        if preview.has_unsaved_changes() || preview.file_path() != Some(binding.source.as_path())
            || !self.is_active_view_workspace(binding.workspace)
        {
            return None;
        }
        let source = preview.verified_view_source().ok()?;
        if source.path != binding.canonical {
            return None;
        }
        let fingerprint = binding.store.cell_fingerprint_for_content(source.content).ok()?;
        Some((binding.workspace, source, fingerprint))
    }

    pub(super) fn view_paragraph_footnote<const PARAGRAPHS: u8>(
        &self, hwnd: HWND, version: DocumentVersion, address: BodyNoteAddress, text: &str,
    ) {
        use jueony_editor_native::{story_evidence::StoryOwner, view_preferences::footnote_view::ParagraphFootnoteSelection};

        let target = |preview: &Preview| {
            let (current, marker) = preview.body_insertion().ok()?;
            let page = preview.page()?.index;
            (current == version && marker.paragraph == address.anchor).then_some((marker, page))
        };
        let story = StoryOwner::RootFootnote(address);
        let tab = self.active_document_tab();
        let (preview_owner, marker_page, evidence) = {
            let preview = self.preview.borrow();
            (preview.story_view_owner(), target(&preview), preview.story_evidence(version, story, text))
        };
        let opened = marker_page.and_then(|(marker, page)| {
            let scope = self.verified_story_view_source()?;
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_paragraph_footnote_for::<PARAGRAPHS>(address).ok()?;
            Some((scope, snapshot, marker, page))
        });
        let initial = opened.as_ref().and_then(|((_, source, fingerprint), snapshot, marker, page)| {
            snapshot.value()?.for_evidence(evidence)?
                .restore(*fingerprint, source.generation, address, *marker, *page, text)
        });
        let result = crate::story_dialog::view_paragraph_footnote::<PARAGRAPHS>(hwnd, text, initial);

        let is_current_owner = |preview: &Preview| {
            self.active_document_tab() == tab && Arc::ptr_eq(&preview_owner, &preview.story_view_owner())
                && preview.is_current_version(version)
        };
        if !is_current_owner(&self.preview.borrow()) {
            return;
        }
        restore_story_owner_focus(hwnd);
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some((scope, snapshot, marker, page)) = opened else { return };
        let preview = self.preview.borrow();
        let same_projection = is_current_owner(&preview) && target(&preview) == Some((marker, page))
            && preview.body_note_for_edit(address.kind).ok().flatten()
                .is_some_and(|(current, owner, _)| current == version && owner == address)
            && preview.paragraph_footnote_view::<PARAGRAPHS>(version, address).ok().flatten().as_deref() == Some(text)
            && preview.story_evidence(version, story, text) == evidence;
        drop(preview);
        if !same_projection || self.verified_story_view_source().as_ref() != Some(&scope) {
            return;
        }
        let (_, source, fingerprint) = scope;
        let Some(selection) = ParagraphFootnoteSelection::<PARAGRAPHS>::capture(
            fingerprint, source.generation, address, marker, page, text, range,
        ) else { return };
        let selection = match evidence {
            Some(evidence) => selection.bind_evidence(evidence),
            None => selection,
        };
        if let Some(binding) = self.document_view.borrow().as_ref() {
            let _ = binding.store.save_paragraph_footnote_for(&snapshot, selection);
        }
    }

    pub(super) fn view_two_paragraph_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind) -> bool {
        use jueony_editor_native::{story_evidence::StoryOwner, view_preferences::TwoParagraphStorySelection};

        let (capture, preview_owner, evidence) = {
            let preview = self.preview.borrow();
            let Some(capture) = preview.two_paragraph_header_footer(kind) else { return false };
            let evidence = preview.story_evidence(capture.0, StoryOwner::HeaderFooter(capture.2), &capture.3);
            (capture, preview.story_view_owner(), evidence)
        };
        let (version, page, address, text, styles) = &capture;
        let tab = self.active_document_tab();
        let source_scope = || self.verified_story_view_source();
        let opened = source_scope().and_then(|scope| {
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_two_paragraph_story_for(*address).ok()?;
            Some((scope, snapshot))
        });
        let initial = opened.as_ref().and_then(|((_, source, fingerprint), snapshot)| {
            snapshot.selection?.for_evidence(evidence)?
                .restore(*fingerprint, source.generation, *address, *page, text, *styles)
        });
        let title = match kind {
            HeaderFooterKind::Header => "머리말 두 문단 보기",
            HeaderFooterKind::Footer => "꼬리말 두 문단 보기",
        };
        // The existing EditStory command owns the file prompt guard.
        let result = crate::story_dialog::view_two_paragraph_header_footer(hwnd, title, text, initial);
        if tab == self.active_document_tab() && Arc::ptr_eq(&preview_owner, &self.preview.borrow().story_view_owner()) {
            restore_story_owner_focus(hwnd);
        }
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return true,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        let Some((opened_scope, snapshot)) = opened else { return true };
        let preview = self.preview.borrow();
        let same_projection = tab == self.active_document_tab()
            && Arc::ptr_eq(&preview_owner, &preview.story_view_owner())
            && preview.two_paragraph_header_footer(kind).as_ref() == Some(&capture)
            && preview.story_evidence(*version, StoryOwner::HeaderFooter(*address), text) == evidence;
        drop(preview);
        if !same_projection || source_scope().as_ref() != Some(&opened_scope) {
            return true;
        }
        let (_, source, fingerprint) = opened_scope;
        if let Some(selection) = TwoParagraphStorySelection::capture(
            fingerprint, source.generation, *address, *page, text, *styles, range,
        ) {
            let selection = match evidence {
                Some(evidence) => selection.bind_evidence(evidence),
                None => selection,
            };
            if let Some(binding) = self.document_view.borrow().as_ref() {
                let _ = binding.store.save_two_paragraph_story_for(&snapshot, selection);
            }
        }
        true
    }

    /// Opens a three- or four-paragraph header or footer read-only and keeps
    /// the confirmed selection for the same owner, page, text and formats.
    pub(super) fn view_paragraph_header_footer(&self, hwnd: HWND, kind: HeaderFooterKind) -> bool {
        use jueony_editor_native::{story_evidence::StoryOwner, view_preferences::ParagraphStorySelection};

        let (capture, preview_owner, evidence) = {
            let preview = self.preview.borrow();
            let Some(capture) = preview.paragraph_header_footer(kind) else { return false };
            let evidence = preview.story_evidence(capture.0, StoryOwner::HeaderFooter(capture.2), &capture.3);
            (capture, preview.story_view_owner(), evidence)
        };
        let (version, page, address, text, styles) = &capture;
        let tab = self.active_document_tab();
        let source_scope = || self.verified_story_view_source();
        let opened = source_scope().and_then(|scope| {
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_paragraph_story(*address).ok()?;
            Some((scope, snapshot))
        });
        let initial = opened.as_ref().and_then(|((_, source, fingerprint), snapshot)| {
            snapshot.value()?.restore(*fingerprint, source.generation, *address, *page, text, styles, evidence)
        });
        let paragraphs = match (kind, styles.len()) {
            (HeaderFooterKind::Header, 3) => "머리말 세 문단 보기",
            (HeaderFooterKind::Header, 4) => "머리말 네 문단 보기",
            (HeaderFooterKind::Header, _) => "머리말 여러 문단 보기",
            (HeaderFooterKind::Footer, 3) => "꼬리말 세 문단 보기",
            (HeaderFooterKind::Footer, 4) => "꼬리말 네 문단 보기",
            (HeaderFooterKind::Footer, _) => "꼬리말 여러 문단 보기",
        };
        // The existing EditStory command owns the file prompt guard.
        let result = crate::story_dialog::view_paragraph_header_footer(hwnd, paragraphs, text, styles, initial);
        let same_owner = |preview: &Preview| {
            tab == self.active_document_tab() && Arc::ptr_eq(&preview_owner, &preview.story_view_owner())
        };
        if same_owner(&self.preview.borrow()) {
            restore_story_owner_focus(hwnd);
        }
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return true,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        let Some((opened_scope, snapshot)) = opened else { return true };
        let preview = self.preview.borrow();
        let same_projection = same_owner(&preview)
            && preview.paragraph_header_footer(kind).as_ref() == Some(&capture)
            && preview.story_evidence(*version, StoryOwner::HeaderFooter(*address), text) == evidence;
        drop(preview);
        if !same_projection || source_scope().as_ref() != Some(&opened_scope) {
            return true;
        }
        let (_, source, fingerprint) = opened_scope;
        if let Some(selection) = ParagraphStorySelection::capture(
            fingerprint, source.generation, *address, *page, text, styles, range,
        ) {
            let selection = match evidence {
                Some(evidence) => selection.bind_evidence(evidence),
                None => selection,
            };
            if let Some(binding) = self.document_view.borrow().as_ref() {
                let _ = binding.store.save_paragraph_story(&snapshot, selection);
            }
        }
        true
    }

    /// Opens a footnote of a direct table cell on the current page read-only
    /// (the one in the caret's cell, or the page's only cell footnote) and
    /// keeps the confirmed selection for that cell owner, page, drawn number,
    /// text and paragraph formats.
    pub(super) fn view_cell_footnote(&self, hwnd: HWND) {
        if self.edit_note_here(hwnd, Some(jueony_editor_native::note_editing::BodyNoteKind::Footnote)) {
            return;
        }
        self.open_cell_footnote(hwnd, false);
    }

    /// Opens the cell footnote after the one this window last opened in the
    /// same cell, wrapping to the cell's first; without one, as `view_cell_footnote`.
    pub(super) fn view_next_cell_footnote(&self, hwnd: HWND) {
        let footnote = Some(jueony_editor_native::note_editing::BodyNoteKind::Footnote);
        if self.step_edited_note(hwnd, footnote, true) || self.edit_note_here(hwnd, footnote) {
            return;
        }
        self.open_cell_footnote(hwnd, true);
    }

    /// Menu entry for the footnote of the selected body text box.
    pub(super) fn view_text_box_footnote(&self, hwnd: HWND) {
        if self.edit_note_here(hwnd, Some(jueony_editor_native::note_editing::BodyNoteKind::Footnote)) {
            return;
        }
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let shown = self.show_text_box_footnote(hwnd);
        self.end_file_prompt(hwnd);
        if !shown {
            self.set_notice(hwnd, "각주가 하나 있는 글상자를 고르세요. 그 쪽의 각주는 모두 온전히 그려져야 합니다.");
        }
    }

    /// Opens the only footnote of the selected body text box read-only and
    /// keeps the confirmed selection for that text box owner, page, drawn
    /// number, text and paragraph formats. Opens nothing and returns false
    /// when no such footnote is selected. The caller owns the file prompt guard.
    pub(super) fn show_text_box_footnote(&self, hwnd: HWND) -> bool {
        use jueony_editor_native::view_preferences::footnote_view::TextBoxFootnoteSelection;

        let (capture, preview_owner) = {
            let preview = self.preview.borrow();
            (preview.text_box_footnote_view(), preview.story_view_owner())
        };
        let Some(capture) = capture else { return false };
        let (_, page, view) = &capture;
        let tab = self.active_document_tab();
        let source_scope = || self.verified_story_view_source();
        let opened = source_scope().and_then(|scope| {
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_text_box_footnote(view).ok()?;
            Some((scope, snapshot))
        });
        let initial = opened.as_ref().and_then(|((_, source, fingerprint), snapshot)| {
            snapshot.value()?.restore(*fingerprint, source.generation, *page, view)
        });
        let result = crate::story_dialog::view_text_box_footnote(hwnd, &view.text, view.style_fingerprints.len(), initial);
        let same_owner = |preview: &Preview| {
            tab == self.active_document_tab() && Arc::ptr_eq(&preview_owner, &preview.story_view_owner())
        };
        if !same_owner(&self.preview.borrow()) {
            return true;
        }
        restore_story_owner_focus(hwnd);
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return true,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return true;
            }
        };
        let Some((opened_scope, snapshot)) = opened else { return true };
        let same_projection = {
            let preview = self.preview.borrow();
            same_owner(&preview) && preview.text_box_footnote_view().as_ref() == Some(&capture)
        };
        if !same_projection || source_scope().as_ref() != Some(&opened_scope) {
            return true;
        }
        let (_, source, fingerprint) = opened_scope;
        if let Some(selection) = TextBoxFootnoteSelection::capture(fingerprint, source.generation, *page, view, range) {
            if let Some(binding) = self.document_view.borrow().as_ref() {
                let _ = binding.store.save_text_box_footnote(&snapshot, selection);
            }
        }
        true
    }

    fn open_cell_footnote(&self, hwnd: HWND, next: bool) {
        use jueony_editor_native::view_preferences::footnote_view::CellFootnoteSelection;

        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let tab = self.active_document_tab();
        let owner = hwnd.0 as isize;
        let current = CELL_FOOTNOTE_CURSOR.get().filter(|cursor| next && cursor.owner == owner && cursor.tab == tab);
        let project = |preview: &Preview| {
            let current = current
                .filter(|cursor| preview.page().is_some_and(|page| page.index == cursor.page)
                    && preview.is_current_version(cursor.version))
                .map(|cursor| (cursor.cell, cursor.control));
            if next { preview.next_cell_footnote_view(current) } else { preview.cell_footnote_view() }
        };
        let (capture, preview_owner) = {
            let preview = self.preview.borrow();
            (project(&preview), preview.story_view_owner())
        };
        // A note of a cell of a table inside a table cell (12-18) opens its box at its mark: the
        // one in the caret's nested cell first, or the page's when no direct cell note is there.
        if self.open_page_nested_cell_footnote(hwnd, true) {
            return;
        }
        let Some(capture) = capture else {
            if self.open_page_nested_cell_footnote(hwnd, false) {
                return;
            }
            return self.set_notice(hwnd, "각주가 모두 온전히 그려진 쪽에서 볼 수 있습니다. 표 셀 각주가 여럿이면 그 셀에 캐럿을 두세요.");
        };
        let (version, page, view) = &capture;
        CELL_FOOTNOTE_CURSOR.set(Some(CellFootnoteCursor {
            owner, tab, version: *version, page: *page, cell: view.cell, control: view.control,
        }));
        let source_scope = || self.verified_story_view_source();
        let opened = source_scope().and_then(|scope| {
            let binding = self.document_view.borrow();
            let snapshot = binding.as_ref()?.store.load_cell_footnote(view.cell, view.control).ok()?;
            Some((scope, snapshot))
        });
        let initial = opened.as_ref().and_then(|((_, source, fingerprint), snapshot)| {
            snapshot.value()?.restore(*fingerprint, source.generation, *page, view)
        });
        self.file_prompt.set(true);
        let result = crate::story_dialog::view_cell_footnote(hwnd, &view.text, view.style_fingerprints.len(), initial);
        self.file_prompt.set(false);
        let same_owner = |preview: &Preview| {
            tab == self.active_document_tab() && Arc::ptr_eq(&preview_owner, &preview.story_view_owner())
        };
        if !same_owner(&self.preview.borrow()) {
            return;
        }
        restore_story_owner_focus(hwnd);
        let range = match result {
            Ok(Some(range)) => range,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some((opened_scope, snapshot)) = opened else { return };
        let same_projection = {
            let preview = self.preview.borrow();
            same_owner(&preview) && project(&preview).as_ref() == Some(&capture)
        };
        if !same_projection || source_scope().as_ref() != Some(&opened_scope) {
            return;
        }
        let (_, source, fingerprint) = opened_scope;
        let Some(selection) = CellFootnoteSelection::capture(fingerprint, source.generation, *page, view, range) else {
            return;
        };
        if let Some(binding) = self.document_view.borrow().as_ref() {
            let _ = binding.store.save_cell_footnote(&snapshot, selection);
        }
    }

    pub(super) fn persist_story_selection(
        &self, owner: jueony_editor_native::HeaderFooterAddress, range: (usize, usize),
        body_return: Option<TextPosition>,
    ) {
        let mut binding = self.document_view.borrow_mut();
        let Some(binding) = binding.as_mut() else { return };
        let preview = self.preview.borrow();
        let Some(fingerprint) = binding.story_fingerprint(&preview) else { return };
        let Some(selection) = preview.capture_story_view(fingerprint, owner, range, body_return) else { return };
        let view = self.view.get();
        let state = DocumentViewState { view: view.preference(), scroll: view.saved_scroll(), selection: None };
        if let Ok(snapshot) = binding.store.save_document_story_selection(&binding.snapshot, state, selection) {
            binding.snapshot = snapshot;
        }
    }
    pub(super) fn open_document_view(
        &self, hwnd: HWND, preview: &mut Preview, restore: bool, workspace: Option<WorkspaceId>,
    ) -> Option<(DocumentViewBinding, View)> {
        self.document_file_session().open_view(preview, restore, workspace, self.document_viewport(hwnd))
    }

    pub(super) fn persist_document_view(&self) {
        self.document_file_session().persist_view();
    }

    pub(super) fn persist_document_view_before_transition(&self, hwnd: HWND) {
        self.paint_picture_pair_before_view_persist(hwnd);
        self.persist_document_view();
    }

    pub(super) fn paint_picture_pair_before_view_persist(&self, hwnd: HWND) {
        let needs_paint = self.preview.try_borrow().is_ok_and(|preview| {
            preview.picture_pair_owners().is_some_and(|owners| !preview.has_painted_inline_pictures(&owners))
        });
        if needs_paint {
            // Resize or DPI can invalidate a receipt just before the active
            // page is saved. Let the normal renderer produce a fresh receipt.
            invalidate(hwnd);
            let _ = unsafe { UpdateWindow(hwnd) };
        }
    }

    pub(super) fn picture_pair_binding_is_current(&self, preview: &Preview, binding: Option<&DocumentViewBinding>) -> bool {
        let Some(binding) = binding else { return false };
        preview.view_source().is_ok_and(|(path, _)| path == binding.canonical)
            && self.is_active_view_workspace(binding.workspace)
    }

    fn is_active_view_workspace(&self, workspace: WorkspaceId) -> bool {
        self.view_profile.borrow().as_ref()
            .and_then(crate::workspace_session::WorkspaceSession::existing_active_workspace)
            == Some(workspace)
    }

    pub(super) fn mixed_restore_frame_scope(
        &self, preview: &Preview,
    ) -> Option<(Option<crate::document_tabs::DocumentTabId>, WorkspaceId, jueony_editor_native::view_preferences::VerifiedViewSource)> {
        let binding = self.document_view.try_borrow().ok()?;
        let binding = binding.as_ref()?;
        let source = preview.verified_view_source().ok()?;
        (preview.file_path() == Some(binding.source.as_path()) && source.path == binding.canonical
            && self.is_active_view_workspace(binding.workspace))
            .then(|| (self.active_document_tab(), binding.workspace, source))
    }

    pub(super) fn document_viewport(&self, hwnd: HWND) -> Option<(f32, f32)> {
        let size = self.document_client_size(hwnd)?;
        let scale = 96.0 / dpi(hwnd) as f32;
        let height = size.height.checked_sub(self.tab_height.get())?;
        Some((size.width as f32 * scale, height as f32 * scale))
    }
}

impl DocumentFileSession<'_> {
    pub(super) fn open(&self, path: PathBuf, viewport: Option<(f32, f32)>) -> std::result::Result<(), FileError> {
        self.persist_view();
        self.preview.borrow_mut().open_file(path)?;
        self.replace_view(true, viewport);
        Ok(())
    }

    pub(super) fn attach_prepared_file(
        &self, prepared: jueony_editor_native::PreparedPlainFile, viewport: Option<(f32, f32)>,
    ) -> std::result::Result<(), FileError> {
        self.persist_view();
        self.preview.borrow_mut().attach_prepared_file(prepared)?;
        self.replace_view(true, viewport);
        Ok(())
    }

    pub(super) fn attach_protected_file(
        &self, selected: jueony_editor_native::ProtectedFileOpen, password: &[u8], viewport: Option<(f32, f32)>,
    ) -> std::result::Result<(), FileError> {
        self.persist_view();
        self.preview.borrow_mut().attach_protected_file(selected, password)?;
        self.replace_view(true, viewport);
        Ok(())
    }

    pub(super) fn publish_distribution_copy(
        &self, path: &Path, password: &str, limits: jueony_editor_native::document_security::DistributionLimits,
    ) -> std::result::Result<(), FileError> {
        self.publish_new_copy(path, |target| {
            self.preview.borrow().write_distribution_copy(target.to_owned(), password, limits)
        })
    }

    pub(super) fn save_dialog_target(&self, new_path: bool) -> Option<(DocumentFormat, DocumentVersion)> {
        let preview = self.preview.borrow();
        (new_path || preview.file_path().is_none()).then(|| (preview.preferred_format(), preview.document_version()))
    }

    pub(super) fn save_first_if_current(
        &self, current_tab: Option<crate::document_tabs::DocumentTabId>, version: DocumentVersion, path: PathBuf,
    ) -> Option<std::result::Result<FileSaveOutcome, FileError>> {
        let preview = self.preview.borrow();
        if self.tab != current_tab || !preview.is_current_version(version) || preview.file_path().is_some() {
            return None;
        }
        drop(preview);
        Some(self.save(Some(path)))
    }

    pub(super) fn save(&self, new_path: Option<PathBuf>) -> std::result::Result<FileSaveOutcome, FileError> {
        if let Some(path) = new_path {
            self.persist_view();
            self.with_save_policy(&path, true)?;
            self.replace_view(false, None);
        } else if self.preview.borrow().has_unsaved_changes() {
            let path = self.preview.borrow().file_path().ok_or(FileError::NoFileBinding)?.to_owned();
            self.with_save_policy(&path, false)?;
        } else {
            self.persist_view();
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            super::window_tabs_test::N014_UNCHANGED_SAVE_COUNT.with(|count| count.set(count.get() + 1));
            return Ok(FileSaveOutcome::Unchanged);
        }
        self.persist_view();
        Ok(FileSaveOutcome::Written)
    }

    /// Starts a 백그라운드 저장 of a document that belongs to no workspace; false leaves the saving
    /// to `save`.
    pub(super) fn begin_background_save(&self) -> bool {
        let path = {
            let preview = self.preview.borrow();
            preview.file_path().filter(|_| preview.has_unsaved_changes()).map(Path::to_path_buf)
        };
        path.is_some_and(|path| self.with_file_policy(
            &path, false, |_: &Path| self.preview.borrow_mut().start_background_save(), |_, _, _| Err(FileError::NoFileBinding),
        ).is_ok())
    }

    fn with_save_policy(
        &self, path: &Path, new_file: bool,
    ) -> std::result::Result<(), FileError> {
        let save = |path: &Path| {
            let mut preview = self.preview.borrow_mut();
            if new_file { preview.save_new_file(path.to_owned()) } else { preview.save_file() }
        };
        self.with_file_policy(path, new_file, save, |target, directory, owner| {
            self.preview.borrow_mut().save_workspace_file(target, directory, owner)
        })
    }

    pub(super) fn publish_password_copy(&self, path: &Path, password: &[u8], confirmation: &[u8]) -> std::result::Result<(), FileError> {
        self.publish_new_copy(path, |target| {
            self.preview.borrow().write_password_copy(target.to_owned(), password, confirmation)
        })
    }

    pub(super) fn publish_portable_paragraph_style_roots(
        &self, path: &Path, version: jueony_editor_native::DocumentVersion, roots: &[u8],
    ) -> std::result::Result<(), FileError> {
        self.publish_new_copy(path, |target| {
            self.preview.borrow().export_portable_paragraph_style_roots(version, roots, target)
        })
    }

    pub(super) fn publish_portable_styles(
        &self, path: &Path, version: jueony_editor_native::DocumentVersion, style: u8,
    ) -> std::result::Result<(), FileError> {
        self.publish_new_copy(path, |target| {
            self.preview.borrow().export_portable_styles(version, style, target)
        })
    }

    pub(super) fn publish_paragraph_outline_binding(
        &self, path: &Path, version: jueony_editor_native::DocumentVersion, paragraph: jueony_editor_native::Paragraph,
    ) -> std::result::Result<(), FileError> {
        self.publish_new_copy(path, |target| {
            self.preview.borrow().export_paragraph_outline_binding(version, paragraph, target)
        })
    }

    fn publish_new_copy(
        &self, path: &Path, publish: impl Fn(&Path) -> std::result::Result<(), FileError>,
    ) -> std::result::Result<(), FileError> {
        self.with_file_policy(path, true, &publish, |target, _, _| {
            publish(&target.ok_or(FileError::InvalidTarget)?)
        })
    }

    fn file_policy_directory(&self) -> std::result::Result<Option<PathBuf>, FileError> {
        if let Some(directory) = super::workspace_session_fixture() {
            return Ok(Some(directory));
        }
        let profile = self.profile.borrow();
        #[cfg(test)]
        if profile.is_none() {
            return Ok(None);
        }
        let denied = |_| FileError::PermissionDenied;
        let profile = match profile.as_ref() {
            Some(profile) => profile.with_area(ProfileArea::Workspaces),
            None => ProfileDirectory::for_current_user(ProfileArea::Workspaces).map_err(denied)?,
        };
        profile.existing().map_err(denied)
    }

    fn unprotected_copy_workspace(&self) -> std::result::Result<Option<UnprotectedCopyWorkspace>, FileError> {
        self.file_policy_directory()?.map(|directory| {
            let store = crate::workspace_session::WorkspaceSession::store_at(&directory).map_err(|_| FileError::PermissionDenied)?;
            Ok(UnprotectedCopyWorkspace {
                directory, active: store.state().active_workspace().map(|id| id.get()), revision: store.state().revision(),
            })
        }).transpose()
    }

    fn guard_unprotected_copy_workspace(
        &self, scope: Option<UnprotectedCopyWorkspace>,
    ) -> std::result::Result<Option<std::fs::File>, FileError> {
        match (scope, self.file_policy_directory()?) {
            (None, None) => Ok(None),
            (Some(scope), Some(directory)) if scope.directory == directory => {
                crate::workspace_session::WorkspaceSession::guard_activation_snapshot(&directory, scope.active, scope.revision)
                    .map(Some).map_err(|_| FileError::ExternalChange)
            }
            _ => Err(FileError::ExternalChange),
        }
    }

    fn authorize_protected_original(&self, path: &Path) -> std::result::Result<ProtectedOriginalAuthorization, FileError> {
        let canonical = path.canonicalize().map_err(|_| FileError::ExternalChange)?;
        let (policy_directory, workspace) = match self.file_policy_directory()? {
            Some(directory) => crate::workspace_session::WorkspaceSession::with_protected_original_policy(&directory, |store, identity| {
                Ok((Some((directory.clone(), identity)), store.prepare_protected_original_save(&canonical)?))
            })?,
            None => (None, None),
        };
        Ok(ProtectedOriginalAuthorization { canonical, policy_directory, workspace })
    }

    fn write_authorized_protected_original(
        &self, path: &Path, approval: ProtectedOriginalAuthorization,
        write: impl FnOnce() -> std::result::Result<(), FileError>,
    ) -> std::result::Result<(), FileError> {
        let ProtectedOriginalAuthorization { canonical, policy_directory, workspace } = approval;
        if path.canonicalize().map_err(|_| FileError::ExternalChange)? != canonical {
            return Err(FileError::ExternalChange);
        }
        let current_directory = self.file_policy_directory()?;
        match (current_directory, policy_directory) {
            (Some(directory), Some((approved_path, approved_identity))) if directory == approved_path =>
                crate::workspace_session::WorkspaceSession::with_protected_original_policy(&directory, |store, identity| {
                    if identity != approved_identity { return Err(FileError::ExternalChange); }
                    store.commit_protected_original_save(&canonical, workspace, write)
                }),
            (None, None) if workspace.is_none() => write(),
            _ => Err(FileError::ExternalChange),
        }
    }

    fn with_file_policy(
        &self, path: &Path, new_file: bool,
        save: impl FnOnce(&Path) -> std::result::Result<(), FileError>,
        save_workspace: impl FnOnce(Option<PathBuf>, &Path, WorkspaceId) -> std::result::Result<(), FileError>,
    ) -> std::result::Result<(), FileError> {
        use jueony_editor_native::workspaces::{WorkspaceMutations, save_owner};
        let Some(directory) = self.file_policy_directory()? else { return save(path) };
        let store = crate::workspace_session::WorkspaceSession::store_at(&directory).map_err(|_| FileError::PermissionDenied)?;
        let workspaces = store.state().workspaces();
        if !workspaces.iter().any(|workspace| workspace.work_root().is_some()) {
            return save(path);
        }
        let canonical = if new_file {
            let parent = path.parent().ok_or(FileError::InvalidTarget)?;
            let name = path.file_name().ok_or(FileError::InvalidTarget)?;
            parent.canonicalize().map_err(|_| FileError::InvalidTarget)?.join(name)
        } else {
            self.preview.borrow().view_source()?.0
        };
        let roots = workspaces.iter().filter_map(|workspace| Some((workspace.id(), workspace.work_root()?)));
        let Some((owner, root, relative)) = save_owner(&canonical, roots).map_err(|_| FileError::PermissionDenied)?
            else { return save(path) };
        let service = WorkspaceMutations::for_workspace(root, &directory, owner)
            .map_err(|_| FileError::PermissionDenied)?;
        // Preserve the existing file adapter's error once policy has allowed it.
        if new_file {
            let ticket = service.prepare_copy(relative).map_err(|_| FileError::PermissionDenied)?;
            service.commit_copy(ticket, |target| {
                Ok(save_workspace(Some(target.to_owned()), &directory, owner))
            }).map_err(|_| FileError::PermissionDenied)?
        } else {
            let ticket = service.prepare_edit(relative).map_err(|_| FileError::PermissionDenied)?;
            service.commit_existing(ticket, || {
                Ok(save_workspace(None, &directory, owner))
            }).map_err(|_| FileError::PermissionDenied)?
        }
    }

    fn open_view(
        &self, preview: &mut Preview, restore: bool, workspace: Option<WorkspaceId>, viewport: Option<(f32, f32)>,
    ) -> Option<(DocumentViewBinding, View)> {
        let profile = self.profile.borrow();
        let profile = profile.as_ref()?;
        let source = preview.file_path()?.to_path_buf();
        let workspace = workspace.or_else(|| {
            crate::workspace_session::WorkspaceSession::existing_active_workspace(profile)
        })?;
        let (canonical, fingerprint) = preview.view_source().ok()?;
        let store = crate::preference_session::document(&profile.ensure().ok()?, workspace, &canonical).ok()?;
        // Records no version can read are moved aside, bytes kept, so their owners can be saved again.
        let _ = store.set_aside_damaged_view_records();
        let snapshot = store.load().ok()?;
        let mut view = self.startup_view.get();
        let at_start = crate::phrases::preference(crate::phrases::OPEN_AT_START);
        if let Some(state) = snapshot.document_state().filter(|_| restore) {
            view = View::from_preference(state.view);
            if at_start {
                // 문서를 불러올 때 문서 첫 줄로 커서 이동: the caret stays at the top.
            } else if let Some(selection) = state.selection {
                preview.restore_view_selection(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.direct_object_view(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_direct_object_view(fingerprint, selection, self.tab, workspace);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.equation_pair(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_equation_pair_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.mixed_object_selection(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_mixed_object_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.equation_selection(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_equation_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.picture_selection(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_picture_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.picture_pair(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_picture_pair_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.cell_selection(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_cell_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.rectangle_selection(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_rectangle_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.rectangle_pair(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_rectangle_pair_view(fingerprint, selection);
            } else if let (Some(selection), Ok(fingerprint)) =
                (snapshot.rectangle_triple(), store.cell_fingerprint_for_content(fingerprint))
            {
                preview.restore_rectangle_triple_view(fingerprint, selection);
            }
            if let (Some(scroll), Some((width, height))) = (state.scroll.filter(|_| !at_start), viewport) {
                view.restore_scroll(scroll, width, height, preview.sheet());
            }
        }
        let ordered = restore && !at_start && {
            let body = snapshot.document_state().and_then(|state| state.selection);
            rectangle_set_view::restore(&store, preview, fingerprint, body)
        };
        let ordered_restore = ordered.then(|| preview.verified_view_source().ok()).flatten()
            .map(|verified| (self.tab, workspace, verified));
        Some((DocumentViewBinding {
            store, snapshot, source, canonical, workspace, restore_direct_group_focus: Cell::new(restore),
            ordered_restore: RefCell::new(ordered_restore),
        }, view))
    }

    fn replace_view(&self, restore: bool, viewport: Option<(f32, f32)>) {
        let workspace = if restore {
            None
        } else {
            self.binding.borrow().as_ref().map(|binding| binding.workspace)
        };
        let binding = self.open_view(&mut self.preview.borrow_mut(), restore, workspace, viewport);
        match binding {
            Some((binding, view)) => {
                self.binding.replace(Some(binding));
                if restore {
                    self.view.set(view);
                }
            }
            None => {
                self.binding.take();
                if restore {
                    self.view.set(self.startup_view.get());
                }
            }
        }
    }

    fn persist_view(&self) {
        let mut binding = self.binding.borrow_mut();
        let Some(binding) = binding.as_mut() else { return };
        let preview = self.preview.borrow();
        let active = self.profile.borrow().as_ref()
            .and_then(crate::workspace_session::WorkspaceSession::existing_active_workspace);
        if preview.file_path() != Some(binding.source.as_path()) || active != Some(binding.workspace) {
            return;
        }
        if preview.pending_mixed_object_restore() || preview.pending_direct_object_triple() { return; }
        if preview.direct_object_triple_active() {
            let Ok(source) = preview.verified_view_source() else { return; };
            if preview.has_unsaved_changes() || source.path != binding.canonical { return; }
            let Ok(fingerprint) = binding.store.cell_fingerprint_for_content(source.content) else { return; };
            let scope = (self.tab, binding.workspace, source.generation);
            let Some(selection) = preview.capture_direct_object_view(fingerprint, scope) else { return; };
            let view = self.view.get();
            match binding.store.save_document_direct_object_view(
                &binding.snapshot, view.preference(), view.saved_scroll(), selection,
            ) {
                Ok(committed) => binding.snapshot = committed,
                Err(error) => report_view_preferences_error("N015 direct object triple", "save", &error),
            }
            return;
        }
        let fingerprint = if preview.has_unsaved_changes() {
            None
        } else {
            preview.view_source().ok().filter(|(path, _)| *path == binding.canonical)
                .map(|(_, fingerprint)| fingerprint)
        };
        let view = self.view.get();
        let stale_orders = rectangle_set_view::persist(binding, &preview, fingerprint);
        if preview.mixed_object_owners().is_some() {
            if let Some(fingerprint) = fingerprint.and_then(|content| binding.store.cell_fingerprint_for_content(content).ok()) {
                let saved = if let Some(selection) = preview.capture_equation_pair_view(fingerprint) {
                    binding.store.save_document_equation_pair_state(
                        &binding.snapshot, view.preference(), view.saved_scroll(), selection,
                    )
                } else if let Some(selection) = preview.capture_mixed_object_view(fingerprint) {
                    binding.store.save_document_mixed_object_state(
                        &binding.snapshot, view.preference(), view.saved_scroll(), selection,
                    )
                } else {
                    return;
                };
                match saved {
                    Ok(committed) => binding.snapshot = committed,
                    Err(error) => report_view_preferences_error("N015 mixed object view", "save", &error),
                }
            }
            return;
        }
        if let Some(equation) = fingerprint.and_then(|fingerprint| binding.store.cell_fingerprint_for_content(fingerprint).ok())
            .and_then(|fingerprint| preview.capture_equation_view(fingerprint))
        {
            if let Ok(committed) = binding.store.save_document_equation_state(
                &binding.snapshot, view.preference(), view.saved_scroll(), equation,
            ) {
                binding.snapshot = committed;
            }
            return;
        }
        let rectangle = fingerprint.and_then(|fingerprint| binding.store.cell_fingerprint_for_content(fingerprint).ok())
            .and_then(|fingerprint| preview.capture_rectangle_view(fingerprint));
        let pair = fingerprint.and_then(|fingerprint| binding.store.cell_fingerprint_for_content(fingerprint).ok())
            .and_then(|fingerprint| preview.capture_rectangle_pair_view(fingerprint));
        let triple = fingerprint.and_then(|fingerprint| binding.store.cell_fingerprint_for_content(fingerprint).ok())
            .and_then(|fingerprint| preview.capture_rectangle_triple_view(fingerprint));
        if let Some(triple) = triple {
            match binding.store.save_document_rectangle_triple(
                &binding.snapshot, view.preference(), view.saved_scroll(), triple,
            ) {
                Ok(committed) => binding.snapshot = committed,
                Err(error) => report_view_preferences_error("N015 rectangle triple view", "save", &error),
            }
            return;
        }
        if let Some(pair) = pair {
            match binding.store.save_document_rectangle_pair(
                &binding.snapshot, view.preference(), view.saved_scroll(), pair,
            ) {
                Ok(committed) => binding.snapshot = committed,
                Err(error) => report_view_preferences_error("N015 rectangle pair view", "save", &error),
            }
            return;
        }
        if let Some(rectangle) = rectangle {
            match binding.store.save_document_rectangle_state(
                &binding.snapshot, view.preference(), view.saved_scroll(), rectangle,
            ) {
                Ok(committed) => binding.snapshot = committed,
                Err(error) => report_view_preferences_error("N015 rectangle view", "save", &error),
            }
            return;
        }
        if let Some(picture_pair) = fingerprint
            .and_then(|content| binding.store.cell_fingerprint_for_content(content).ok())
            .and_then(|fingerprint| preview.capture_picture_pair_view(fingerprint))
        {
            match binding.store.save_document_picture_pair(
                &binding.snapshot, view.preference(), view.saved_scroll(), picture_pair,
            ) {
                Ok(committed) => binding.snapshot = committed,
                Err(error) => report_view_preferences_error("N015 picture pair view", "save", &error),
            }
            return;
        }
        let picture = fingerprint.and_then(|fingerprint| binding.store.cell_fingerprint_for_content(fingerprint).ok())
            .and_then(|fingerprint| preview.capture_picture_view(fingerprint));
        if let Some(picture) = picture {
            if let Ok(committed) = binding.store.save_document_picture_state(
                &binding.snapshot, view.preference(), view.saved_scroll(), picture,
            ) {
                binding.snapshot = committed;
            }
            return;
        }
        if preview.picture_selection_bounds().is_some() || preview.picture_pair_owners().is_some() {
            return;
        }
        let cell = fingerprint.and_then(|fingerprint| binding.store.cell_fingerprint_for_content(fingerprint).ok())
            .and_then(|fingerprint| preview.capture_cell_view(fingerprint));
        if let Some(cell) = cell {
            if binding.snapshot.cell_selection() == Some(&cell)
                && binding.snapshot.document_state().is_some_and(|saved| {
                    saved.view == view.preference() && saved.scroll == view.saved_scroll()
                })
            {
                return;
            }
            if let Ok(committed) = binding.store.save_document_cell_state(
                &binding.snapshot, view.preference(), view.saved_scroll(), cell,
            ) {
                binding.snapshot = committed;
            }
            return;
        }
        // N015: a caret at byte 0 of a stale order's anchor paragraph would revive that order.
        let selection = fingerprint.and_then(|fingerprint| preview.capture_view_selection(fingerprint))
            .filter(|body| !stale_orders.claims(body));
        let next = DocumentViewState { view: view.preference(), scroll: view.saved_scroll(), selection };
        if binding.snapshot.document_state() == Some(next) && binding.snapshot.cell_selection().is_none()
            && binding.snapshot.picture_selection().is_none()
            && binding.snapshot.picture_pair().is_none()
            && binding.snapshot.equation_selection().is_none()
            && binding.snapshot.mixed_object_selection().is_none()
            && binding.snapshot.equation_pair().is_none()
            && binding.snapshot.direct_object_view().is_none()
            && binding.snapshot.rectangle_selection().is_none()
            && binding.snapshot.rectangle_pair().is_none()
        {
            return;
        }
        if let Ok(committed) = binding.store.save_document_state(&binding.snapshot, next) {
            binding.snapshot = committed;
        }
    }

}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;

    #[test]
    fn protected_original_approval_rejects_same_path_policy_directory_replacement() {
        use jueony_editor_native::workspaces::WorkspaceCommand;

        window_tabs_test::on_worker_desktop("protected_original_approval_rejects_same_path_policy_directory_replacement", || {
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let policy = profile.with_area(ProfileArea::Workspaces);
            let directory = policy.ensure().unwrap();
            let source = scratch.path().join("synthetic-source.hwpx");
            let fixture = b"synthetic scope proof";
            std::fs::write(&source, fixture).unwrap();
            let window = Window::create().unwrap();
            window.state.view_profile.replace(Some(profile));
            let session = window.state.document_file_session();

            let stable = session.authorize_protected_original(&source).unwrap();
            let mut store = WorkspaceStore::open(&directory).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무".into() }).unwrap();
            let called = Cell::new(false);
            session.write_authorized_protected_original(&source, stable, || { called.set(true); Ok(()) }).unwrap();
            assert!(called.get(), "same directory and owner classification remain valid");

            let stale = session.authorize_protected_original(&source).unwrap();
            assert!(stale.workspace.is_none());
            let (approved_path, approved_identity) = stale.policy_directory.as_ref().unwrap();
            let held = scratch.path().join("held-policy-directory");
            std::fs::rename(&directory, &held).unwrap();
            assert_eq!(policy.ensure().unwrap(), directory);
            assert_eq!(session.file_policy_directory().unwrap().as_ref(), Some(approved_path));
            WorkspaceStore::with_protected_original_policy(&directory, |store, identity| {
                assert_ne!(identity, *approved_identity);
                assert!(store.prepare_protected_original_save(&source.canonicalize().unwrap())?.is_none());
                Ok(())
            }).unwrap();
            let rejected = session.write_authorized_protected_original(&source, stale, || {
                panic!("replacement policy directory must not publish")
            });
            assert_eq!(rejected, Err(FileError::ExternalChange));
            assert!(held.is_dir());
            assert_eq!(std::fs::read(source).unwrap(), fixture);
        });
    }

    #[test]
    fn protected_original_approval_rejects_added_or_removed_policy_directory() {
        window_tabs_test::on_worker_desktop("protected_original_approval_rejects_added_or_removed_policy_directory", || {
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let policy = profile.with_area(ProfileArea::Workspaces);
            let source = scratch.path().join("synthetic-source.hwpx");
            let fixture = b"synthetic scope proof";
            std::fs::write(&source, fixture).unwrap();
            let window = Window::create().unwrap();
            window.state.view_profile.replace(Some(profile));
            let session = window.state.document_file_session();
            assert_eq!(session.file_policy_directory().unwrap(), None);
            let without_policy = session.authorize_protected_original(&source).unwrap();
            let directory = policy.ensure().unwrap();
            let rejected = || -> std::result::Result<(), FileError> { panic!("changed policy source must not publish") };
            assert_eq!(session.write_authorized_protected_original(&source, without_policy, rejected), Err(FileError::ExternalChange));

            let unchanged = session.authorize_protected_original(&source).unwrap();
            let called = Cell::new(false);
            session.write_authorized_protected_original(&source, unchanged, || { called.set(true); Ok(()) }).unwrap();
            assert!(called.get());
            let with_policy = session.authorize_protected_original(&source).unwrap();
            std::fs::rename(directory, scratch.path().join("held-workspaces")).unwrap();
            assert_eq!(session.file_policy_directory().unwrap(), None);
            assert_eq!(session.write_authorized_protected_original(&source, with_policy, rejected), Err(FileError::ExternalChange));
            assert_eq!(std::fs::read(source).unwrap(), fixture);
        });
    }
}

#[cfg(test)]
mod n016_endnote_view_tests {
    use super::*;
    use jueony_editor_native::note_editing::{BodyNoteKind, ReplaceBodyNoteText};
    use jueony_editor_native::workspaces::WorkspaceCommand;
    use jueony_editor_native::{Paragraph, ReplaceText, TextRange};

    #[test]
    fn n016_direct_endnote_reopen_restores_reverse_selection_only_for_active_document() {
        let root = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(root.path()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "미주 보기".into() }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let bind = |source: &Path| {
            let store = ViewPreferencesStore::open_document(root.path(), workspace, source).unwrap();
            let snapshot = store.load().unwrap();
            DocumentViewBinding {
                store, snapshot, source: source.to_owned(), canonical: source.canonicalize().unwrap(), workspace,
                restore_direct_group_focus: Cell::new(false), ordered_restore: RefCell::new(None),
            }
        };

        let mut writer = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        let marker = TextPosition { paragraph, byte: "가😀".len() };
        let blank = writer.create_document().unwrap();
        let body = writer.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "가😀나다",
        }).unwrap();
        let kind = BodyNoteKind::Endnote;
        let note = writer.add_body_note(body, marker, kind).unwrap();
        let end = writer.body_note_text(note.version, note.address).unwrap().len();
        let written = writer.replace_body_note_text(ReplaceBodyNoteText {
            version: note.version, address: note.address, bytes: end..end, replacement: "미😀끝",
        }).unwrap();

        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let original = root.path().join(format!("note.{extension}"));
            let copy = root.path().join(format!("copy.{extension}"));
            let bytes = writer.encode_document(written.version, format).unwrap();
            std::fs::write(&original, &bytes).unwrap();
            std::fs::write(&copy, &bytes).unwrap();

            let fingerprint;
            let owner;
            let reverse;
            {
                let mut preview = Preview::new().unwrap();
                preview.open_file(original.clone()).unwrap();
                preview.return_from_story(marker);
                let binding = bind(&original);
                fingerprint = binding.story_fingerprint(&preview).unwrap();
                let (version, address, text) = preview.body_note_for_edit(kind).unwrap().unwrap();
                owner = address;
                reverse = (text.find('😀').unwrap() + '😀'.len_utf8(), 0);
                assert_eq!(preview.body_insertion().unwrap(), (version, marker));
                let selection = preview.capture_body_note_view(fingerprint, version, owner, reverse).unwrap();
                let snapshot = binding.store.load_body_note_view(kind).unwrap();
                binding.store.save_body_note_view(kind, &snapshot, selection).unwrap();

                preview.open_file(copy.clone()).unwrap();
                preview.return_from_story(marker);
                let (other_version, other_owner, _) = preview.body_note_for_edit(kind).unwrap().unwrap();
                assert_ne!(other_version.document, version.document);
                assert_eq!(other_owner, owner);
                assert!(binding.story_fingerprint(&preview).is_none());
                let other = bind(&copy);
                let other_fingerprint = other.story_fingerprint(&preview).unwrap();
                assert!(other.store.load_body_note_view(kind).unwrap().value().is_none());
                assert_eq!(preview.restore_body_note_view(selection, other_fingerprint, other_version, other_owner), None);
            }

            let mut reopened = Preview::new().unwrap();
            reopened.open_file(original.clone()).unwrap();
            reopened.return_from_story(marker);
            let binding = bind(&original);
            let reopened_fingerprint = binding.story_fingerprint(&reopened).unwrap();
            assert_eq!(reopened_fingerprint, fingerprint);
            let (version, address, _) = reopened.body_note_for_edit(kind).unwrap().unwrap();
            assert_eq!(address, owner);
            let saved = binding.store.load_body_note_view(kind).unwrap().value().unwrap();
            assert_eq!(reopened.restore_body_note_view(saved, reopened_fingerprint, version, address), Some(reverse));
            assert_eq!(reopened.body_insertion().unwrap(), (version, marker));
            assert_eq!(std::fs::read(original).unwrap(), bytes);
            assert_eq!(std::fs::read(copy).unwrap(), bytes);
        }
    }
}

impl DocumentViewBinding {
    /// The file this tab was opened from, when it belongs to `workspace`.
    pub(super) fn tab_entry(&self, workspace: WorkspaceId) -> Option<&std::path::Path> {
        (self.workspace == workspace).then_some(self.source.as_path())
    }
}

impl DocumentViewBinding {
    fn bound_story_fingerprint(
        &self, preview: &Preview,
    ) -> Option<(CellDocumentFingerprint, jueony_editor_native::view_preferences::ViewSourceGeneration)> {
        if preview.has_unsaved_changes() || preview.file_path() != Some(self.source.as_path()) {
            return None;
        }
        let source = preview.verified_view_source().ok()?;
        if source.path != self.canonical { return None; }
        Some((self.store.cell_fingerprint_for_content(source.content).ok()?, source.generation))
    }

    fn story_fingerprint(&self, preview: &Preview) -> Option<jueony_editor_native::view_preferences::CellDocumentFingerprint> {
        if preview.has_unsaved_changes() || preview.file_path() != Some(self.source.as_path()) {
            return None;
        }
        let (path, fingerprint) = preview.view_source().ok()?;
        if path != self.canonical {
            return None;
        }
        self.store.cell_fingerprint_for_content(fingerprint).ok()
    }
}

fn report_view_preferences_error(scope: &str, operation: &str, error: &ViewPreferencesError) {
    let reason = match error {
        ViewPreferencesError::Publish(error) => format!("publish kind={:?} os={:?}", error.kind(), error.raw_os_error()),
        ViewPreferencesError::Io(error) => format!("io kind={:?} os={:?}", error.kind(), error.raw_os_error()),
        other => format!("{other:?}"),
    };
    // GUI invocations may have no standard error handle. Reporting is best effort.
    let _ = writeln!(io::stderr().lock(), "{scope} {operation}: {reason}");
}

fn cell_input_field_publication_result(
    result: std::result::Result<(), ViewPreferencesError>,
) -> std::result::Result<(), ViewPreferencesError> {
    match result {
        // A newer snapshot owns the selection; the older modal has nothing to write.
        Ok(()) | Err(ViewPreferencesError::Conflict) => Ok(()),
        Err(error) => {
            report_view_preferences_error("N016 cell input field view", "save", &error);
            Err(error)
        }
    }
}

#[cfg(test)]
mod cell_input_field_publication_tests {
    use super::*;

    #[test]
    fn unchanged_or_stale_selection_stays_silent_but_failed_publication_is_reportable() {
        assert!(cell_input_field_publication_result(Ok(())).is_ok());
        assert!(cell_input_field_publication_result(Err(ViewPreferencesError::Conflict)).is_ok());
        let denied = io::Error::from_raw_os_error(5);
        assert!(matches!(
            cell_input_field_publication_result(Err(ViewPreferencesError::Publish(denied))),
            Err(ViewPreferencesError::Publish(error)) if error.raw_os_error() == Some(5)
        ));
        assert!(matches!(
            cell_input_field_publication_result(Err(ViewPreferencesError::Busy)),
            Err(ViewPreferencesError::Busy)
        ));
    }
}


#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[test]
fn n020_story_exit_restores_only_unclaimed_focus_on_the_active_owner() {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{GetActiveWindow, SetActiveWindow},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, ShowWindow, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE,
            WINDOW_STYLE, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
        },
    };

    struct WindowHandle(HWND);
    impl WindowHandle {
        fn new(parent: Option<HWND>, style: WINDOW_STYLE) -> Self {
            Self(unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("N020 읽기 창 포커스"),
                style, 0, 0, 200, 120, parent, None, None, None) }.unwrap())
        }
    }
    impl Drop for WindowHandle {
        fn drop(&mut self) { let _ = unsafe { DestroyWindow(self.0) }; }
    }

    crate::window::on_test_desktop("N020StoryExitOwner", |_| {
        let owner = WindowHandle::new(None, WS_OVERLAPPEDWINDOW);
        let peer = WindowHandle::new(None, WS_OVERLAPPEDWINDOW);
        let child = WindowHandle::new(Some(owner.0), WS_CHILD | WS_VISIBLE | WS_TABSTOP);
        unsafe {
            let _ = ShowWindow(owner.0, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(peer.0, SW_SHOWNOACTIVATE);
            let _ = SetActiveWindow(peer.0);
            let _ = SetFocus(Some(peer.0));
        }
        assert_eq!(unsafe { (GetActiveWindow(), GetFocus()) }, (peer.0, peer.0));
        restore_story_owner_focus(owner.0);
        assert_eq!(unsafe { (GetActiveWindow(), GetFocus()) }, (peer.0, peer.0));

        unsafe {
            let _ = SetActiveWindow(owner.0);
            let _ = SetFocus(Some(child.0));
        }
        assert_eq!(unsafe { (GetActiveWindow(), GetFocus()) }, (owner.0, child.0));
        restore_story_owner_focus(owner.0);
        assert_eq!(unsafe { GetFocus() }, child.0);

        let _ = unsafe { SetFocus(None) };
        assert_eq!(unsafe { GetActiveWindow() }, owner.0);
        assert!(unsafe { GetFocus() }.0.is_null());
        restore_story_owner_focus(owner.0);
        assert_eq!(unsafe { (GetActiveWindow(), GetFocus()) }, (owner.0, owner.0));
    });
}
