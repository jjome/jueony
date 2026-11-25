use super::WindowState;
use crate::{document_tabs::DocumentTabId, workspace_dialog::document_history::choose_workspace_version};
use jueony_editor_native::{DocumentFormat, workspaces::{WorkspaceId, WorkspaceStore}};
use windows::Win32::Foundation::HWND;

impl WindowState {
    /// The caller resolves the persisted document ID and format for this active tab.
    pub(super) fn compare_workspace_version(
        &self, hwnd: HWND, store: &mut WorkspaceStore, tab: DocumentTabId,
        workspace: WorkspaceId, document: &str, format: DocumentFormat,
    ) {
        if self.active_document_tab() != Some(tab) || !self.begin_file_prompt(hwnd) {
            return;
        }
        self.compare_workspace_version_in_prompt(hwnd, store, tab, workspace, document, format);
        self.end_file_prompt(hwnd);
    }

    fn compare_workspace_version_in_prompt(
        &self, hwnd: HWND, store: &mut WorkspaceStore, tab: DocumentTabId,
        workspace: WorkspaceId, document: &str, format: DocumentFormat,
    ) {
        let current = self.preview.borrow().document_version();
        let same_document = || self.active_document_tab() == Some(tab)
            && self.preview.borrow().is_current_version(current);
        if !same_document() {
            return;
        }
        let bytes = match choose_workspace_version(hwnd, store, workspace, document, format, same_document) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let mut other = jueony_editor_native::open();
        let version = match other.open_document(&bytes) {
            Ok(version) => version,
            Err(_) => return self.set_notice(hwnd, "이력 문서를 열 수 없습니다."),
        };
        self.show_open_document_comparison(hwnd, Some(tab), &other, version, || {
            same_document() && store.refresh().is_ok() && store.state().active_workspace() == Some(workspace)
        });
    }
}
