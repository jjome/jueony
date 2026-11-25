use super::*;
use crate::preview::table_cell_size::TableRowSplitReview;

impl WindowState {
    pub(super) fn capture_agent_table_row_split_request(&self, hwnd: HWND)
        -> std::result::Result<Option<TableRowSplitReview>, crate::agent_review::AgentEditError>
    {
        use windows::Win32::UI::WindowsAndMessaging::IDYES;
        let scope = self.next_style_scope().map_err(|_| crate::agent_review::AgentEditError::ChangedContext)?;
        let review = self.preview.borrow().prepare_agent_table_row_split(scope)?;
        let message = format!("{}\n\n선택한 행 위를 제안 대상으로 확인할까요?", review.comparison().after);
        let message: Vec<_> = message.encode_utf16().chain([0]).collect();
        if unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("표 나누기 행 경계 확인"),
                MB_YESNO | MB_DEFBUTTON2)
        } != IDYES {
            return Ok(None);
        }
        let scope = self.next_style_scope().map_err(|_| crate::agent_review::AgentEditError::ChangedContext)?;
        self.preview.borrow().check_agent_table_row_split(scope, &review)?;
        Ok(Some(review))
    }
}
