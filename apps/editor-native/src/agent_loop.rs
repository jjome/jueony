//! N031 — one bounded observe → act → verify run over an approved body range.
//!
//! The run is a state machine with no editor, provider, window or clock of its own:
//!
//! 1. *Observe.* The model lists and reads inside the approved range through a
//!    [`DocumentReadFacade`]. Calls, characters, turns, input size and time are bounded.
//! 2. *Act.* The model may propose one replacement of the whole range, and only after reading
//!    all of it. The run hands the proposal to the host, which routes it through local approval.
//! 3. *Verify.* The host reports an [`EditResolution`]. A committed edit must read back as the
//!    approved text; the model then gets one observation of the result and may only finish.
//!
//! One run commits at most one edit, and that edit is one undo unit owned by the approval path.
//! Every refusal, limit, failure and cancellation closes the run and keeps what already happened.

use std::time::{Duration, Instant};

use crate::{
    TextRange,
    agent_context::{
        AgentAction, AgentContextBuilder, AgentInstruction, AppliedStructure, BudgetLeft, EditScope, RunLimits, StoryLabel,
        TurnObservation, WireError, decode_action,
    },
    agent_ports::{AgentModelPort, AppliedEdit, DocumentEditFacade, DocumentReadFacade, EditResolution, ProposedEdit},
    agent_run_record::{AgentRunRecord, RunEdit, RunEnd, ToolKind},
    document_context::{ContextError, MAX_READ_CHARACTERS},
    document_read_loop::{ModelPlanApproval, PlannerFailure},
    model_runtime::{Cancellation, ModelFailure},
};

/// G018: how a completion without a committed edit is introduced.
pub const UNCHANGED_ANSWER: &str = "AI 실행이 문서를 바꾸지 않았습니다.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartError {
    /// The range is empty, longer than the read budget, or not on character boundaries.
    InvalidScope,
    InvalidLimits,
}

/// Why [`AgentLoop::begin_turn`] produced no payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnRefusal {
    /// A transient failure is waiting for the user's explicit replan decision. The run stays open.
    ReplanApprovalRequired,
    Ended(RunEnd),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoopStep {
    /// A tool ran or an approved edit was verified. Call [`AgentLoop::begin_turn`] next.
    Observed(ToolKind),
    /// The provider was temporarily unavailable before any commit. One replan may follow,
    /// and only with [`ModelPlanApproval::Replan`].
    ReplanAvailable,
    /// Route this proposal through local approval, then call [`AgentLoop::edit_resolved`].
    EditProposed(ProposedEdit),
    /// Route these proposals through one batch approval (one undo unit), then call
    /// [`AgentLoop::edit_resolved`]. Only multi-range runs produce this.
    EditsProposed(Vec<ProposedEdit>),
    Finished(RunEnd),
}

/// Counters for a progress line. They contain no document text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunProgress {
    pub model_turns: usize,
    pub model_turn_limit: usize,
    pub tool_calls: usize,
    pub tool_call_limit: usize,
    pub read_characters: usize,
    pub committed: bool,
}

