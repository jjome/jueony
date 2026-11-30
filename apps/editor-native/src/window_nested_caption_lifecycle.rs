//! Local step before an Agent request that adds or deletes a nested table caption.
//!
//! A new caption is typed here and stays on this device. A deletion needs no input: the
//! stored caption is shown in the edit review after the model confirms the fixed slot.

use windows::Win32::Foundation::HWND;

use jueony_editor_native::{NestedCaptionDirection, NestedVerticalCaption};

use crate::agent_review::AgentEditError;
use crate::preview::nested_table_read::{PositionedNestedCaptionReview, nested_caption_label};

use super::super::WindowState;

impl WindowState {
    pub(in crate::window) fn capture_agent_nested_caption_lifecycle_request(
        &self, hwnd: HWND, direction: NestedVerticalCaption, create: bool,
    ) -> Result<Option<PositionedNestedCaptionReview>, AgentEditError> {
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
            return Err(AgentEditError::ChangedContext);
        }
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        let target = self.preview.borrow().capture_agent_nested_caption_lifecycle(scope, direction, create)?;
        let text = if create {
            let label = nested_caption_label(NestedCaptionDirection::Vertical(direction));
            let Some(text) = crate::story_dialog::edit_single_line(
                hwnd, &format!("AI 중첩 표 {label} 캡션 추가"),
                "추가할 한 줄의 캡션을 입력하세요. 입력값은 이 장치에만 남습니다.", "",
            ).map_err(|_| AgentEditError::InvalidReplacement)? else { return Ok(None); };
            if self.tsf_is_composing() || !self.drain_tsf(hwnd, true) {
                return Err(AgentEditError::ChangedContext);
            }
            Some(text)
        } else {
            None
        };
        let scope = self.next_style_scope().map_err(|_| AgentEditError::ChangedContext)?;
        self.preview.borrow().prepare_agent_nested_caption_lifecycle(scope, target, text).map(Some)
    }
}
