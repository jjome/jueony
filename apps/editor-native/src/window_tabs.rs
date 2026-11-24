use std::path::PathBuf;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;

use crate::auto_recovery::{AutoRecovery, RecoveryUpdate};
use crate::document_tabs::{DocumentTab, DocumentTabId, DocumentTabs, DocumentTabsError, MAX_LABEL_UNITS};
use crate::file_dialog;
use crate::page::View;
use crate::preview::Preview;

use super::{DocumentViewBinding, RECOVERY_FAILED, WindowState, client_size, dpi, file_error_message, show_file_error};

pub(super) struct WindowTabs {
    strip: DocumentTabs,
    entries: Vec<DocumentTab>,
    active: DocumentTabId,
    next: u64,
    inactive: Vec<InactiveTab>,
}

struct InactiveTab {
    id: DocumentTabId,
    preview: Preview,
    view: View,
    recovery: Option<AutoRecovery>,
    document_view: Option<DocumentViewBinding>,
}

impl WindowState {
    pub(super) fn active_document_tab(&self) -> Option<DocumentTabId> {
        self.tabs.borrow().as_ref().map(|tabs| tabs.active)
    }

    pub(super) fn enable_document_tabs(&self, hwnd: HWND) -> Result<(), DocumentTabsError> {
        let mut strip = DocumentTabs::attach(hwnd)?;
        let id = DocumentTabId::new(1).unwrap();
        let entries = vec![DocumentTab { id, label: tab_label(&self.preview.borrow(), id) }];
        if let Some(size) = client_size(hwnd) {
            strip.resize(size.width, dpi(hwnd))?;
        }
        strip.replace(&entries, Some(id))?;
        self.tab_height.set(strip.height_px());
        self.tabs.replace(Some(WindowTabs { strip, entries, active: id, next: 2, inactive: Vec::new() }));
        Ok(())
    }

    pub(super) fn resize_document_tabs(&self, hwnd: HWND) {
        let Some(size) = client_size(hwnd) else { return };
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        if let Some(tabs) = session.as_mut() {
            if let Ok(height) = tabs.strip.resize(size.width, dpi(hwnd)) {
                self.tab_height.set(height);
            }
        }
    }

