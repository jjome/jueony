//! N040 Agent menu: the model fills the `{{항목}}` and `{{본문:항목}}` markers of the open
//! document (body, direct flat table with a merged or two-paragraph cell, direct headers and
//! footers) from facts the person types and reviews in the transmission consent.
//!
//! OpenAI answers through a strict tool with one string per field; a local model on 127.0.0.1
//! answers the same JSON object in text. Only the field names, their kinds and the facts are
//! sent. The reply is staged on a saved and reopened copy, listed as structure units in the
//! regular approval window and committed once as one Undo step. A changed tab, revision, caret
//! or workspace, or a lock, is refused and the document stays as it was.

use std::{path::PathBuf, sync::Arc};

use jueony_editor_native::{
    DocumentVersion,
    agent_ports::{ApprovedModel, LoopbackTurnPort},
    business_form::agent::{FormAgentReview, FormAgentTarget, FormFacts, FormPlace},
    model_runtime::{ModelFailure, OPENAI_BOOKMARK_MODEL, ProviderId, institutional_policy::check_configured_request},
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::super::{WindowState, load_window_model_key, read_range_policy_snapshot, workspace_session_fixture};
use super::TurnPort;
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request, confirm_structured_agent_edit};
use crate::model_job::ModelOutput;
use crate::review_structure::{StructureKind, StructureUnit};
use crate::workspace_session::WorkspaceSession;

const CARET_NOTICE: &str = "AI 양식 채우기는 본문에 캐럿을 두고(선택·표 셀·머리말 편집 없이) 실행하세요.";
const CHANGED_NOTICE: &str = "응답을 기다리는 동안 문서, 탭, 캐럿 또는 업무가 바뀌어 AI 양식 채우기를 넣지 않았습니다. 문서는 바뀌지 않았습니다.";
const REVIEW_CHANGED_NOTICE: &str = "검토하는 동안 문서, 탭, 캐럿 또는 업무가 바뀌어 AI 양식 채우기를 넣지 않았습니다. 문서는 바뀌지 않았습니다.";

/// What the request was approved against: the tab, the revision and the active workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FormAgentContext {
    tab: u64,
    tab_epoch: u64,
    version: DocumentVersion,
    workspace: Option<(PathBuf, Option<u64>, u64)>,
}

/// The N040 request in flight.
pub(super) struct PendingFormRequest {
    pub(super) turn: usize,
    context: FormAgentContext,
    target: FormAgentTarget,
}

/// The structure list of a staged fill: one changed paragraph per line.
pub(super) fn structure_units(review: &FormAgentReview) -> Vec<StructureUnit> {
    review.changes().iter().map(|change| {
        let kind = match change.place {
            FormPlace::Body => StructureKind::Paragraph,
            FormPlace::TableCell => StructureKind::TableCell,
            FormPlace::HeaderFooter => StructureKind::HeaderFooter,
        };
        StructureUnit::replace(kind, &change.location, &change.before, &change.after)
    }).collect()
}

