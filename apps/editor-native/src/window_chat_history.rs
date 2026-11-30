use super::*;

impl WindowState {
    pub(super) fn open_chat_history(&self, hwnd: HWND) {
        let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            let session = WorkspaceSession::existing(workspace_session_fixture())?;
            let (workspace, thread) = session.as_ref().and_then(WorkspaceSession::active_chat)
                .ok_or("기록을 볼 업무 채팅을 먼저 선택하세요.")?;
            show_workspace_chat(hwnd, workspace, thread)?;
            Ok(())
        })();
        if let Err(error) = result {
            self.set_notice(hwnd, error.to_string());
        }
    }
}
