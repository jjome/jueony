//! R10 — what a finished agent run leaves behind.
//!
//! A record holds counts and outcomes only. It never contains the instruction, document text,
//! a model reply, a file path or a model name, so storing it needs no new upload approval.

use serde::{Deserialize, Serialize};

use crate::agent_context::RunLimits;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    List,
    Read,
    ProposeEdit,
}

/// What happened to the document during the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEdit {
    /// No edit was proposed.
    None,
    Declined,
    Rejected,
    /// Approved, but equal to the current text. Nothing was committed.
    Unchanged,
    /// Committed as one undo unit and read back as approved.
    AppliedVerified,
    /// Committed as one undo unit, but the read-back did not confirm it.
    AppliedUnverified,
}

impl RunEdit {
    pub fn changed_document(self) -> bool {
        matches!(self, Self::AppliedVerified | Self::AppliedUnverified)
    }
}

/// Why the run stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEnd {
    Completed,
    Cancelled,
    /// The document, tab, workspace or transmission policy changed under the run.
    Stale,
    TurnLimit,
    ToolLimit,
    InputLimit,
    TimeLimit,
    ReadBudget,
    /// The model repeated a tool call it had already made.
    Duplicate,
    /// A step arrived that the current state does not allow, such as a second edit.
    InvalidSequence,
    /// The model proposed an edit before reading the whole approved range.
    UnreadEdit,
    /// The model asked for an address outside the approved range.
    OutsideScope,
    InvalidResponse,
    Refused,
    RequestFailed,
    /// A second transient provider failure after the one permitted replan.
    RetryLimit,
    EditDeclined,
    EditRejected,
    /// The edit was committed but could not be confirmed by reading it back.
    Unverified,
    /// G018: the model asked for a step the run does not support, or said the request needs one.
    /// Nothing was proposed or changed.
    Unsupported,
}

impl RunEnd {
    /// A short sentence for the status line.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Completed => "AI 실행을 마쳤습니다.",
            Self::Cancelled => "AI 실행을 취소했습니다.",
            Self::Stale => "문서, 탭, 업무 또는 전송 정책이 바뀌어 AI 실행을 중단했습니다.",
            Self::TurnLimit => "승인한 모델 요청 횟수에 도달해 AI 실행을 중단했습니다.",
            Self::ToolLimit => "승인한 문서 조회 횟수에 도달해 AI 실행을 중단했습니다.",
            Self::InputLimit => "승인한 전송 글자 수에 도달해 AI 실행을 중단했습니다.",
            Self::TimeLimit => "승인한 실행 시간을 넘어 AI 실행을 중단했습니다.",
            Self::ReadBudget => "문서 읽기 한도를 넘는 요청이어서 AI 실행을 중단했습니다.",
            Self::Duplicate => "모델이 같은 조회를 반복해 AI 실행을 중단했습니다.",
            Self::InvalidSequence => "현재 단계에서 허용하지 않는 요청이어서 AI 실행을 중단했습니다.",
            Self::UnreadEdit => "읽지 않은 범위의 편집 제안이어서 AI 실행을 중단했습니다.",
            Self::OutsideScope => "승인한 범위 밖의 요청이어서 AI 실행을 중단했습니다.",
            Self::InvalidResponse => "모델 응답을 해석할 수 없어 AI 실행을 중단했습니다.",
            Self::Refused => "모델이 응답을 거절해 AI 실행을 중단했습니다.",
            Self::RequestFailed => "모델 요청에 실패해 AI 실행을 중단했습니다.",
            Self::RetryLimit => "모델 요청이 다시 실패해 AI 실행을 중단했습니다.",
            Self::EditDeclined => "편집 제안을 승인하지 않아 AI 실행을 마쳤습니다.",
            Self::EditRejected => "편집 제안을 적용할 수 없어 AI 실행을 중단했습니다.",
            Self::Unverified => "편집을 적용했지만 결과를 확인하지 못해 AI 실행을 중단했습니다.",
            Self::Unsupported => "AI 실행이 지원하지 않는 작업이어서 문서를 바꾸지 않고 중단했습니다.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AgentRunRecord {
    pub limits: RunLimits,
    /// Turns the run started, including one cancelled, failed or blocked before sending.
    pub model_turns: usize,
    /// Tools the run executed, in order.
    pub tools: Vec<ToolKind>,
    pub read_characters: usize,
    pub input_characters: usize,
    pub replanned: bool,
    pub edit: RunEdit,
    pub end: RunEnd,
}

impl AgentRunRecord {
    /// Whether the counts and outcomes can describe one real run.
    pub fn is_consistent(&self) -> bool {
        let proposals = self.tools.iter().filter(|tool| **tool == ToolKind::ProposeEdit).count();
        let reads = self.tools.len() - proposals;
        self.limits.checked().is_some()
            && self.model_turns <= self.limits.model_turns
            && self.input_characters <= self.limits.input_characters
            && reads <= self.limits.tool_calls
            && proposals <= 1
            // A run stopped while its proposal awaited review has a proposal and no edit outcome.
            && (self.edit == RunEdit::None || proposals == 1)
            && (self.end == RunEnd::EditDeclined) == (self.edit == RunEdit::Declined)
            && (self.end == RunEnd::EditRejected) == (self.edit == RunEdit::Rejected)
            && (self.end == RunEnd::Unverified) == (self.edit == RunEdit::AppliedUnverified)
            && (self.end != RunEnd::Unsupported || (self.edit == RunEdit::None && proposals == 0))
    }

    /// One line for the status bar or a chat activity entry.
    pub fn summary(&self) -> String {
        let edit = match self.edit {
            RunEdit::None => "편집 제안 없음",
            RunEdit::Declined => "편집 미승인",
            RunEdit::Rejected => "편집 거절됨",
            RunEdit::Unchanged => "변경 없음",
            RunEdit::AppliedVerified => "편집 적용·확인",
            RunEdit::AppliedUnverified => "편집 적용·미확인",
        };
        format!(
            "{} 모델 요청 {}/{}회 · 문서 조회 {}회 · 읽은 글자 {}자 · {edit}",
            self.end.describe(), self.model_turns, self.limits.model_turns,
            self.tools.iter().filter(|tool| **tool != ToolKind::ProposeEdit).count(), self.read_characters,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunRecordError {
    Inconsistent,
    Unavailable,
}

/// Where finished runs are recorded. A failure to record never changes the run's document outcome.
pub trait RunRecordPort {
    fn record(&mut self, record: &AgentRunRecord) -> Result<(), RunRecordError>;
}

/// Records for the life of one window. Nothing is written to disk.
#[derive(Default)]
pub struct SessionRunRecords(Vec<AgentRunRecord>);

impl SessionRunRecords {
    pub const CAPACITY: usize = 64;

    pub fn latest(&self) -> Option<&AgentRunRecord> {
        self.0.last()
    }

    pub fn all(&self) -> &[AgentRunRecord] {
        &self.0
    }
}

impl RunRecordPort for SessionRunRecords {
    fn record(&mut self, record: &AgentRunRecord) -> Result<(), RunRecordError> {
        if !record.is_consistent() {
            return Err(RunRecordError::Inconsistent);
        }
        if self.0.len() == Self::CAPACITY {
            self.0.remove(0);
        }
        self.0.push(record.clone());
        Ok(())
    }
}
