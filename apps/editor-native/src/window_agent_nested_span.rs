//! G132: captures the AI merge of selected cells in one row, or split of one merged cell, of a
//! table nested one level deep. The edit is proven on a copy before the model confirms slot 0.

use super::*;
use crate::agent_review::AgentEditError;
use crate::preview::nested_table_read::NestedSpanReview;

impl WindowState {
    pub(super) fn capture_agent_nested_span_request(&self, hwnd: HWND, split: bool)
        -> std::result::Result<Option<NestedSpanReview>, AgentEditError>
    {
        use windows::Win32::UI::WindowsAndMessaging::IDYES;
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return Err(AgentEditError::ChangedContext);
        }
        if !self.active_document_allows_cell_edit() {
            return Err(AgentEditError::ProtectedRange);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        let review = self.preview.borrow().prepare_agent_nested_span(scope, split)?;
        let question = if split { "선택한 중첩 표 병합 셀의 분할을 제안 대상으로 확인할까요?" }
            else { "선택한 중첩 표 셀의 병합을 제안 대상으로 확인할까요?" };
        let message = format!("{}\n\n{question}", review.comparison().after);
        let message: Vec<_> = message.encode_utf16().chain([0]).collect();
        if unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("중첩 표 셀 병합·나누기 확인"),
                MB_YESNO | MB_DEFBUTTON2)
        } != IDYES {
            return Ok(None);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        self.preview.borrow().check_agent_nested_span(scope, &review)?;
        Ok(Some(review))
    }
}
