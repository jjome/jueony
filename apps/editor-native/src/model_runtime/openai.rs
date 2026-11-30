use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ApiKey, BodyToolArguments, BodyToolCall, Cancellation, GenerationOutcome, GenerationRequest, MAX_BODY_TOOL_CALLS,
    ModelFailure, ModelReferenceData, ProviderId, ProviderPort, REPLACE_BODY_TOOL, RequestBudget,
    winhttp::{Endpoint, MAX_RESPONSE_BYTES, post_json},
};

const MAX_OUTPUT_TOKENS: u32 = 2048;

enum TextResponse {
    General,
    Candidate { max_output_tokens: u32 },
    BodyDraft,
    LayoutObservation,
}

#[path = "openai_bookmark.rs"]
mod bookmark;
pub use bookmark::OPENAI_BOOKMARK_MODEL;

#[derive(Deserialize)]
struct ToolResponse<'a> {
    status: &'a str,
    #[serde(default, borrow)]
    output: Vec<ToolOutput<'a>>,
}

#[derive(Deserialize)]
struct ToolOutput<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    status: Option<&'a str>,
    name: Option<&'a str>,
    call_id: Option<&'a str>,
    arguments: Option<String>,
}

pub struct OpenAiResponses {
    endpoint: Endpoint,
    /// When set, the structured tool contracts send through this port instead of `endpoint`.
    strict: Option<std::sync::Arc<dyn super::StrictToolPort + Send + Sync>>,
}

impl OpenAiResponses {
    pub fn new() -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::OpenAiResponses), strict: None }
    }

    /// G083: runs the structured tool contracts (tool schema, prompt and argument checks) over
    /// `port`, which carries the single strict tool call. Consent, provider and model checks still
    /// run here first. Text and body-tool requests of this value keep the official endpoint.
    pub fn over_strict_port(port: std::sync::Arc<dyn super::StrictToolPort + Send + Sync>) -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::OpenAiResponses), strict: Some(port) }
    }

    pub(super) fn strict_port(&self) -> Option<&(dyn super::StrictToolPort + Send + Sync)> {
        self.strict.as_deref()
    }

    pub fn generate_body_tools(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<Vec<u8>, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        let selection = request.selection;
        self.generate_body_tools_with(request, cancellation, |payload| {
            let response = post_json(self.endpoint, selection, key, payload, &budget)?;
            budget.remaining()?;
            Ok(response)
        })
    }

    /// The transport receives the exact wire payload. Response decoding and local approval are separate.
    pub fn generate_body_tools_with(
        &self, request: GenerationRequest<'_>, cancellation: &Cancellation,
        transport: impl FnOnce(Vec<u8>) -> Result<Vec<u8>, ModelFailure>,
    ) -> Result<Vec<u8>, ModelFailure> {
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        request.validate(ProviderId::OpenAiResponses)?;
        let mut payload = request_payload(&request, json!(request.prompt));
        payload["tools"] = json!([{
            "type": "function", "name": REPLACE_BODY_TOOL, "strict": true,
            "description": "Propose replacement text for the user's selected body range. Applying it requires local approval.",
            "parameters": {
                "type": "object",
                "properties": {
                    "slot": { "type": "integer", "enum": [0] },
                    "replacement": { "type": "string" }
                },
                "required": ["slot", "replacement"],
                "additionalProperties": false
            }
        }]);
        payload["tool_choice"] = json!({ "type": "function", "name": REPLACE_BODY_TOOL });
        payload["parallel_tool_calls"] = json!(false);
        let bytes = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = transport(bytes)?;
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        Ok(response)
    }

    /// Decodes a complete tool-only Responses payload. This entry point performs no I/O.
    pub fn decode_body_tool_response(
        bytes: &[u8], cancellation: &Cancellation,
    ) -> Result<Vec<BodyToolCall>, ModelFailure> {
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(ModelFailure::ResponseTooLarge);
        }
        let response: ToolResponse<'_> = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
        match response.status {
            "completed" => {}
            "incomplete" | "queued" | "in_progress" => return Err(ModelFailure::Incomplete),
            _ => return Err(ModelFailure::InvalidResponse),
        }
        if response.output.is_empty() || response.output.len() > MAX_BODY_TOOL_CALLS {
            return Err(ModelFailure::InvalidResponse);
        }
        let mut calls = Vec::with_capacity(response.output.len());
        for item in response.output {
            if item.kind != "function_call" || item.name != Some(REPLACE_BODY_TOOL) {
                return Err(ModelFailure::InvalidResponse);
            }
            match item.status {
                Some("completed") => {}
                Some("incomplete" | "in_progress") => return Err(ModelFailure::Incomplete),
                _ => return Err(ModelFailure::InvalidResponse),
            }
            let arguments = item.arguments.ok_or(ModelFailure::InvalidResponse)?;
            let args: BodyToolArguments = serde_json::from_str(&arguments).map_err(|_| ModelFailure::InvalidResponse)?;
            calls.push(BodyToolCall {
                call_id: item.call_id.ok_or(ModelFailure::InvalidResponse)?.to_owned(),
                slot: args.slot,
                replacement: args.replacement,
            });
        }
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        Ok(calls)
    }

    #[cfg(any(all(test, feature = "model-loopback-tests"), feature = "native-isolated-desktop-tests"))]
    #[doc(hidden)]
    pub fn loopback(port: u16) -> Self {
        Self { endpoint: Endpoint::Loopback(ProviderId::OpenAiResponses, port), strict: None }
    }
}

