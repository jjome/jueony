//! N011 Agent menu: the model picks one paragraph style of a source document the user chose, and
//! the name it takes in this document. The source file and its style list are read locally, the
//! regular review shows the import, it is preflighted on a same-format copy, and one approval
//! imports it once as one undo step.
//!
//! Only the source's paragraph style names and the user's reviewed request are sent. The turn runs
//! as one strict tool call through the port router, on the existing model worker slot. The tab,
//! revision, workspace scope and institutional policy are checked again when the reply arrives,
//! and the tab, revision and scope once more when the approved import is applied.

use std::path::PathBuf;
use std::sync::Arc;

use jueony_editor_native::{
    DocumentVersion,
    agent_ports::{ApprovedModel, OwnedStrictTool},
    model_runtime::{ModelFailure, OPENAI_BOOKMARK_MODEL, ProviderId, institutional_policy::check_configured_request},
};
use serde_json::{Value, json};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::super::{WindowState, load_window_model_key, read_range_policy_snapshot};
use super::PolicySnapshot;
use crate::agent_review::next_paragraph_style::NextStyleScope;
use crate::agent_review::style_import::{StyleImportCall, StyleImportSource};
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request};
use crate::model_job::ModelOutput;

/// The model runtime's registration of the N011 tool: one strict call per request.
pub(super) const STYLE_IMPORT_TOOL: &str = "import_paragraph_style";
const STYLE_IMPORT_TOOL_DESCRIPTION: &str = "Pick the one paragraph style of the user's source document that fits \
the request, and the name it takes in the current document. The style is imported after the local user approves.";

/// What a request in flight was sent for, with what was read locally to send it.
pub(super) enum TransferRequest {
    Import(StyleImportSource),
}

/// The request in flight for the style transfer menus.
pub(super) struct PendingTransferRequest {
    pub(super) turn: usize,
    tab: u64,
    version: DocumentVersion,
    scope: NextStyleScope,
    policy: PolicySnapshot,
    request: TransferRequest,
}

/// The N011 tool in the form strict function calling accepts: the style is one of the source's
/// names, and both properties are required.
pub(super) fn import_parameters(names: &[String]) -> Value {
    json!({
        "type": "object",
        "properties": {
            "style": { "type": "string", "enum": names },
            "name": { "type": "string" }
        },
        "required": ["style", "name"],
        "additionalProperties": false
    })
}

/// Reads the strict tool arguments. A style outside the source list read locally is refused, and
/// the remaining checks are the shared N011 call parser's.
pub(super) fn parse_import_call(reply: &str, names: &[String]) -> Result<StyleImportCall, &'static str> {
    let Ok(value) = serde_json::from_str::<Value>(reply) else {
        return Err("모델 응답을 해석할 수 없습니다.");
    };
    let call = StyleImportCall::parse(&value).map_err(|_| "모델이 제안한 스타일 가져오기를 확인할 수 없습니다.")?;
    if !names.iter().any(|name| name == call.style()) {
        return Err("모델이 고른 스타일이 원본 목록에 없어 제안을 버렸습니다.");
    }
    Ok(call)
}

