//! N031 window host for the observe → act → verify agent loop.
//!
//! The run itself (`jueony_editor_native::agent_loop`) owns no editor, provider or window.
//! This host supplies them one step at a time:
//!
//! * each model turn runs on the existing `ModelSession` worker slot, so Ctrl+Shift+M, the busy
//!   prompt, tab and selection invalidation and window teardown apply unchanged;
//! * reads go through the approved read facade over the active editor;
//! * the single edit goes through the existing approval controller — `prepare_document_review`,
//!   the same review dialog, `AGENT_APPLY_MESSAGE` and `apply_document_review` — so the copy
//!   check, history, read-range receipt and one-step undo are the ones every agent edit uses.
//!
//! No `RefCell` borrow of the run is held across a dialog, because dialogs pump messages.

use std::{path::PathBuf, sync::Arc, time::Instant};

use jueony_editor_native::{
    agent_context::{AGENT_STEP_TOOL, AGENT_STEP_TOOL_DESCRIPTION, AgentInstruction, RunLimits, step_tool_parameters},
    agent_loop::{AgentLoop, LoopStep, TurnRefusal},
    agent_ports::{
        AgentModelPort, AppliedEdit, ApprovedModel, ApprovedReadFacade, EditResolution, LoopbackTurnPort,
        OwnedStrictTool, ProposedEdit, StrictTurnPort, TextStamp, TextTurnPort,
    },
    agent_run_record::{AgentRunRecord, RunEdit, RunEnd, RunRecordPort, SessionRunRecords, ToolKind},
    document_context::ApprovedDocumentContext,
    document_read_loop::ModelPlanApproval,
    model_runtime::{
        AnthropicMessages, GeminiGenerateContent, HyperClovaChatCompletions, ModelFailure, OPENAI_BOOKMARK_MODEL,
        ProviderId, institutional_policy::check_configured_request,
    },
    view_preferences::DocumentContentFingerprint,
};
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, IsChild, IsWindow, KillTimer, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_YESNO, MessageBoxW, PostMessageW, SetTimer,
};
use windows::core::{PCWSTR, w};
use jueony_editor_native::workspaces::{ActivityRecordScope, ActivityRunId, AgentRunActivity, WorkspaceStore};

use super::window_agent_review::AGENT_APPLY_MESSAGE;
use super::{ModelPreferences, WindowState, load_window_model_key, read_range_policy_snapshot, workspace_session_fixture};
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::agent_review::{AgentToolCall, REPLACE_BODY_TOOL, ReadRangeEditOrigin, WindowAgentReview};
use crate::chat_record::ChatActivationScope;
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request, confirm_structured_agent_edit};
use crate::model_job::{ModelJob, ModelOutput, ports};
use crate::workspace_session::WorkspaceSession;

type TurnPort = Arc<dyn AgentModelPort + Send + Sync>;
type PolicySnapshot = Option<(PathBuf, [u8; 32])>;

const DEFAULT_INSTRUCTION: &str = "선택한 문장을 공문서에 맞게 다듬어 주세요.";

/// The window's agent runs: at most one open run and the session records of finished ones.
#[derive(Default)]
pub(super) struct AgentLoopSlot {
    active: Option<ActiveAgentRun>,
    records: SessionRunRecords,
    /// The tab and receipts of the latest run's commit. It needs no file, so it also covers
    /// a new document that was never saved.
    last_applied: Option<(u64, Vec<AppliedEdit>)>,
    /// The N012 character style definition request in flight.
    style_request: Option<character_style::PendingStyleRequest>,
}

#[path = "window_character_style_agent.rs"]
mod character_style;

struct ActiveAgentRun {
    run: AgentLoop,
    context: ApprovedDocumentContext,
    model: Arc<ApprovedModel>,
    port: TurnPort,
    tab: u64,
    workspace: Option<ChatActivationScope>,
    policy: PolicySnapshot,
    source: Option<(PathBuf, DocumentContentFingerprint)>,
    started: Instant,
    /// The `ModelSession` request carrying the turn in flight.
    turn: Option<usize>,
    /// The staged review carrying the proposed edit.
    review: Option<usize>,
    /// The original and approved text of the proposal, for the read-back after the commit.
    proposal: Option<(String, String)>,
    replan: bool,
    /// The chat the run started from, for the separately approved run record (R10).
    activity: Option<ActivityRecordScope>,
}

