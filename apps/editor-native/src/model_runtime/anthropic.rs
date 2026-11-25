use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ApiKey, BodyToolArguments, BodyToolCall, Cancellation, GenerationOutcome, GenerationRequest, MAX_BODY_TOOL_CALLS,
    ModelFailure, ModelReferenceData, ProviderId, ProviderPort, REPLACE_BODY_TOOL, RequestBudget,
    winhttp::{Endpoint, MAX_RESPONSE_BYTES, post_json},
};

const MAX_OUTPUT_TOKENS: u32 = 2048;

#[derive(Deserialize)]
struct ToolMessage<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    role: &'a str,
    stop_reason: Option<&'a str>,
    #[serde(default)]
    content: Vec<ToolBlock>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ToolBlock {
    Text { #[serde(rename = "text")] _text: String },
    ToolUse { id: String, name: String, input: BodyToolArguments },
}

/// Uses the first-party Claude Messages API with a workspace-scoped Console key.
pub struct AnthropicMessages {
    endpoint: Endpoint,
}

impl AnthropicMessages {
    pub fn new() -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::AnthropicMessages) }
    }

    pub fn generate_body_tools(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<Vec<u8>, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::AnthropicMessages)?;
        let mut payload = request_payload(&request, json!(request.prompt));
        payload["tools"] = json!([{
            "name": REPLACE_BODY_TOOL,
            "description": "Propose replacement text for the user's selected body range. Applying it requires local approval.",
            "input_schema": {
                "type": "object",
                "properties": {
                    "slot": { "type": "integer", "enum": [0] },
                    "replacement": { "type": "string" }
                },
                "required": ["slot", "replacement"],
                "additionalProperties": false
            }
        }]);
        payload["tool_choice"] = json!({
            "type": "tool", "name": REPLACE_BODY_TOOL, "disable_parallel_tool_use": true,
        });
        let body = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(self.endpoint, request.selection, key, body, &budget)?;
        budget.remaining()?;
        Ok(response)
    }

    /// Reads a complete Messages response without I/O. Only tool_use blocks produce calls.
    pub fn decode_body_tool_response(bytes: &[u8], cancellation: &Cancellation) -> Result<Vec<BodyToolCall>, ModelFailure> {
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(ModelFailure::ResponseTooLarge);
        }
        let response: ToolMessage<'_> = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
        if response.kind != "message" || response.role != "assistant" {
            return Err(ModelFailure::InvalidResponse);
        }
        match response.stop_reason {
            Some("tool_use") => {}
            None | Some("max_tokens" | "pause_turn" | "model_context_window_exceeded") => {
                return Err(ModelFailure::Incomplete);
            }
            Some("refusal") => return Err(ModelFailure::Refused),
            _ => return Err(ModelFailure::InvalidResponse),
        }
        let mut calls = Vec::new();
        for block in response.content {
            if let ToolBlock::ToolUse { id, name, input } = block {
                if name != REPLACE_BODY_TOOL || calls.len() == MAX_BODY_TOOL_CALLS {
                    return Err(ModelFailure::InvalidResponse);
                }
                calls.push(BodyToolCall { call_id: id, slot: input.slot, replacement: input.replacement });
            }
        }
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        if calls.is_empty() {
            return Err(ModelFailure::InvalidResponse);
        }
        Ok(calls)
    }

    #[cfg(all(feature = "model-loopback-tests", any(test, feature = "native-isolated-desktop-tests")))]
    pub fn loopback(port: u16) -> Self {
        Self { endpoint: Endpoint::Loopback(ProviderId::AnthropicMessages, port) }
    }
}

impl Default for AnthropicMessages {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderPort for AnthropicMessages {
    fn generate(
        &self,
        request: GenerationRequest<'_>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        self.generate_request(request, None, key, cancellation, timeout)
    }

    fn generate_with_references(
        &self,
        request: GenerationRequest<'_>,
        references: ModelReferenceData,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        self.generate_request(request, Some(references), key, cancellation, timeout)
    }
}

impl AnthropicMessages {
    fn generate_request(
        &self,
        request: GenerationRequest<'_>,
        references: Option<ModelReferenceData>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::AnthropicMessages)?;
        let payload = serde_json::to_vec(&reference_request_payload(&request, references)?)
            .map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(self.endpoint, request.selection, key, payload, &budget)?;
        let text = decode_text(&response)?;
        budget.remaining()?;
        Ok(GenerationOutcome { selection: request.selection.clone(), text })
    }
}

pub(super) fn reference_request_payload(
    request: &GenerationRequest<'_>, references: Option<ModelReferenceData>,
) -> Result<Value, ModelFailure> {
    Ok(request_payload(request, request.user_message_content(references)?))
}