impl WindowState {
    /// Menu entry for N011.
    pub(in crate::window) fn run_style_import_agent_command(&self, hwnd: HWND) {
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
            self.start_style_import_request(hwnd);
        } else {
            self.set_notice(hwnd, "열린 대화상자를 닫은 뒤 AI 요청을 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    fn start_style_import_request(&self, hwnd: HWND) {
        let Some(tab) = self.active_document_tab().map(|tab| tab.get()) else {
            return self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다.");
        };
        let scope = match self.next_style_scope() {
            Ok(scope) => scope,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let version = self.preview.borrow().document_version();
        // 1. The source file and its style list are read here, not by the model.
        let path = match crate::story_dialog::edit_single_line(
            hwnd, "AI 스타일 가져오기 원본", "HWP 또는 HWPX 원본 파일의 전체 경로", "",
        ) {
            Ok(Some(path)) => PathBuf::from(path.trim()),
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let source = match StyleImportSource::read(&path) {
            Ok(source) => source,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let names = source.names();
        if names.is_empty() {
            return self.set_notice(hwnd, "원본에 가져올 수 있는 문단 스타일이 없습니다.");
        }

        // 2. One transmission consent for the source style names and the reviewed request.
        let provider = ProviderId::OpenAiResponses;
        let existing_key = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
            .map(|saved| Arc::clone(&saved.key))
            .filter(|key| !key.is_account_access())
            .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new));
        let initial = format!(
            "원본 문서의 문단 스타일 중 요청에 맞는 하나를 골라, 이 문서에서 쓸 이름과 함께 제안해 주세요.\r\n원본 문단 스타일: {}",
            names.join(", "),
        );
        let disclosure = format!(
            "원본 「{}」의 문단 스타일 이름과 요청 문구만 전송합니다. 두 문서의 본문과 파일 경로는 보내지 않습니다.\r\n\
             모델은 가져올 스타일 하나와 이 문서에서 쓸 이름만 제안합니다. 적용 전에 같은 형식의 임시 사본에서 가져오기를 확인하고 따로 승인받습니다.",
            source.file_name(),
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, Some(OPENAI_BOOKMARK_MODEL), existing_key.is_some(), Some(&initial), Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, "문단 스타일 가져오기 제안 요청을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if selection.provider() != provider || selection.name() != OPENAI_BOOKMARK_MODEL {
            return self.set_notice(hwnd, "문단 스타일 가져오기 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.");
        }
        let Some(key) = replacement_key.map(Arc::new).or(existing_key) else {
            return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
        };
        if self.active_document_tab().map(|current| current.get()) != Some(tab)
            || !self.preview.borrow().is_current_version(version)
            || self.next_style_scope().as_ref().ok() != Some(&scope)
        {
            return self.set_notice(hwnd, "확인한 문서나 탭, 업무가 바뀌어 전송하지 않았습니다.");
        }
        let Some(policy) = read_range_policy_snapshot() else {
            return self.set_notice(hwnd, "기관 전송 정책을 확인할 수 없습니다.");
        };
        let model = match ApprovedModel::new(selection, consent, Some(key)) {
            Ok(model) => Arc::new(model),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let policy_path = policy.as_ref().map(|(path, _)| path.as_path());
        if let Err(error) = check_configured_request(policy_path, &model.request(&prompt), false, false) {
            return self.set_notice(hwnd, error.to_string());
        }
        let tool = OwnedStrictTool {
            name: STYLE_IMPORT_TOOL.to_owned(), description: STYLE_IMPORT_TOOL_DESCRIPTION.to_owned(),
            parameters: import_parameters(&names),
        };
        let Ok(turn_port) = crate::model_launch::strict_turn_port("N011", model, tool) else {
            return self.set_notice(hwnd, "OpenAI 연결을 준비할 수 없습니다.");
        };

        // 3. One strict tool call on the existing model worker slot.
        let mut turn = None;
        let started = self.model_session.start(None, None, |id| {
            if unsafe { SetTimer(Some(hwnd), id, 125, None) } == 0 {
                return Err("AI 작업 상태 확인을 시작할 수 없습니다.");
            }
            turn = Some(id);
            crate::model_launch::agent_turn(turn_port, prompt, Some(tab)).map_err(|_| {
                let _ = unsafe { KillTimer(Some(hwnd), id) };
                "문단 스타일 가져오기 제안을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                self.agent_loop.borrow_mut().transfer_request = turn.map(|turn| PendingTransferRequest {
                    turn, tab, version, scope, policy, request: TransferRequest::Import(source),
                });
                self.set_notice(hwnd, "OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn is_style_transfer_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow()
            .is_ok_and(|slot| slot.transfer_request.as_ref().is_some_and(|pending| pending.turn == id))
    }

    /// Consumes the reply and hands a valid proposal to the regular review and apply path.
    pub(super) fn finish_style_transfer_request(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        let pending = self.agent_loop.borrow_mut().transfer_request.take();
        let Some(pending) = pending.filter(|pending| pending.turn == id) else { return };
        if cancelled {
            return self.set_notice(hwnd, "AI 요청을 취소했습니다.");
        }
        if invalidated || self.active_document_tab().map(|tab| tab.get()) != Some(pending.tab)
            || !self.preview.borrow().is_current_version(pending.version)
            || self.next_style_scope().as_ref().ok() != Some(&pending.scope)
        {
            return self.set_notice(hwnd, "응답을 기다리는 동안 문서나 탭, 업무가 바뀌어 제안을 버렸습니다.");
        }
        if read_range_policy_snapshot().as_ref() != Some(&pending.policy) {
            return self.set_notice(hwnd, "응답을 기다리는 동안 기관 전송 정책이 바뀌어 제안을 버렸습니다.");
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(Ok(reply)))) => reply,
            Ok(Ok(ModelOutput::AgentTurn(Err(error)))) | Ok(Err(error)) => return self.set_notice(hwnd, error.to_string()),
            Ok(Ok(_)) | Err(_) => return self.set_notice(hwnd, "모델 응답을 해석할 수 없습니다."),
        };
        let PendingTransferRequest { scope, request, .. } = pending;
        let staged = match request {
            TransferRequest::Import(source) => {
                let call = match parse_import_call(&reply, &source.names()) {
                    Ok(call) => call,
                    Err(message) => return self.set_notice(hwnd, message),
                };
                self.model_session.prepare_style_import(&self.preview.borrow(), scope, source, &call)
            }
        };
        self.confirm_staged_agent_review(hwnd, staged);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;
    use crate::agent_review::style_import::{StyleImportReview, tests::{SOURCE_STYLE, open_target, scope, write_source}};
    use jueony_editor_native::agent_ports::{AgentModelPort, StrictTurnPort};
    use jueony_editor_native::model_runtime::{
        ApiKey, Cancellation, GenerationRequest, ModelReferenceData, ModelSelection, NetworkConsent, StrictTool, StrictToolPort,
    };
    use jueony_editor_native::DocumentFormat;

    type Calls = Arc<Mutex<Vec<(String, String, Value)>>>;

    /// A strict tool port that records each call and answers with one scripted reply.
    struct ScriptedStrictPort {
        calls: Calls,
        reply: String,
    }

    impl StrictToolPort for ScriptedStrictPort {
        fn call_strict_tool(
            &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
            _: &ApiKey, _: &Cancellation, _: Duration,
        ) -> Result<String, ModelFailure> {
            assert!(references.is_none());
            assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
            self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
            Ok(self.reply.clone())
        }
    }

    fn approved_model() -> Arc<ApprovedModel> {
        let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
        let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
        Arc::new(ApprovedModel::new(selection.clone(), NetworkConsent::from_user_approval(&selection), Some(key)).unwrap())
    }

    #[test]
    fn n011_agent_strict_reply_is_bound_to_the_source_style_list() {
        let names = vec![SOURCE_STYLE.to_owned(), "원본 본문".to_owned()];
        let schema = import_parameters(&names);
        assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["properties"]["style"]["enum"], json!(names));

        let call = parse_import_call(&json!({"style": SOURCE_STYLE, "name": "가져온 제목"}).to_string(), &names).unwrap();
        assert_eq!(call.style(), SOURCE_STYLE);
        for refused in [
            json!({"style": "목록에 없는 스타일", "name": "가져온 제목"}).to_string(),
            json!({"style": SOURCE_STYLE, "name": "가져온 제목", "next": "본문"}).to_string(),
            json!({"style": SOURCE_STYLE, "name": null}).to_string(),
            json!([SOURCE_STYLE]).to_string(),
            "원본 제목을 가져왔습니다.".to_owned(),
        ] {
            assert!(parse_import_call(&refused, &names).is_err(), "{refused}");
        }
    }

    #[test]
    fn n011_agent_strict_turn_through_an_injected_port_imports_once_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let path = write_source(scratch.path(), format);
            let source = StyleImportSource::read(&path).unwrap();
            let names = source.names();
            let calls: Calls = Arc::default();
            let tool = OwnedStrictTool {
                name: STYLE_IMPORT_TOOL.to_owned(), description: STYLE_IMPORT_TOOL_DESCRIPTION.to_owned(),
                parameters: import_parameters(&names),
            };
            let reply = json!({"style": SOURCE_STYLE, "name": "N011 포트 제목"}).to_string();
            let port = StrictTurnPort::new(ScriptedStrictPort { calls: Arc::clone(&calls), reply }, approved_model(), tool.clone());
            let answer = port.turn("승인한 요청 문구", &Cancellation::default(), Duration::from_secs(5)).unwrap();
            // Only the reviewed request and the tool with the local style list reach the port.
            assert_eq!(*calls.lock().unwrap(), [("승인한 요청 문구".to_owned(), tool.name.clone(), tool.parameters.clone())]);

            let call = parse_import_call(&answer, &names).unwrap();
            let (mut editor, opened) = open_target(scratch.path(), format);
            let before = editor.encode_document(opened, format).unwrap();
            let (review, _) = StyleImportReview::capture(&editor, opened, scope(1), format, source, &call)
                .unwrap_or_else(|error| panic!("{format:?}: {error}"));
            let applied = review.approve().apply(&mut editor, opened, scope(1)).unwrap();
            assert_eq!(applied.revision, opened.revision + 1, "{format:?}: one edit");
            let names = editor.paragraph_style_declarations(applied).unwrap();
            assert_eq!(names.last().map(|(_, name)| name.as_str()), Some("N011 포트 제목"), "{format:?}");
            let undone = editor.undo(applied).unwrap();
            assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?}: one Undo");
        }
    }
}
