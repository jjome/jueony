use std::{ops::Range, sync::atomic::{AtomicBool, Ordering}};

use serde::Deserialize;
use serde_json::json;

use crate::{Jueony, Paragraph, document_context::{ApprovedDocumentContext, ContextError, ParagraphList}, model_runtime::ModelFailure};

pub const MAX_TOOL_CALLS: usize = 8;
const MAX_JSON_REPLY_BYTES: usize = 1024;

/// Serializes observations and admits only read actions for one previously approved span.
/// Transport and its per-request approval remain the responsibility of the caller.
pub struct ScopedReadWire {
    paragraph: Paragraph,
    characters: Range<usize>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum WireReply {
    List { section: usize, offset: usize },
    Read { paragraph: Paragraph, start: usize, count: usize },
    Complete {},
}

impl ScopedReadWire {
    pub fn new(paragraph: Paragraph, characters: Range<usize>) -> Option<Self> {
        let count = characters.end.checked_sub(characters.start)?;
        (1..=crate::document_context::MAX_READ_CHARACTERS).contains(&count)
            .then_some(Self { paragraph, characters })
    }

    pub fn encode_observation(&self, observation: &Observation) -> Result<Vec<u8>, PlannerFailure> {
        let observed = match observation {
            Observation::Start => json!({"kind":"start"}),
            Observation::Listed(list) => json!({
                "kind":"list", "paragraphs":list.paragraphs.iter()
                    .filter(|address| **address == self.paragraph).collect::<Vec<_>>(),
            }),
            Observation::Read { paragraph, text, characters, .. }
                if *paragraph == self.paragraph && characters.start >= self.characters.start
                    && characters.end <= self.characters.end
                    && characters.end.checked_sub(characters.start) == Some(text.chars().count()) => json!({
                    "kind":"read","paragraph":paragraph,"text":text,
                    "start":characters.start,"end":characters.end,
                }),
            Observation::Read { .. } => return Err(PlannerFailure::Refused),
        };
        serde_json::to_vec(&json!({"observation":observed})).map_err(|_| PlannerFailure::InvalidResponse)
    }

    pub fn decode_action(&self, response: &[u8]) -> Result<ReadAction, PlannerFailure> {
        match Self::decode_reply(response)? {
            WireReply::List { section, offset } if section == self.paragraph.section && offset == 0 =>
                Ok(ReadAction::List { section, offset }),
            WireReply::Read { paragraph, start, count }
                if paragraph == self.paragraph && count != 0 && start >= self.characters.start
                    && start.checked_add(count).is_some_and(|end| end <= self.characters.end) =>
                Ok(ReadAction::Read { paragraph, start, count }),
            WireReply::Complete {} => Ok(ReadAction::Confirm),
            _ => Err(PlannerFailure::Refused),
        }
    }

    pub(crate) fn proposed_whole_paragraph(response: &[u8]) -> Option<Paragraph> {
        let WireReply::Read { paragraph, start: 0, count: crate::document_context::MAX_READ_CHARACTERS } =
            Self::decode_reply(response).ok()? else { return None };
        Some(paragraph)
    }

