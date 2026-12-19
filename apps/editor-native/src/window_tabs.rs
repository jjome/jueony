use std::path::PathBuf;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{IDNO, IDOK, IDYES, IsChild, IsWindow, IsWindowVisible, MB_DEFBUTTON2, MB_OKCANCEL, MESSAGEBOX_RESULT, MessageBoxW};
use windows::core::{PCWSTR, w};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, IsWindowEnabled, SetFocus};

use jueony_editor_native::{DocumentError, FileError};

use crate::auto_recovery::AutoRecovery;
use crate::document_tabs::{DocumentTabId, DocumentTabs, DocumentTabsError};
use crate::file_dialog;
use crate::preview::Preview;
use crate::recovery_prompt::ClaimedRecoveryDraft;

use super::document_tab_session::{DocumentTabSession, TabDocument, TabProtection};
use super::{WindowState, dpi, file_error_message, show_file_error};

pub(super) struct WindowTabs {
    strip: DocumentTabs,
    pub(super) session: DocumentTabSession,
}

impl WindowState {
    pub(super) fn active_document_tab(&self) -> Option<DocumentTabId> {
        self.tabs.borrow().as_ref().map(|tabs| tabs.session.active())
    }

    pub(super) fn enable_document_tabs(&self, hwnd: HWND) -> Result<(), DocumentTabsError> {
        let mut strip = DocumentTabs::attach(hwnd)?;
        if self.chrome_attached() {
            strip.conceal();
        }
        let session = DocumentTabSession::new(&self.preview.borrow());
        if let Some(size) = self.whole_document_size(hwnd) {
            strip.resize_at(self.whole_document_left(hwnd), size.width, dpi(hwnd))?;
        }
        strip.replace(session.entries(), Some(session.active()))?;
        self.publish_strip_height(strip.height_px());
        self.tabs.replace(Some(WindowTabs { strip, session }));
        self.update_tab_name();
        self.png_tab_scope.borrow_mut().clear();
        self.reference_tab_scope.borrow_mut().clear();
        self.reference_search_return.take();
        self.stamp_open_tab_scopes();
        Ok(())
    }

    pub(super) fn resize_document_tabs(&self, hwnd: HWND) {
        let Some(size) = self.whole_document_size(hwnd) else { return };
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        if let Some(tabs) = session.as_mut() {
            if let Ok(height) = tabs.strip.resize_at(self.whole_document_left(hwnd), size.width, dpi(hwnd)) {
                self.publish_strip_height(height);
            }
        }
    }

    pub(super) fn update_tab_name(&self) {
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        let Ok(preview) = self.preview.try_borrow() else { return };
        let store = self.tab_protection_store();
        let protected = |document: &Preview| {
            if document.content_read_only() { TabProtection::ReadOnly }
            else { document_protection(&store, document.file_path()) }
        };
        self.document_protection.set(protected(&preview));
        let Some(WindowTabs { strip, session }) = session.as_mut() else { return };
        {
            let active = session.active();
            let version = |id| if id == active { Some(preview.document_version()) }
                else { session.parked_preview(id).map(Preview::document_version) };
            let mut pending = self.reference_search_return.borrow_mut();
            if pending.as_ref().is_some_and(|resume|
                version(resume.source_tab) != Some(resume.source_version)
                || version(resume.request_tab) != Some(resume.request_version))
            {
                pending.take();
            }
        }
        let changed = session.refresh_labels(&preview, protected, |entries, id| strip.replace(entries, Some(id)));
        if matches!(changed, Ok(true)) {
            self.publish_strip_height(strip.height_px());
        }
    }

    pub(super) fn active_document_allows_cell_edit(&self) -> bool {
        let store = self.tab_protection_store();
        let preview = self.preview.borrow();
        !preview.content_read_only()
            && document_protection(&store, preview.file_path()) == TabProtection::Unprotected
    }