impl RunProgress {
    pub fn describe(&self) -> String {
        format!(
            "AI 실행 중 · 모델 요청 {}/{}회 · 문서 조회 {}/{}회 · 읽은 글자 {}자{}",
            self.model_turns, self.model_turn_limit, self.tool_calls, self.tool_call_limit, self.read_characters,
            if self.committed { " · 편집 적용됨" } else { "" },
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ready,
    AwaitingReply,
    AwaitingEdit,
    Finished,
}

pub struct AgentLoop {
    builder: AgentContextBuilder,
    ranges: Vec<TextRange>,
    /// The ranges handed out for approval, in proposal order.
    proposed: Vec<TextRange>,
    limits: RunLimits,
    tab: u64,
    state: State,
    observation: TurnObservation,
    calls: Vec<AgentAction>,
    tools: Vec<ToolKind>,
    model_turns: usize,
    input_characters: usize,
    read_characters: usize,
    replanned: bool,
    retry_pending: bool,
    committed: Vec<AppliedEdit>,
    edit: RunEdit,
    end: Option<RunEnd>,
    answer: Option<String>,
}

impl AgentLoop {
    /// `paragraph` is the current text of the paragraph holding `range`, and `range` is the body
    /// selection the user approved for reading and replacing. `tab` identifies the document tab.
    pub fn new(
        instruction: AgentInstruction, paragraph: &str, range: TextRange, limits: RunLimits, tab: u64,
    ) -> Result<Self, StartError> {
        Self::with_ranges(instruction, &[(paragraph, range)], limits, tab)
    }

    /// Several approved ranges, each with the current text of its paragraph. Ranges may sit in
    /// different paragraphs; together they stay inside the read budget and never overlap.
    pub fn with_ranges(
        instruction: AgentInstruction, targets: &[(&str, TextRange)], limits: RunLimits, tab: u64,
    ) -> Result<Self, StartError> {
        let limits = limits.checked().ok_or(StartError::InvalidLimits)?;
        let mut scopes = Vec::with_capacity(targets.len());
        for (paragraph, range) in targets {
            let selected = paragraph.get(range.bytes.clone()).ok_or(StartError::InvalidScope)?;
            let start = paragraph[..range.bytes.start].chars().count();
            scopes.push(EditScope { paragraph: range.paragraph, characters: start..start + selected.chars().count() });
        }
        let builder = AgentContextBuilder::with_scopes(instruction, scopes).map_err(|_| StartError::InvalidScope)?;
        Ok(Self {
            builder, ranges: targets.iter().map(|(_, range)| range.clone()).collect(), proposed: Vec::new(),
            limits, tab, state: State::Ready, observation: TurnObservation::Start,
            calls: Vec::new(), tools: Vec::new(), model_turns: 0, input_characters: 0, read_characters: 0,
            replanned: false, retry_pending: false, committed: Vec::new(), edit: RunEdit::None, end: None, answer: None,
        })
    }

    /// A run over one story — a table cell, header or footer — instead of body paragraphs.
    /// `targets` are in story coordinates: section 0, paragraph index inside the story. The host
    /// supplies a story read facade (`agent_story::StoryReadFacade`) and routes the proposal to
    /// that story's own approval path.
    pub fn with_story(
        instruction: AgentInstruction, story: StoryLabel, targets: &[(&str, TextRange)], limits: RunLimits, tab: u64,
    ) -> Result<Self, StartError> {
        let mut run = Self::with_ranges(instruction, targets, limits, tab)?;
        run.builder.set_story(story).map_err(|_| StartError::InvalidScope)?;
        Ok(run)
    }

    /// The story of a story run; `None` for a body run.
    pub fn story(&self) -> Option<&StoryLabel> {
        self.builder.story()
    }

    /// The first approved range in the UTF-8 coordinates of the approved revision.
    pub fn range(&self) -> &TextRange {
        &self.ranges[0]
    }

    /// Every approved range, by slot.
    pub fn ranges(&self) -> &[TextRange] {
        &self.ranges
    }

    pub fn scope(&self) -> &EditScope {
        self.builder.scope()
    }

    pub fn end(&self) -> Option<RunEnd> {
        self.end
    }

    /// The model's closing text, present only after a completed run.
    pub fn answer(&self) -> Option<&str> {
        self.answer.as_deref()
    }

    /// G018: the model's closing words as a window may show them. They read as a result only
    /// when the run committed an edit. A completion without one says the document is unchanged,
    /// and a refusal gives the model's reason after the refusal itself.
    pub fn presented_answer(&self) -> Option<String> {
        let answer = self.answer.as_deref()?;
        match self.end? {
            RunEnd::Completed if !self.committed.is_empty() => Some(answer.to_owned()),
            RunEnd::Completed => Some(format!("{UNCHANGED_ANSWER} 모델 답변: {answer}")),
            RunEnd::Unsupported => Some(format!("{} 모델이 밝힌 이유: {answer}", RunEnd::Unsupported.describe())),
            _ => None,
        }
    }

    /// The first edit this run committed, with its read-back result.
    pub fn committed(&self) -> Option<&AppliedEdit> {
        self.committed.first()
    }

    /// Every range of the run's single commit, in proposal order.
    pub fn committed_all(&self) -> &[AppliedEdit] {
        &self.committed
    }

    pub fn is_awaiting_edit(&self) -> bool {
        self.state == State::AwaitingEdit
    }

    pub fn progress(&self) -> RunProgress {
        RunProgress {
            model_turns: self.model_turns, model_turn_limit: self.limits.model_turns,
            tool_calls: self.lookups(), tool_call_limit: self.limits.tool_calls,
            read_characters: self.read_characters, committed: !self.committed.is_empty(),
        }
    }

    /// The record of a finished run. `None` while the run is open.
    pub fn record(&self) -> Option<AgentRunRecord> {
        Some(AgentRunRecord {
            limits: self.limits, model_turns: self.model_turns, tools: self.tools.clone(),
            read_characters: self.read_characters, input_characters: self.input_characters,
            replanned: self.replanned, edit: self.edit, end: self.end?,
        })
    }

    /// Produces the next request text and counts it against the turn and input limits.
    /// Before the commit `read` must still serve the approved revision; after it `read` is unused.
    pub fn begin_turn(
        &mut self, read: &dyn DocumentReadFacade, cancelled: bool, active_tab: u64, elapsed: Duration,
        approval: ModelPlanApproval,
    ) -> Result<String, TurnRefusal> {
        if let Some(end) = self.end {
            return Err(TurnRefusal::Ended(end));
        }
        if self.state != State::Ready {
            return Err(TurnRefusal::Ended(self.finish(RunEnd::InvalidSequence)));
        }
        if let Some(end) = self.interrupted(read, cancelled, active_tab) {
            return Err(TurnRefusal::Ended(self.finish(end)));
        }
        if self.retry_pending && approval != ModelPlanApproval::Replan {
            return Err(TurnRefusal::ReplanApprovalRequired);
        }
        if !self.retry_pending && approval == ModelPlanApproval::Replan {
            return Err(TurnRefusal::Ended(self.finish(RunEnd::InvalidSequence)));
        }
        if elapsed.as_secs() >= self.limits.seconds {
            return Err(TurnRefusal::Ended(self.finish(RunEnd::TimeLimit)));
        }
        if self.model_turns == self.limits.model_turns {
            return Err(TurnRefusal::Ended(self.finish(RunEnd::TurnLimit)));
        }
        let left = BudgetLeft {
            model_turns: self.limits.model_turns - self.model_turns - 1,
            tool_calls: self.limits.tool_calls - self.lookups(),
            read_characters: MAX_READ_CHARACTERS.saturating_sub(self.read_characters),
        };
        let Ok(payload) = self.builder.build(&self.observation, left) else {
            return Err(TurnRefusal::Ended(self.finish(RunEnd::OutsideScope)));
        };
        let size = payload.chars().count();
        if size > self.limits.input_characters - self.input_characters {
            return Err(TurnRefusal::Ended(self.finish(RunEnd::InputLimit)));
        }
        self.input_characters += size;
        self.model_turns += 1;
        self.retry_pending = false;
        self.state = State::AwaitingReply;
        Ok(payload)
    }

    /// Consumes the reply of the turn in flight. A second delivery for the same turn runs nothing.
    pub fn receive_reply(
        &mut self, read: &mut dyn DocumentReadFacade, cancelled: bool, active_tab: u64,
        reply: Result<&str, ModelFailure>,
    ) -> LoopStep {
        if let Some(end) = self.end {
            return LoopStep::Finished(end);
        }
        if self.state != State::AwaitingReply {
            return LoopStep::Finished(self.finish(RunEnd::InvalidSequence));
        }
        if let Some(end) = self.interrupted(&*read, cancelled, active_tab) {
            return LoopStep::Finished(self.finish(end));
        }
        let text = match reply {
            Ok(text) => text,
            Err(failure) => {
                let end = match PlannerFailure::from(failure) {
                    PlannerFailure::TemporarilyUnavailable if !self.replanned && self.committed.is_empty() => {
                        self.replanned = true;
                        self.retry_pending = true;
                        self.state = State::Ready;
                        return LoopStep::ReplanAvailable;
                    }
                    PlannerFailure::TemporarilyUnavailable if self.committed.is_empty() => RunEnd::RetryLimit,
                    // A request that follows a commit is never retried.
                    PlannerFailure::TemporarilyUnavailable | PlannerFailure::RequestFailed => RunEnd::RequestFailed,
                    PlannerFailure::Cancelled => RunEnd::Cancelled,
                    PlannerFailure::Refused => RunEnd::Refused,
                    PlannerFailure::InvalidResponse => RunEnd::InvalidResponse,
                };
                return LoopStep::Finished(self.finish(end));
            }
        };
        let action = match decode_action(text) {
            Ok(action) => action,
            // G018: a step outside the protocol asks for a command this run cannot carry out.
            // Before any commit that is a refusal, never a completion.
            Err(WireError::UnknownAction) if self.committed.is_empty() => {
                return LoopStep::Finished(self.finish(RunEnd::Unsupported));
            }
            Err(_) => return LoopStep::Finished(self.finish(RunEnd::InvalidResponse)),
        };
        if !self.committed.is_empty() {
            // The edit is in the document. The model may describe the result and nothing else.
            return LoopStep::Finished(match action {
                AgentAction::Complete { answer } => {
                    self.answer = answer;
                    self.finish(RunEnd::Completed)
                }
                _ => self.finish(RunEnd::InvalidSequence),
            });
        }
        match action {
            AgentAction::Complete { answer } => {
                self.answer = answer;
                LoopStep::Finished(self.finish(RunEnd::Completed))
            }
            AgentAction::Unsupported { reason } => {
                self.answer = reason;
                LoopStep::Finished(self.finish(RunEnd::Unsupported))
            }
            // The single form names no slot, so it is only unambiguous for a single-range run.
            AgentAction::ProposeEdit { .. } if self.ranges.len() != 1 => {
                LoopStep::Finished(self.finish(RunEnd::InvalidSequence))
            }
            AgentAction::ProposeEdit { replacement } => self.propose(&*read, vec![(0, replacement)]),
            AgentAction::ProposeEdits { edits } => {
                if edits.iter().any(|edit| edit.slot >= self.ranges.len()) {
                    return LoopStep::Finished(self.finish(RunEnd::OutsideScope));
                }
                self.propose(&*read, edits.into_iter().map(|edit| (edit.slot, edit.replacement)).collect())
            }
            action => self.look_up(read, action),
        }
    }

    /// Hands out the proposals for `slots` after checking that each whole range was read.
    fn propose(&mut self, read: &dyn DocumentReadFacade, slots: Vec<(usize, String)>) -> LoopStep {
        for (slot, _) in &slots {
            if let Err(error) = read.check_edit(&self.ranges[*slot]) {
                let end = match error {
                    ContextError::UnreadRange => RunEnd::UnreadEdit,
                    ContextError::OutsideEditScope | ContextError::InvalidRange => RunEnd::OutsideScope,
                    _ => RunEnd::Stale,
                };
                return LoopStep::Finished(self.finish(end));
            }
        }
        let mut edits: Vec<ProposedEdit> = slots.into_iter()
            .map(|(slot, replacement)| ProposedEdit { range: self.ranges[slot].clone(), replacement })
            .collect();
        self.proposed = edits.iter().map(|edit| edit.range.clone()).collect();
        self.tools.push(ToolKind::ProposeEdit);
        self.state = State::AwaitingEdit;
        if edits.len() == 1 {
            LoopStep::EditProposed(edits.remove(0))
        } else {
            LoopStep::EditsProposed(edits)
        }
    }

    /// Reports the outcome of the local approval path for the proposal this run handed out.
    pub fn edit_resolved(&mut self, resolution: EditResolution) -> LoopStep {
        if let Some(end) = self.end {
            return LoopStep::Finished(end);
        }
        if self.state != State::AwaitingEdit {
            return LoopStep::Finished(self.finish(RunEnd::InvalidSequence));
        }
        match resolution {
            EditResolution::Declined => {
                self.edit = RunEdit::Declined;
                LoopStep::Finished(self.finish(RunEnd::EditDeclined))
            }
            EditResolution::Rejected => {
                self.edit = RunEdit::Rejected;
                LoopStep::Finished(self.finish(RunEnd::EditRejected))
            }
            EditResolution::Unchanged => {
                self.edit = RunEdit::Unchanged;
                LoopStep::Finished(self.finish(RunEnd::Completed))
            }
            EditResolution::Applied(applied) => self.committed_edits(vec![applied]),
            EditResolution::AppliedBatch(applied) => self.committed_edits(applied),
        }
    }

    fn committed_edits(&mut self, applied: Vec<AppliedEdit>) -> LoopStep {
        // Receipts for other ranges, or in another order, cannot confirm this run's proposal.
        let verified = !applied.is_empty() && applied.iter().all(AppliedEdit::verified)
            && applied.iter().map(|edit| &edit.range).eq(self.proposed.iter());
        // N029: a several-range commit reports each approved range by slot, never by its text.
        let mut structures: Vec<AppliedStructure> = if verified && applied.len() > 1 {
            applied.iter().filter_map(|edit| Some(AppliedStructure {
                slot: self.ranges.iter().position(|range| *range == edit.range)?,
                paragraph: edit.range.paragraph, changed: edit.before != edit.approved, verified: edit.verified(),
            })).collect()
        } else {
            Vec::new()
        };
        structures.sort_by_key(|structure| structure.slot);
        self.observation = TurnObservation::Applied {
            verified,
            characters_before: applied.iter().map(|edit| edit.before.characters).sum(),
            characters_after: applied.iter().map(|edit| edit.approved.characters).sum(),
            structures,
        };
        self.committed = applied;
        if !verified {
            // The change stays in the document with its undo entry. Nothing is retried.
            self.edit = RunEdit::AppliedUnverified;
            return LoopStep::Finished(self.finish(RunEnd::Unverified));
        }
        self.edit = RunEdit::AppliedVerified;
        self.state = State::Ready;
        LoopStep::Observed(ToolKind::ProposeEdit)
    }

    /// The user stopped the run. A committed edit and its receipt are kept.
    pub fn cancel(&mut self) -> RunEnd {
        self.stop(RunEnd::Cancelled)
    }

    /// The host saw the document, tab, workspace or transmission policy change.
    pub fn mark_stale(&mut self) -> RunEnd {
        self.stop(RunEnd::Stale)
    }

    /// The host could not start or complete a model request.
    pub fn fail_request(&mut self) -> RunEnd {
        self.stop(RunEnd::RequestFailed)
    }

    fn stop(&mut self, end: RunEnd) -> RunEnd {
        match self.end {
            Some(end) => end,
            None => self.finish(end),
        }
    }

    fn finish(&mut self, end: RunEnd) -> RunEnd {
        self.state = State::Finished;
        self.end = Some(end);
        end
    }

    fn lookups(&self) -> usize {
        self.tools.iter().filter(|tool| **tool != ToolKind::ProposeEdit).count()
    }

    fn interrupted(&self, read: &dyn DocumentReadFacade, cancelled: bool, active_tab: u64) -> Option<RunEnd> {
        if cancelled {
            return Some(RunEnd::Cancelled);
        }
        if active_tab != self.tab || (self.committed.is_empty() && read.check_current().is_err()) {
            return Some(RunEnd::Stale);
        }
        None
    }

    fn look_up(&mut self, read: &mut dyn DocumentReadFacade, action: AgentAction) -> LoopStep {
        if self.calls.contains(&action) {
            return LoopStep::Finished(self.finish(RunEnd::Duplicate));
        }
        if self.lookups() == self.limits.tool_calls {
            return LoopStep::Finished(self.finish(RunEnd::ToolLimit));
        }
        // A read must lie inside one approved range; a listing must name a section holding one.
        let read_scope = match &action {
            AgentAction::Read { paragraph, start, count } if *count != 0 => self.builder.scopes().iter().find(|scope| {
                *paragraph == scope.paragraph && *start >= scope.characters.start
                    && start.checked_add(*count).is_some_and(|end| end <= scope.characters.end)
            }).cloned(),
            _ => None,
        };
        let observed = match (&action, read_scope) {
            (AgentAction::List { section, offset }, _)
                if self.builder.scopes().iter().any(|scope| scope.paragraph.section == *section) =>
            {
                read.list(*section, *offset).map(|page| (
                    TurnObservation::Listed { paragraphs: page.paragraphs, next_offset: page.next_offset },
                    ToolKind::List,
                ))
            }
            (AgentAction::Read { paragraph, start, count }, Some(scope)) => {
                read.read(*paragraph, *start, *count).map(|window| (
                    TurnObservation::Read {
                        paragraph: *paragraph, text: window.text, characters: window.characters,
                        // Whether the paragraph continues past the approved range stays local.
                        next_offset: window.next_offset.filter(|next| *next < scope.characters.end),
                    },
                    ToolKind::Read,
                ))
            }
            _ => Err(ContextError::OutsideEditScope),
        };
        let (observation, tool) = match observed {
            Ok(observed) => observed,
            Err(error) => {
                let end = match error {
                    ContextError::BudgetExceeded => RunEnd::ReadBudget,
                    ContextError::Document(_) | ContextError::WrongEditor => RunEnd::Stale,
                    ContextError::InvalidRange | ContextError::OutsideEditScope | ContextError::UnreadRange => {
                        RunEnd::OutsideScope
                    }
                };
                return LoopStep::Finished(self.finish(end));
            }
        };
        self.read_characters = read.characters_read();
        self.calls.push(action);
        self.tools.push(tool);
        self.observation = observation;
        self.state = State::Ready;
        LoopStep::Observed(tool)
    }
}

/// Runs a whole loop on the calling thread. `document` supplies both document facades and
/// `approve_replan` is the user's decision after a transient provider failure.
pub fn drive<D: DocumentReadFacade + DocumentEditFacade>(
    run: &mut AgentLoop, document: &mut D, model: &dyn AgentModelPort, cancellation: &Cancellation,
    turn_timeout: Duration, tab: u64, mut approve_replan: impl FnMut() -> bool,
) -> RunEnd {
    let started = Instant::now();
    let mut approval = ModelPlanApproval::Initial;
    loop {
        let begun = run.begin_turn(&*document, cancellation.is_cancelled(), tab, started.elapsed(), approval);
        let payload = match begun {
            Ok(payload) => payload,
            Err(TurnRefusal::Ended(end)) => return end,
            Err(TurnRefusal::ReplanApprovalRequired) => return run.fail_request(),
        };
        approval = ModelPlanApproval::Initial;
        let reply = model.turn(&payload, cancellation, turn_timeout);
        let reply = reply.as_deref().map_err(|failure| *failure);
        let mut step = run.receive_reply(&mut *document, cancellation.is_cancelled(), tab, reply);
        let resolution = match &step {
            LoopStep::EditProposed(edit) => Some(document.resolve(edit)),
            LoopStep::EditsProposed(edits) => Some(document.resolve_batch(edits)),
            _ => None,
        };
        if let Some(resolution) = resolution {
            step = run.edit_resolved(resolution);
        }
        match step {
            LoopStep::Observed(_) => {}
            LoopStep::ReplanAvailable => {
                if !approve_replan() {
                    return run.cancel();
                }
                approval = ModelPlanApproval::Replan;
            }
            LoopStep::EditProposed(_) | LoopStep::EditsProposed(_) => return run.fail_request(),
            LoopStep::Finished(end) => return end,
        }
    }
}
