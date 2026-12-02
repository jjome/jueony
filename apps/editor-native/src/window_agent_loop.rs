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
//!   check, history, read-range receipt and one-step undo are the ones every agent edit uses;
//! * a selection across paragraphs (one section, at most 8 ranges and 4,000 characters) runs
//!   over one range per paragraph. Its read approval lists every range, and its proposal is one
//!   `WindowAgentReview` over all ranges: one review window with a structure unit per range,
//!   one copy check, one batch commit and one Undo step;
//! * a focused direct table cell, or a collapsed body caret on a page with a direct single-line
//!   header or footer, starts a story run (`window_story_agent.rs`): one range in story
//!   coordinates, and its proposal goes through that story's own existing review in the same
//!   approval window.
//!
//! No `RefCell` borrow of the run is held across a dialog, because dialogs pump messages.

use std::{path::PathBuf, sync::Arc, time::Instant};

use jueony_editor_native::{
    agent_context::{AgentInstruction, RunLimits},
    agent_loop::{AgentLoop, LoopStep, TurnRefusal},
    agent_ports::{
        AgentModelPort, AppliedEdit, ApprovedModel, ApprovedReadFacade, DocumentReadFacade, EditResolution, ProposedEdit,
        TextStamp,
    },
    agent_run_record::{AgentRunRecord, RunEdit, RunRecordPort, SessionRunRecords, ToolKind},
    agent_story::StoryReadFacade,
    document_context::ApprovedDocumentContext,
    document_read_loop::ModelPlanApproval,
    model_runtime::{
        ModelFailure, OPENAI_BOOKMARK_MODEL, ProviderId, institutional_policy::check_configured_request,
    },
    view_preferences::DocumentContentFingerprint,
    DocumentVersion, Jueony, TextRange,
};
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    IDOK, IDYES, IsChild, IsWindow, KillTimer, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_OKCANCEL, MB_YESNO, MessageBoxW,
    PostMessageW, SetTimer,
};
use windows::core::{PCWSTR, w};
use jueony_editor_native::workspaces::{ActivityRecordScope, ActivityRunId, AgentRunActivity};

use super::window_agent_review::AGENT_APPLY_MESSAGE;
use super::{ModelPreferences, WindowState, load_window_model_key, read_range_policy_snapshot, workspace_session_fixture};
use crate::agent_edit_controller::{ReviewApplication, ReviewDecision};
use crate::agent_review::{AgentToolCall, REPLACE_BODY_TOOL, ReadRangeEditOrigin, WindowAgentReview};
use crate::chat_record::ChatActivationScope;
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request, confirm_structured_agent_edit};
use crate::model_job::ModelOutput;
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
    /// The tab and receipt of the latest story run's commit (a table cell or header/footer).
    last_story: Option<(u64, story::StoryReceipt)>,
    /// The N012 character style definition request in flight.
    style_request: Option<character_style::PendingStyleRequest>,
    /// The G089 basic draft request in flight.
    draft_request: Option<basic_draft::PendingDraftRequest>,
    /// The N040 form fill request in flight.
    form_request: Option<form_agent::PendingFormRequest>,
    /// The N033·G084·G126 reference question in flight.
    reference_question: Option<reference_question::ActiveReferenceQuestion>,
}

#[path = "window_style_transfer_agent.rs"]
mod style_transfer;

#[path = "window_character_style_agent.rs"]
mod character_style;
#[path = "window_basic_draft_agent.rs"]
mod basic_draft;
#[path = "window_form_agent.rs"]
mod form_agent;
#[path = "window_reference_question_agent.rs"]
mod reference_question;

struct ActiveAgentRun {
    run: AgentLoop,
    context: RunContext,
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
    /// The range, original and approved text of each proposed edit, in proposal order, for the
    /// read-back after the commit.
    proposals: Vec<(TextRange, String, String)>,
    replan: bool,
    /// The chat the run started from, for the separately approved run record (R10).
    activity: Option<ActivityRecordScope>,
}

/// The approved document side of a run: body ranges, or one table cell or header/footer story
/// (N031 5차, `window_story_agent.rs`).
enum RunContext {
    Body(ApprovedDocumentContext),
    Story(story::StoryRun),
}

