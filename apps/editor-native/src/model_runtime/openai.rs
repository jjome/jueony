use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ApiKey, BodyToolArguments, BodyToolCall, Cancellation, GenerationOutcome, GenerationRequest, MAX_BODY_TOOL_CALLS,
    ModelFailure, ModelReferenceData, ProviderId, ProviderPort, REPLACE_BODY_TOOL, RequestBudget,
    winhttp::{Endpoint, MAX_RESPONSE_BYTES, post_event_stream, post_json},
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
        let plan = key.is_chatgpt_account();
        // A ChatGPT plan request has no output limit, and the candidate comparison is bounded by one.
        if plan && matches!(response, TextResponse::Candidate { .. }) {
            return Err(ModelFailure::AccountUnsupported);
        }
        let input = request_input(&request, references)?;
        let mut payload = if plan { plan_payload(&request, input) } else { request_payload(&request, input) };
        if let TextResponse::Candidate { max_output_tokens } = &response {
            payload["max_output_tokens"] = json!(max_output_tokens);
        }
        if matches!(response, TextResponse::BodyDraft) {
            payload["instructions"] = json!("Return only one short plain-text body paragraph, at most 1024 characters. No headings, markup, or line breaks.");
        }
        let payload = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let json: Value = if plan {
            let stream = post_event_stream(self.endpoint, request.selection, key, payload, &budget)?;
            final_streamed_response(&stream)?
        } else {
            let bytes = post_json(self.endpoint, request.selection, key, payload, &budget)?;
            serde_json::from_slice(&bytes).map_err(|_| ModelFailure::InvalidResponse)?
        };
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

/// The request a ChatGPT plan accepts: streamed, not stored, no output limit, and the input as
/// a list of messages.
fn plan_payload(request: &GenerationRequest<'_>, input: Value) -> Value {
    let input = match input {
        Value::String(text) => json!([{
            "type": "message",
            "role": "user",
            "content": [{ "type": "input_text", "text": text }],
        }]),
        list => list,
    };
    json!({
        "model": request.selection.name(),
        "input": input,
        "store": false,
        "stream": true,
    })
}

/// Reads a whole Responses event stream and returns the response its `response.completed`
/// event carries, which has the same shape as a non-streamed reply.
fn final_streamed_response(stream: &[u8]) -> Result<Value, ModelFailure> {
    let text = std::str::from_utf8(stream).map_err(|_| ModelFailure::InvalidResponse)?;
    let mut data = String::new();
    // Events end at a blank line. A trailing event without one still counts.
    for line in text.split('\n').map(|line| line.strip_suffix('\r').unwrap_or(line)).chain([""]) {
        if let Some(value) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(value.strip_prefix(' ').unwrap_or(value));
            continue;
        }
        if !line.is_empty() || data.is_empty() {
            continue;
        }
        let event = std::mem::take(&mut data);
        if event == "[DONE]" {
            continue;
        }
        let mut event: Value = serde_json::from_str(&event).map_err(|_| ModelFailure::InvalidResponse)?;
        match event["type"].as_str() {
            Some("response.completed") => return Ok(event["response"].take()),
            Some("response.incomplete") => return Err(ModelFailure::Incomplete),
            Some("response.failed") => return Err(plan_failure(&event["response"]["error"])),
            Some("error") => {
                let error = if event["error"].is_object() { &event["error"] } else { &event };
                return Err(plan_failure(error));
            }
            _ => {}
        }
    }
    // A stream that ends without `response.completed` did not finish.
    Err(ModelFailure::Incomplete)
}