/// What the approval controller did with the run's proposal.
pub(super) enum AgentReviewOutcome {
    Resolved(EditResolution, Option<String>),
    /// The review disappeared before it was applied: the user cancelled or the window closed it.
    Cancelled,
}

impl WindowState {
    /// Menu entry: read the approved selection, ask the model in bounded turns, apply at most one
    /// approved edit and confirm it. Every request and the edit need their own approval.
    pub(super) fn run_agent_loop_command(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        if self.agent_loop_busy() || self.model_session.has_request() || self.model_session.has_review() {
            return self.set_notice(hwnd, "진행 중인 AI 요청을 마치거나 Ctrl+Shift+M으로 취소한 뒤 다시 실행하세요.");
        }
        if !self.document_read_input_ready() {
            return self.set_notice(hwnd, "한글 입력 반영을 마친 뒤 문서 읽기를 다시 요청하세요.");
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        if self.close_find_dialog() && self.document_read_input_ready() {
            self.start_agent_loop(hwnd);
        } else {
            self.set_notice(hwnd, "한글 입력 조합이나 열린 대화상자를 마친 뒤 AI 요청을 여세요.");
        }
        self.end_document_read_modal();
    }

    fn start_agent_loop(&self, hwnd: HWND) {
        let Some(tab) = self.active_document_tab().map(|tab| tab.get()) else {
            return self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다.");
        };
        let captured = self.preview.borrow().capture_agent_tool_review(None);
        let review = match captured {
            Ok(review) => review,
            Err(error) => return self.set_notice(hwnd, format!("{error} 본문 한 문단 안에서 서식이 같은 범위를 선택하세요.")),
        };
        let (version, range, selected) = (review.version(), review.selection().clone(), review.selected_text().to_owned());
        let paragraph = {
            let preview = self.preview.borrow();
            let editor = preview.reference_editor();
            if editor.check_document_edit_policy(version).is_err() {
                return self.set_notice(hwnd, "현재 문서의 편집 잠금을 확인하세요.");
            }
            match editor.paragraph(version, range.paragraph) {
                Ok(text) => text.to_owned(),
                Err(_) => return self.set_notice(hwnd, "선택한 본문 문단을 읽을 수 없습니다."),
            }
        };
        let chat = match WorkspaceSession::model_context(workspace_session_fixture()) {
            Ok(chat) => chat,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let workspace = chat.as_ref().map(|chat| chat.activation_scope());
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "선택 본문의 기관 전송 정책을 확인할 수 없습니다.");
        };

        // 1. Local read approval of the exact selected text.
        if !self.approve_model_read_selection(hwnd, &selected) {
            return self.set_notice(hwnd, "본문 읽기 승인이 취소됐거나 선택 범위가 바뀌었습니다.");
        }

        // 2. Transmission consent for the model, with the run's limits disclosed.
        let fallback = self.last_provider.get();
        let (provider, preferred) = chat.as_ref().map_or((fallback, None), |chat| {
            let (provider, model) = chat.preferred_model(None, fallback);
            (provider, model.map(str::to_owned))
        });
        let preferred = preferred
            .or_else(|| (provider == ProviderId::OpenAiResponses).then(|| OPENAI_BOOKMARK_MODEL.to_owned()));
        let local = matches!(provider, ProviderId::OpenAiCompatibleLoopback(_));
        let existing_key = if local { None } else {
            self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
                .map(|saved| Arc::clone(&saved.key))
                // A connected-account token is short-lived, so it is read from the store each run.
                .filter(|key| !key.is_account_access())
                .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new))
        };
        let limits = RunLimits::DEFAULT;
        let disclosure = format!(
            "선택 본문(구역 {} · 문단 {} · {}자) 안에서만 읽은 글자를 전송합니다. 다른 문단, 파일 경로, 업무 이름은 보내지 않습니다.\r\n\
             이 실행은 모델 요청 최대 {}회, 문서 조회 최대 {}회, 전송 최대 {}자, {}초로 제한됩니다.\r\n\
             편집 제안은 따로 확인한 뒤 한 번만 적용하며 한 번에 되돌릴 수 있습니다.",
            range.paragraph.section + 1, range.paragraph.index + 1, selected.chars().count(),
            limits.model_turns, limits.tool_calls, limits.input_characters, limits.seconds,
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, preferred.as_deref(), existing_key.is_some(), Some(DEFAULT_INSTRUCTION), Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, "AI 실행 요청을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let Ok(instruction) = AgentInstruction::new(&prompt) else {
            return self.set_notice(hwnd, "AI에 요청할 내용을 2,000자 이내의 일반 텍스트로 입력하세요.");
        };
        let key = replacement_key.map(Arc::new).or(existing_key);
        if !local && key.is_none() {
            return self.set_notice(hwnd, "선택한 모델의 API 키를 입력하세요.");
        }

        // 3. Nothing may have moved while the dialogs were open.
        let current = self.document_read_input_ready()
            && self.active_document_tab().map(|tab| tab.get()) == Some(tab)
            && {
                let preview = self.preview.borrow();
                preview.is_current_version(version) && preview.matches_agent_review_selection(&review)
            }
            && read_range_policy_snapshot().as_ref() == Some(&policy)
            && self.current_chat_scope() == workspace;
        if !current {
            return self.set_notice(hwnd, "확인한 문서, 선택 범위, 업무 또는 전송 정책이 바뀌어 전송하지 않았습니다.");
        }
        let model = match ApprovedModel::new(selection.clone(), consent, key.clone()) {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let port = match agent_turn_port(&model) {
            Ok(port) => port,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let run = match AgentLoop::new(instruction, &paragraph, range.clone(), limits, tab) {
            Ok(run) => run,
            Err(_) => return self.set_notice(hwnd, "선택 범위는 4,000자 이하의 한 문단 범위여야 합니다."),
        };
        let (context, source) = {
            let preview = self.preview.borrow();
            let context = ApprovedDocumentContext::from_user_approval(preview.reference_editor(), version, vec![range]);
            (context, preview.view_source().ok())
        };
        let Ok(context) = context else {
            return self.set_notice(hwnd, "승인한 선택 범위를 문서에서 확인할 수 없습니다.");
        };
        if let Some(key) = key {
            let mut preferences = self.model_preferences.borrow_mut();
            preferences.retain(|saved| saved.provider != selection.provider());
            preferences.push(ModelPreferences { provider: selection.provider(), model: selection.name().to_owned(), key });
        }
        self.last_provider.set(selection.provider());
        let activity = chat.as_ref().and_then(|chat| chat.activity_scope());
        self.agent_loop.borrow_mut().active = Some(ActiveAgentRun {
            run, context, model, port, tab, workspace, policy, source, started: Instant::now(),
            turn: None, review: None, proposal: None, replan: false, activity,
        });
        self.next_agent_turn(hwnd);
    }

    /// Whether `id` is the model request carrying the open run's turn or the N012 request.
    pub(super) fn is_agent_loop_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow().is_ok_and(|slot| slot.active.as_ref().is_some_and(|active| active.turn == Some(id)))
            || self.is_character_style_turn(id)
    }

    fn agent_loop_busy(&self) -> bool {
        self.agent_loop.try_borrow().map_or(true, |slot| slot.active.is_some() || slot.style_request.is_some())
    }

    fn next_agent_turn(&self, hwnd: HWND) {
        let stale = self.agent_loop.borrow().active.as_ref().is_some_and(|active| self.agent_run_is_stale(active));
        let mut slot = self.agent_loop.borrow_mut();
        let Some(active) = slot.active.as_mut() else { return };
        if stale {
            active.run.mark_stale();
            drop(slot);
            return self.finish_agent_loop(hwnd, None);
        }
        let approval = if std::mem::take(&mut active.replan) { ModelPlanApproval::Replan } else { ModelPlanApproval::Initial };
        // Tab IDs are non-zero, so 0 never matches the run's tab.
        let active_tab = self.active_document_tab().map_or(0, |tab| tab.get());
        let begun = {
            let preview = self.preview.borrow();
            let facade = ApprovedReadFacade::new(preview.reference_editor(), &mut active.context);
            active.run.begin_turn(&facade, false, active_tab, active.started.elapsed(), approval)
        };
        let payload = match begun {
            Ok(payload) => payload,
            Err(TurnRefusal::Ended(_)) => {
                drop(slot);
                return self.finish_agent_loop(hwnd, None);
            }
            Err(TurnRefusal::ReplanApprovalRequired) => {
                active.run.fail_request();
                drop(slot);
                return self.finish_agent_loop(hwnd, None);
            }
        };
        let policy_path = active.policy.as_ref().map(|(path, _)| path.clone());
        if let Err(error) = check_configured_request(policy_path.as_deref(), &active.model.request(&payload), true, false) {
            active.run.mark_stale();
            drop(slot);
            return self.finish_agent_loop(hwnd, Some(error.to_string()));
        }
        // Before the commit the worker is bound to the approved selection, so a tab, selection
        // or revision change invalidates the turn through the existing candidate dispatch check.
        let guard = if active.run.committed().is_none() {
            let preview = self.preview.borrow();
            WindowAgentReview::capture(preview.reference_editor(), active.context.version(), active.run.range().clone(), None).ok()
        } else {
            None
        };
        let port = Arc::clone(&active.port);
        let tab = active.tab;
        let mut turn = None;
        let started = self.model_session.start(guard, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            turn = Some(id);
            ModelJob::spawn_agent_turn(port, payload, Some(tab)).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "AI 실행 요청을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                active.turn = turn;
                let progress = active.run.progress().describe();
                drop(slot);
                self.set_notice(hwnd, format!("{progress} · Ctrl+Shift+M으로 취소할 수 있습니다."));
            }
            Err(message) => {
                active.run.fail_request();
                drop(slot);
                self.finish_agent_loop(hwnd, Some(message.to_owned()));
            }
        }
    }

    /// Consumes a finished turn. Called from the model completion handler for the run's request.
    pub(super) fn continue_agent_loop(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        if self.is_character_style_turn(id) {
            return self.finish_character_style_request(hwnd, id, result, cancelled, invalidated);
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(reply))) => reply,
            Ok(Ok(_)) | Err(_) => Err(ModelFailure::InvalidResponse),
            Ok(Err(failure)) => Err(failure),
        };
        let stale = invalidated || self.agent_loop.borrow().active.as_ref()
            .is_some_and(|active| active.turn == Some(id) && self.agent_run_is_stale(active));
        let mut slot = self.agent_loop.borrow_mut();
        let Some(active) = slot.active.as_mut().filter(|active| active.turn == Some(id)) else { return };
        active.turn = None;
        if stale {
            active.run.mark_stale();
            drop(slot);
            return self.finish_agent_loop(hwnd, None);
        }
        let active_tab = self.active_document_tab().map_or(0, |tab| tab.get());
        let step = {
            let preview = self.preview.borrow();
            let mut facade = ApprovedReadFacade::new(preview.reference_editor(), &mut active.context);
            active.run.receive_reply(&mut facade, cancelled, active_tab, reply.as_deref().map_err(|failure| *failure))
        };
        drop(slot);
        self.handle_agent_step(hwnd, step);
    }

    fn handle_agent_step(&self, hwnd: HWND, step: LoopStep) {
        match step {
            LoopStep::Observed(_) => self.next_agent_turn(hwnd),
            LoopStep::ReplanAvailable => {
                // The dialog pumps messages. The run is re-borrowed and rechecked afterwards.
                if self.approve_model_read_replan(hwnd) {
                    if let Some(active) = self.agent_loop.borrow_mut().active.as_mut() {
                        active.replan = true;
                    }
                    self.next_agent_turn(hwnd);
                } else {
                    if let Some(active) = self.agent_loop.borrow_mut().active.as_mut() {
                        active.run.cancel();
                    }
                    self.finish_agent_loop(hwnd, None);
                }
            }
            LoopStep::EditProposed(edit) => self.review_agent_loop_edit(hwnd, edit),
            // The window starts single-range runs, so a batch proposal cannot be routed here.
            LoopStep::EditsProposed(_) => {
                if let Some(active) = self.agent_loop.borrow_mut().active.as_mut() {
                    active.run.fail_request();
                }
                self.finish_agent_loop(hwnd, None);
            }
            LoopStep::Finished(_) => self.finish_agent_loop(hwnd, None),
        }
    }

    /// Routes the run's one proposal through the existing approval controller.
    fn review_agent_loop_edit(&self, hwnd: HWND, edit: ProposedEdit) {
        let snapshot = self.agent_loop.borrow().active.as_ref().map(|active| {
            (active.context.version(), active.policy.clone(), active.workspace.clone(), active.source.clone())
        });
        let Some((version, policy, workspace, source)) = snapshot else { return };
        let captured = WindowAgentReview::capture(self.preview.borrow().reference_editor(), version, edit.range.clone(), None);
        let mut review = match captured {
            Ok(review) => review,
            Err(error) => return self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some(error.to_string())),
        };
        let before = review.selected_text().to_owned();
        // A file-backed document in a workspace gets the read-range guard. The controller then
        // re-holds the workspace and policy at apply time and records the read-range receipt that
        // the "최근 승인 편집 결과" and "최근 승인한 본문 교체 되돌리기" commands use.
        if let (Some(source), Some(workspace)) = (source, workspace) {
            if let Ok(Some(chat)) = WorkspaceSession::model_context(workspace_session_fixture()) {
                if chat.activation_scope() == workspace {
                    review.bind_read_range_guard(
                        ReadRangeEditOrigin { source, workspace },
                        move || chat.hold_current().ok(),
                        move || read_range_policy_snapshot().as_ref() == Some(&policy),
                    );
                }
            }
        }
        let call = AgentToolCall {
            id: "agent-loop-edit".to_owned(), name: REPLACE_BODY_TOOL.to_owned(), slot: 0,
            replacement: edit.replacement.clone(),
        };
        let staged = self.model_session.prepare_document_review(&self.preview.borrow(), review, |review| review.receive(vec![call]));
        let (id, comparison) = match staged {
            Ok(staged) => staged,
            Err(message) => return self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some(message)),
        };
        {
            let mut slot = self.agent_loop.borrow_mut();
            let Some(active) = slot.active.as_mut() else {
                return self.model_session.discard_document_review(id);
            };
            active.review = Some(id);
            active.proposal = Some((before, edit.replacement));
        }
        let focus = unsafe { GetFocus() };
        // The same structure-aware review the regular agent edits use.
        let accepted = confirm_structured_agent_edit(
            hwnd, self.model_session.review_outline(id), &comparison.before, &comparison.after);
        restore_focus(hwnd, focus);
        let declined = matches!(accepted, Ok(false));
        match self.model_session.resolve_document_review(id, accepted.map_err(|error| error.to_string())) {
            ReviewDecision::Queue => {
                if unsafe { PostMessageW(Some(hwnd), AGENT_APPLY_MESSAGE, WPARAM(id), Default::default()) }.is_err() {
                    self.model_session.discard_document_review(id);
                    return self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some("AI 제안 적용을 예약하지 못했습니다.".into()));
                }
                self.set_notice(hwnd, "AI 실행의 편집을 승인했습니다. 적용을 기다립니다.");
            }
            ReviewDecision::Notice(_) if declined => self.resolve_agent_loop_edit(hwnd, EditResolution::Declined, None),
            ReviewDecision::Notice(message) => self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some(message)),
            ReviewDecision::Ignored => self.cancel_agent_loop_review(hwnd),
        }
    }

    /// Called by the apply handler right after `apply_document_review`, before its notices.
    /// Returns `None` unless `review` is the open run's proposal.
    pub(super) fn agent_loop_review_outcome(&self, review: usize, application: &ReviewApplication) -> Option<AgentReviewOutcome> {
        let slot = self.agent_loop.try_borrow().ok()?;
        let active = slot.active.as_ref().filter(|active| active.review == Some(review))?;
        let resolution = match application {
            ReviewApplication::Ignored => return Some(AgentReviewOutcome::Cancelled),
            ReviewApplication::Unchanged => EditResolution::Unchanged,
            ReviewApplication::Notice(message) => {
                return Some(AgentReviewOutcome::Resolved(EditResolution::Rejected, Some(message.clone())));
            }
            ReviewApplication::Changed | ReviewApplication::ChangedWithHistoryError
            | ReviewApplication::ChangedWithUnverifiedReadRange { .. } => {
                let (before, replacement) = active.proposal.as_ref()?;
                let range = active.run.range().clone();
                let approved = TextStamp::of(replacement);
                let preview = self.preview.try_borrow().ok()?;
                // The controller already compared its own read-back. Keep its negative result.
                let read_back = if matches!(application, ReviewApplication::ChangedWithUnverifiedReadRange { .. }) {
                    None
                } else {
                    preview.applied_read_range_text(&range, approved.bytes).map(TextStamp::of)
                };
                EditResolution::Applied(AppliedEdit {
                    original: active.context.version(), applied: preview.document_version(), range,
                    before: TextStamp::of(before), approved, read_back,
                })
            }
        };
        Some(AgentReviewOutcome::Resolved(resolution, None))
    }

    pub(super) fn resume_agent_loop(&self, hwnd: HWND, outcome: AgentReviewOutcome) {
        match outcome {
            AgentReviewOutcome::Resolved(resolution, message) => self.resolve_agent_loop_edit(hwnd, resolution, message),
            AgentReviewOutcome::Cancelled => self.cancel_agent_loop_review(hwnd),
        }
    }

    fn resolve_agent_loop_edit(&self, hwnd: HWND, resolution: EditResolution, message: Option<String>) {
        let step = {
            let mut slot = self.agent_loop.borrow_mut();
            let Some(active) = slot.active.as_mut() else { return };
            active.review = None;
            active.run.edit_resolved(resolution)
        };
        match step {
            LoopStep::Finished(_) => self.finish_agent_loop(hwnd, message),
            step => self.handle_agent_step(hwnd, step),
        }
    }

    fn cancel_agent_loop_review(&self, hwnd: HWND) {
        if let Some(active) = self.agent_loop.borrow_mut().active.as_mut() {
            active.review = None;
            active.run.cancel();
        }
        self.finish_agent_loop(hwnd, None);
    }

    /// Closes the open run, keeps its record for this window and reports the outcome.
    fn finish_agent_loop(&self, hwnd: HWND, message: Option<String>) {
        let Some(mut active) = self.agent_loop.borrow_mut().active.take() else { return };
        if active.run.end().is_none() {
            active.run.cancel();
        }
        if active.turn.is_some() {
            self.model_session.cancel_request();
        }
        if let Some(review) = active.review {
            self.model_session.discard_document_review(review);
        }
        let Some(record) = active.run.record() else { return };
        let saved = {
            let mut slot = self.agent_loop.borrow_mut();
            let applied = active.run.committed_all();
            slot.last_applied = (!applied.is_empty()).then(|| (active.tab, applied.to_vec()));
            slot.records.record(&record)
        };
        let mut notice = record.summary();
        if saved.is_err() {
            notice.push_str(" 실행 기록을 남기지 못했습니다.");
        }
        if let Some(message) = message {
            notice = format!("{message} {notice}");
        }
        let guarded = !self.file_prompt.replace(true);
        if let (RunEnd::Completed, Some(answer)) = (record.end, active.run.answer()) {
            self.present_model_response(hwnd, active.model.selection(), answer, None);
        }
        // R10: the workspace keeps a run only after its own recording approval.
        if let Some(scope) = active.activity.take().filter(|_| record.model_turns > 0) {
            if let Some(stored) = self.record_agent_run_in_workspace(hwnd, scope, record) {
                notice.push(' ');
                notice.push_str(stored);
            }
        }
        if guarded {
            self.end_file_prompt(hwnd);
        }
        self.set_notice(hwnd, notice);
    }

    /// Asks once whether to keep the finished run in the chat it started from, then appends it
    /// only if that chat, its revision and the workspace snapshot are unchanged.
    fn record_agent_run_in_workspace(
        &self, hwnd: HWND, scope: ActivityRecordScope, record: AgentRunRecord,
    ) -> Option<&'static str> {
        let Ok(run) = ActivityRunId::new() else { return Some("실행 기록을 업무에 저장하지 못했습니다.") };
        let mut store = WorkspaceSession::store_at(scope.directory()).ok()?;
        // A chat switched during the run is no longer the run's chat. Nothing is asked or stored.
        let review = scope.review_agent_run(&store, AgentRunActivity { run, record }).ok()?;
        let question = format!(
            "현재 업무 채팅에 이 AI 실행 기록을 저장할까요?\r\n\r\n{}\r\n\r\n기록에는 횟수와 결과만 있고 문서 내용, 요청 문구, 모델 응답은 없습니다.",
            describe_record(&review.entry().record).1,
        );
        let wide: Vec<u16> = question.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("AI 실행 기록 저장"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        if answer != IDYES {
            return None;
        }
        let saved =review.verify_current(&store).and_then(|()| store.append_approved_agent_run(review.approve()));
        Some(match saved {
            Ok(_) => "실행 기록을 현재 업무 채팅에 저장했습니다.",
            Err(_) => "업무나 채팅이 바뀌어 실행 기록을 저장하지 않았습니다.",
        })
    }

    /// Menu entry: the latest finished run of this window, as counts and outcomes only.
    pub(super) fn show_last_agent_run(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let latest = self.agent_loop.borrow().records.latest().map(describe_record);
        let Some((label, mut text)) = latest else {
            return self.set_notice(hwnd, "이 창에서 끝난 AI 실행이 없습니다.");
        };
        if let Some(receipt) = self.describe_last_applied() {
            text.push_str("\r\n\r\n");
            text.push_str(&receipt);
        }
        self.file_prompt.set(true);
        let shown = crate::story_dialog::inspect_text(hwnd, "최근 AI 실행 기록", &label, &text);
        self.end_file_prompt(hwnd);
        if let Err(error) = shown {
            self.set_notice(hwnd, error.to_string());
        }
    }

    #[cfg(test)]
    pub(super) fn last_agent_run_record(&self) -> Option<AgentRunRecord> {
        self.agent_loop.borrow().records.latest().cloned()
    }

    #[cfg(test)]
    pub(super) fn has_active_agent_run(&self) -> bool {
        self.agent_loop.borrow().active.is_some()
    }

    /// The latest commit's location and size, checked against the live document now. Saved and
    /// new documents alike: the check reads the applied revision, not the file on disk.
    fn describe_last_applied(&self) -> Option<String> {
        let slot = self.agent_loop.try_borrow().ok()?;
        let (tab, applied) = slot.last_applied.as_ref()?;
        let preview = self.preview.try_borrow().ok()?;
        let same_tab = self.active_document_tab().map(|current| current.get()) == Some(*tab);
        let mut lines = vec!["최근 적용 결과".to_owned()];
        for edit in applied {
            let current = same_tab && preview.is_current_version(edit.applied);
            // Earlier ranges of the same paragraph in one commit shift this one.
            let shift = applied.iter()
                .filter(|other| other.range.paragraph == edit.range.paragraph && other.range.bytes.start < edit.range.bytes.start)
                .map(|other| other.approved.bytes as isize - other.before.bytes as isize).sum::<isize>();
            let matches = current && edit.range.bytes.start.checked_add_signed(shift).and_then(|start| {
                let moved = jueony_editor_native::TextRange { paragraph: edit.range.paragraph, bytes: start..start };
                preview.applied_read_range_text(&moved, edit.approved.bytes)
            }).is_some_and(|text| TextStamp::of(text) == edit.approved);
            let status = if matches {
                "현재 문서에서 승인한 문구 그대로 확인됨"
            } else if current {
                "현재 문서에서 승인한 문구를 확인하지 못함"
            } else {
                "그 뒤 문서가 바뀌었거나 다른 탭이어서 확인하지 않음"
            };
            lines.push(format!(
                "구역 {} · 문단 {} · 원본 UTF-8 {}..{} · {}자 → {}자 · 리비전 {} → {} · {status}",
                edit.range.paragraph.section + 1, edit.range.paragraph.index + 1,
                edit.range.bytes.start, edit.range.bytes.end, edit.before.characters, edit.approved.characters,
                edit.original.revision, edit.applied.revision,
            ));
        }
        Some(lines.join("\r\n"))
    }

    #[cfg(test)]
    pub(super) fn last_agent_run_receipt(&self) -> Option<String> {
        self.describe_last_applied()
    }

    fn agent_run_is_stale(&self, active: &ActiveAgentRun) -> bool {
        // The transmission policy binds every turn. The workspace binds the turns that can carry text.
        read_range_policy_snapshot().as_ref() != Some(&active.policy)
            || (active.run.committed().is_none() && self.current_chat_scope() != active.workspace)
    }

    fn current_chat_scope(&self) -> Option<ChatActivationScope> {
        WorkspaceSession::model_context(workspace_session_fixture()).ok().flatten().map(|chat| chat.activation_scope())
    }
}

