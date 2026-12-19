//! Model job launch boundary for the editor window (R12).
//!
//! The window says what a model should do. This module picks the `ModelJob` and, through the port
//! router, the provider port. Window code calls these functions inside the launch closure it
//! gives `ModelSession::start`, so the session still owns the request's lifetime.

use std::{io, sync::Arc};

use jueony_editor_native::model_runtime::{ApiKey, ModelReferenceData, ModelSelection, NetworkConsent};

use jueony_editor_native::{
    agent_context::{AGENT_STEP_TOOL, AGENT_STEP_TOOL_DESCRIPTION, step_tool_parameters},
    agent_ports::{AgentModelPort, ApprovedModel, LoopbackTurnPort, OwnedStrictTool, StrictTurnPort, TextTurnPort},
    model_runtime::{ProviderId, tool_support::{AgentTool, supports_tool}},
};

use crate::model_job::{ModelJob, OpenAiEditRequest, ports};

/// One agent turn port, whichever provider the approved model uses.
pub(crate) type TurnPort = Arc<dyn AgentModelPort + Send + Sync>;

/// A structured document edit (table, list, style and section menus) over the strict tool port.
pub(crate) fn structured_edit(
    target: OpenAiEditRequest, selection: ModelSelection, prompt: String, consent: NetworkConsent,
    key: Arc<ApiKey>, references: Option<ModelReferenceData>,
) -> io::Result<ModelJob> {
    ModelJob::spawn_openai_edit(target, selection, prompt, consent, key, references)
}

/// Bounded body candidate rounds over a port that reports token usage.
pub(crate) fn body_candidates(
    selection: ModelSelection, prompt: String, consent: NetworkConsent, key: Arc<ApiKey>,
    rounds: Option<usize>, tab: Option<u64>, policy_path: Option<std::path::PathBuf>,
) -> io::Result<ModelJob> {
    ModelJob::spawn_openai_body_candidates(selection, prompt, consent, key, rounds, tab, policy_path)
}

/// A read suggestion for the current tab over the plain text port.
pub(crate) fn read_suggestion(
    selection: ModelSelection, prompt: String, consent: NetworkConsent, key: Arc<ApiKey>, tab: Option<u64>, retry: bool,
) -> io::Result<ModelJob> {
    ModelJob::spawn_openai_read_suggestion(selection, prompt, consent, key, tab, retry)
}

/// A001 body draft over the shaped text port.
pub(crate) fn body_draft(
    draft: crate::model_job::BodyDraftContext, selection: ModelSelection, prompt: String, consent: NetworkConsent,
    key: Arc<ApiKey>,
) -> io::Result<ModelJob> {
    // G083: the A001 draft takes its provider port from the router.
    use jueony_editor_native::model_runtime::{ShapedTextPort, TextShape};
    crate::model_job::ports::openai_shaped("A001").and_then(|port| {
        ModelJob::spawn_body_draft_with(draft, selection, prompt, consent,
            move |request, cancellation, timeout| port
                .generate_shaped(request, &key, cancellation, timeout, TextShape::BodyDraft)
                .map(|outcome| outcome.text))
    })
}

/// G125 layout observation over the shaped text port.
pub(crate) fn layout_audit(
    target: crate::preview::agent_layout_audit::LayoutAuditTarget,
    selection: ModelSelection, prompt: String, consent: NetworkConsent, key: Arc<ApiKey>,
) -> io::Result<ModelJob> {
    ModelJob::spawn_openai_layout_audit(target, selection, prompt, consent, key)
}

/// A chat answer or a body rewrite with the provider the user selected.
pub(crate) fn chat_or_rewrite(
    selection: ModelSelection, prompt: String, consent: NetworkConsent, key: Arc<ApiKey>,
    references: Option<ModelReferenceData>, rewrite: bool,
) -> io::Result<ModelJob> {
    ModelJob::spawn_chat_or_rewrite(selection, prompt, consent, key, references, rewrite)
}

/// A read seed on the local model chosen in the chat settings.
pub(crate) fn local_read_seed(
    current: &jueony_editor_native::model_runtime::ChatModelSettings,
    approval: jueony_editor_native::model_runtime::ChatModelApproval, payload: String,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_read_seed(current, approval, payload)
}

/// A read range proposal on the local model chosen in the chat settings.
pub(crate) fn local_read_range_proposal(
    current: &jueony_editor_native::model_runtime::ChatModelSettings, consent: NetworkConsent, prompt: String,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_read_range_proposal(current, consent, prompt)
}

/// A connection check of the local model the window is about to use.
pub(crate) fn local_connection_check(
    scope: crate::window::LocalConnectionScope, selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_connection_check(scope, selection, prompt, consent)
}

/// A chat answer on the local model chosen in the chat settings.
pub(crate) fn local_text(
    current: &jueony_editor_native::model_runtime::ChatModelSettings,
    approval: jueony_editor_native::model_runtime::ChatModelApproval,
    prompt: String, references: Option<ModelReferenceData>,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_text(current, approval, prompt, references)
}

