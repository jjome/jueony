//! N012 Agent menu: the model proposes a definition change for one character style the user
//! chose locally. The regular review lists every linked range in every story, the change is
//! preflighted on a same-format copy, and one approval applies it once as one undo step.
//!
//! Only the style name and the user's reviewed request are sent. The turn runs as one strict
//! tool call through the port router, on the existing model worker slot.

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
use crate::agent_review::character_style_definition::CharacterStyleDefinitionCall;
use crate::model_dialog::{ApprovedModelRequest, confirm_scoped_model_request};
use crate::model_job::ModelOutput;

/// The model runtime's registration of the N012 tool: one strict call per request.
pub(super) const CHARACTER_STYLE_TOOL: &str = "set_character_style_definition";
const CHARACTER_STYLE_TOOL_DESCRIPTION: &str = "Propose a new definition for the one named character style the user chose. \
Every range that uses the style follows it after the local user approves. Leave unchanged properties null.";

/// The request in flight for the N012 menu.
pub(super) struct PendingStyleRequest {
    pub(super) turn: usize,
    tab: u64,
    /// The tab and workspace at request time; the reply and the apply must still match it.
    scope: crate::agent_review::next_paragraph_style::NextStyleScope,
    version: DocumentVersion,
    style: String,
}

/// The N012 tool in the form strict function calling accepts: every property is required and
/// properties the model leaves unchanged are null. [`parse_strict_call`] drops the nulls.
pub(super) fn strict_parameters() -> Value {
    let optional = |kind: &str| json!({ "type": [kind, "null"] });
    json!({
        "type": "object",
        "properties": {
            "style": { "type": "string" },
            "bold": optional("boolean"),
            "italic": optional("boolean"),
            "underline": optional("boolean"),
            "strikethrough": optional("boolean"),
            "size_pt": optional("number"),
            "color": optional("string")
        },
        "required": ["style", "bold", "italic", "underline", "strikethrough", "size_pt", "color"],
        "additionalProperties": false
    })
}

/// Reads the strict tool arguments for the locally chosen `style`. A reply naming another style is
/// refused rather than redirected, and the remaining checks are the shared N012 call parser's.
pub(super) fn parse_strict_call(reply: &str, style: &str) -> Result<CharacterStyleDefinitionCall, &'static str> {
    let Ok(Value::Object(mut fields)) = serde_json::from_str::<Value>(reply) else {
        return Err("모델 응답을 해석할 수 없습니다.");
    };
    if fields.get("style").and_then(Value::as_str) != Some(style) {
        return Err("모델이 고른 글자 스타일이 선택한 스타일과 달라 제안을 버렸습니다.");
    }
    fields.retain(|_, value| !value.is_null());
    CharacterStyleDefinitionCall::parse(&Value::Object(fields)).map_err(|_| "모델이 제안한 정의 변경을 확인할 수 없습니다.")
}