impl RunContext {
    /// The revision the user approved.
    fn version(&self) -> DocumentVersion {
        match self {
            Self::Body(context) => context.version(),
            Self::Story(story) => story.context.version(),
        }
    }

    /// The run's read facade over the live editor.
    fn facade<'a>(&'a mut self, editor: &'a Jueony) -> Box<dyn DocumentReadFacade + 'a> {
        match self {
            Self::Body(context) => Box::new(ApprovedReadFacade::new(editor, context)),
            Self::Story(story) => Box::new(StoryReadFacade::new(editor, &mut story.context)),
        }
    }

    fn story(&self) -> Option<&story::StoryRun> {
        match self {
            Self::Body(_) => None,
            Self::Story(story) => Some(story),
        }
    }
}

#[path = "window_story_agent.rs"]
mod story;

/// What a run is about to ask approval for and start over.
enum RunScope {
    Body { review: WindowAgentReview, ranges: Vec<TextRange>, paragraphs: Vec<String> },
    Story(story::PreparedStory),
}

impl RunScope {
    fn version(&self) -> DocumentVersion {
        match self {
            Self::Body { review, .. } => review.version(),
            Self::Story(story) => story.version,
        }
    }

    /// The scope sentence of the transmission consent.
    fn describe(&self) -> Option<String> {
        match self {
            Self::Body { ranges, paragraphs, .. } => {
                let characters: usize = ranges.iter().zip(paragraphs)
                    .map(|(range, text)| text.get(range.bytes.clone()).map_or(0, |text| text.chars().count())).sum();
                let first = ranges.first()?;
                Some(match ranges.as_slice() {
                    [_] => format!("선택 본문(구역 {} · 문단 {} · {characters}자)",
                        first.paragraph.section + 1, first.paragraph.index + 1),
                    [.., last] => format!("선택 본문(구역 {} · 문단 {}–{} 중 {}개 범위 · {characters}자)",
                        first.paragraph.section + 1, first.paragraph.index + 1, last.paragraph.index + 1, ranges.len()),
                    [] => return None,
                })
            }
            Self::Story(story) => Some(format!("선택한 {}({} · {}자)",
                story::kind_name(story.label.kind()), story.label.location(), story.selected().chars().count())),
        }
    }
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
        // N031 5차: a focused direct table cell, or a collapsed body caret on a page with a direct
        // header or footer, starts a story run. Anything else is a body run: one range inside a
        // paragraph, or one range per paragraph of a selection across paragraphs of one section
        // (at most 8 ranges and 4,000 characters).
        let scope = match self.capture_agent_story(hwnd, tab) {
            Some(Ok(story)) => RunScope::Story(story),
            Some(Err(message)) => return self.set_notice(hwnd, message),
            None => {
                let captured = self.preview.borrow().capture_agent_scope_review();
                let review = match captured {
                    Ok(review) => review,
                    Err(error) => return self.set_notice(hwnd, format!("{error} 한 구역의 본문에서 최대 8개 문단, 4,000자 안을 선택하세요.")),
                };
                let ranges = review.scope_ranges().to_vec();
                let paragraphs = {
                    let preview = self.preview.borrow();
                    let editor = preview.reference_editor();
                    match ranges.iter().map(|range| editor.paragraph(review.version(), range.paragraph).map(str::to_owned))
                        .collect::<Result<Vec<_>, _>>()
                    {
                        Ok(texts) => texts,
                        Err(_) => return self.set_notice(hwnd, "선택한 본문 문단을 읽을 수 없습니다."),
                    }
                };
                RunScope::Body { review, ranges, paragraphs }
            }
        };
        let version = scope.version();
        if self.preview.borrow().reference_editor().check_document_edit_policy(version).is_err() {
            return self.set_notice(hwnd, "현재 문서의 편집 잠금을 확인하세요.");
        }
        let chat = match WorkspaceSession::model_context(workspace_session_fixture()) {
            Ok(chat) => chat,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let workspace = chat.as_ref().map(|chat| chat.activation_scope());
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "선택 본문의 기관 전송 정책을 확인할 수 없습니다.");
        };

        // 1. Local read approval of the exact selected text: range by range for a span, with the
        //    story's address for a cell or header/footer.
        let read_approved = match &scope {
            RunScope::Body { review, .. } if review.spans_paragraphs() => self.approve_agent_scope_read(hwnd, review),
            RunScope::Body { review, .. } => self.approve_model_read_selection(hwnd, &review.selected_text().to_owned()),
            RunScope::Story(story) => self.approve_agent_story_read(hwnd, story, tab),
        };
        if !read_approved {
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
        let Some(described) = scope.describe() else { return };
        let disclosure = format!(
            "{described} 안에서만 읽은 글자를 전송합니다. 선택 밖의 글자, 파일 경로, 업무 이름은 보내지 않습니다.\r\n\
             이 실행은 모델 요청 최대 {}회, 문서 조회 최대 {}회, 전송 최대 {}자, {}초로 제한됩니다.\r\n\
             편집 제안은 모든 범위를 한 창에서 확인한 뒤 한 번만 적용하며 한 번에 되돌릴 수 있습니다.",
            limits.model_turns, limits.tool_calls, limits.input_characters, limits.seconds,
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, preferred.as_deref(), existing_key.as_deref().into(), Some(DEFAULT_INSTRUCTION), Some(&disclosure),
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
        let scope_current = match &scope {
            RunScope::Body { review, .. } => {
                let preview = self.preview.borrow();
                preview.is_current_version(version) && preview.matches_agent_review_selection(review)
            }
            RunScope::Story(story) => self.agent_story_is_current(story, tab),
        };
        let current = self.document_read_input_ready()
            && self.active_document_tab().map(|tab| tab.get()) == Some(tab)
            && scope_current
            && read_range_policy_snapshot().as_ref() == Some(&policy)
            && self.current_chat_scope() == workspace;
        if !current {
            return self.set_notice(hwnd, "확인한 문서, 선택 범위, 업무 또는 전송 정책이 바뀌어 전송하지 않았습니다.");
        }
        let model = match ApprovedModel::new(selection.clone(), consent, key.clone())
            .map(|model| model.with_transmission_policy(policy.clone(), true))
        {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let port = match crate::model_launch::agent_turn_port(&model) {
            Ok(port) => port,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let (started, context, source) = {
            let preview = self.preview.borrow();
            let editor = preview.reference_editor();
            let (started, context) = match scope {
                RunScope::Body { ranges, paragraphs, .. } => {
                    let started = if ranges.len() == 1 {
                        AgentLoop::new(instruction, &paragraphs[0], ranges[0].clone(), limits, tab)
                    } else {
                        let targets: Vec<(&str, _)> = paragraphs.iter().map(String::as_str).zip(ranges.iter().cloned()).collect();
                        AgentLoop::with_ranges(instruction, &targets, limits, tab)
                    };
                    (started, ApprovedDocumentContext::from_user_approval(editor, version, ranges).map(RunContext::Body))
                }
                RunScope::Story(story) => {
                    let targets = [(story.text.as_str(), story.range.clone())];
                    let started = AgentLoop::with_story(instruction, story.label.clone(), &targets, limits, tab);
                    (started, story.into_run(editor).map(RunContext::Story))
                }
            };
            (started, context, preview.view_source().ok())
        };
        let Ok(run) = started else {
            return self.set_notice(hwnd, "선택 범위는 한 구역의 최대 8개 문단, 4,000자 이하여야 합니다.");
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
            turn: None, review: None, proposals: Vec::new(), replan: false, activity,
        });
        self.next_agent_turn(hwnd);
    }

    /// Whether `id` is the model request carrying the open run's turn or the N012 request.
    pub(super) fn is_agent_loop_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow().is_ok_and(|slot| slot.active.as_ref().is_some_and(|active| active.turn == Some(id)))
            || self.is_character_style_turn(id) || self.is_style_transfer_turn(id) || self.is_basic_draft_turn(id)
            || self.is_reference_question_turn(id) || self.is_form_agent_turn(id)
    }

    pub(super) fn agent_loop_busy(&self) -> bool {
        self.agent_loop.try_borrow().map_or(true, |slot| {
            // An N011/N013 style transfer in flight is a model session request, which every AI
            // menu already refuses to overlap; its record lives in `style_transfer`, not here.
            slot.active.is_some() || slot.style_request.is_some() || slot.draft_request.is_some()
                || slot.reference_question.is_some() || slot.form_request.is_some()
        })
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
            let facade = active.context.facade(preview.reference_editor());
            active.run.begin_turn(&*facade, false, active_tab, active.started.elapsed(), approval)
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
        // A story run's ranges are story coordinates, not a body selection: its turns are bound
        // by the story facade's revision check and the tab check instead.
        let guard = if active.run.committed().is_none() && active.context.story().is_none() {
            let preview = self.preview.borrow();
            WindowAgentReview::capture_scope(preview.reference_editor(), active.context.version(), active.run.ranges()).ok()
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
            crate::model_launch::agent_turn(port, payload, Some(tab)).map_err(|_| {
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
        if self.is_style_transfer_turn(id) {
            return self.finish_style_transfer_request(hwnd, id, result, cancelled, invalidated);
        }
        if self.is_basic_draft_turn(id) {
            return self.finish_basic_draft_request(hwnd, id, result, cancelled, invalidated);
        }
        if self.is_form_agent_turn(id) {
            return self.finish_form_agent_request(hwnd, id, result, cancelled, invalidated);
        }
        if self.is_reference_question_turn(id) {
            return self.continue_reference_question(hwnd, id, result, cancelled, invalidated);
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
            let mut facade = active.context.facade(preview.reference_editor());
            active.run.receive_reply(&mut *facade, cancelled, active_tab, reply.as_deref().map_err(|failure| *failure))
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
            LoopStep::EditProposed(edit) => self.review_agent_loop_edits(hwnd, vec![edit]),
            // A run over a selection across paragraphs proposes its edits as one batch.
            LoopStep::EditsProposed(edits) => self.review_agent_loop_edits(hwnd, edits),
            LoopStep::Finished(_) => self.finish_agent_loop(hwnd, None),
        }
    }

    /// Routes the run's proposal — one edit, or one edit per range of a span — through the existing
    /// approval controller as one review, so all of it is approved, applied and undone at once.
    fn review_agent_loop_edits(&self, hwnd: HWND, edits: Vec<ProposedEdit>) {
        let story = self.agent_loop.borrow().active.as_ref().is_some_and(|active| active.context.story().is_some());
        if story {
            return self.review_story_agent_edit(hwnd, edits);
        }
        let snapshot = self.agent_loop.borrow().active.as_ref().map(|active| {
            (active.context.version(), active.policy.clone(), active.workspace.clone(), active.source.clone(),
                active.run.ranges().to_vec())
        });
        let Some((version, policy, workspace, source, ranges)) = snapshot else { return };
        let captured = {
            let preview = self.preview.borrow();
            let editor = preview.reference_editor();
            WindowAgentReview::capture_scope(editor, version, &ranges).map(|review| {
                let befores = ranges.iter().map(|range| editor.paragraph(version, range.paragraph).ok()
                    .and_then(|text| text.get(range.bytes.clone())).map(str::to_owned)).collect::<Vec<_>>();
                (review, befores)
            })
        };
        let (mut review, befores) = match captured {
            Ok(captured) => captured,
            Err(error) => return self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some(error.to_string())),
        };
        // Each edit names one of the run's approved ranges, which is the review slot of the same index.
        let mut calls = Vec::with_capacity(edits.len());
        let mut proposals = Vec::with_capacity(edits.len());
        for (index, edit) in edits.into_iter().enumerate() {
            let Some((slot, Some(before))) = ranges.iter().position(|range| *range == edit.range)
                .map(|slot| (slot, befores[slot].clone())) else {
                return self.resolve_agent_loop_edit(hwnd, EditResolution::Rejected, Some("AI 제안이 승인한 범위를 벗어났습니다.".into()));
            };
            calls.push(AgentToolCall {
                id: format!("agent-loop-edit-{index}"), name: REPLACE_BODY_TOOL.to_owned(), slot,
                replacement: edit.replacement.clone(),
            });
            proposals.push((edit.range, before, edit.replacement));
        }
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
        let staged = self.model_session.prepare_document_review(&self.preview.borrow(), review, |review| review.receive(calls));
        self.confirm_agent_loop_review(hwnd, staged, proposals);
    }

    /// Shows a staged run review in the structure-aware approval window and queues or resolves it.
    /// Body batches, table cells and headers/footers all come through here.
    fn confirm_agent_loop_review(
        &self, hwnd: HWND, staged: Result<(usize, crate::agent_review::AgentReviewText), String>,
        proposals: Vec<(TextRange, String, String)>,
    ) {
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
            active.proposals = proposals;
        }
        let focus = unsafe { GetFocus() };
        // The same structure-aware review the regular agent edits use: one structure unit per
        // range, so a batch over several paragraphs is listed and approved in one window.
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
                let preview = self.preview.try_borrow().ok()?;
                // The controller already compared its own read-back. Keep its negative result.
                let unverified = matches!(application, ReviewApplication::ChangedWithUnverifiedReadRange { .. });
                let mut applied: Vec<AppliedEdit> = active.proposals.iter().map(|(range, before, replacement)| {
                    let approved = TextStamp::of(replacement);
                    // Earlier edits of the same paragraph in this commit shift this range.
                    let shift = active.proposals.iter()
                        .filter(|(other, ..)| other.paragraph == range.paragraph && other.bytes.start < range.bytes.start)
                        .map(|(_, other_before, other_after)| other_after.len() as isize - other_before.len() as isize)
                        .sum::<isize>();
                    let read_back = match active.context.story() {
                        // A story run reads its one range back from the live cell or header/footer.
                        Some(story) => story.read_back(&preview, range, approved.bytes),
                        None => range.bytes.start.checked_add_signed(shift).filter(|_| !unverified).and_then(|start| {
                            let moved = TextRange { paragraph: range.paragraph, bytes: start..start };
                            preview.applied_read_range_text(&moved, approved.bytes)
                        }).map(TextStamp::of),
                    };
                    AppliedEdit {
                        original: active.context.version(), applied: preview.document_version(), range: range.clone(),
                        before: TextStamp::of(before), approved, read_back,
                    }
                }).collect();
                match applied.len() {
                    0 => return None,
                    1 => EditResolution::Applied(applied.remove(0)),
                    _ => EditResolution::AppliedBatch(applied),
                }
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
            // The body receipt re-reads body ranges. A story run's ranges are story coordinates,
            // so it keeps a story receipt that re-reads its cell or header/footer instead.
            slot.last_applied = (!applied.is_empty() && active.context.story().is_none())
                .then(|| (active.tab, applied.to_vec()));
            slot.last_story = active.context.story().filter(|_| !applied.is_empty())
                .map(|story| (active.tab, story.receipt(applied.to_vec())));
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
        // G018: the model's words read as a result only when the run committed an edit.
        if let Some(answer) = active.run.presented_answer() {
            self.present_model_response(hwnd, active.model.selection(), &answer, None);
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

    /// The local read approval of a selection across paragraphs: every range's exact text with its
    /// address. The span must still cut into the same ranges after the dialog.
    fn approve_agent_scope_read(&self, hwnd: HWND, review: &WindowAgentReview) -> bool {
        let Some(ranges) = self.preview.borrow().describe_agent_scope(review) else { return false };
        if ranges.contains('\0') {
            return false;
        }
        let question = format!(
            "AI 실행이 다음 {}개 범위의 본문을 읽고 고칠 수 있도록 승인할까요?\r\n\r\n{ranges}",
            review.scope_ranges().len(),
        );
        let wide: Vec<u16> = question.encode_utf16().chain([0]).collect();
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("문서 읽기 승인"), MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        answer == IDOK && self.document_read_input_ready() && {
            let preview = self.preview.borrow();
            preview.matches_agent_review_selection(review)
                && preview.describe_agent_scope(review).is_some_and(|current| current == ranges)
        }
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
        if let Some((tab, receipt)) = &slot.last_story {
            let preview = self.preview.try_borrow().ok()?;
            let same_tab = self.active_document_tab().map(|current| current.get()) == Some(*tab);
            return Some(receipt.describe(&preview, same_tab));
        }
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