    fn decode_reply(response: &[u8]) -> Result<WireReply, PlannerFailure> {
        if response.len() > MAX_JSON_REPLY_BYTES {
            return Err(PlannerFailure::InvalidResponse);
        }
        serde_json::from_slice(response).map_err(|_| PlannerFailure::InvalidResponse)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadAction {
    List { section: usize, offset: usize },
    Read { paragraph: Paragraph, start: usize, count: usize },
    Confirm,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Observation {
    Start,
    Listed(ParagraphList),
    Read {
        paragraph: Paragraph,
        text: String,
        characters: Range<usize>,
        next_offset: Option<usize>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadLoopError {
    Closed,
    Cancelled,
    Duplicate,
    CallLimit,
    InvalidSequence,
    PlannerFailed(PlannerFailure),
    RetryLimit,
    ReplanApprovalRequired,
    ModelPlanRequired,
    TabChanged,
    Context(ContextError),
}

/// Failures reported by the local planner before it returns a tool action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlannerFailure {
    TemporarilyUnavailable,
    InvalidResponse,
    Refused,
    Cancelled,
    RequestFailed,
}

impl From<ModelFailure> for PlannerFailure {
    fn from(failure: ModelFailure) -> Self {
        match failure {
            ModelFailure::HttpStatus(503) => Self::TemporarilyUnavailable,
            ModelFailure::Cancelled => Self::Cancelled,
            ModelFailure::Refused => Self::Refused,
            ModelFailure::InvalidResponse | ModelFailure::Incomplete | ModelFailure::EmptyResponse
                | ModelFailure::ResponseTooLarge => Self::InvalidResponse,
            _ => Self::RequestFailed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelPlanApproval {
    Initial,
    Replan,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Progress {
    AwaitingAction,
    RetryPending,
    Confirmed,
}

/// Owns one local, read-only execution. The callback sees only the latest
/// observation and has no editor or provider handle supplied by this adapter.
pub struct DocumentReadLoop {
    context: ApprovedDocumentContext,
    calls: Vec<ReadAction>,
    listed: Vec<Paragraph>,
    observation: Option<Observation>,
    retried: bool,
    retry_pending: bool,
    model_tab: Option<u64>,
}

impl DocumentReadLoop {
    pub fn new(context: ApprovedDocumentContext) -> Self {
        Self {
            context, calls: Vec::new(), listed: Vec::new(),
            observation: Some(Observation::Start), retried: false, retry_pending: false, model_tab: None,
        }
    }

    /// A future model caller supplies its own transport and N045-approved input.
    /// Replan approval only resumes this execution; it never authorizes a new upload.
    pub fn step_with_model_plan(
        &mut self, editor: &Jueony, cancelled: &AtomicBool, active_tab: u64, approval: ModelPlanApproval,
        plan: impl FnOnce(&Observation) -> Result<ReadAction, ModelFailure>,
    ) -> Result<Progress, ReadLoopError> {
        self.prepare_model_plan(editor, cancelled, active_tab, approval)?;
        self.advance(editor, cancelled, |observation| plan(observation).map_err(Into::into))
    }

    /// Recheck before starting a worker, and again when consuming its result.
    /// A successful preflight does not spend the observation or any tool budget.
    pub fn prepare_model_plan(
        &mut self, editor: &Jueony, cancelled: &AtomicBool, active_tab: u64, approval: ModelPlanApproval,
    ) -> Result<&Observation, ReadLoopError> {
        if self.observation.is_none() { return Err(ReadLoopError::Closed); }
        let current = check_cancelled(cancelled)
            .and_then(|()| self.context.check_current(editor).map_err(ReadLoopError::Context));
        if let Err(error) = current {
            self.observation = None;
            return Err(error);
        }
        if *self.model_tab.get_or_insert(active_tab) != active_tab {
            self.observation = None;
            return Err(ReadLoopError::TabChanged);
        }
        if self.retry_pending && approval != ModelPlanApproval::Replan {
            return Err(ReadLoopError::ReplanApprovalRequired);
        }
        if !self.retry_pending && approval == ModelPlanApproval::Replan {
            self.observation = None;
            return Err(ReadLoopError::InvalidSequence);
        }
        self.observation.as_ref().ok_or(ReadLoopError::Closed)
    }

    pub fn step(
        &mut self, editor: &Jueony, cancelled: &AtomicBool,
        observe: impl FnOnce(&Observation) -> ReadAction,
    ) -> Result<Progress, ReadLoopError> {
        self.step_with_planner(editor, cancelled, |observation| Ok(observe(observation)))
    }

    /// Allows one replan per execution after a transient planner failure.
    /// The observation is retained, and no tool or document budget is consumed.
    /// Every terminal error closes the execution.
    pub fn step_with_planner(
        &mut self, editor: &Jueony, cancelled: &AtomicBool,
        plan: impl FnOnce(&Observation) -> Result<ReadAction, PlannerFailure>,
    ) -> Result<Progress, ReadLoopError> {
        if self.observation.is_none() { return Err(ReadLoopError::Closed); }
        if self.model_tab.is_some() { return Err(ReadLoopError::ModelPlanRequired); }
        self.advance(editor, cancelled, plan)
    }

    fn advance(
        &mut self, editor: &Jueony, cancelled: &AtomicBool,
        plan: impl FnOnce(&Observation) -> Result<ReadAction, PlannerFailure>,
    ) -> Result<Progress, ReadLoopError> {
        let previous = self.observation.take().ok_or(ReadLoopError::Closed)?;
        self.retry_pending = false;
        check_cancelled(cancelled)?;
        self.context.check_current(editor).map_err(ReadLoopError::Context)?;
        let planned = plan(&previous);
        check_cancelled(cancelled)?;
        let action = match planned {
            Ok(action) => action,
            Err(PlannerFailure::TemporarilyUnavailable) if !self.retried => {
                self.retried = true;
                self.retry_pending = true;
                self.observation = Some(previous);
                return Ok(Progress::RetryPending);
            }
            Err(PlannerFailure::TemporarilyUnavailable) => return Err(ReadLoopError::RetryLimit),
            Err(PlannerFailure::Cancelled) => return Err(ReadLoopError::Cancelled),
            Err(error) => return Err(ReadLoopError::PlannerFailed(error)),
        };

        if action == ReadAction::Confirm {
            return if matches!(previous, Observation::Read { .. }) {
                Ok(Progress::Confirmed)
            } else {
                Err(ReadLoopError::InvalidSequence)
            };
        }
        if self.calls.contains(&action) {
            return Err(ReadLoopError::Duplicate);
        }
        if self.calls.len() == MAX_TOOL_CALLS {
            return Err(ReadLoopError::CallLimit);
        }
        let observation = match action {
            ReadAction::List { section, offset } => {
                let page = self.context.list(editor, section, offset).map_err(ReadLoopError::Context)?;
                self.listed.extend(page.paragraphs.iter().copied());
                Observation::Listed(page)
            }
            ReadAction::Read { paragraph, start, count } => {
                if !self.listed.contains(&paragraph) {
                    return Err(ReadLoopError::InvalidSequence);
                }
                let window = self.context.read(editor, paragraph, start, count).map_err(ReadLoopError::Context)?;
                Observation::Read {
                    paragraph, text: window.text.to_owned(),
                    characters: window.characters, next_offset: window.next_offset,
                }
            }
            ReadAction::Confirm => unreachable!("confirmation terminates before document access"),
        };
        check_cancelled(cancelled)?;
        self.calls.push(action);
        self.observation = Some(observation);
        Ok(Progress::AwaitingAction)
    }
}

fn check_cancelled(cancelled: &AtomicBool) -> Result<(), ReadLoopError> {
    if cancelled.load(Ordering::Acquire) { Err(ReadLoopError::Cancelled) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_read_wire_rejects_foreign_observation_and_oversized_valid_reply() {
        let paragraph = Paragraph { section: 0, index: 0 };
        let foreign = Paragraph { section: 0, index: 1 };
        let wire = ScopedReadWire::new(paragraph, 1..3).unwrap();
        let listed = Observation::Listed(ParagraphList { paragraphs: vec![paragraph, foreign], next_offset: None });
        let payload: serde_json::Value = serde_json::from_slice(&wire.encode_observation(&listed).unwrap()).unwrap();
        assert_eq!(payload, json!({"observation":{"kind":"list","paragraphs":[paragraph]}}));
        assert_eq!(wire.encode_observation(&Observation::Read {
            paragraph: foreign, text: "🧩".into(), characters: 1..2, next_offset: None,
        }), Err(PlannerFailure::Refused));
        assert_eq!(wire.encode_observation(&Observation::Read {
            paragraph, text: "가🧩나".into(), characters: 1..3, next_offset: None,
        }), Err(PlannerFailure::Refused));

        let mut reply = br#"{"action":"complete"}"#.to_vec();
        reply.resize(MAX_JSON_REPLY_BYTES, b' ');
        assert_eq!(wire.decode_action(&reply), Ok(ReadAction::Confirm));
        reply.push(b' ');
        assert_eq!(wire.decode_action(&reply), Err(PlannerFailure::InvalidResponse));
    }

    #[test]
    fn seed_proposal_accepts_only_a_single_whole_paragraph_read() {
        assert_eq!(ScopedReadWire::proposed_whole_paragraph(
            br#"{"action":"read","paragraph":{"section":1,"index":2},"start":0,"count":4000}"#,
        ), Some(Paragraph { section: 1, index: 2 }));
        for reply in [
            br#"{"action":"read","paragraph":{"section":1,"index":2},"start":1,"count":4000}"#.as_slice(),
            br#"{"action":"read","paragraph":{"section":1,"index":2},"start":0,"count":4001}"#,
            br#"{"action":"complete"}"#,
            br#"[{"action":"read","paragraph":{"section":1,"index":2},"start":0,"count":4000}]"#,
        ] {
            assert!(ScopedReadWire::proposed_whole_paragraph(reply).is_none());
        }
    }
}