/// A G125 layout observation on the local model.
pub(crate) fn local_layout_audit(
    target: crate::preview::agent_layout_audit::LayoutAuditTarget,
    selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_layout_audit(target, selection, prompt, consent)
}

/// A summary of the approved selection on the local model.
pub(crate) fn local_selection_summary(
    target: crate::window::LocalSelectionSummaryScope, selection: ModelSelection,
    prompt: crate::model_job::LocalSelectionSummaryPrompt, consent: NetworkConsent,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_selection_summary(target, selection, prompt, consent)
}

/// 번역 of the confirmed pieces, one request after another.
pub(crate) fn translation(
    task: crate::model_job::translation::Task, target: crate::window::TranslationTarget, selection: ModelSelection,
    consent: NetworkConsent, key: Arc<ApiKey>,
) -> io::Result<ModelJob> {
    ModelJob::spawn_translation(task, target, selection, consent, key)
}

/// Form field suggestions on the local model.
pub(crate) fn local_form_suggestions(
    names: Vec<String>, selection: ModelSelection, prompt: String, consent: NetworkConsent,
) -> io::Result<ModelJob> {
    ModelJob::spawn_local_form_suggestions(names, selection, prompt, consent)
}

/// The turn port for one agent loop run. The approved model decides which provider port it takes.
pub(crate) fn agent_turn_port(model: &Arc<ApprovedModel>) -> Result<TurnPort, &'static str> {
    fn shared(port: impl AgentModelPort + Send + Sync + 'static) -> TurnPort {
        Arc::new(port)
    }
    let model_for_port = Arc::clone(model);
    Ok(match model.selection().provider() {
        // G131: a model with strict tool support answers each step as one tool call. Others
        // answer in text, which the loop parses and checks the same way.
        ProviderId::OpenAiResponses if supports_tool(model.selection(), AgentTool::StrictFunction) => {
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
        provider @ (ProviderId::AnthropicMessages | ProviderId::GeminiGenerateContent | ProviderId::HyperClovaChatCompletions) => {
            let port = ports::hosted_text(provider).map_err(|_| "AI 공급자 연결을 준비할 수 없습니다.")?;
            shared(TextTurnPort::new(port, model_for_port))
        }
        ProviderId::OpenAiCompatibleLoopback(_) => {
            shared(LoopbackTurnPort::new(model_for_port).map_err(|_| "로컬 모델 설정을 확인하세요.")?)
        }
    })
}

/// One agent turn over a turn port from this boundary. `tab` lets the window drop a stale turn.
pub(crate) fn agent_turn(
    port: impl AgentModelPort + Send + 'static, payload: String, tab: Option<u64>,
) -> io::Result<ModelJob> {
    ModelJob::spawn_agent_turn(port, payload, tab)
}

/// A strict tool turn port for one structured request, such as the N012 character style definition.
pub(crate) fn strict_turn_port(purpose: &str, model: Arc<ApprovedModel>, tool: OwnedStrictTool) -> io::Result<TurnPort> {
    // G131: a model without strict tool support gets no tool port at all.
    if !supports_tool(model.selection(), AgentTool::StrictFunction) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "the selected model does not support strict tool calls"));
    }
    let port = ports::openai_strict(purpose)?;
    Ok(Arc::new(StrictTurnPort::new(port, model, tool)))
}

#[cfg(test)]
mod g131_tests {
    use super::*;

    fn approved(selection: ModelSelection) -> Arc<ApprovedModel> {
        let consent = NetworkConsent::from_user_approval(&selection);
        let key = Arc::new(ApiKey::new("synthetic-g131-key".to_owned()).unwrap());
        Arc::new(ApprovedModel::new(selection, consent, Some(key)).unwrap())
    }

    fn step_tool() -> OwnedStrictTool {
        OwnedStrictTool {
            name: AGENT_STEP_TOOL.to_owned(), description: AGENT_STEP_TOOL_DESCRIPTION.to_owned(),
            parameters: step_tool_parameters(),
        }
    }

    #[test]
    fn g131_agent_launch_gives_strict_tool_ports_only_to_tool_capable_models() {
        for selection in [
            ModelSelection::openai("gpt-synthetic-text".to_owned()).unwrap(),
            ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
            ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap(),
            ModelSelection::hyperclova("HCX-005".to_owned()).unwrap(),
        ] {
            let refused = strict_turn_port("g131", approved(selection), step_tool());
            assert_eq!(refused.err().map(|error| error.kind()), Some(io::ErrorKind::InvalidInput));
        }
        // An agent run on a model without strict tools answers each step in text instead.
        for selection in [
            ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
            ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap(),
            ModelSelection::hyperclova("HCX-007".to_owned()).unwrap(),
        ] {
            assert!(agent_turn_port(&approved(selection)).is_ok());
        }
    }
}
