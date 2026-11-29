use super::{WindowState, workspace_session_fixture};
use super::window_history_summary::SummaryScope;
use crate::{
    comparison_text::comparison_text, document_tabs::DocumentTabId, model_dialog::{SavedComparisonAction, show_saved_document_comparison},
    workspace_dialog::document_history::{HistoryComparison, choose_workspace_comparison},
};
use crate::workspace_session::WorkspaceSession;
use jueony_editor_native::{
    DocumentFormat, document_compare::ComparisonSide, document_history::compare_workspace_versions,
    workspaces::{WorkspaceId, WorkspaceRootError, WorkspaceStore},
};
use windows::Win32::Foundation::HWND;

#[path = "window_history_restore.rs"]
mod restore;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_history_pair_test.rs"]
mod tests;

impl WindowState {
    pub(super) fn open_current_document_history(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let Some(tab) = self.active_document_tab() else {
            return self.set_notice(hwnd, "이력을 확인할 문서 탭이 없습니다.");
        };
        let mut session = match WorkspaceSession::existing(workspace_session_fixture()) {
            Ok(Some(session)) => session,
            Ok(None) => return self.set_notice(hwnd, "먼저 업무를 선택하세요."),
            Err(_) => return self.set_notice(hwnd, "업무 상태를 읽을 수 없습니다."),
        };
        let Some(workspace) = session.active_workspace_id() else {
            return self.set_notice(hwnd, "먼저 업무를 선택하세요.");
        };
        let store = session.store_mut();
        let preview = self.preview.borrow();
        let Some(parent) = preview.file_path().and_then(std::path::Path::parent) else {
            drop(preview);
            return self.set_notice(hwnd, "문서를 저장한 뒤 버전 이력을 확인하세요.");
        };
        // Check ownership before lookup so a file in another workspace has a distinct notice.
        match store.resolve_work_root_save_parent(workspace, parent) {
            Ok(_) => {}
            Err(error) => {
                drop(preview);
                return self.set_notice(hwnd, match error {
                    WorkspaceRootError::NotAssigned => "현재 업무의 작업 폴더를 먼저 연결하세요.",
                    WorkspaceRootError::OutsideRoot => "현재 문서는 활성 업무의 작업 폴더에 속하지 않습니다.",
                    _ => "현재 문서의 업무 소유권을 확인할 수 없습니다.",
                });
            }
        }
        let format = preview.preferred_format();
        let document = preview.workspace_history_document_id(store, workspace);
        drop(preview);
        let document = match document {
            Ok(Some(document)) => document,
            Ok(None) => return self.set_notice(hwnd, "현재 문서에 저장된 버전 이력이 없습니다."),
            Err(_) => return self.set_notice(hwnd, "현재 문서의 버전 이력을 확인할 수 없습니다."),
        };
        self.compare_workspace_version(hwnd, store, tab, workspace, &document, format);
    }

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
        let tab_epoch = self.manual_model_tab_epoch.get();
        let same_document = || self.active_document_tab() == Some(tab)
            && self.manual_model_tab_epoch.get() == tab_epoch
            && self.preview.borrow().is_current_version(current);
        if !same_document() {
            return;
        }
        let binding_is_current = |store: &mut WorkspaceStore| {
            let preview = self.preview.borrow();
            preview.preferred_format() == format
                && preview.workspace_history_document_id(store, workspace).is_ok_and(|id| id.as_deref() == Some(document))
        };
        let file_name = self.preview.borrow().file_path().and_then(std::path::Path::file_name)
            .map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "제목 없음".into());
        let selection = match choose_workspace_comparison(hwnd, store, workspace, document, format, &file_name, same_document, binding_is_current) {
            Ok(Some(selection)) => selection,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Some(scope) = SummaryScope::capture(tab, current, store) else { return };
        let generation = store.state().revision();
        let (name, bytes, id) = match selection {
            HistoryComparison::Current { name, bytes, id } => (name, bytes, id),
            HistoryComparison::OpenCopy { bytes } => {
                if self.open_reviewed_document_copy(hwnd, &bytes, format) {
                    self.set_notice(hwnd, "선택한 저장본을 제목 없는 새 탭에 열었습니다.");
                }
                return;
            }
            HistoryComparison::Restore { name, id } => {
                self.restore_workspace_history(hwnd, store, tab, workspace, current, &name, &id);
                return;
            }
            HistoryComparison::Saved { mut before, mut after, mut comparison } => {
                loop {
                    let (left, right) = comparison_text(comparison.report());
                    let action = match show_saved_document_comparison(hwnd, &before, &after, &left, &right) {
                        Ok(SavedComparisonAction::Close) => {
                            self.publish_history_summary(hwnd, scope, comparison.report(), [&before, &after]);
                            return;
                        }
                        Ok(action) => action,
                        Err(error) => return self.set_notice(hwnd, error.to_string()),
                    };
                    if !same_document() || !binding_is_current(store) || store.refresh().is_err()
                        || store.state().active_workspace() != Some(workspace)
                        || store.state().revision() != generation
                    {
                        return self.set_notice(hwnd, "문서 또는 업무가 변경됐습니다. 이력을 다시 열어 주세요.");
                    }
                    if action == SavedComparisonAction::RestoreCompared {
                        self.restore_workspace_history(hwnd, store, tab, workspace, current,
                            &after, comparison.version_id(ComparisonSide::After));
                        return;
                    }
                    match compare_workspace_versions(store, workspace, document, format,
                        comparison.version_id(ComparisonSide::After), comparison.version_id(ComparisonSide::Before),
                    ) {
                        Ok(swapped) => comparison = Box::new(swapped),
                        Err(error) => return self.set_notice(hwnd, error.to_string()),
                    }
                    std::mem::swap(&mut before, &mut after);
                }
            }
        };
        let mut other = jueony_editor_native::open();
        let version = match other.open_document(&bytes) {
            Ok(version) => version,
            Err(_) => return self.set_notice(hwnd, "이력 문서를 열 수 없습니다."),
        };
        let restore_requested = std::cell::Cell::new(false);
        let report = self.show_open_document_comparison(hwnd, Some(tab), &other, version, Some(&name), Some(&restore_requested), || {
            same_document() && store.refresh().is_ok() && store.state().active_workspace() == Some(workspace)
        });
        if restore_requested.get() {
            if !same_document() || !binding_is_current(store) || store.refresh().is_err()
                || store.state().active_workspace() != Some(workspace) || store.state().revision() != generation
            {
                return self.set_notice(hwnd, "문서 또는 업무가 변경됐습니다. 이력을 다시 열어 주세요.");
            }
            self.restore_workspace_history(hwnd, store, tab, workspace, current, &name, &id);
            return;
        }
        if let Some(report) = report {
            let name_current = self.preview.borrow().file_path().and_then(std::path::Path::file_name)
                .map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "제목 없음".into());
            self.publish_current_history_summary(hwnd, scope, report, other, [&name_current, &name]);
        }
    }
}
