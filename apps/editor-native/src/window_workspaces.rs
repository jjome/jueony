use super::*;

impl WindowState {
    pub(super) fn open_workspaces(&self, hwnd: HWND) {
        if self.file_prompt.replace(true) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if self.close_find_dialog() && self.drain_tsf(hwnd, false) && !self.tsf_is_composing() {
            self.close_chat_pane(hwnd);
            let result = WorkspaceSession::for_management(workspace_session_fixture())
                .and_then(|session| session.manage(|store| {
                    let active = |store: &WorkspaceStore| {
                        let state = store.state();
                        state.active_workspace().and_then(|id| state.workspace(id).map(|workspace| (id, workspace.active_thread())))
                    };
                    let before = active(store);
                    let revision = store.state().revision();
                    let result = show_workspace_dialog(hwnd, store);
                    if store.state().revision() != revision {
                        self.cell_endnote_read.borrow_mut().take();
                    }
                    if active(store) != before {
                        let mut preview = self.preview.borrow_mut();
                        preview.clear_rectangle_triple_focus();
                        preview.clear_picture_pair_focus();
                        drop(preview);
                        self.candidate_workspace_changed(hwnd);
                        invalidate(hwnd);
                    }
                    result
                }));
            match result {
                Ok(notice) => self.set_notice(hwnd, notice),
                Err(error) => show_file_error(hwnd, &error.to_string()),
            }
        } else {
            self.set_notice(hwnd, "한글 입력 조합이나 열린 대화상자를 마친 뒤 업무 관리를 여세요.");
        }
        self.file_prompt.set(false);
        self.refresh_workspace_pane_label();
        self.update_tab_name();
        self.refresh_requested_chat_pane(hwnd);
        self.tsf_update(hwnd);
    }
}
