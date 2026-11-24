use super::{WindowState, invalidate};
use crate::agent_review::{AgentReviewText, AgentToolCall, AgentToolPortError, WindowAgentReview};
use crate::model_dialog::confirm_agent_edit;
use jueony_editor_native::model_runtime::Cancellation;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetFocus, IsWindowEnabled, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{IsChild, IsWindow, PostMessageW, WM_APP};

pub(super) const AGENT_APPLY_MESSAGE: u32 = WM_APP + 32;
static NEXT_REVIEW: AtomicUsize = AtomicUsize::new(1);

pub(super) struct QueuedAgentReview {
    id: usize,
    review: WindowAgentReview,
    confirmed: bool,
}

impl WindowState {
    pub(super) fn review_agent_tools(
        &self, hwnd: HWND, review: WindowAgentReview, calls: Vec<AgentToolCall>,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive(calls));
    }

    pub(super) fn review_openai_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_openai_response(bytes, cancellation));
    }

    pub(super) fn review_anthropic_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_anthropic_response(bytes, cancellation));
    }

    pub(super) fn review_gemini_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_gemini_response(bytes, cancellation));
    }

    pub(super) fn review_hyperclova_tools(
        &self, hwnd: HWND, review: WindowAgentReview, bytes: &[u8], cancellation: &Cancellation,
    ) {
        self.review_agent_response(hwnd, review, |review| review.receive_hyperclova_response(bytes, cancellation));
    }

    fn review_agent_response(
        &self, hwnd: HWND, mut review: WindowAgentReview,
        receive: impl FnOnce(&mut WindowAgentReview) -> Result<AgentReviewText, AgentToolPortError>,
    ) {
        if self.agent_review.borrow().is_some() {
            return self.set_notice(hwnd, "이미 검토 중인 AI 제안이 있습니다.");
        }
        if !self.preview.borrow().is_current_version(review.version()) {
            return self.set_notice(hwnd, "응답을 기다리는 동안 문서가 바뀌어 이 제안은 적용할 수 없습니다.");
        }
        if !self.preview.borrow().matches_agent_review_selection(&review) {
            return self.set_notice(hwnd, "응답을 기다리는 동안 선택 범위가 바뀌어 이 제안을 표시할 수 없습니다.");
        }
        let AgentReviewText { before, after, changed } = match receive(&mut review) {
            Ok(previews) => previews,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if changed == 0 {
            return self.set_notice(hwnd, "변경 전과 변경 후가 같습니다.");
        }
        let Ok(id) = NEXT_REVIEW.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1)) else {
            return self.set_notice(hwnd, "AI 검토 요청을 시작할 수 없습니다.");
        };
        self.agent_review.replace(Some(QueuedAgentReview { id, review, confirmed: false }));

        let original_focus = unsafe { GetFocus() };
        let accepted = confirm_agent_edit(hwnd, &before, &after);
        restore_review_focus(hwnd, original_focus);

        // A close event can cancel the review while the owned modal pumps messages.
        let mut slot = self.agent_review.borrow_mut();
        let Some(pending) = slot.as_mut().filter(|pending| pending.id == id) else { return };
        let notice = match accepted {
            Ok(true) => match pending.review.confirm() {
                Ok(()) => {
                    pending.confirmed = true;
                    if unsafe { PostMessageW(Some(hwnd), AGENT_APPLY_MESSAGE, WPARAM(id), Default::default()) }.is_ok() {
                        return;
                    }
                    "AI 제안 적용을 예약하지 못했습니다.".to_owned()
                }
                Err(error) => error.to_string(),
            }
            Ok(false) => "AI 제안 적용을 취소했습니다.".to_owned(),
            Err(error) => error.to_string(),
        };
        slot.take();
        drop(slot);
        self.set_notice(hwnd, notice);
    }

    pub(super) fn cancel_agent_review(&self) {
        if let Some(mut pending) = self.agent_review.borrow_mut().take() {
            pending.review.cancel();
        }
    }

    pub(super) fn apply_queued_agent_review(&self, hwnd: HWND, id: usize) {
        let review = {
            let mut slot = self.agent_review.borrow_mut();
            if !slot.as_ref().is_some_and(|pending| pending.id == id && pending.confirmed) {
                return;
            }
            slot.take().expect("matching pending review").review
        };
        if self.file_prompt.get() || self.tsf_is_composing() {
            return self.set_notice(hwnd, "열린 대화상자나 한글 입력 조합 때문에 AI 제안 적용을 취소했습니다.");
        }
        let notice = {
            let mut preview = self.preview.borrow_mut();
            match preview.apply_agent_tool_review(review) {
                Ok(true) => {
                    self.sync_active_tsf(&mut preview);
                    preview.page().is_some().then(|| "AI 제안을 본문에 적용했습니다.".to_owned())
                }
                Ok(false) => Some("변경 전과 변경 후가 같습니다.".to_owned()),
                Err(error) => Some(error.to_string()),
            }
        };
        if let Some(notice) = notice {
            self.set_notice(hwnd, notice);
        } else {
            invalidate(hwnd);
        }
    }
}

fn restore_review_focus(owner: HWND, previous: HWND) {
    unsafe {
        let current = GetFocus();
        if GetActiveWindow() == owner
            && (current == owner || current.0.is_null())
            && IsWindow(Some(previous)).as_bool()
            && IsWindowEnabled(previous).as_bool()
            && (previous == owner || IsChild(owner, previous).as_bool())
        {
            let _ = SetFocus(Some(previous));
        }
    }
}
