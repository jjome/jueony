use std::cell::RefCell;

use crate::agent_review::{AgentReviewText, AgentToolPortError, WindowAgentReview};
use crate::model_session::ModelSession;
use crate::preview::Preview;

pub(crate) enum ReviewDecision {
    Ignored,
    Queue,
    Notice(String),
}

pub(crate) enum ReviewApplication {
    Ignored,
    Changed,
    Notice(String),
}

impl ModelSession {
    pub(crate) fn prepare_document_review(
        &self, preview: &Preview, mut review: WindowAgentReview,
        receive: impl FnOnce(&mut WindowAgentReview) -> Result<AgentReviewText, AgentToolPortError>,
    ) -> Result<(usize, AgentReviewText), String> {
        if self.has_review() {
            return Err("이미 검토 중인 AI 제안이 있습니다.".into());
        }
        if !preview.is_current_version(review.version()) {
            return Err("응답을 기다리는 동안 문서가 바뀌어 이 제안은 적용할 수 없습니다.".into());
        }
        if !preview.matches_agent_review_selection(&review) {
            return Err("응답을 기다리는 동안 선택 범위가 바뀌어 이 제안을 표시할 수 없습니다.".into());
        }
        let comparison = receive(&mut review).map_err(|error| error.to_string())?;
        if comparison.changed == 0 {
            return Err("변경 전과 변경 후가 같습니다.".into());
        }
        let id = self.stage_review(review).ok_or("AI 검토 요청을 시작할 수 없습니다.")?;
        Ok((id, comparison))
    }

    pub(crate) fn resolve_document_review(&self, id: usize, decision: Result<bool, String>) -> ReviewDecision {
        // The modal can pump messages that close the owner and cancel the review.
        if !self.is_review(id) {
            return ReviewDecision::Ignored;
        }
        let message = match decision {
            Ok(true) => match self.confirm_review(id) {
                Some(Ok(())) => return ReviewDecision::Queue,
                Some(Err(error)) => error.to_string(),
                None => return ReviewDecision::Ignored,
            },
            Ok(false) => "AI 제안 적용을 취소했습니다.".into(),
            Err(error) => error,
        };
        self.discard_document_review(id);
        ReviewDecision::Notice(message)
    }

    pub(crate) fn discard_document_review(&self, id: usize) {
        if self.is_review(id) {
            self.cancel_review();
        }
    }

    pub(crate) fn apply_document_review(
        &self, id: usize, preview: &RefCell<Preview>, blocked: impl FnOnce() -> bool,
    ) -> ReviewApplication {
        let Some(review) = self.take_review(id) else { return ReviewApplication::Ignored };
        if blocked() {
            return ReviewApplication::Notice("열린 대화상자나 한글 입력 조합 때문에 AI 제안 적용을 취소했습니다.".into());
        }
        match preview.borrow_mut().apply_agent_tool_review(review) {
            Ok(true) => ReviewApplication::Changed,
            Ok(false) => ReviewApplication::Notice("변경 전과 변경 후가 같습니다.".into()),
            Err(error) => ReviewApplication::Notice(error.to_string()),
        }
    }
}