impl WindowState {
    /// Menu entry for the N040 Agent.
    pub(in crate::window) fn run_form_agent_command(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        let busy = self.agent_loop_busy() || self.model_session.has_request() || self.model_session.has_review();
        if busy {
            return self.set_notice(hwnd, "진행 중인 AI 요청을 마치거나 Ctrl+Shift+M으로 취소한 뒤 다시 실행하세요.");
        }
        if !self.document_read_input_ready() {
            return self.set_notice(hwnd, "한글 입력 반영을 마친 뒤 다시 요청하세요.");
        }
        self.file_prompt.set(true);
        self.cancel_text_drag(hwnd);
        if self.close_find_dialog() {
            self.start_form_agent_request(hwnd);
        } else {
            self.set_notice(hwnd, "열린 대화상자를 닫은 뒤 AI 요청을 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    /// The tab, revision and workspace the request is bound to. `None` when the caret is not in
    /// the body or the workspace cannot be read.
    fn form_agent_context(&self) -> Option<FormAgentContext> {
        let tab = self.active_document_tab()?.get();
        let caret_in_body = self.preview.borrow().agent_body_insert_position().is_ok();
        if !caret_in_body {
            return None;
        }
        let workspace = WorkspaceSession::existing(workspace_session_fixture()).ok()?.map(|session| {
            let store = session.store();
            (store.directory().to_owned(), store.state().active_workspace().map(|id| id.get()), store.state().revision())
        });
        let version = self.preview.borrow().document_version();
        Some(FormAgentContext { tab, tab_epoch: self.manual_model_tab_epoch.get(), version, workspace })
    }

    fn start_form_agent_request(&self, hwnd: HWND) {
        if self.active_document_tab().is_none() {
            return self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다.");
        }
        let Some(context) = self.form_agent_context() else {
            return self.set_notice(hwnd, CARET_NOTICE);
        };
        // 1. The form is read locally; a locked document or a document without markers stops here.
        let captured = self.preview.borrow().capture_agent_form_fill();
        let target = match captured {
            Ok(target) => target,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };

        // 2. One transmission consent for the field names and the facts the person types or reviews.
        let provider = match self.last_provider.get() {
            local @ ProviderId::OpenAiCompatibleLoopback(_) => local,
            _ => ProviderId::OpenAiResponses,
        };
        let local = provider != ProviderId::OpenAiResponses;
        let saved = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
            .map(|saved| (saved.model.clone(), Arc::clone(&saved.key)));
        let existing_key = if local {
            None
        } else {
            saved.as_ref().map(|(_, key)| Arc::clone(key)).filter(|key| !key.is_account_access())
                .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new))
        };
        let preferred = if local { saved.map(|(model, _)| model) } else { Some(OPENAI_BOOKMARK_MODEL.to_owned()) };
        let names: Vec<_> = target.fields().map(|(name, _)| name.to_owned()).collect();
        let initial = names.iter().map(|name| format!("{name}: ")).collect::<Vec<_>>().join("\r\n");
        let disclosure = format!(
            "양식 항목 이름({})과 아래에 입력한 사실만 전송합니다. 문서 본문, 파일 이름, 업무 이름은 보내지 않습니다.\r\n\
             모델은 항목 값만 채웁니다. 바뀌는 문단을 보여 주고 따로 승인받으며, 한 번에 되돌릴 수 있습니다.",
            names.join(", "),
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, preferred.as_deref(), existing_key.as_deref().into(), Some(&initial), Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, "AI 양식 채우기 요청을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if selection.provider() != provider {
            return self.set_notice(hwnd, "AI 양식 채우기에는 OpenAI 또는 로컬 모델 설정이 필요합니다.");
        }
        let key = if local {
            None
        } else {
            let Some(key) = replacement_key.map(Arc::new).or(existing_key) else {
                return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
            };
            Some(key)
        };
        let facts = match FormFacts::new(&prompt) {
            Ok(facts) => facts,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.form_agent_context().as_ref() != Some(&context) {
            return self.set_notice(hwnd, "확인한 문서, 탭, 캐럿 또는 업무가 바뀌어 전송하지 않았습니다.");
        }
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "기관 전송 정책을 확인할 수 없습니다.");
        };
        let model = match ApprovedModel::new(selection, consent, key)
            .map(|model| model.with_transmission_policy(policy.clone(), false))
        {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let payload = target.payload(&facts);
        let policy_path = policy.as_ref().map(|(path, _)| path.as_path());
        if let Err(error) = check_configured_request(policy_path, &model.request(&payload), false, false) {
            return self.set_notice(hwnd, error.to_string());
        }
        let turn_port: TurnPort = if local {
            match LoopbackTurnPort::new(model) {
                Ok(port) => Arc::new(port) as TurnPort,
                Err(_) => return self.set_notice(hwnd, "로컬 모델 설정을 확인하세요."),
            }
        } else {
            match crate::model_launch::strict_turn_port("N040", model, target.tool()) {
                Ok(port) => port,
                Err(_) => return self.set_notice(hwnd, "OpenAI 연결을 준비할 수 없습니다. 도구 호출을 지원하는 모델인지 확인하세요."),
            }
        };

        // 3. One turn on the existing model worker slot.
        let tab = context.tab;
        let mut turn = None;
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            turn = Some(id);
            crate::model_launch::agent_turn(turn_port, payload, Some(tab)).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "AI 양식 채우기 요청을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                self.agent_loop.borrow_mut().form_request = turn.map(|turn| PendingFormRequest { turn, context, target });
                self.set_notice(hwnd, "AI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn is_form_agent_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow().is_ok_and(|slot| slot.form_request.as_ref().is_some_and(|pending| pending.turn == id))
    }

    /// Consumes the N040 reply: checks it, stages it, asks for approval and commits it once.
    pub(super) fn finish_form_agent_request(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        let pending = self.agent_loop.borrow_mut().form_request.take();
        let Some(PendingFormRequest { context, target, .. }) = pending.filter(|pending| pending.turn == id) else { return };
        if cancelled {
            return self.set_notice(hwnd, "AI 요청을 취소했습니다. 문서는 바뀌지 않았습니다.");
        }
        if invalidated || self.form_agent_context().as_ref() != Some(&context) {
            return self.set_notice(hwnd, CHANGED_NOTICE);
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(Ok(reply)))) => reply,
            Ok(Ok(ModelOutput::AgentTurn(Err(error)))) | Ok(Err(error)) => {
                return self.set_notice(hwnd, format!("{error} 문서는 바뀌지 않았습니다."));
            }
            Ok(Ok(_)) | Err(_) => return self.set_notice(hwnd, "모델 응답을 해석할 수 없습니다. 문서는 바뀌지 않았습니다."),
        };
        let values = match target.parse(&reply) {
            Ok(values) => values,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        // The staging borrow ends before any notice: `set_notice` shows nothing while one is held.
        let staged = self.preview.borrow().stage_agent_form_fill(&target, &values);
        let review = match staged {
            Ok(review) => review,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let (before, after) = { let (before, after) = review.text(); (before.to_owned(), after.to_owned()) };
        let filled = values.len();
        let guarded = !self.file_prompt.replace(true);
        let accepted = confirm_structured_agent_edit(hwnd, structure_units(&review), &before, &after);
        if guarded {
            self.end_file_prompt(hwnd);
        }
        match accepted {
            Ok(true) => {}
            Ok(false) => return self.set_notice(hwnd, "AI 양식 채우기를 넣지 않았습니다. 문서는 바뀌지 않았습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        // The approval window pumped messages. The tab, revision, caret and workspace must still be the reviewed ones.
        if self.form_agent_context().as_ref() != Some(&context) || !self.document_read_input_ready() {
            return self.set_notice(hwnd, REVIEW_CHANGED_NOTICE);
        }
        let applied = self.preview.borrow_mut().apply_agent_form_fill(review.approve());
        match applied {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, format!(
                    "AI가 양식 항목 {filled}개를 채웠습니다. 실행 취소 한 번으로 되돌릴 수 있습니다.",
                ));
            }
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }
}
