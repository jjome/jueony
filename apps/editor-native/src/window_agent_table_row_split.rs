use super::*;
use crate::preview::table_cell_size::TableRowSplitReview;

impl WindowState {
    pub(super) fn capture_agent_table_row_split_request(&self, hwnd: HWND)
        -> std::result::Result<Option<TableRowSplitReview>, crate::agent_review::AgentEditError>
    {
        use windows::Win32::UI::WindowsAndMessaging::IDYES;
        let tab = self.active_document_tab();
        let review = self.preview.borrow().prepare_agent_table_row_split(tab.map(|id| id.get()))?;
        let message = format!("{}\n\n선택한 행 위를 제안 대상으로 확인할까요?", review.comparison().after);
        let message: Vec<_> = message.encode_utf16().chain([0]).collect();
        if unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("표 나누기 행 경계 확인"),
                MB_YESNO | MB_DEFBUTTON2)
        } != IDYES {
            return Ok(None);
        }
        self.preview.borrow().check_agent_table_row_split(self.active_document_tab().map(|id| id.get()), &review)?;
        Ok(Some(review))
    }
}