impl Default for OpenAiResponses {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderPort for OpenAiResponses {
    fn generate(
        &self,
        request: GenerationRequest<'_>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        self.generate_with_usage(request, key, cancellation, timeout).map(|(outcome, _)| outcome)
    }

    fn generate_with_references(
        &self,
        request: GenerationRequest<'_>,
        references: ModelReferenceData,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        self.generate_request(request, Some(references), key, cancellation, timeout, TextResponse::General)
            .map(|(outcome, _)| outcome)
    }
}

impl super::UsageTextPort for OpenAiResponses {
    fn generate_counted(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        max_output_tokens: Option<u32>,
    ) -> Result<(GenerationOutcome, super::OpenAiUsage), ModelFailure> {
        match max_output_tokens {
            Some(limit) => self.generate_candidate_with_usage(request, key, cancellation, timeout, limit),
            None => self.generate_with_usage(request, key, cancellation, timeout),
        }
    }
}

impl OpenAiResponses {
    pub fn generate_with_usage(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<(GenerationOutcome, super::OpenAiUsage), ModelFailure> {
        self.generate_request(request, None, key, cancellation, timeout, TextResponse::General)
    }

    pub fn generate_candidate_with_usage(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        max_output_tokens: u32,
    ) -> Result<(GenerationOutcome, super::OpenAiUsage), ModelFailure> {
        if !(1..=super::BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL).contains(&max_output_tokens) {
            return Err(ModelFailure::InvalidPrompt);
        }
        self.generate_request(request, None, key, cancellation, timeout, TextResponse::Candidate { max_output_tokens })
    }

    pub fn generate_body_draft(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.generate_request(request, None, key, cancellation, timeout, TextResponse::BodyDraft)
            .map(|(outcome, _)| outcome.text)
    }

    pub fn generate_layout_observation(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        self.generate_request(request, None, key, cancellation, timeout, TextResponse::LayoutObservation)
            .map(|(outcome, _)| outcome)
    }

    fn generate_request(
        &self,
        request: GenerationRequest<'_>,
        references: Option<ModelReferenceData>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
        response: TextResponse,
    ) -> Result<(GenerationOutcome, super::OpenAiUsage), ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::OpenAiResponses)?;
        let input = request_input(&request, references)?;
        let mut payload = request_payload(&request, input);
        if let TextResponse::Candidate { max_output_tokens } = &response {
            payload["max_output_tokens"] = json!(max_output_tokens);
        }
        if matches!(response, TextResponse::BodyDraft) {
            payload["instructions"] = json!("Return only one short plain-text body paragraph, at most 1024 characters. No headings, markup, or line breaks.");
        }
        let payload = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let bytes = post_json(self.endpoint, request.selection, key, payload, &budget)?;
        let json: Value = serde_json::from_slice(&bytes).map_err(|_| ModelFailure::InvalidResponse)?;
        let text = match response {
            TextResponse::General | TextResponse::Candidate { .. } => decode_text(&json)?,
            TextResponse::BodyDraft => decode_body_draft(&json)?,
            TextResponse::LayoutObservation => {
                let text = decode_body_draft(&json)?;
                if text.trim_start().starts_with(['{', '[', '`']) {
                    return Err(ModelFailure::InvalidResponse);
                }
                text
            }
        };
        let usage = super::OpenAiUsage::from_response(&json);
        budget.remaining()?;
        Ok((GenerationOutcome { selection: request.selection.clone(), text }, usage))
    }
}

