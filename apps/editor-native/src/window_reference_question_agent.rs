//! N033·G084·G126 Agent menu: the model answers one question from one reference file the user
//! attaches, through the local reference tool port (`jueony_editor_native::reference_agent`).
//!
//! Only the question, the file's name and the excerpts the user approves are sent. Each turn is
//! one strict `reference_step` call on the existing model worker slot. Every search result is
//! read again from the file and shown for approval before a turn carries it; an answer must cite
//! approved excerpts, which are read again before it is shown. A question the file ranks no
//! evidence for ends here without any request (N033).
//!
//! No `RefCell` borrow of the run is held across a dialog: the run leaves its slot while the
//! approval or the answer is shown.

use std::{fmt::Write as _, path::PathBuf, sync::Arc};

use jueony_editor_native::{
    agent_ports::{ApprovedModel, OwnedStrictTool},
    model_runtime::{ModelFailure, OPENAI_BOOKMARK_MODEL, ProviderId, institutional_policy::check_configured_request},
    reference_agent::{
        AttachedCitation, AttachedReferences, Evidence, EvidenceLocation, REFERENCE_STEP_TOOL,
        REFERENCE_STEP_TOOL_DESCRIPTION, ReferenceRun, ReferenceRunEnd, ReferenceRunLimits, ReferenceRunOutcome,
        ReferenceStep, reference_tool_parameters,
    },
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, KillTimer, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_YESNO, MessageBoxW, SetTimer,
};
use windows::core::PCWSTR;

use super::super::{WindowState, load_window_model_key, read_range_policy_snapshot};
use super::{PolicySnapshot, TurnPort};
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request};
use crate::model_job::ModelOutput;
use crate::reference_source::ReferenceQuestionSource;

/// Title of the approval asked before found excerpts are sent.
pub(in crate::window) const EVIDENCE_TITLE: &str = "AI 참고 자료 발췌 전송";

/// The reference question in flight.
pub(super) struct ActiveReferenceQuestion {
    /// The `ModelSession` request carrying the turn in flight.
    pub(super) turn: Option<usize>,
    source: ReferenceQuestionSource,
    run: ReferenceRun<AttachedCitation>,
    model: Arc<ApprovedModel>,
    port: TurnPort,
    policy: PolicySnapshot,
}

impl ActiveReferenceQuestion {
    /// Runs one step of the run over a port on its own attached file.
    fn step<T>(
        &mut self, action: impl FnOnce(&mut ReferenceRun<AttachedCitation>, &mut AttachedReferences<'_>) -> T,
    ) -> Result<T, &'static str> {
        let mut port = self.source.port()?;
        Ok(action(&mut self.run, &mut port))
    }
}

/// The workspace profile the reference file is attached under.
fn reference_profile() -> Result<PathBuf, &'static str> {
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).map_err(|_| "업무 프로필을 열 수 없습니다.")?;
    profile.existing().map_err(|_| "업무 프로필을 열 수 없습니다.")?.ok_or("먼저 참고 자료를 사용할 업무를 만드세요.")
}

/// Where an excerpt lies, in the words of the reference selection window.
pub(in crate::window) fn describe_location(location: &EvidenceLocation) -> String {
    match location {
        EvidenceLocation::Body { section, paragraph } => format!("{}구역 본문 {}번째 문단", section + 1, paragraph + 1),
        EvidenceLocation::Cell { section, anchor_paragraph, table_control, row, column, paragraph } => format!(
            "{}구역 {}번째 문단의 표 {} · 행 {} · 열 {} · 셀 문단 {}",
            section + 1, anchor_paragraph + 1, table_control + 1, usize::from(*row) + 1, usize::from(*column) + 1, paragraph + 1,
        ),
        EvidenceLocation::PdfPage { page } => format!("{page}쪽"),
        EvidenceLocation::WordParagraph { paragraph } => format!("{paragraph}번째 문단"),
        EvidenceLocation::ExcelCell { sheet, cell } => format!("{sheet} 시트 {cell} 셀"),
    }
}