    pub(super) fn tab_protection_store(&self) -> std::io::Result<Option<jueony_editor_native::workspaces::WorkspaceStore>> {
        use std::io;
        let profile = match super::workspace_session_fixture() {
            Some(directory) => Some(directory),
            None => {
                use crate::profile_directory::{ProfileArea, ProfileDirectory};
                let area = ProfileArea::Workspaces;
                let profile = self.view_profile.borrow();
                #[cfg(test)]
                if profile.is_none() { return Ok(None); }
                let directory = match profile.as_ref() {
                    Some(profile) => profile.with_area(area),
                    None => ProfileDirectory::for_current_user(area).map_err(io::Error::other)?,
                };
                directory.existing().map_err(io::Error::other)?
            }
        };
        profile.map(|directory| crate::workspace_session::WorkspaceSession::store_at(&directory))
            .transpose().map_err(io::Error::other)
    }

    pub(super) fn add_document_tab(&self, hwnd: HWND, open: bool) {
        if self.tab_change_blocked(hwnd) {
            return;
        }
        let path = if open {
            match file_dialog::open_document(hwnd) {
                Ok(Some(path)) => Some(path),
                Ok(None) => return,
                Err(error) => return show_file_error(hwnd, &error.to_string()),
            }
        } else {
            None
        };
        if path.as_deref().is_some_and(|path| self.open_office_document(hwnd, path)) {
            return;
        }
        if self.create_document_tab(hwnd, path) && open {
            self.record_recent_document(hwnd);
        }
    }

    pub(super) fn create_document_tab(&self, hwnd: HWND, path: Option<PathBuf>) -> bool {
        let defaults = if path.is_none() {
            let Ok(defaults) = self.new_document_defaults() else {
                self.set_notice(hwnd, "새 문서 기본값을 읽을 수 없습니다.");
                return false;
            };
            defaults
        } else {
            Default::default()
        };
        let Ok(mut preview) = Preview::new_with_defaults(defaults) else {
            self.set_notice(hwnd, "새 탭의 문서를 준비할 수 없습니다.");
            return false;
        };
        if let Some(path) = path {
            match preview.open_file(path.clone()) {
                Ok(()) => {}
                Err(FileError::Document(DocumentError::ProtectedDocument)) => {
                    let Some(opened) = self.protected_file_for_tab(hwnd, path) else { return false };
                    preview = opened;
                }
                Err(error) => {
                    show_file_error(hwnd, file_error_message(error));
                    return false;
                }
            }
        }
        let protection = preview.protection();
        if !self.drain_tsf(hwnd, true) {
            return false;
        }
        self.persist_document_view_before_transition(hwnd);
        let published = self.publish_document_tab(hwnd, preview);
        if published && (protection.write_locked || protection.distribution.is_some()) {
            self.after_protected_open(hwnd);
        }
        if published {
            self.ask_linked_pictures(hwnd);
            self.update_automatic_ole_links(hwnd);
        }
        published
    }

    pub(super) fn restore_recovery_document_tab(&self, hwnd: HWND, draft: ClaimedRecoveryDraft) {
        let Ok(mut preview) = Preview::new() else {
            self.set_notice(hwnd, "새 탭의 문서를 준비할 수 없습니다.");
            return;
        };
        if !self.ask_draft_password(hwnd, &draft.snapshot, &mut preview) {
            return;
        }
        if preview.restore_claimed_untitled(draft).is_err() {
            self.set_notice(hwnd, "선택한 자동 복구 초안을 열 수 없습니다.");
            return;
        }
        if !self.drain_tsf(hwnd, true) {
            return;
        }
        self.persist_document_view_before_transition(hwnd);
        self.publish_document_tab(hwnd, preview);
    }

    /// 메일 머지 만들기 › 화면: the merged document in a new untitled tab.
    pub(super) fn open_merged_document(&self, hwnd: HWND, bytes: &[u8]) -> bool {
        let Ok(preview) = Preview::new_reviewed_document_copy(bytes, jueony_editor_native::DocumentFormat::Hwpx) else {
            self.set_notice(hwnd, "메일 머지 결과를 열 수 없습니다.");
            return false;
        };
        if self.tab_change_blocked(hwnd) || !self.drain_tsf(hwnd, true) {
            return false;
        }
        self.persist_document_view_before_transition(hwnd);
        self.publish_document_tab(hwnd, preview)
    }

    pub(super) fn open_reviewed_document_copy(&self, hwnd: HWND, bytes: &[u8], format: jueony_editor_native::DocumentFormat) -> bool {
        let preview = match Preview::new_reviewed_document_copy(bytes, format) {
            Ok(preview) => preview,
            Err(_) => {
                self.set_notice(hwnd, "검토 묶음의 본문을 열 수 없습니다.");
                return false;
            }
        };
        if !self.drain_tsf(hwnd, true) {
            return false;
        }
        self.persist_document_view_before_transition(hwnd);
        self.publish_document_tab(hwnd, preview)
    }