fn request_input(request: &GenerationRequest<'_>, references: Option<ModelReferenceData>) -> Result<Value, ModelFailure> {
    Ok(match request.encode_references(references)? {
        None => json!(request.prompt),
        Some(data) => json!([{
            "type": "message",
            "role": "user",
            "content": [
                { "type": "input_text", "text": request.prompt },
                { "type": "input_text", "text": data },
            ],
        }]),
    })
}

fn request_payload(request: &GenerationRequest<'_>, input: Value) -> Value {
    json!({
        "model": request.selection.name(),
        "input": input,
        "store": false,
        "stream": false,
        "max_output_tokens": MAX_OUTPUT_TOKENS,
    })
}

pub fn valid_body_draft(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= 1024
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
}

fn decode_body_draft(response: &Value) -> Result<String, ModelFailure> {
    let output = response["output"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    let [item] = output.as_slice() else { return Err(ModelFailure::InvalidResponse) };
    let content = item["content"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    if content.len() != 1 {
        return Err(ModelFailure::InvalidResponse);
    }
    let text = decode_text(response)?;
    if !valid_body_draft(&text) {
        return Err(ModelFailure::InvalidResponse);
    }
    Ok(text)
}

fn decode_text(response: &Value) -> Result<String, ModelFailure> {
    match response["status"].as_str() {
        Some("completed") => {}
        Some("incomplete" | "in_progress" | "queued") => return Err(ModelFailure::Incomplete),
        _ => return Err(ModelFailure::InvalidResponse),
    }
    let output = response["output"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    let mut text = String::new();
    for item in output {
        if item["type"] == "reasoning" {
            continue;
        }
        if item["type"] != "message" || item["role"] != "assistant" || item["status"] != "completed" {
            return Err(ModelFailure::InvalidResponse);
        }
        for part in item["content"].as_array().ok_or(ModelFailure::InvalidResponse)? {
            match part["type"].as_str() {
                Some("output_text") => {
                    text.push_str(part["text"].as_str().ok_or(ModelFailure::InvalidResponse)?);
                }
                Some("refusal") => return Err(ModelFailure::Refused),
                _ => return Err(ModelFailure::InvalidResponse),
            }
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
    fn rejects_unapproved_and_cancelled_requests_during_preflight() {
        let runtime = OpenAiResponses::new();
        let model = ModelSelection::openai("synthetic-model".to_owned()).unwrap();
        let other = ModelSelection::openai("other-model".to_owned()).unwrap();
        let approval = NetworkConsent::from_user_approval(&other);
        let key = ApiKey::new("synthetic-value".to_owned()).unwrap();
        let cancel = Cancellation::default();
        let timeout = Duration::from_secs(1);
        let request = GenerationRequest {
            selection: &model, prompt: "시험",
            consent: Some(&approval),
        };
        assert_eq!(runtime.generate(request, &key, &cancel, timeout).unwrap_err(), ModelFailure::ConsentRequired);
        let consent = NetworkConsent::from_user_approval(&model);
        let request = GenerationRequest { selection: &model, prompt: "시험", consent: Some(&consent) };
        cancel.cancel();
        assert_eq!(runtime.generate(request, &key, &cancel, timeout).unwrap_err(), ModelFailure::Cancelled);
    }

    #[test]
    fn decodes_only_completed_assistant_text() {
        let response = json!({
            "status": "completed",
            "output": [{"type": "message", "role": "assistant", "status": "completed",
                "content": [{"type": "output_text", "text": "한글 응답"}]}]
        });
        assert_eq!(decode_text(&response).unwrap(), "한글 응답");
        assert_eq!(decode_text(&json!({"status":"incomplete"})), Err(ModelFailure::Incomplete));
        assert_eq!(decode_text(&json!({"status":"completed","output":[{"type":"function_call"}]})),
            Err(ModelFailure::InvalidResponse));
    }
}
