//! G131: which selected models may be sent a tool request.
//!
//! Adapters keep their own checks. This table is what callers ask before they start a run, so a
//! model without tool support is refused before any approval, port or request exists.
use super::{HyperClovaChatCompletions, ModelFailure, ModelSelection, OPENAI_BOOKMARK_MODEL, ProviderId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AgentTool {
    /// One `replace_body_text` call in the provider's own tool format (selected body rewrite).
    BodyReplacement,
    /// One strict function call with caller-defined arguments (agent loop steps, structured edits).
    StrictFunction,
}

/// Whether `selection` may be sent a request for `tool`.
///
/// Strict function calls are verified on the OpenAI Responses model the structured edit menus
/// use. Body replacement runs on every hosted provider, and on HyperCLOVA X only on HCX-005.
/// The local OpenAI-compatible model is sent text only.
pub fn supports_tool(selection: &ModelSelection, tool: AgentTool) -> bool {
    match (selection.provider(), tool) {
        (ProviderId::OpenAiResponses, AgentTool::StrictFunction) => selection.name() == OPENAI_BOOKMARK_MODEL,
        (ProviderId::OpenAiResponses | ProviderId::AnthropicMessages | ProviderId::GeminiGenerateContent,
            AgentTool::BodyReplacement) => true,
        (ProviderId::HyperClovaChatCompletions, AgentTool::BodyReplacement) => {
            HyperClovaChatCompletions::supports_body_tools(selection)
        }
        _ => false,
    }
}

/// Refuses a tool request for a model without that tool, before anything is sent.
pub fn require_tool(selection: &ModelSelection, tool: AgentTool) -> Result<(), ModelFailure> {
    if supports_tool(selection, tool) { Ok(()) } else { Err(ModelFailure::InvalidModel) }
}