    pub(super) fn update_tab_name(&self) {
        let Ok(mut session) = self.tabs.try_borrow_mut() else { return };
        let Some(tabs) = session.as_mut() else { return };
        let label = tab_label(&self.preview.borrow(), tabs.active);
        let Some(index) = tabs.entries.iter().position(|entry| entry.id == tabs.active) else { return };
        if tabs.entries[index].label == label {
            return;
        }
        let mut entries = tabs.entries.clone();
        entries[index].label = label;
        if tabs.strip.replace(&entries, Some(tabs.active)).is_ok() {
            self.tab_height.set(tabs.strip.height_px());
            tabs.entries = entries;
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
        let Ok(mut preview) = Preview::new() else {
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
        let (document_view, view) = self.open_document_view(hwnd, &mut preview, true, None)
            .map_or((None, self.startup_view.get()), |(binding, view)| (Some(binding), view));
        let result = (|| {
            let mut session = self.tabs.borrow_mut();
            let tabs = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            let id = DocumentTabId::new(tabs.next).ok_or(DocumentTabsError::TooManyTabs)?;
            let mut entries = tabs.entries.clone();
            entries.push(DocumentTab { id, label: tab_label(&preview, id) });
            tabs.strip.replace(&entries, Some(id))?;
            self.tab_height.set(tabs.strip.height_px());
            let recovery = self.recovery.borrow().as_ref().map(AutoRecovery::for_another_document);
            let old = self.exchange_tab(tabs.active, preview, view, recovery, document_view);
            tabs.inactive.push(old);
            tabs.entries = entries;
            tabs.active = id;
            tabs.next = tabs.next.checked_add(1).unwrap_or(0);
            Ok::<_, DocumentTabsError>(())
        })();
        match result {
            Ok(()) => {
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
        let next = self.tabs.borrow().as_ref().and_then(|tabs| {
            let index = tabs.entries.iter().position(|entry| entry.id == tabs.active)?;
            let len = tabs.entries.len();
            let target = if backwards { (index + len - 1) % len } else { (index + 1) % len };
            (target != index).then_some(tabs.entries[target].id)
        });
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

    fn activate_document_tab(&self, hwnd: HWND, id: DocumentTabId) -> Result<(), DocumentTabsError> {
        if self.tabs.borrow().as_ref().is_some_and(|tabs| tabs.active == id) {
            return Ok(());
        }
        self.persist_document_view();
        {
            let mut session = self.tabs.borrow_mut();
            let tabs = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            let index = tabs.inactive.iter().position(|tab| tab.id == id).ok_or(DocumentTabsError::UnknownSelection)?;
            tabs.strip.select(Some(id))?;
            let target = tabs.inactive.swap_remove(index);
            let old = self.exchange_tab(tabs.active, target.preview, target.view, target.recovery, target.document_view);
            tabs.inactive.push(old);
            tabs.active = id;
        }
        self.refresh_active_tab(hwnd);
        Ok(())
    }

    pub(super) fn close_active_tab(&self, hwnd: HWND) {
        if self.tab_change_blocked(hwnd) {
            return;
        }
        let multi = self.tabs.borrow().as_ref().is_some_and(|tabs| tabs.entries.len() > 1);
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
            let tabs = session.as_mut().ok_or(DocumentTabsError::Unavailable)?;
            let position = tabs.entries.iter().position(|entry| entry.id == tabs.active).ok_or(DocumentTabsError::UnknownSelection)?;
            let mut entries = tabs.entries.clone();
            entries.remove(position);
            let neighbor = entries[position.min(entries.len() - 1)].id;
            let next = tabs.inactive.iter().position(|tab| tab.id == neighbor).ok_or(DocumentTabsError::UnknownSelection)?;
            tabs.strip.replace(&entries, Some(neighbor))?;
            let target = tabs.inactive.swap_remove(next);
            self.exchange_tab(tabs.active, target.preview, target.view, target.recovery, target.document_view);
            self.tab_height.set(tabs.strip.height_px());
            tabs.entries = entries;
            tabs.active = neighbor;
            Ok::<_, DocumentTabsError>(())
        })();
        match result {
            Ok(()) => self.refresh_active_tab(hwnd),
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }

    pub(super) fn confirm_all_documents(&self, hwnd: HWND) -> bool {
        let pending = self.tabs.borrow().as_ref().map(|tabs| {
            let mut dirty = Vec::new();
            if self.preview.borrow().has_unsaved_changes() {
                dirty.push(tabs.active);
            }
            dirty.extend(tabs.inactive.iter().filter(|tab| tab.preview.has_unsaved_changes()).map(|tab| tab.id));
            (tabs.active, dirty)
        });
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
        for tab in &mut tabs.inactive {
            if let Some(recovery) = tab.recovery.as_mut() {
                let preview = &mut tab.preview;
                let state = recovery.poll(now, preview.dirty_version(), |version| preview.recovery_snapshot(version));
                if state == RecoveryUpdate::Failed {
                    preview.show_notice(RECOVERY_FAILED);
                }
            }
        }
    }

    fn tab_change_blocked(&self, hwnd: HWND) -> bool {
        let busy = self.model_job.borrow().is_some();
        if busy {
            self.set_notice(hwnd, "현재 AI 요청이 끝난 뒤 문서 탭을 바꾸세요.");
        }
        busy
    }

    fn exchange_tab(
        &self, active: DocumentTabId, preview: Preview, view: View, recovery: Option<AutoRecovery>,
        document_view: Option<DocumentViewBinding>,
    ) -> InactiveTab {
        let mut previous = self.preview.replace(preview);
        previous.cancel_pending_input();
        InactiveTab {
            id: active,
            preview: previous,
            view: self.view.replace(view),
            recovery: self.recovery.replace(recovery),
            document_view: self.document_view.replace(document_view),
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

fn tab_label(preview: &Preview, id: DocumentTabId) -> String {
    let Some(name) = preview.file_path().and_then(|path| path.file_name()) else {
        return format!("제목 없음 {}", id.get());
    };
    let name = name.to_string_lossy();
    let mut remaining = MAX_LABEL_UNITS;
    name.chars().take_while(|character| {
        let needed = character.len_utf16();
        if remaining < needed { return false }
        remaining -= needed;
        true
    }).map(|character| if character.is_control() { ' ' } else { character }).collect()
}
