use std::{ops::Range, sync::atomic::{AtomicBool, Ordering}};

use crate::{Jueony, Paragraph, document_context::{ApprovedDocumentContext, ContextError, ParagraphList}};

pub const MAX_TOOL_CALLS: usize = 8;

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
    Context(ContextError),
}

/// Failures reported by the local planner before it returns a tool action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlannerFailure {
    TemporarilyUnavailable,
    InvalidResponse,
    Refused,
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
}

impl DocumentReadLoop {
    pub fn new(context: ApprovedDocumentContext) -> Self {
        Self {
            context, calls: Vec::new(), listed: Vec::new(),
            observation: Some(Observation::Start), retried: false,
        }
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
        let previous = self.observation.take().ok_or(ReadLoopError::Closed)?;
        check_cancelled(cancelled)?;
        self.context.check_current(editor).map_err(ReadLoopError::Context)?;
        let planned = plan(&previous);
        check_cancelled(cancelled)?;
        let action = match planned {
            Ok(action) => action,
            Err(PlannerFailure::TemporarilyUnavailable) if !self.retried => {
                self.retried = true;
                self.observation = Some(previous);
                return Ok(Progress::RetryPending);
            }
            Err(PlannerFailure::TemporarilyUnavailable) => return Err(ReadLoopError::RetryLimit),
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
