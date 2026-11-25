use std::path::PathBuf;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{IDOK, IsWindow, MB_DEFBUTTON2, MB_OKCANCEL, MessageBoxW};
use windows::core::{PCWSTR, w};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;

use crate::auto_recovery::AutoRecovery;
use crate::document_tabs::{DocumentTabId, DocumentTabs, DocumentTabsError};
use crate::file_dialog;
use crate::preview::Preview;

use super::document_tab_session::{DocumentTabSession, TabDocument};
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
        let session = DocumentTabSession::new(&self.preview.borrow());
        if let Some(size) = self.document_client_size(hwnd) {
            strip.resize_at(self.document_client_left(hwnd), size.width, dpi(hwnd))?;
        }
        strip.replace(session.entries(), Some(session.active()))?;
        self.tab_height.set(strip.height_px());
        self.tabs.replace(Some(WindowTabs { strip, session }));
        self.png_tab_scope.borrow_mut().clear();
        self.stamp_png_tab_scope();
        Ok(())
    }

    pub(super) fn resize_document_tabs(&self, hwnd: HWND) {
        let Some(size) = self.document_client_size(hwnd) else { return };
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        if let Some(tabs) = session.as_mut() {
            if let Ok(height) = tabs.strip.resize_at(self.document_client_left(hwnd), size.width, dpi(hwnd)) {
                self.tab_height.set(height);
            }
        }
    }

    pub(super) fn update_tab_name(&self) {
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        let Some(WindowTabs { strip, session }) = session.as_mut() else { return };
        let changed = session.rename_active(&self.preview, |entries, id| strip.replace(entries, Some(id)));
        if matches!(changed, Ok(true)) {
            self.tab_height.set(strip.height_px());
        }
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
            if let Err(error) = preview.open_file(path) {
                show_file_error(hwnd, file_error_message(error));
                return false;
            }
        }
        if !self.drain_tsf(hwnd, true) {
            return false;
        }
        self.persist_document_view();
        self.publish_document_tab(hwnd, preview)
    }

    pub(super) fn body_draft_generation(&self) -> Option<crate::model_job::BodyDraftGeneration> {
        super::WorkspaceSession::existing(super::workspace_session_fixture())
            .ok().flatten().and_then(|session| session.active_generation())
    }

    #[cfg(test)]
    /// Opens an untitled document only after the shown body and active work are approved.
    pub(super) fn review_new_body_draft(&self, hwnd: HWND, text: &str) -> bool {
        let Some(generation) = self.body_draft_generation() else { return false };
        self.review_current_body_draft(hwnd, generation, text)
    }

    pub(super) fn review_current_body_draft(
        &self, hwnd: HWND, generation: crate::model_job::BodyDraftGeneration, text: &str,
    ) -> bool {
        if !jueony_editor_native::model_runtime::valid_body_draft(text) {
            self.set_notice(hwnd, "1~1,024자의 일반 본문 한 문단을 준비하세요.");
            return false;
        }
        if self.body_draft_generation() != Some(generation) {
            self.set_notice(hwnd, "업무 또는 채팅이 바뀌어 새 본문 초안을 열지 않았습니다.");
            return false;
        }
        if self.file_prompt.replace(true) { return false; }
        let displayed: Vec<_> = format!("이 본문으로 제목 없는 새 탭을 열까요?\r\n\r\n{text}")
            .encode_utf16().chain([0]).collect();
        let accepted = unsafe { MessageBoxW(Some(hwnd), PCWSTR(displayed.as_ptr()),
            w!("새 본문 초안 승인"), MB_OKCANCEL | MB_DEFBUTTON2) } == IDOK;
        self.file_prompt.set(false);
        if !accepted || !unsafe { IsWindow(Some(hwnd)) }.as_bool() { return false; }
        let ready = self.tsf.try_borrow().is_ok_and(|tsf| {
            tsf.as_ref().is_none_or(|tsf| !tsf.lock_is_active() && tsf.document_change_ready())
        });
        if !ready {
            self.set_notice(hwnd, "현재 입력을 마친 뒤 새 본문 초안을 여세요.");
            return false;
        }
        let prepared = self.new_document_defaults().ok().and_then(|defaults| Preview::new_body_draft(defaults, text).ok());
        let Some(preview) = prepared else {
            self.set_notice(hwnd, "새 본문 초안을 준비할 수 없습니다.");
            return false;
        };
        if self.body_draft_generation() != Some(generation) {
            self.set_notice(hwnd, "업무 또는 채팅이 바뀌어 새 본문 초안을 열지 않았습니다.");
            return false;
        }
        self.publish_document_tab(hwnd, preview)
    }

    fn publish_document_tab(&self, hwnd: HWND, mut preview: Preview) -> bool {
        let (document_view, view) = self.open_document_view(hwnd, &mut preview, true, None)
            .map_or((None, self.startup_view.get()), |(binding, view)| (Some(binding), view));
        let result = (|| {
            let mut session = self.tabs.borrow_mut();
            let WindowTabs { strip, session } = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            let recovery = self.recovery.borrow().as_ref().map(AutoRecovery::for_another_document);
            session.open(
                TabDocument { preview, view, recovery, document_view },
                |entries, id| strip.replace(entries, Some(id)),
                |document| self.exchange_tab(document),
            )?;
            self.tab_height.set(strip.height_px());
            Ok::<_, DocumentTabsError>(())
        })();
        match result {
            Ok(()) => {
                self.stamp_png_tab_scope();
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

    fn request_tab(&self, hwnd: HWND, id: DocumentTabId) {
        if self.file_prompt.get() || self.tab_change_blocked(hwnd) {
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

    fn activate_document_tab(&self, hwnd: HWND, id: DocumentTabId) -> Result<(), DocumentTabsError> {
        if self.active_document_tab() == Some(id) {
            return Ok(());
        }
        self.persist_document_view();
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
        let multi = self.tabs.borrow().as_ref().is_some_and(|tabs| tabs.session.entries().len() > 1);
        if !multi {
            self.new_document(hwnd);
            return;
        }
        if !self.confirm_document_change(hwnd) || !self.drain_tsf(hwnd, true) {
            return;
        }
        self.persist_document_view();
        let result = (|| {
            let mut session = self.tabs.borrow_mut();
            let WindowTabs { strip, session } = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            session.close_active(
                |entries, id| strip.replace(entries, Some(id)),
                |document| self.exchange_tab(document),
            )?;
            self.tab_height.set(strip.height_px());
            Ok::<_, DocumentTabsError>(())
        })();
        match result {
            Ok(()) => self.refresh_active_tab(hwnd),
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn confirm_all_documents(&self, hwnd: HWND) -> bool {
        let pending = self.tabs.borrow().as_ref()
            .map(|tabs| (tabs.session.active(), tabs.session.dirty_tabs(&self.preview.borrow())));
        let Some((initial, dirty)) = pending else { return self.confirm_document_change(hwnd) };
        for id in dirty {
            if self.activate_document_tab(hwnd, id).is_err() || !self.confirm_document_change(hwnd) {
                if self.activate_document_tab(hwnd, initial).is_err() {
                    self.set_notice(hwnd, "이전 탭으로 돌아가지 못했습니다.");
                }
                return false;
            }
        }
        true
    }

    pub(super) fn poll_background_tabs(&self, now: Instant) {
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        let Some(tabs) = session.as_mut() else { return };
        tabs.session.poll_parked_recovery(now);
    }

    fn tab_change_blocked(&self, hwnd: HWND) -> bool {
        let busy = self.model_session.has_request();
        if busy {
            self.set_notice(hwnd, "현재 AI 요청이 끝난 뒤 문서 탭을 바꾸세요.");
        }
        busy
    }

    fn exchange_tab(&self, document: TabDocument) -> TabDocument {
        {
            let mut preview = self.preview.borrow_mut();
            preview.clear_rectangle_focus();
            preview.clear_cell_input_field_focus();
        }
        TabDocument {
            preview: self.preview.replace(document.preview),
            view: self.view.replace(document.view),
            recovery: self.recovery.replace(document.recovery),
            document_view: self.document_view.replace(document.document_view),
        }
    }

    fn refresh_active_tab(&self, hwnd: HWND) {
        self.publish_accessible_page(None);
        self.clear_tsf_viewport();
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        let _ = unsafe { SetFocus(Some(hwnd)) };
        self.refresh_file_view(hwnd);
    }
}
