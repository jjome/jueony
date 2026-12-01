//! N006: captures the AI one-line replacement of the selected nested cell. The replacement is typed
//! on this device and proven on a copy before the model confirms slot 0.

use super::*;
use crate::agent_review::AgentEditError;
use crate::preview::nested_table_read::NestedCellTextReview;

impl WindowState {
    pub(super) fn capture_agent_nested_cell_text_request(&self, hwnd: HWND)
        -> std::result::Result<Option<NestedCellTextReview>, AgentEditError>
    {
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return Err(AgentEditError::ChangedContext);
        }
        if !self.active_document_allows_cell_edit() {
            return Err(AgentEditError::ProtectedRange);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        let target = self.preview.borrow().capture_agent_nested_cell_text(scope)?;
        let Some(replacement) = crate::story_dialog::edit_single_line(
            hwnd, "AI 중첩 셀 한 줄 바꾸기",
            "셀 문단 전체를 바꿀 문구를 입력하세요. 문자·숫자와 단어 사이 공백 한 칸만, 최대 64자. 입력값은 이 장치에만 남습니다.",
            target.source(),
        ).map_err(|_| AgentEditError::InvalidReplacement)? else { return Ok(None); };
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) || !self.active_document_allows_cell_edit() {
            return Err(AgentEditError::ChangedContext);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        self.preview.borrow().prepare_agent_nested_cell_text(scope, target, replacement).map(Some)
    }
}