    pub(super) fn body_draft_generation(&self) -> Option<crate::model_job::BodyDraftGeneration> {
        super::WorkspaceSession::existing(super::workspace_session_fixture())
            .ok().flatten().and_then(|session| session.active_generation())
    }

    pub(super) fn body_draft_context(&self) -> Option<crate::model_job::BodyDraftContext> {
        Some((self.body_draft_generation()?, self.active_document_tab(), self.preview.borrow().document_version()))
    }

    fn body_draft_input_ready(&self) -> bool {
        self.tsf.try_borrow().is_ok_and(|tsf| {
            tsf.as_ref().is_none_or(|tsf| !tsf.lock_is_active() && tsf.document_change_ready())
        })
    }

    #[cfg(test)]
    /// Opens an untitled document only after the shown body and active work are approved.
    pub(super) fn review_new_body_draft(&self, hwnd: HWND, text: &str) -> bool {
        let Some(context) = self.body_draft_context() else { return false };
        self.review_current_body_draft(hwnd, context, text)
    }

    pub(super) fn review_current_body_draft(
        &self, hwnd: HWND, context: crate::model_job::BodyDraftContext, text: &str,
    ) -> bool {
        if !jueony_editor_native::model_runtime::valid_body_draft(text) {
            self.set_notice(hwnd, "1~1,024자의 일반 본문 한 문단을 준비하세요.");
            return false;
        }
        if self.body_draft_context() != Some(context) {
            self.set_notice(hwnd, "업무, 채팅 또는 문서가 바뀌어 새 본문 초안을 열지 않았습니다.");
            return false;
        }
        if !self.body_draft_input_ready() {
            self.set_notice(hwnd, "현재 입력을 마친 뒤 새 본문 초안을 여세요.");
            return false;
        }
        if self.file_prompt.replace(true) { return false; }
        let displayed: Vec<_> = format!("이 본문으로 제목 없는 새 탭을 열까요?\r\n\r\n{text}")
            .encode_utf16().chain([0]).collect();
        let accepted = unsafe { MessageBoxW(Some(hwnd), PCWSTR(displayed.as_ptr()),
            w!("새 본문 초안 승인"), MB_OKCANCEL | MB_DEFBUTTON2) } == IDOK;
        self.file_prompt.set(false);
        if !accepted || !unsafe { IsWindow(Some(hwnd)) }.as_bool() { return false; }
        if !self.body_draft_input_ready() {
            self.set_notice(hwnd, "현재 입력을 마친 뒤 새 본문 초안을 여세요.");
            return false;
        }
        let prepared = self.new_document_defaults().ok().and_then(|defaults| Preview::new_body_draft(defaults, text).ok());
        let Some(preview) = prepared else {
            self.set_notice(hwnd, "새 본문 초안을 준비할 수 없습니다.");
            return false;
        };
        if self.body_draft_context() != Some(context) {
            self.set_notice(hwnd, "업무, 채팅 또는 문서가 바뀌어 새 본문 초안을 열지 않았습니다.");
            return false;
        }
        self.publish_document_tab(hwnd, preview)
    }

    pub(super) fn publish_legacy_body_draft(
        &self, hwnd: HWND, paragraphs: &[String],
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if !self.body_draft_input_ready() {
            return Err("현재 입력을 마친 뒤 레거시 새 문서를 여세요.".into());
        }
        let defaults = self.new_document_defaults()?;
        let preview = Preview::new_body_draft(defaults, &paragraphs.join("\n"))
            .map_err(|_| "레거시 새 문서의 본문을 준비할 수 없습니다.")?;
        Ok(self.publish_document_tab(hwnd, preview))
    }

