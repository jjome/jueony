use super::{WindowState, invalidate};
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::agent_review::{
    AddBookmarkCall, AgentReviewText, AgentToolCall, AgentToolPortError, BookmarkTarget, DeleteBookmarkCall, DeleteBookmarkTarget,
    RenameBookmarkCall, RenameBookmarkTarget, SplitPrimaryCall, SplitPrimaryTarget, WindowAgentReview,
};
use crate::model_dialog::confirm_agent_edit;
use jueony_editor_native::model_runtime::Cancellation;
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetFocus, IsWindowEnabled, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{IsChild, IsWindow, PostMessageW, WM_APP};

pub(super) const AGENT_APPLY_MESSAGE: u32 = WM_APP + 32;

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
        &self, hwnd: HWND, review: WindowAgentReview,
        receive: impl FnOnce(&mut WindowAgentReview) -> Result<AgentReviewText, AgentToolPortError>,
    ) {
        let staged = self.model_session.prepare_document_review(&self.preview.borrow(), review, receive);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    /// Internal entry point for point-bookmark proposals. Provider responses do not route here.
    pub(super) fn review_agent_bookmark(&self, hwnd: HWND, target: BookmarkTarget, calls: Vec<AddBookmarkCall>) {
        let staged = self.model_session.prepare_bookmark_review(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_bookmark_rename(&self, hwnd: HWND, target: RenameBookmarkTarget, calls: Vec<RenameBookmarkCall>) {
        let staged = self.model_session.prepare_bookmark_rename(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_bookmark_delete(&self, hwnd: HWND, target: DeleteBookmarkTarget, calls: Vec<DeleteBookmarkCall>) {
        let staged = self.model_session.prepare_bookmark_delete(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_split_primary(&self, hwnd: HWND, target: SplitPrimaryTarget, calls: &[SplitPrimaryCall]) {
        let staged = self.model_session.prepare_split_primary(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_replace_primary(
        &self, hwnd: HWND, target: crate::agent_review::ReplacePrimaryTarget, calls: &[crate::agent_review::ReplacePrimaryCall],
    ) {
        let staged = self.model_session.prepare_replace_primary(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    pub(super) fn review_agent_subdivision(
        &self, hwnd: HWND, target: crate::agent_review::SubdivisionTarget,
        calls: Option<&[crate::agent_review::SubdivisionCall]>,
    ) {
        let staged = self.model_session.prepare_subdivision(&self.preview.borrow(), target, calls);
        self.confirm_staged_agent_review(hwnd, staged);
    }

    fn confirm_staged_agent_review(&self, hwnd: HWND, staged: Result<(usize, AgentReviewText), String>) {
        let (id, comparison) = match staged {
            Ok(staged) => staged,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let original_focus = unsafe { GetFocus() };
        let accepted = confirm_agent_edit(hwnd, &comparison.before, &comparison.after);
        restore_review_focus(hwnd, original_focus);

        match self.model_session.resolve_document_review(id, accepted.map_err(|error| error.to_string())) {
            ReviewDecision::Ignored => {}
            ReviewDecision::Notice(message) => self.set_notice(hwnd, message),
            ReviewDecision::Queue => {
                if unsafe { PostMessageW(Some(hwnd), AGENT_APPLY_MESSAGE, WPARAM(id), Default::default()) }.is_err() {
                    self.model_session.discard_document_review(id);
                    self.set_notice(hwnd, "AI 제안 적용을 예약하지 못했습니다.");
                }
            }
        }
    }

    pub(super) fn cancel_agent_review(&self) {
        self.model_session.cancel_review();
    }

    pub(super) fn apply_queued_agent_review(&self, hwnd: HWND, id: usize) {
        match self.model_session.apply_document_review(id, &self.preview, || {
            self.file_prompt.get() || self.tsf_is_composing()
        }) {
            ReviewApplication::Ignored => {}
            ReviewApplication::Notice(message) => self.set_notice(hwnd, message),
            ReviewApplication::Changed => {
                let visible = {
                    let mut preview = self.preview.borrow_mut();
                    self.sync_active_tsf(&mut preview);
                    preview.page().is_some()
                };
                if visible {
                    self.set_notice(hwnd, "AI 제안을 본문에 적용했습니다.");
                } else {
                    invalidate(hwnd);
                }
            }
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