fn agent_turn_port(model: &Arc<ApprovedModel>) -> Result<TurnPort, &'static str> {
    fn shared(port: impl AgentModelPort + Send + Sync + 'static) -> TurnPort {
        Arc::new(port)
    }
    let model_for_port = Arc::clone(model);
    Ok(match model.selection().provider() {
        ProviderId::OpenAiResponses if model.selection().name() == OPENAI_BOOKMARK_MODEL => {
            // The model must answer each turn as one strict function call.
            let tool = OwnedStrictTool {
                name: AGENT_STEP_TOOL.to_owned(), description: AGENT_STEP_TOOL_DESCRIPTION.to_owned(),
                parameters: step_tool_parameters(),
            };
            let port = ports::openai_strict("agent loop").map_err(|_| "OpenAI 연결을 준비할 수 없습니다.")?;
            shared(StrictTurnPort::new(port, model_for_port, tool))
        }
        ProviderId::OpenAiResponses => {
            let port = ports::openai_text("agent loop").map_err(|_| "OpenAI 연결을 준비할 수 없습니다.")?;
            shared(TextTurnPort::new(port, model_for_port))
        }
        ProviderId::AnthropicMessages => shared(TextTurnPort::new(AnthropicMessages::new(), model_for_port)),
        ProviderId::GeminiGenerateContent => shared(TextTurnPort::new(GeminiGenerateContent::new(), model_for_port)),
        ProviderId::HyperClovaChatCompletions => shared(TextTurnPort::new(HyperClovaChatCompletions::new(), model_for_port)),
        ProviderId::OpenAiCompatibleLoopback(_) => {
            shared(LoopbackTurnPort::new(model_for_port).map_err(|_| "로컬 모델 설정을 확인하세요.")?)
        }
    })
}

