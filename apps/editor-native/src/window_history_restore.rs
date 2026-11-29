use super::WindowState;
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::{
    DocumentVersion, document_history::VersionId, workspaces::{WorkspaceId, WorkspaceStore},
};
use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::{
        IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW,
    }},
    core::{PCWSTR, w},
};

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_history_restore_test.rs"]
mod tests;

impl WindowState {
    pub(super) fn restore_workspace_history(
        &self, hwnd: HWND, store: &mut WorkspaceStore, tab: DocumentTabId,
        workspace: WorkspaceId, version: DocumentVersion, name: &str, id: &VersionId,
    ) {
        let epoch = self.manual_model_tab_epoch.get();
        let is_current = || self.active_document_tab() == Some(tab) && self.manual_model_tab_epoch.get() == epoch
            && self.preview.borrow().is_current_version(version);
        if !is_current() {
            self.set_notice(hwnd, "문서가 변경됐습니다. 이력을 다시 열어 주세요.");
            return;
        }
        let (review, dirty) = {
            let preview = self.preview.borrow();
            (preview.review_history_restore(store, workspace, id), preview.dirty_version().is_some())
        };
        let review = match review {
            Ok(review) => review,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let name = crate::model_dialog::display_single_line(name);
        let destination = self.preview.borrow().file_path().and_then(std::path::Path::file_name)
            .map(|file| crate::model_dialog::display_single_line(&file.to_string_lossy()))
            .unwrap_or_else(|| "현재 파일".into());
        let unsaved = if dirty { "현재 문서의 미저장 변경은 사라집니다." } else { "현재 문서에 미저장 변경이 없습니다." };
        let text: Vec<u16> = format!("저장본 ‘{name}’으로 현재 파일 ‘{destination}’을 교체합니다.\r\n{unsaved}\r\n\r\n복원하시겠습니까?")
            .encode_utf16().chain([0]).collect();
        let accepted = unsafe { MessageBoxW(Some(hwnd), PCWSTR(text.as_ptr()), w!("저장본 복원"), MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING) } == IDOK;
        let Some(approval) = review.respond(accepted) else { return };
        if !is_current() {
            self.set_notice(hwnd, "문서가 변경됐습니다. 이력을 다시 열어 주세요.");
            return;
        }
        let result = self.preview.borrow_mut().apply_history_restore(store, approval);
        let notice = match result {
            Ok(Ok(_)) => "파일을 복원하고 새 버전 이력을 기록했습니다.",
            Ok(Err(_)) => "파일은 복원됐지만 새 버전 이력을 기록하지 못했습니다.",
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        self.publish_accessible_page(None);
        self.clear_tsf_viewport();
        let mut preview = self.preview.borrow_mut();
        if let Some((binding, view)) = self.open_document_view(hwnd, &mut preview, false, Some(workspace)) {
            self.document_view.replace(Some(binding));
            self.view.set(view);
        } else {
            self.document_view.take();
            self.view.set(self.startup_view.get());
        }
        self.sync_active_tsf(&mut preview);
        drop(preview);
        self.set_notice(hwnd, notice);
        self.refresh_file_view(hwnd);
    }
}