fn request_payload(request: &GenerationRequest<'_>, content: Value) -> Value {
    json!({
        "model": request.selection.name(),
        "messages": [{ "role": "user", "content": content }],
        "max_tokens": MAX_OUTPUT_TOKENS,
        "stream": false,
    })
}

fn decode_text(bytes: &[u8]) -> Result<String, ModelFailure> {
    let response: Value = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    if response["type"] != "message" || response["role"] != "assistant" {
        return Err(ModelFailure::InvalidResponse);
    }
    match response["stop_reason"].as_str() {
        Some("end_turn") => {}
        Some("max_tokens" | "pause_turn" | "model_context_window_exceeded") => {
            return Err(ModelFailure::Incomplete);
        }
        Some("refusal") => return Err(ModelFailure::Refused),
        _ => return Err(ModelFailure::InvalidResponse),
    }
    let content = response["content"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    let mut text = String::new();
    for block in content {
        match block["type"].as_str() {
            Some("text") => text.push_str(block["text"].as_str().ok_or(ModelFailure::InvalidResponse)?),
            Some("thinking" | "redacted_thinking") => {}
            _ => return Err(ModelFailure::InvalidResponse),
        }
    }
    if super::is_blank_model_text(&text) {
        return Err(ModelFailure::EmptyResponse);
    }
    Ok(text)
}

#[cfg(test)]
mod preflight_tests {
    use super::*;
    use crate::model_runtime::{ModelSelection, NetworkConsent};

    #[test]
    fn grants_are_bound_to_the_exact_claude_model_and_provider() {
        let runtime = AnthropicMessages::new();
        let model = ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap();
        assert_eq!(model.provider(), ProviderId::AnthropicMessages);
        let different = ModelSelection::anthropic("claude-other-synthetic".to_owned()).unwrap();
        let openai = ModelSelection::openai("claude-synthetic".to_owned()).unwrap();
        let key = ApiKey::new("synthetic-claude-key".to_owned()).unwrap();
        let timeout = Duration::from_secs(1);
        let cancellation = Cancellation::default();

        for wrong in [different, openai.clone()] {
            let approval = NetworkConsent::from_user_approval(&wrong);
            let request = GenerationRequest { selection: &model, prompt: "한글", consent: Some(&approval) };
            assert_eq!(
                runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
                ModelFailure::ConsentRequired
            );
        }
        let approval = NetworkConsent::from_user_approval(&openai);
        let wrong_provider = GenerationRequest { selection: &openai, prompt: "한글", consent: Some(&approval) };
        assert_eq!(
            runtime.generate(wrong_provider, &key, &cancellation, timeout).unwrap_err(),
            ModelFailure::InvalidModel
        );
        cancellation.cancel();
        let approval = NetworkConsent::from_user_approval(&model);
        let request = GenerationRequest { selection: &model, prompt: "한글", consent: Some(&approval) };
        assert_eq!(
            runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
            ModelFailure::Cancelled
        );
    }

    #[test]
    fn rejects_tools_and_surfaces_typed_refusal_and_incomplete_turns() {
        let response = |reason: &str, content: Value| json!({
            "type": "message", "role": "assistant", "stop_reason": reason, "content": content,
        }).to_string();
        let plaintext = response("end_turn", json!([
            {"type": "thinking", "thinking": "hidden"},
            {"type": "redacted_thinking", "data": "opaque"},
            {"type": "text", "text": "한글 "},
            {"type": "text", "text": "응답 👩\u{200d}💻"},
        ]));
        assert_eq!(decode_text(plaintext.as_bytes()), Ok("한글 응답 👩\u{200d}💻".to_owned()));
        let invisible = json!([{"type":"text","text":" \u{200b}\u{2060}\u{feff}"}]);
        assert_eq!(decode_text(response("end_turn", invisible.clone()).as_bytes()), Err(ModelFailure::EmptyResponse));
        assert_eq!(decode_text(response("refusal", invisible).as_bytes()), Err(ModelFailure::Refused));
        for (reason, failure) in [
            ("max_tokens", ModelFailure::Incomplete),
            ("pause_turn", ModelFailure::Incomplete),
            ("model_context_window_exceeded", ModelFailure::Incomplete),
            ("refusal", ModelFailure::Refused),
            ("tool_use", ModelFailure::InvalidResponse),
            ("stop_sequence", ModelFailure::InvalidResponse),
        ] {
            assert_eq!(decode_text(response(reason, json!([])).as_bytes()), Err(failure));
        }
        let tool = response("end_turn", json!([{"type": "tool_use", "name": "edit_document"}]));
        assert_eq!(decode_text(tool.as_bytes()), Err(ModelFailure::InvalidResponse));
        assert_eq!(decode_text(b"not a response"), Err(ModelFailure::InvalidResponse));
    }
}