impl WindowState {
    /// Menu entry for N012.
    pub(in crate::window) fn run_character_style_agent_command(&self, hwnd: HWND) {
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
            self.start_character_style_request(hwnd);
        } else {
            self.set_notice(hwnd, "열린 대화상자를 닫은 뒤 AI 요청을 여세요.");
        }
        self.end_file_prompt(hwnd);
    }

    fn start_character_style_request(&self, hwnd: HWND) {
        let Some(tab) = self.active_document_tab().map(|tab| tab.get()) else {
            return self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다.");
        };
        let scope = match self.next_style_scope() {
            Ok(scope) if scope.0.map(|current| current.get()) == Some(tab) => scope,
            Ok(_) => return self.set_notice(hwnd, "AI를 실행할 문서 탭이 없습니다."),
            Err(message) => return self.set_notice(hwnd, message),
        };
        let (version, names) = {
            let preview = self.preview.borrow();
            (preview.document_version(), preview.owned_character_style_names())
        };
        let names = match names {
            Ok(names) if !names.is_empty() => names,
            Ok(_) => return self.set_notice(hwnd,
                "정의를 바꿀 수 있는 글자 스타일이 없습니다. 선택 범위로 만들거나 가져온 글자 스타일을 사용하세요."),
            Err(_) => return self.set_notice(hwnd, "글자 스타일 목록을 읽을 수 없습니다."),
        };
        // 1. The style is chosen here, not by the model.
        let label = format!("정의를 바꿀 글자 스타일 이름을 입력하세요.\r\n사용할 수 있는 스타일: {}", names.join(", "));
        let chosen = match crate::story_dialog::edit_single_line(hwnd, "글자 스타일 정의 변경", &label, &names[0]) {
            Ok(Some(name)) => name.trim().to_owned(),
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if !names.contains(&chosen) {
            return self.set_notice(hwnd, "목록에 있는 글자 스타일 이름을 정확히 입력하세요.");
        }

        // 2. One transmission consent for the style name and the reviewed request.
        let provider = ProviderId::OpenAiResponses;
        let existing_key = self.model_preferences.borrow().iter().find(|saved| saved.provider == provider)
            .map(|saved| Arc::clone(&saved.key))
            .filter(|key| !key.is_account_access())
            .or_else(|| load_window_model_key(provider).ok().flatten().map(Arc::new));
        let initial = format!("글자 스타일 「{chosen}」의 정의를 굵게 바꿔 주세요.");
        let disclosure = format!(
            "글자 스타일 이름 「{chosen}」과 요청 문구만 전송합니다. 문서 본문과 파일 이름은 보내지 않습니다.\r\n\
             모델은 바꿀 속성(굵게·기울임·밑줄·취소선·크기·글자색)만 제안합니다. 적용 전에 이 스타일을 쓰는 모든 범위를 보여 주고 따로 승인받습니다.",
        );
        let approved = confirm_scoped_model_request(
            hwnd, provider, Some(OPENAI_BOOKMARK_MODEL), existing_key.as_deref().into(), Some(&initial), Some(&disclosure),
        );
        let ApprovedModelRequest { selection, replacement_key, prompt, consent } = match approved {
            Ok(Some(request)) => request,
            Ok(None) => return self.set_notice(hwnd, "글자 스타일 정의 제안 요청을 취소했습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        if selection.provider() != provider || selection.name() != OPENAI_BOOKMARK_MODEL {
            return self.set_notice(hwnd, "글자 스타일 정의 제안에는 OpenAI gpt-4.1-mini 설정이 필요합니다.");
        }
        let Some(key) = replacement_key.map(Arc::new).or(existing_key) else {
            return self.set_notice(hwnd, "OpenAI API 키를 입력하세요.");
        };
        if self.active_document_tab().map(|current| current.get()) != Some(tab)
            || self.next_style_scope().ok() != Some(scope)
            || !self.preview.borrow().is_current_version(version)
        {
            return self.set_notice(hwnd, "확인한 문서나 탭이 바뀌어 전송하지 않았습니다.");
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
        let policy_path = policy.as_ref().map(|(path, _)| path.as_path());
        if let Err(error) = check_configured_request(policy_path, &model.request(&prompt), false, false) {
            return self.set_notice(hwnd, error.to_string());
        }
        let tool = OwnedStrictTool {
            name: CHARACTER_STYLE_TOOL.to_owned(), description: CHARACTER_STYLE_TOOL_DESCRIPTION.to_owned(),
            parameters: strict_parameters(),
        };
        let Ok(turn_port) = crate::model_launch::strict_turn_port("N012", model, tool) else {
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
                "글자 스타일 정의 제안을 시작할 수 없습니다."
            })
        });
        match started {
            Ok(()) => {
                self.agent_loop.borrow_mut().style_request = turn.map(|turn| PendingStyleRequest {
                    turn, tab, scope, version, style: chosen,
                });
                self.set_notice(hwnd, "OpenAI 응답을 기다립니다. Ctrl+Shift+M으로 취소할 수 있습니다.");
            }
            Err(message) => self.set_notice(hwnd, message),
        }
    }

    pub(super) fn is_character_style_turn(&self, id: usize) -> bool {
        self.agent_loop.try_borrow().is_ok_and(|slot| slot.style_request.as_ref().is_some_and(|pending| pending.turn == id))
    }

    /// Consumes the N012 reply and hands a valid proposal to the regular review and apply path.
    pub(super) fn finish_character_style_request(
        &self, hwnd: HWND, id: usize, result: std::thread::Result<Result<ModelOutput, ModelFailure>>,
        cancelled: bool, invalidated: bool,
    ) {
        let pending = self.agent_loop.borrow_mut().style_request.take();
        let Some(pending) = pending.filter(|pending| pending.turn == id) else { return };
        if cancelled {
            return self.set_notice(hwnd, "AI 요청을 취소했습니다.");
        }
        if invalidated || self.active_document_tab().map(|tab| tab.get()) != Some(pending.tab)
            || self.next_style_scope().ok() != Some(pending.scope)
            || !self.preview.borrow().is_current_version(pending.version)
        {
            return self.set_notice(hwnd, "응답을 기다리는 동안 문서나 탭이 바뀌어 제안을 버렸습니다.");
        }
        let reply = match result {
            Ok(Ok(ModelOutput::AgentTurn(Ok(reply)))) => reply,
            Ok(Ok(ModelOutput::AgentTurn(Err(error)))) | Ok(Err(error)) => return self.set_notice(hwnd, error.to_string()),
            Ok(Ok(_)) | Err(_) => return self.set_notice(hwnd, "모델 응답을 해석할 수 없습니다."),
        };
        let call = match parse_strict_call(&reply, &pending.style) {
            Ok(call) => call,
            Err(message) => return self.set_notice(hwnd, message),
        };
        let staged = self.model_session.prepare_character_style_definition(&self.preview.borrow(), pending.scope, &call);
        self.confirm_staged_agent_review(hwnd, staged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n012_strict_reply_is_bound_to_the_locally_chosen_style() {
        let schema = strict_parameters();
        assert_eq!(schema["required"].as_array().unwrap().len(), schema["properties"].as_object().unwrap().len());
        assert_eq!(schema["additionalProperties"], json!(false));

        let reply = |value: Value| value.to_string();
        let full = |style: &str| json!({
            "style": style, "bold": true, "italic": null, "underline": null, "strikethrough": null,
            "size_pt": 11.5, "color": "#1A2B3C",
        });
        let expected = CharacterStyleDefinitionCall::parse(&json!({ "style": "업무 강조", "bold": true, "size_pt": 11.5, "color": "#1A2B3C" })).unwrap();
        assert_eq!(parse_strict_call(&reply(full("업무 강조")), "업무 강조"), Ok(expected));

        for (refused, style) in [
            (reply(full("다른 스타일")), "업무 강조"),
            (reply(json!({ "style": "업무 강조", "bold": null, "italic": null, "underline": null,
                "strikethrough": null, "size_pt": null, "color": null })), "업무 강조"),
            (reply(json!({ "style": "업무 강조", "bold": true, "font": "바탕" })), "업무 강조"),
            (reply(json!({ "style": "업무 강조", "size_pt": 10.3 })), "업무 강조"),
            (reply(json!(["업무 강조"])), "업무 강조"),
            ("굵게 바꿨습니다.".to_owned(), "업무 강조"),
        ] {
            assert!(parse_strict_call(&refused, style).is_err(), "{refused}");
        }
    }

    /// N012 without a desktop: the strict tool turn over an injected port, the reply bound to
    /// the chosen style, then review, approval under the same tab and workspace, one apply,
    /// save and one Undo, in both formats.
    #[test]
    fn n012_agent_definition_change_over_an_injected_strict_turn_port() {
        use crate::agent_edit_controller::{
            ReviewApplication, ReviewDecision,
            strict_port_tests::{ScriptedStrictPort, SharedScriptedPort},
        };
        use crate::agent_review::AgentEditError;
        use crate::{document_tabs::DocumentTabId, model_session::ModelSession, preview::Preview};
        use jueony_editor_native::{
            DocumentFormat, FontWeight, Paragraph, ReplaceText, TextPosition, TextRange, open,
            agent_ports::{AgentModelPort, StrictTurnPort},
            model_runtime::{ApiKey, Cancellation, ModelSelection, NetworkConsent},
        };
        use std::{cell::RefCell, time::Duration};

        const STYLE: &str = "N012 업무 강조";
        let port = Arc::new(ScriptedStrictPort::default());
        let reply = json!({
            "style": STYLE, "bold": true, "italic": null, "underline": null, "strikethrough": null,
            "size_pt": null, "color": null,
        });
        port.replies.lock().unwrap().push_back(Ok(reply.to_string()));
        let selection = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
        let consent = NetworkConsent::from_user_approval(&selection);
        let key = Arc::new(ApiKey::new("synthetic-key".into()).unwrap());
        let model = Arc::new(ApprovedModel::new(selection, consent, Some(key)).unwrap());
        let tool = OwnedStrictTool {
            name: CHARACTER_STYLE_TOOL.to_owned(), description: CHARACTER_STYLE_TOOL_DESCRIPTION.to_owned(),
            parameters: strict_parameters(),
        };
        let turn = StrictTurnPort::new(SharedScriptedPort(Arc::clone(&port)), model, tool);
        let prompt = format!("글자 스타일 「{STYLE}」의 정의를 굵게 바꿔 주세요.");
        let answer = turn.turn(&prompt, &Cancellation::default(), Duration::from_secs(7)).unwrap();
        {
            let calls = port.calls.lock().unwrap();
            assert_eq!(calls.len(), 1);
            assert_eq!((calls[0].0.as_str(), calls[0].1.as_str()), (prompt.as_str(), CHARACTER_STYLE_TOOL));
            assert_eq!(calls[0].2, strict_parameters());
        }
        let call = parse_strict_call(&answer, STYLE).unwrap();

        let paragraph = Paragraph { section: 0, index: 0 };
        let text = "가나다라마";
        let styled = TextRange { paragraph, bytes: "가".len().."가나다".len() };
        let scope = (DocumentTabId::new(1), None);
        let other_workspace = (scope.0, Some((None, 1)));
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let mut seed = open();
            let blank = seed.create_document().unwrap();
            let typed = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
            let (version, _) = seed.create_owned_body_character_style(typed, styled.clone(), STYLE, true).unwrap();
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("source.{extension}"));
            std::fs::write(&source, seed.encode_document(version, format).unwrap()).unwrap();
            let mut preview = Preview::new().unwrap();
            preview.open_file(source).unwrap();
            let live = RefCell::new(preview);
            let session = ModelSession::default();
            let apply = |id, active| session.apply_document_review(id, &live, Some(1), || false, || Ok(active), || Ok(None));
            // Saves the live document and reads the weight inside and outside the linked range.
            let weights = |label: &str| {
                let output = scratch.path().join(format!("{label}.{extension}"));
                live.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut copy = open();
                let saved = copy.open_file(output).unwrap();
                assert_eq!(copy.paragraph(saved, paragraph), Ok(text));
                let at = |byte| copy.body_character_format_at(saved, TextPosition { paragraph, byte }).unwrap().weight;
                (at(styled.bytes.start), at(0))
            };
            assert_eq!(weights("initial"), (FontWeight::Regular, FontWeight::Regular));

            // Approval after the workspace changed is refused without an edit.
            let before = live.borrow().document_version();
            let (id, comparison) = session.prepare_character_style_definition(&live.borrow(), scope, &call).unwrap();
            assert!(comparison.after.ends_with("정의 변경: 굵게"), "{extension}: {}", comparison.after);
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(id, other_workspace), ReviewApplication::Notice(_)));
            assert_eq!(live.borrow().document_version(), before);

            let stale = live.borrow().review_character_style_definition(scope, &call).unwrap().0;
            let (id, _) = session.prepare_character_style_definition(&live.borrow(), scope, &call).unwrap();
            assert!(matches!(session.resolve_document_review(id, Ok(true)), ReviewDecision::Queue));
            assert!(matches!(apply(id, scope), ReviewApplication::Changed));
            assert!(matches!(apply(id, scope), ReviewApplication::Ignored));
            assert_eq!(live.borrow().document_version().revision, before.revision + 1, "{extension}");
            assert_eq!(live.borrow().check_character_style_definition(scope, &stale), Err(AgentEditError::StaleRevision));
            assert_eq!(weights("applied"), (FontWeight::Bold, FontWeight::Regular), "{extension}");

            live.borrow_mut().restore_history(false);
            assert_eq!(weights("undone"), (FontWeight::Regular, FontWeight::Regular), "{extension}");
            println!("{extension}: N012 strict turn, scoped approval, one apply and one Undo");
        }
    }
}