/// Maps the plan-usage error codes OpenAI documents. Other codes stay generic, since the text
/// of an error can echo the request.
fn plan_failure(error: &Value) -> ModelFailure {
    match error["code"].as_str() {
        Some("subscription_sharing_usage_limit_exceeded") => ModelFailure::RateLimited,
        Some("subscription_sharing_invalid_user" | "subscription_sharing_user_not_eligible"
            | "chatpass_v2_scope_not_authorized" | "chatpass_v2_invalid_authorization_context") => ModelFailure::Authentication,
        Some("subscription_sharing_unsupported_capability" | "subscription_sharing_route_not_supported") => {
            ModelFailure::AccountUnsupported
        }
        _ => ModelFailure::InvalidResponse,
    }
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
    fn plan_requests_stream_without_storage_or_an_output_limit() {
        let model = ModelSelection::openai("synthetic-model".to_owned()).unwrap();
        let request = GenerationRequest { selection: &model, prompt: "시험", consent: None };
        let payload = plan_payload(&request, json!("시험"));
        assert_eq!(payload, json!({
            "model": "synthetic-model", "store": false, "stream": true,
            "input": [{"type": "message", "role": "user", "content": [{"type": "input_text", "text": "시험"}]}],
        }));
        let listed = json!([{"type": "message", "role": "user", "content": []}]);
        assert_eq!(plan_payload(&request, listed.clone())["input"], listed);
    }

    #[test]
    fn plan_candidate_requests_are_refused_before_sending() {
        let runtime = OpenAiResponses::new();
        let model = ModelSelection::openai("synthetic-model".to_owned()).unwrap();
        let consent = NetworkConsent::from_user_approval(&model);
        let request = GenerationRequest { selection: &model, prompt: "시험", consent: Some(&consent) };
        let key = ApiKey::chatgpt_account_bearer(zeroize::Zeroizing::new("synthetic-plan-token".to_owned())).unwrap();
        assert_eq!(
            runtime.generate_candidate_with_usage(request, &key, &Cancellation::default(), Duration::from_secs(1), 64).unwrap_err(),
            ModelFailure::AccountUnsupported,
        );
    }

    #[test]
    fn reads_the_completed_response_from_an_event_stream() {
        let completed = json!({"status": "completed", "output": [{"type": "message", "role": "assistant",
            "status": "completed", "content": [{"type": "output_text", "text": "한글 응답"}]}]});
        let stream = format!(
            "event: response.created\r\ndata: {{\"type\":\"response.created\"}}\r\n\r\n\
             event: response.output_text.delta\ndata: {{\"type\":\"response.output_text.delta\",\"delta\":\"한글\"}}\n\n\
             event: response.completed\ndata: {}\n\ndata: [DONE]\n\n",
            json!({"type": "response.completed", "response": completed}),
        );
        let response = final_streamed_response(stream.as_bytes()).unwrap();
        assert_eq!(decode_text(&response).unwrap(), "한글 응답");
        // A last event without the closing blank line still counts.
        let unterminated = format!("data: {}", json!({"type": "response.completed", "response": completed}));
        assert_eq!(final_streamed_response(unterminated.as_bytes()).unwrap(), completed);
    }

    #[test]
    fn stream_failures_map_to_typed_errors() {
        let failed = |code: &str| format!("data: {}\n\n", json!({"type": "response.failed",
            "response": {"error": {"code": code, "message": "echo of request"}}}));
        assert_eq!(final_streamed_response(failed("subscription_sharing_usage_limit_exceeded").as_bytes()),
            Err(ModelFailure::RateLimited));
        assert_eq!(final_streamed_response(failed("subscription_sharing_invalid_user").as_bytes()),
            Err(ModelFailure::Authentication));
        assert_eq!(final_streamed_response(failed("subscription_sharing_unsupported_capability").as_bytes()),
            Err(ModelFailure::AccountUnsupported));
        assert_eq!(final_streamed_response(failed("server_error").as_bytes()), Err(ModelFailure::InvalidResponse));
        let error = format!("data: {}\n\n", json!({"type": "error", "code": "subscription_sharing_usage_limit_exceeded"}));
        assert_eq!(final_streamed_response(error.as_bytes()), Err(ModelFailure::RateLimited));
        let incomplete = format!("data: {}\n\n", json!({"type": "response.incomplete"}));
        assert_eq!(final_streamed_response(incomplete.as_bytes()), Err(ModelFailure::Incomplete));
        assert_eq!(final_streamed_response(b"data: {\"type\":\"response.created\"}\n\n"), Err(ModelFailure::Incomplete));
        assert_eq!(final_streamed_response(b"data: not json\n\n"), Err(ModelFailure::InvalidResponse));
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