    pub(super) fn publish_document_tab(&self, hwnd: HWND, mut preview: Preview) -> bool {
        if !self.finish_hidden_comment_screen(hwnd) {
            return false;
        }
        let (document_view, view) = self.open_document_view(hwnd, &mut preview, true, None)
            .map_or((None, self.startup_view.get()), |(binding, view)| (Some(binding), view));
        let result = (|| {
            let mut session = self.tabs.borrow_mut();
            let WindowTabs { strip, session } = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            let recovery = if preview.content_read_only() {
                None
            } else {
                self.recovery.borrow().as_ref().map(AutoRecovery::for_another_document)
                    .or_else(|| self.recovery_catalog.borrow().clone().map(AutoRecovery::new))
            };
            session.open(
                TabDocument { preview, view, recovery, document_view },
                |entries, id| strip.replace(entries, Some(id)),
                |document| self.exchange_tab(document),
            )?;
            self.publish_strip_height(strip.height_px());
            Ok::<_, DocumentTabsError>(())
        })();
        match result {
            Ok(()) => {
                // The detached preview read its sidecar before the tab ID existed.
                self.preview.borrow().attach_direct_object_restore_tab(self.active_document_tab());
                self.stamp_open_tab_scopes();
                self.refresh_active_tab(hwnd);
                true
            }
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                false
            }
        }
    }

    pub(super) unsafe fn document_tab_notification(&self, hwnd: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        let request = {
            let Ok(session) = self.tabs.try_borrow() else { return false };
            let Some(tabs) = session.as_ref() else { return false };
            // The caller is the parent dispatching this synchronous WM_NOTIFY.
            unsafe { tabs.strip.selection_request(hwnd, word, parameter) }
        };
        match request {
            Ok(Some(id)) => self.request_tab(hwnd, id),
            Ok(None) => return false,
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
        true
    }

    pub(super) fn cycle_document_tab(&self, hwnd: HWND, backwards: bool) {
        let next = self.tabs.borrow().as_ref().and_then(|tabs| tabs.session.neighbor(backwards));
        if let Some(next) = next {
            self.request_tab(hwnd, next);
        }
    }

    pub(super) fn request_tab(&self, hwnd: HWND, id: DocumentTabId) {
        if self.file_prompt.get() || self.tab_change_blocked(hwnd) || !self.finish_hidden_comment_screen(hwnd) {
            return;
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        if !self.close_find_dialog() {
            self.set_notice(hwnd, "열려 있는 찾기 창을 닫지 못했습니다.");
        } else if self.drain_tsf(hwnd, true) {
            if let Err(error) = self.activate_document_tab(hwnd, id) {
                self.set_notice(hwnd, error.to_string());
            }
        }
        self.file_prompt.set(false);
        self.tsf_update(hwnd);
    }

    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    pub(super) fn change_tab_during_test_prompt(&self, hwnd: HWND) {
        let next = self.tabs.borrow().as_ref().and_then(|tabs| tabs.session.neighbor(false)).unwrap();
        self.activate_document_tab(hwnd, next).unwrap();
    }

    pub(super) fn activate_document_tab(&self, hwnd: HWND, id: DocumentTabId) -> Result<(), DocumentTabsError> {
        if self.active_document_tab() == Some(id) {
            return Ok(());
        }
        if !self.finish_hidden_comment_screen(hwnd) {
            return Err(DocumentTabsError::Unavailable);
        }
        self.persist_document_view_before_transition(hwnd);
        {
            let mut session = self.tabs.borrow_mut();
            let WindowTabs { strip, session } = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            session.activate(id, |id| strip.select(Some(id)), |document| self.exchange_tab(document))?;
        }
        self.refresh_active_tab(hwnd);
        Ok(())
    }

    pub(super) fn close_active_tab(&self, hwnd: HWND) {
        if self.tab_change_blocked(hwnd) {
            return;
        }
        let target = self.tabs.borrow().as_ref().and_then(|tabs| tabs.session.close_target());
        let Some(target) = target else {
            self.new_document_after_confirmation(hwnd, || self.confirm_document_change(hwnd));
            return;
        };
        let document = self.preview.borrow().document_version().document;
        if !self.confirm_document_change(hwnd) || !self.drain_tsf(hwnd, true)
            || self.active_document_tab() != Some(target) || self.preview.borrow().document_version().document != document
        {
            return;
        }
        self.persist_document_view_before_transition(hwnd);
        let result = (|| {
            let mut session = self.tabs.borrow_mut();
            let WindowTabs { strip, session } = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            session.close_active(
                target,
                |entries, id| strip.replace(entries, Some(id)),
                |document| self.exchange_tab(document),
            )?;
            self.publish_strip_height(strip.height_px());
            Ok::<_, DocumentTabsError>(())
        })();
        match result {
            Ok(()) => {
                self.reference_tab_scope.borrow_mut().remove(&target);
                let mut pending = self.reference_search_return.borrow_mut();
                if pending.as_ref().is_some_and(|resume| target == resume.source_tab || target == resume.request_tab) {
                    pending.take();
                }
                drop(pending);
                self.refresh_active_tab(hwnd);
            }
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn confirm_document_change_with(&self, hwnd: HWND, ask: impl FnOnce(HWND) -> MESSAGEBOX_RESULT) -> bool {
        self.end_background_save(hwnd, true);
        let tab = self.active_document_tab();
        let version = {
            let preview = self.preview.borrow();
            if !preview.has_unsaved_changes() {
                return true;
            }
            preview.document_version()
        };
        let choice = ask(hwnd);
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        super::window_tabs_test::trace_r12_close(format_args!("ask_document_change returned {}", choice.0));
        if self.active_document_tab() != tab || !self.preview.borrow().is_current_version(version) {
            self.set_notice(hwnd, "저장 확인 중 문서가 바뀌었습니다. 다시 시도하세요.");
            return false;
        }
        match choice {
            IDYES => {
                let saved = self.save_file(hwnd, false);
                #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
                super::window_tabs_test::trace_r12_close(format_args!("save_file returned {saved}"));
                saved
            }
            IDNO => true,
            _ => false,
        }
    }

    pub(super) fn confirm_all_documents(&self, hwnd: HWND) -> bool {
        let pending = self.tabs.borrow().as_ref()
            .map(|tabs| (tabs.session.active(), tabs.session.dirty_tabs(&self.preview.borrow())));
        let Some((initial, dirty)) = pending else { return self.confirm_document_change(hwnd) };
        let focus = unsafe { GetFocus() };
        let owned_focus = unsafe { IsChild(hwnd, focus).as_bool() };
        for id in dirty {
            if self.activate_document_tab(hwnd, id).is_err() || !self.confirm_document_change(hwnd) {
                if self.activate_document_tab(hwnd, initial).is_err() {
                    self.set_notice(hwnd, "이전 탭으로 돌아가지 못했습니다.");
                } else if owned_focus && unsafe {
                    GetActiveWindow() == hwnd && IsChild(hwnd, focus).as_bool()
                        && IsWindowVisible(focus).as_bool() && IsWindowEnabled(focus).as_bool()
                } {
                    let _ = unsafe { SetFocus(Some(focus)) };
                }
                return false;
            }
        }
        true
    }

    pub(super) fn poll_background_tabs(&self, now: Instant) {
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        let Some(tabs) = session.as_mut() else { return };
        tabs.session.poll_parked_recovery(now, self.auto_recovery_schedule.get());
    }

    pub(super) fn tab_change_blocked(&self, hwnd: HWND) -> bool {
        let busy = self.model_session.has_request();
        if busy {
            self.set_notice(hwnd, "현재 AI 요청이 끝난 뒤 문서 탭을 바꾸세요.");
        }
        busy
    }

    pub(super) fn exchange_tab(&self, mut document: TabDocument) -> TabDocument {
        // A 백그라운드 저장 ends in the tab it began in.
        let _ = self.preview.borrow_mut().finish_background_save(true);
        self.approved_local_summary.take();
        self.cell_endnote_read.borrow_mut().take();
        self.clear_rectangle_caret();
        self.pending_read_paragraph.borrow_mut().take();
        self.read_paragraph_proof.borrow_mut().take();
        self.manual_model_tab_epoch.set(self.manual_model_tab_epoch.get().wrapping_add(1));
        {
            let mut preview = self.preview.borrow_mut();
            preview.clear_wrapped_line_end();
            preview.cancel_read_only_body_span();
            preview.clear_rectangle_focus();
            preview.clear_cell_input_field_focus();
            preview.record_painted_object_owners(None);
            preview.clear_mixed_object_focus();
        }
        document.preview.clear_wrapped_line_end();
        document.preview.record_painted_object_owners(None);
        document.preview.restore_response_return_selection();
        if document.preview.picture_pair_owners().is_some()
            && !self.picture_pair_binding_is_current(&document.preview, document.document_view.as_ref())
        {
            document.preview.clear_picture_pair_focus();
        }
        TabDocument {
            preview: self.preview.replace(document.preview),
            view: self.view.replace(document.view),
            recovery: self.recovery.replace(document.recovery),
            document_view: self.document_view.replace(document.document_view),
        }
    }

    /// 금칙 문자 사용자 설정 on the front document's stored lines, if any goes against it.
    pub(super) fn apply_line_break_rule_to_document(&self, hwnd: HWND) {
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        if matches!(preview.apply_line_break_rule(), Ok(true)) {
            self.sync_active_tsf(&mut preview);
            drop(preview);
            super::invalidate(hwnd);
        }
    }

    fn refresh_active_tab(&self, hwnd: HWND) {
        self.apply_line_break_rule_to_document(hwnd);
        self.catch_up_user_info(hwnd);
        self.cancel_page_number_prefix(hwnd);
        self.cancel_calendar_prefix();
        self.publish_accessible_page(None);
        self.clear_tsf_viewport();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.refresh_file_view(hwnd);
        self.persist_open_tabs();
    }
}

pub(super) fn document_protection(
    store: &std::io::Result<Option<jueony_editor_native::workspaces::WorkspaceStore>>,
    path: Option<&std::path::Path>,
) -> TabProtection {
    use jueony_editor_native::workspaces::{WorkspaceMutations, save_owner};
    let Some(path) = path else { return TabProtection::Unprotected };
    let store = match store {
        Ok(Some(store)) => store,
        Ok(None) => return TabProtection::Unprotected,
        Err(_) => return TabProtection::Unavailable,
    };
    let inspect = || -> std::io::Result<bool> {
        let roots = store.state().workspaces().iter()
            .filter_map(|workspace| Some((workspace.id(), workspace.work_root()?)));
        if roots.clone().next().is_none() {
            return Ok(false);
        }
        let path = path.canonicalize()?;
        let Some((owner, root, relative)) = save_owner(&path, roots)? else { return Ok(false) };
        WorkspaceMutations::file_is_protected(root, store.directory(), owner, &relative)
    };
    match inspect() {
        Ok(false) => TabProtection::Unprotected,
        Ok(true) => TabProtection::ReadOnly,
        Err(_) => TabProtection::Unavailable,
    }
}

#[cfg(test)]
mod protection_tests {
    use super::*;
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};

    #[test]
    fn document_protection_distinguishes_missing_unlocked_locked_and_unreadable_policy() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("root");
        let profile = scratch.path().join("profile");
        for directory in [&root, &profile] { std::fs::create_dir(directory).unwrap(); }
        let file = root.join("bound.hwpx");
        let unrelated = scratch.path().join("unrelated.hwp");
        for path in [&file, &unrelated] { std::fs::write(path, b"synthetic").unwrap(); }

        let mut store = WorkspaceStore::open(&profile).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "시험 업무" }).unwrap();
        let owner = store.state().active_workspace().unwrap();
        store.set_work_root(owner, Some(&root)).unwrap();
        let policy = profile.join(format!("mutation-locks-{}", owner.get()));
        let state = || Ok(Some(WorkspaceStore::open(&profile).unwrap()));
        assert_eq!(document_protection(&state(), Some(&file)), TabProtection::Unprotected);
        assert!(!policy.exists());

        let root = store.state().workspace(owner).unwrap().work_root().unwrap();
        let service = WorkspaceMutations::for_workspace(root, &profile, owner).unwrap();
        let relative = FolderRelativePath::root();
        service.protect_directory(&relative, true).unwrap();
        assert_eq!(document_protection(&state(), Some(&file)), TabProtection::ReadOnly);
        service.protect_directory(&relative, false).unwrap();
        assert_eq!(document_protection(&state(), Some(&file)), TabProtection::Unprotected);
        std::fs::write(policy.join("mutation-locks.json"), b"{").unwrap();
        assert_eq!(document_protection(&state(), Some(&file)), TabProtection::Unavailable);
        assert_eq!(document_protection(&state(), Some(&unrelated)), TabProtection::Unprotected);
        assert_eq!(document_protection(&state(), None), TabProtection::Unprotected);
    }
}