fn restore_focus(owner: HWND, previous: HWND) {
    unsafe {
        if !previous.0.is_null() && IsWindow(Some(previous)).as_bool()
            && (previous == owner || IsChild(owner, previous).as_bool())
        {
            let _ = SetFocus(Some(previous));
        }
    }
}

fn describe_record(record: &AgentRunRecord) -> (String, String) {
    let lists = record.tools.iter().filter(|tool| **tool == ToolKind::List).count();
    let reads = record.tools.iter().filter(|tool| **tool == ToolKind::Read).count();
    let edit = match record.edit {
        RunEdit::None => "편집 제안 없음",
        RunEdit::Declined => "편집 제안을 승인하지 않음",
        RunEdit::Rejected => "편집 제안을 적용할 수 없음 (문서 변경 없음)",
        RunEdit::Unchanged => "승인했지만 바뀐 내용 없음 (문서 변경 없음)",
        RunEdit::AppliedVerified => "한 번 적용, 적용 결과 확인 (실행 취소 한 번으로 되돌림)",
        RunEdit::AppliedUnverified => "한 번 적용, 적용 결과 확인 실패 (실행 취소 한 번으로 되돌림)",
    };
    let text = format!(
        "모델 요청: {}/{}회\r\n문서 조회: 주소 목록 {}회 · 본문 읽기 {}회 (한도 {}회)\r\n읽은 글자: {}자\r\n전송한 글자: {}/{}자\r\n재계획: {}\r\n편집: {edit}\r\n\r\n이 기록은 현재 창에만 남으며 문서 내용, 요청 문구, 모델 응답은 담지 않습니다.",
        record.model_turns, record.limits.model_turns, lists, reads, record.limits.tool_calls,
        record.read_characters, record.input_characters, record.limits.input_characters,
        if record.replanned { "한 번" } else { "없음" },
    );
    (record.end.describe().to_owned(), text)
}
