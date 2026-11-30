//! Keeps the saved documents open in this window's tabs for the active
//! workspace and reopens them on request (업무 → 이전에 열었던 문서 다시 열기).
//!
//! Only documents opened from a file under the active workspace are listed.
//! Unsaved changes are kept by automatic recovery, so reopening reads each
//! file as it is on disk.

use std::{cell::Cell, path::Path};

use super::{HWND, ProfileArea, WindowState};
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::workspaces::{MAX_OPEN_TABS, OpenTabList, OpenTabStore, WorkspaceId};

thread_local! {
    /// Tab changes made while reopening are recorded once, at the end.
    static REOPENING: Cell<bool> = const { Cell::new(false) };
}

impl WindowState {
    fn open_tabs_store(&self) -> Option<(OpenTabStore, WorkspaceId)> {
        let profile = self.view_profile.try_borrow().ok()?.clone()?;
        let directory = profile.with_area(ProfileArea::Workspaces).existing().ok().flatten()?;
        let workspace = crate::workspace_session::WorkspaceSession::store_at(&directory).ok()?.state().active_workspace()?;
        Some((crate::workspace_session::WorkspaceSession::open_tab_store_at(&directory, workspace).ok()?, workspace))
    }

    /// Saved documents of `workspace` in tab order, and the active one.
    fn open_tab_list(&self, workspace: WorkspaceId) -> Option<OpenTabList> {
        let tabs = self.tabs.try_borrow().ok()?;
        let tabs = tabs.as_ref()?;
        let active_binding = self.document_view.try_borrow().ok()?;
        let active = tabs.session.active();
        let mut list = OpenTabList::default();
        for entry in tabs.session.entries() {
            let binding = if entry.id == active {
                active_binding.as_ref()
            } else {
                tabs.session.parked_document(entry.id).and_then(|document| document.document_view.as_ref())
            };
            let Some(path) = binding.and_then(|binding| binding.tab_entry(workspace)) else { continue };
            if list.documents.len() == MAX_OPEN_TABS || list.documents.iter().any(|known| known == path) {
                continue;
            }
            if entry.id == active {
                list.active = Some(list.documents.len());
            }
            list.documents.push(path.to_path_buf());
        }
        Some(list)
    }

    fn tab_for_document(&self, workspace: WorkspaceId, path: &Path) -> Option<DocumentTabId> {
        let tabs = self.tabs.try_borrow().ok()?;
        let tabs = tabs.as_ref()?;
        let active_binding = self.document_view.try_borrow().ok()?;
        let active = tabs.session.active();
        tabs.session.entries().iter().find(|entry| {
            let binding = if entry.id == active {
                active_binding.as_ref()
            } else {
                tabs.session.parked_document(entry.id).and_then(|document| document.document_view.as_ref())
            };
            binding.and_then(|binding| binding.tab_entry(workspace)) == Some(path)
        }).map(|entry| entry.id)
    }

    /// Records the current tabs of the active workspace. Failures are silent:
    /// the list is a convenience and never blocks a tab change.
    pub(super) fn persist_open_tabs(&self) {
        if REOPENING.get() {
            return;
        }
        let Some((store, workspace)) = self.open_tabs_store() else { return };
        let Some(list) = self.open_tab_list(workspace) else { return };
        let _ = store.save(&list);
    }

    pub(super) fn reopen_previous_tabs(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let Some((store, workspace)) = self.open_tabs_store() else {
            return self.set_notice(hwnd, "업무를 선택한 뒤 이전에 열었던 문서를 다시 여세요.");
        };
        let list = match store.load() {
            Ok(Some(list)) if !list.documents.is_empty() => list,
            Ok(_) => return self.set_notice(hwnd, "이 업무에는 다시 열 문서 기록이 없습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let already_open = self.open_tab_list(workspace).unwrap_or_default();
        REOPENING.set(true);
        let (mut opened, mut skipped) = (0usize, 0usize);
        for path in &list.documents {
            if already_open.documents.contains(path) {
                continue;
            }
            if path.is_file() && self.create_document_tab(hwnd, Some(path.clone())) {
                opened += 1;
            } else {
                skipped += 1;
            }
        }
        let active = list.active.and_then(|index| list.documents.get(index))
            .and_then(|path| self.tab_for_document(workspace, path));
        if let Some(id) = active {
            let _ = self.activate_document_tab(hwnd, id);
        }
        REOPENING.set(false);
        self.persist_open_tabs();
        self.set_notice(hwnd, if skipped == 0 {
            format!("이전에 열었던 문서 {opened}개를 다시 열었습니다.")
        } else {
            format!("이전에 열었던 문서 {opened}개를 다시 열었습니다. 찾을 수 없거나 열 수 없는 문서 {skipped}개는 건너뛰었습니다.")
        });
    }
}