/// One numbered line per excerpt: source, location and the exact text.
pub(in crate::window) fn describe_evidence(sources: &[String], evidence: &[Evidence]) -> String {
    let mut text = String::new();
    for (index, item) in evidence.iter().enumerate() {
        let source = sources.get(item.source).map_or("", String::as_str);
        let _ = write!(text, "\r\n{}. {source} · {}\r\n\"{}\"", index + 1, describe_location(&item.location), item.excerpt);
    }
    text
}

impl WindowState {
    /// Menu entry for the AI reference question.
    pub(in crate::window) fn run_reference_question_command(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let busy = self.agent_loop_busy() || self.model_session.has_request() || self.model_session.has_review();
        if busy {
            return self.set_notice(hwnd, "진행 중인 AI 요청을 마치거나 Ctrl+Shift+M으로 취소한 뒤 다시 실행하세요.");
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        if self.close_find_dialog() {
            self.start_reference_question(hwnd);
        } else {
            self.set_notice(hwnd, "열린 대화상자를 닫은 뒤 AI 요청을 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    fn start_reference_question(&self, hwnd: HWND) {
        // 1. One reference file the user picks for this question, attached to the active chat.
        let path = match crate::file_dialog::open_reference_question_source(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return self.set_notice(hwnd, "AI 참고 자료 질문을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let directory = match reference_profile() {
            Ok(directory) => directory,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let mut source = match ReferenceQuestionSource::open(&directory, &path) {
            Ok(source) => source,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let name = source.name().to_owned();

        // 2. One transmission consent; the question is typed in it.
        let limits = ReferenceRunLimits::DEFAULT;
        let provider = ProviderId::OpenAiResponses;
        let existing_key = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
            .map(|saved| Arc::clone(&saved.key))
            .filter(|key| !key.is_account_access())
            .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new));
        let disclosure = format!(
            "질문, 첨부한 파일 이름 「{name}」, 검색 결과 중 따로 승인한 발췌만 전송합니다. 파일 경로, 현재 문서, 업무 이름은 보내지 않습니다.\r\n\
             이 실행은 모델 요청 최대 {}회, 검색 최대 {}회로 제한됩니다. 첨부 파일에 질문의 근거가 없으면 요청을 보내지 않고 끝냅니다.",
            limits.model_turns, limits.searches,
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, Some(OPENAI_BOOKMARK_MODEL), existing_key.as_deref().into(), None, Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, "AI 참고 자료 질문을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if selection.provider() != provider || selection.name() != OPENAI_BOOKMARK_MODEL {
            return self.set_notice(hwnd, "AI 참고 자료 질문에는 OpenAI gpt-4.1-mini 설정이 필요합니다.");
        }
        let Some(key) = replacement_key.map(Arc::new).or(existing_key) else {
            return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
        };

        // 3. A question the file holds no evidence for ends here, before anything is sent.
        let started = match source.port() {
            Ok(mut port) => ReferenceRun::start(&mut port, &prompt, limits),
            Err(message) => return self.set_notice(hwnd, message),
        };
        let run = match started {
            Ok(run) => run,
            Err(outcome) => return self.end_reference_question(hwnd, None, outcome, None),
        };
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "기관 전송 정책을 확인할 수 없습니다.");
        };
        let model = match ApprovedModel::new(selection, consent, Some(key)) {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let tool = OwnedStrictTool {
            name: REFERENCE_STEP_TOOL.to_owned(), description: REFERENCE_STEP_TOOL_DESCRIPTION.to_owned(),
            parameters: reference_tool_parameters(),
        };
        let Ok(port) = crate::model_launch::strict_turn_port("reference question", Arc::clone(&model), tool) else {
            return self.set_notice(hwnd, "OpenAI 연결을 준비할 수 없습니다.");
        };
        self.agent_loop.borrow_mut().reference_question = Some(ActiveReferenceQuestion {
            turn: None, source, run, model, port, policy,
        });
        self.next_reference_turn(hwnd);
    }

    /// Sends the run's next turn on the model worker slot.
    fn next_reference_turn(&self, hwnd: HWND) {
        let mut slot = self.agent_loop.borrow_mut();
        let Some(active) = slot.reference_question.as_mut() else { return };
        let payload = match active.run.next_turn() {
            Ok(payload) => payload,
            Err(outcome) => {
                let active = slot.reference_question.take();
                drop(slot);
                return self.end_reference_question(hwnd, active, outcome, None);
            }
        };
        let policy_path = active.policy.as_ref().map(|(path, _)| path.clone());
        let sends_excerpts = !active.run.sent().is_empty();
        let checked = check_configured_request(policy_path.as_deref(), &active.model.request(&payload), false, sends_excerpts);
        if let Err(error) = checked {
            let outcome = active.run.stop(ReferenceRunEnd::Unavailable);
            let active = slot.reference_question.take();
            drop(slot);
            return self.end_reference_question(hwnd, active, outcome, Some(error.to_string()));
        }
        let port = Arc::clone(&active.port);
        let mut turn = None;
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            turn = Some(id);
            crate::model_launch::agent_turn(port, payload, None).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "AI 참고 자료 질문을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                active.turn = turn;
                drop(slot);
                self.set_notice(hwnd, "참고 자료에서 근거를 찾는 AI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => {
                let outcome = active.run.stop(ReferenceRunEnd::Unavailable);
                let active = slot.reference_question.take();
                drop(slot);
                self.end_reference_question(hwnd, active, outcome, Some(message.to_owned()));
            }
        }
    }

    pub(super) fn is_reference_question_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow()
            .is_ok_and(|slot| slot.reference_question.as_ref().is_some_and(|active| active.turn == Some(id)))
    }

    /// Consumes a finished turn of the run. Called from the agent loop completion handler.
    pub(super) fn continue_reference_question(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        let active = {
            let mut slot = self.agent_loop.borrow_mut();
            if !slot.reference_question.as_ref().is_some_and(|active| active.turn == Some(id)) {
                return;
            }
            slot.reference_question.take()
        };
        let Some(mut active) = active else { return };
        active.turn = None;
        if cancelled {
            let outcome = active.run.cancel();
            return self.end_reference_question(hwnd, Some(active), outcome, None);
        }
        if invalidated {
            let outcome = active.run.stop(ReferenceRunEnd::ScopeChanged);
            return self.end_reference_question(hwnd, Some(active), outcome, None);
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(reply))) => reply,
            Ok(Ok(_)) | Err(_) => Err(ModelFailure::InvalidResponse),
            Ok(Err(failure)) => Err(failure),
        };
        let step = active.step(|run, port| run.receive(port, reply.as_deref().map_err(|failure| *failure)));
        self.handle_reference_step(hwnd, active, step);
    }

    fn handle_reference_step(
        &self, hwnd: HWND, mut active: ActiveReferenceQuestion, mut step: Result<ReferenceStep, &'static str>,
    ) {
        loop {
            match step {
                Ok(ReferenceStep::Continue) => {
                    self.agent_loop.borrow_mut().reference_question = Some(active);
                    return self.next_reference_turn(hwnd);
                }
                Ok(ReferenceStep::Review(evidence)) => {
                    let approved = self.approve_reference_evidence(hwnd, active.run.sources(), &evidence);
                    step = Ok(active.run.reviewed(approved));
                }
                Ok(ReferenceStep::Finished(outcome)) => return self.end_reference_question(hwnd, Some(active), outcome, None),
                Err(message) => {
                    let outcome = active.run.stop(ReferenceRunEnd::Unavailable);
                    return self.end_reference_question(hwnd, Some(active), outcome, Some(message.to_owned()));
                }
            }
        }
    }

    /// The user's approval to send the excerpts a search found. The default answer is no.
    fn approve_reference_evidence(&self, hwnd: HWND, sources: &[String], evidence: &[Evidence]) -> bool {
        let text = format!(
            "AI가 찾은 아래 발췌를 다음 요청에 보낼까요? 승인한 발췌만 전송하며, 거절하면 질문을 마칩니다.\r\n{}",
            describe_evidence(sources, evidence),
        );
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let title: Vec<u16> = EVIDENCE_TITLE.encode_utf16().chain([0]).collect();
        let guarded = !self.file_prompt.replace(true);
        let answer = unsafe {
            MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), PCWSTR(title.as_ptr()), MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION)
        };
        if guarded {
            self.end_file_prompt(hwnd);
        }
        answer == IDYES
    }

    /// Shows a cited answer, or says why the run ended.
    fn end_reference_question(
        &self, hwnd: HWND, active: Option<ActiveReferenceQuestion>, outcome: ReferenceRunOutcome,
        message: Option<String>,
    ) {
        let notice = match outcome.end {
            ReferenceRunEnd::Answered { answer, citations } => {
                if let Some(active) = active {
                    let ActiveReferenceQuestion { source, run, model, .. } = active;
                    let text = format!("{answer}\r\n\r\n근거:{}", describe_evidence(run.sources(), &citations));
                    let labels: Vec<_> = citations.iter().map(|item| format!("{} · {} · UTF-8 {}..{}",
                        run.sources()[item.source], describe_location(&item.location), item.bytes.start, item.bytes.end)).collect();
                    let source = std::cell::RefCell::new(source);
                    let read = |index: usize| {
                        let expected = citations.get(index).ok_or_else(|| "승인한 위치를 선택하세요.".to_owned())?;
                        let mut source = source.try_borrow_mut().map_err(|_| "자료를 확인하는 중입니다.".to_owned())?;
                        let _scope = source.hold_response_scope().map_err(str::to_owned)?;
                        let mut port = source.port().map_err(str::to_owned)?;
                        run.reopen_evidence(&mut port, expected).map(|current| current.excerpt)
                            .map_err(|_| "승인한 문서 또는 업무가 바뀌어 원문을 열지 않았습니다.".to_owned())
                    };
                    let guarded = !self.file_prompt.replace(true);
                    let shown = crate::model_dialog::show_response_with_sources(hwnd, model.selection(), &text, &labels, &read);
                    if guarded {
                        self.end_file_prompt(hwnd);
                    }
                    if let Err(error) = shown { return self.set_notice(hwnd, error.to_string()); }
                }
                format!("AI가 승인한 발췌 {}개를 인용해 답했습니다. 인용한 원본을 다시 확인했습니다.", citations.len())
            }
            ReferenceRunEnd::NoAnswer if outcome.model_turns == 0 => {
                "첨부한 파일에서 질문의 근거를 찾지 못했습니다. AI에 요청을 보내지 않았습니다.".to_owned()
            }
            ReferenceRunEnd::NoAnswer => "AI가 승인한 발췌로는 답할 수 없다고 했습니다.".to_owned(),
            ReferenceRunEnd::Declined => "발췌 전송을 거절해 AI 참고 자료 질문을 마쳤습니다. 거절한 발췌는 보내지 않았습니다.".to_owned(),
            ReferenceRunEnd::SourceChanged => "참고 파일이 바뀌어 답을 인용하지 않았습니다. 다시 질문하세요.".to_owned(),
            ReferenceRunEnd::ScopeChanged => "업무 또는 채팅이 바뀌어 AI 참고 자료 질문을 멈췄습니다.".to_owned(),
            ReferenceRunEnd::Uncited => "AI 답이 승인한 발췌를 인용하지 않아 버렸습니다.".to_owned(),
            ReferenceRunEnd::InvalidQuestion => "질문을 500자 이내의 한 줄 텍스트로 입력하세요.".to_owned(),
            ReferenceRunEnd::InvalidReply => "AI 응답을 해석할 수 없어 멈췄습니다.".to_owned(),
            ReferenceRunEnd::TurnLimit | ReferenceRunEnd::SearchLimit => "AI 참고 자료 질문의 요청 횟수 제한에 도달했습니다.".to_owned(),
            ReferenceRunEnd::Cancelled => "AI 참고 자료 질문을 취소했습니다.".to_owned(),
            ReferenceRunEnd::RequestFailed(failure) => failure.to_string(),
            ReferenceRunEnd::Unavailable => "참고 자료를 확인할 수 없어 멈췄습니다.".to_owned(),
        };
        let notice = match message {
            Some(message) => format!("{message} {notice}"),
            None => notice,
        };
        self.set_notice(hwnd, notice);
    }
}
