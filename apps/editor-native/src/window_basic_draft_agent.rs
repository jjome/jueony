//! G089 Agent menu: the model fills a basic draft (official letter, plan or result report) from
//! the facts the user typed, and the draft goes into the empty body paragraph at the caret.
//!
//! Only the draft kind, its field names and the user's reviewed facts are sent, as one strict tool
//! call on the existing model worker slot. The reply is checked and staged on a same-format copy,
//! listed as structure units in the regular approval window, and inserted once as one undo step
//! at the exact revision and caret that were reviewed.

use std::sync::Arc;

use jueony_editor_native::{
    DocumentVersion, TextPosition,
    agent_ports::ApprovedModel,
    business_template::{
        draft_agent::{self, DraftBrief, FilledDraft},
        drafts::BasicDraft,
    },
    model_runtime::{ModelFailure, OPENAI_BOOKMARK_MODEL, ProviderId, institutional_policy::check_configured_request},
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::super::{WindowState, load_window_model_key, read_range_policy_snapshot};
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request, confirm_structured_agent_edit};
use crate::model_job::ModelOutput;
use crate::review_structure::{StructureKind, StructureUnit};

/// The G089 request in flight.
pub(super) struct PendingDraftRequest {
    pub(super) turn: usize,
    tab: u64,
    captured: (DocumentVersion, TextPosition),
    kind: BasicDraft,
}

/// The structure list of a staged draft: one inserted body paragraph per line.
pub(super) fn structure_units(review: &draft_agent::DraftInsertReview) -> Vec<StructureUnit> {
    review.units().iter().map(|unit| StructureUnit::insert(StructureKind::Paragraph, &unit.location, &unit.text)).collect()
}

impl WindowState {
    /// Menu entry for G089.
    pub(in crate::window) fn run_basic_draft_agent_command(&self, hwnd: HWND) {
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
            self.start_basic_draft_request(hwnd);
        } else {
            self.set_notice(hwnd, "열린 대화상자를 닫은 뒤 AI 요청을 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    fn start_basic_draft_request(&self, hwnd: HWND) {
        let Some(tab) = self.active_document_tab().map(|tab| tab.get()) else {
            return self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다.");
        };
        // 1. The target is the empty body paragraph at the caret, checked before anything is sent.
        // Each check ends its preview borrow first: `set_notice` shows nothing while one is held.
        let position = self.preview.borrow().agent_body_insert_position();
        let Ok(captured) = position else {
            return self.set_notice(hwnd, "초안을 넣을 빈 본문 문단의 처음에 캐럿을 놓으세요.");
        };
        let writable_empty = {
            let preview = self.preview.borrow();
            let editor = preview.reference_editor();
            captured.1.byte == 0 && editor.paragraph(captured.0, captured.1.paragraph) == Ok("")
                && editor.tables(captured.0, captured.1.paragraph).is_ok_and(|tables| tables.is_empty())
                && editor.check_document_edit_policy(captured.0).is_ok()
        };
        if !writable_empty {
            return self.set_notice(hwnd, "표가 없는 빈 본문 문단의 처음에 캐럿을 놓고, 편집 잠금을 확인하세요.");
        }

        // 2. The draft kind is chosen here, not by the model.
        let kind = match crate::story_dialog::edit_single_line(
            hwnd, "AI 기본 초안", "초안 종류: 공문, 계획, 결과 보고 중 하나", "공문",
        ) {
            Ok(Some(label)) => match draft_agent::parse_kind(&label) {
                Some(kind) => kind,
                None => return self.set_notice(hwnd, "초안 종류는 공문, 계획, 결과 보고 중 하나로 입력하세요."),
            },
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };

        // 3. One transmission consent for the kind and the facts the user types or reviews.
        let provider = ProviderId::OpenAiResponses;
        let existing_key = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
            .map(|saved| Arc::clone(&saved.key))
            .filter(|key| !key.is_account_access())
            .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new));
        let (required, optional) = draft_agent::fields(kind);
        let initial = match kind {
            BasicDraft::OfficialLetter => "수신: \r\n제목: \r\n요청: \r\n붙임: ",
            BasicDraft::Plan => "제목: \r\n목적: \r\n일정: ",
            BasicDraft::Results => "제목: \r\n수행 내용: \r\n결과: ",
        };
        let disclosure = format!(
            "초안 종류 「{}」, 항목 이름({}), 아래에 입력한 사실만 전송합니다. 문서 본문, 파일 이름, 업무 이름은 보내지 않습니다.\r\n\
             모델은 항목 값만 채웁니다. 넣기 전에 추가할 문단을 보여 주고 따로 승인받으며, 한 번에 되돌릴 수 있습니다.",
            draft_agent::kind_label(kind), required.iter().chain(optional).copied().collect::<Vec<_>>().join(", "),
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, Some(OPENAI_BOOKMARK_MODEL), existing_key.as_deref().into(), Some(initial), Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, "AI 기본 초안 요청을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if selection.provider() != provider || selection.name() != OPENAI_BOOKMARK_MODEL {
            return self.set_notice(hwnd, "AI 기본 초안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.");
        }
        let Some(key) = replacement_key.map(Arc::new).or(existing_key) else {
            return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
        };
        let brief = match DraftBrief::new(&prompt) {
            Ok(brief) => brief,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if self.active_document_tab().map(|current| current.get()) != Some(tab)
            || self.preview.borrow().agent_body_insert_position().ok() != Some(captured)
        {
            return self.set_notice(hwnd, "확인한 문서, 탭 또는 캐럿이 바뀌어 전송하지 않았습니다.");
        }
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "기관 전송 정책을 확인할 수 없습니다.");
        };
        let model = match ApprovedModel::new(selection, consent, Some(key))
            .map(|model| model.with_transmission_policy(policy.clone(), false))
        {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let payload = draft_agent::payload(kind, &brief);
        let policy_path = policy.as_ref().map(|(path, _)| path.as_path());
        if let Err(error) = check_configured_request(policy_path, &model.request(&payload), false, false) {
            return self.set_notice(hwnd, error.to_string());
        }
        let Ok(turn_port) = crate::model_launch::strict_turn_port("G089", model, draft_agent::draft_tool(kind)) else {
            return self.set_notice(hwnd, "OpenAI 연결을 준비할 수 없습니다.");
        };

        // 4. One strict tool call on the existing model worker slot.
        let mut turn = None;
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            turn = Some(id);
            crate::model_launch::agent_turn(turn_port, payload, Some(tab)).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "AI 기본 초안 요청을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                self.agent_loop.borrow_mut().draft_request = turn.map(|turn| PendingDraftRequest { turn, tab, captured, kind });
                self.set_notice(hwnd, "OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn is_basic_draft_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow().is_ok_and(|slot| slot.draft_request.as_ref().is_some_and(|pending| pending.turn == id))
    }

    /// Consumes the G089 reply: checks it, stages it, asks for approval and inserts it once.
    pub(super) fn finish_basic_draft_request(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        let pending = self.agent_loop.borrow_mut().draft_request.take();
        let Some(pending) = pending.filter(|pending| pending.turn == id) else { return };
        if cancelled {
            return self.set_notice(hwnd, "AI 요청을 취소했습니다.");
        }
        let current = |state: &Self| state.active_document_tab().map(|tab| tab.get()) == Some(pending.tab)
            && state.preview.borrow().agent_body_insert_position().ok() == Some(pending.captured);
        if invalidated || !current(self) {
            return self.set_notice(hwnd, "응답을 기다리는 동안 문서, 탭 또는 캐럿이 바뀌어 초안을 버렸습니다.");
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(Ok(reply)))) => reply,
            Ok(Ok(ModelOutput::AgentTurn(Err(error)))) | Ok(Err(error)) => return self.set_notice(hwnd, error.to_string()),
            Ok(Ok(_)) | Err(_) => return self.set_notice(hwnd, "모델 응답을 해석할 수 없습니다."),
        };
        let draft = match FilledDraft::parse(pending.kind, &reply) {
            Ok(draft) => draft,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let prepared = self.preview.borrow().prepare_agent_basic_draft(pending.captured, &draft);
        let review = match prepared {
            Ok(review) => review,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let (before, after) = (review.before_text(), review.after_text());
        let guarded = !self.file_prompt.replace(true);
        let accepted = confirm_structured_agent_edit(hwnd, structure_units(&review), &before, &after);
        if guarded {
            self.end_file_prompt(hwnd);
        }
        match accepted {
            Ok(true) => {}
            Ok(false) => return self.set_notice(hwnd, "AI 기본 초안을 넣지 않았습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        }
        // The approval window pumped messages. The document, tab and caret must still be the reviewed ones.
        if !current(self) || !self.document_read_input_ready() {
            return self.set_notice(hwnd, "검토하는 동안 문서, 탭 또는 캐럿이 바뀌어 초안을 넣지 않았습니다.");
        }
        let applied = self.preview.borrow_mut().apply_agent_basic_draft(review);
        match applied {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, format!(
                    "AI {} 초안을 넣었습니다. 실행 취소 한 번으로 되돌릴 수 있습니다.", draft_agent::kind_label(pending.kind),
                ));
            }
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, open};

    /// The approval window lists the draft as two inserted body paragraphs at their addresses.
    #[test]
    fn g089_agent_review_lists_each_inserted_paragraph_as_a_structure_unit() {
        use crate::review_structure::StructureOperation;
        let reply = r#"{"title":"연습 계획","purpose":"합성 점검","schedule":"12월"}"#;
        let draft = FilledDraft::parse(BasicDraft::Plan, reply).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
            let review = draft_agent::DraftInsertReview::prepare(&editor, blank, at, format, &draft).unwrap();
            let units = structure_units(&review);
            assert_eq!(units.len(), 2);
            for (unit, (location, text)) in units.iter().zip([
                ("구역 1 · 문단 1", BasicDraft::NOTICE), ("구역 1 · 문단 2", "계획 · 제목: 연습 계획 / 목적: 합성 점검 / 일정: 12월"),
            ]) {
                assert_eq!((unit.kind, unit.operation), (StructureKind::Paragraph, StructureOperation::Insert));
                assert_eq!(unit.location, location);
                assert!(text.starts_with(unit.after.trim_end_matches('…')), "{} / {text}", unit.after);
                assert!(unit.before.is_empty());
            }
            let structure = crate::review_structure::StructureSource::from(units)
                .resolve(&review.before_text(), &review.after_text());
            assert_eq!(structure.units().len(), 2);
            assert_eq!(structure.changed(), 2);
            assert!(structure.rows()[0].contains("[본문 문단] 구역 1 · 문단 1 — 추가"), "{:?}", structure.rows());
            // Staging used a copy: the live document still has its one empty paragraph and no history.
            assert_eq!(editor.paragraph(blank, at.paragraph), Ok(""));
            assert!(editor.undo(blank).is_err());
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
mod g131_tests {
    use super::*;
    use jueony_editor_native::{
        agent_ports::{AgentModelPort, StrictTurnPort},
        model_runtime::{ApiKey, Cancellation, ModelSelection, NetworkConsent, OpenAiResponses},
    };
    use std::{net::{Ipv4Addr, TcpListener}, time::Duration};

    /// Menu 2310 (G089): the basic draft agent's own tool and payload, sent for models that have
    /// no strict tool support. Neither the launch boundary nor a strict turn lets a request out.
    #[test]
    #[ignore = "requires Windows loopback access"]
    fn g131_agent_basic_draft_refuses_a_model_without_tool_support_before_any_send() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let brief = DraftBrief::new("합성 계획 초안을 작성하세요.").unwrap();
        let payload = draft_agent::payload(BasicDraft::Plan, &brief);
        for selection in [
            ModelSelection::openai("gpt-synthetic-text".to_owned()).unwrap(),
            ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
            ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap(),
            ModelSelection::hyperclova("HCX-005".to_owned()).unwrap(),
        ] {
            let consent = NetworkConsent::from_user_approval(&selection);
            let key = Arc::new(ApiKey::new("synthetic-g131-draft-key".to_owned()).unwrap());
            let model = Arc::new(ApprovedModel::new(selection.clone(), consent, Some(key)).unwrap());
            let launched = crate::model_launch::strict_turn_port("G089", Arc::clone(&model), draft_agent::draft_tool(BasicDraft::Plan));
            assert_eq!(launched.err().map(|error| error.kind()), Some(std::io::ErrorKind::InvalidInput), "{selection:?}");
            let turn = StrictTurnPort::new(OpenAiResponses::loopback(port), model, draft_agent::draft_tool(BasicDraft::Plan));
            assert_eq!(turn.turn(&payload, &Cancellation::default(), Duration::from_secs(5)),
                Err(ModelFailure::InvalidModel), "{selection:?}");
        }
        assert!(matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));
    }
}
