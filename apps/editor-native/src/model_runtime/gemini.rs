use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ApiKey, BodyToolArguments, BodyToolCall, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure,
    ModelReferenceData, ProviderId, ProviderPort, REPLACE_BODY_TOOL, RequestBudget,
    winhttp::{Endpoint, MAX_RESPONSE_BYTES, post_json},
};

const MAX_OUTPUT_TOKENS: u32 = 2048;

pub struct GeminiGenerateContent {
    endpoint: Endpoint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolResponse {
    prompt_feedback: Option<PromptFeedback>,
    #[serde(default)]
    candidates: Vec<ToolCandidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptFeedback {
    block_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolCandidate {
    finish_reason: Option<String>,
    content: Option<ToolContent>,
}

#[derive(Deserialize)]
struct ToolContent {
    role: String,
    parts: Vec<ToolPart>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ToolPart {
    text: Option<String>,
    thought: Option<bool>,
    #[serde(rename = "thoughtSignature")]
    _thought_signature: Option<String>,
    function_call: Option<FunctionCall>,
}

#[derive(Deserialize)]
struct FunctionCall {
    id: Option<String>,
    name: String,
    args: BodyToolArguments,
}

impl GeminiGenerateContent {
    pub fn new() -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::GeminiGenerateContent) }
    }

    pub fn generate_body_tools(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<Vec<u8>, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::GeminiGenerateContent)?;
        let mut payload = request_payload(vec![json!({"text": request.prompt})]);
        payload["tools"] = json!([{"functionDeclarations":[{
            "name": REPLACE_BODY_TOOL,
            "description": "Propose replacement text for the user-selected body range. Local approval is required.",
            "parametersJsonSchema": {
                "type":"object",
                "properties":{"slot":{"type":"integer","minimum":0,"maximum":0},"replacement":{"type":"string"}},
                "required":["slot","replacement"],
                "additionalProperties":false
            }
        }]}]);
        payload["toolConfig"] = json!({"functionCallingConfig":{
            "mode":"ANY","allowedFunctionNames":[REPLACE_BODY_TOOL],
        }});
        let body = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(self.endpoint, request.selection, key, body, &budget)?;
        budget.remaining()?;
        Ok(response)
    }

    /// Decodes one finished GenerateContent function call without I/O.
    /// The caller supplies a local per-round ID for responses without a provider ID.
    pub fn decode_body_tool_response(
        bytes: &[u8], cancellation: &Cancellation, local_call_id: &str,
    ) -> Result<BodyToolCall, ModelFailure> {
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(ModelFailure::ResponseTooLarge);
        }
        let response: ToolResponse = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
        check_prompt_block(response.prompt_feedback.as_ref().and_then(|feedback| feedback.block_reason.as_deref()))?;
        let [candidate] = <[ToolCandidate; 1]>::try_from(response.candidates)
            .map_err(|_| ModelFailure::InvalidResponse)?;
        check_finish_reason(candidate.finish_reason.as_deref())?;
        let content = candidate.content.ok_or(ModelFailure::InvalidResponse)?;
        if content.role != "model" {
            return Err(ModelFailure::InvalidResponse);
        }
        let mut call = None;
        for part in content.parts {
            match (part.function_call, part.text) {
                (Some(tool), None) if part.thought != Some(true) && call.is_none() => call = Some(tool),
                (None, Some(_)) => {}
                _ => return Err(ModelFailure::InvalidResponse),
            }
        }
        let call = call.ok_or(ModelFailure::InvalidResponse)?;
        if call.name != REPLACE_BODY_TOOL || call.args.slot != 0 {
            return Err(ModelFailure::InvalidResponse);
        }
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        Ok(BodyToolCall {
            call_id: call.id.unwrap_or_else(|| local_call_id.to_owned()),
            slot: call.args.slot,
            replacement: call.args.replacement,
        })
    }

    #[cfg(all(feature = "model-loopback-tests", any(test, feature = "native-isolated-desktop-tests")))]
    pub fn loopback(port: u16) -> Self {
        Self { endpoint: Endpoint::Loopback(ProviderId::GeminiGenerateContent, port) }
    }
}

impl Default for GeminiGenerateContent {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderPort for GeminiGenerateContent {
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

impl GeminiGenerateContent {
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
        request.validate(ProviderId::GeminiGenerateContent)?;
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
    let mut parts = vec![json!({ "text": request.prompt })];
    if let Some(data) = request.encode_references(references)? {
        parts.push(json!({ "text": data }));
    }
    Ok(request_payload(parts))
}

fn request_payload(parts: Vec<Value>) -> Value {
    json!({
        "contents": [{ "role": "user", "parts": parts }],
        "generationConfig": { "candidateCount": 1, "maxOutputTokens": MAX_OUTPUT_TOKENS },
    })
}

fn decode_text(bytes: &[u8]) -> Result<String, ModelFailure> {
    let response: Value = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    if let Some(feedback) = response.get("promptFeedback") {
        let feedback = feedback.as_object().ok_or(ModelFailure::InvalidResponse)?;
        if let Some(reason) = feedback.get("blockReason") {
            check_prompt_block(Some(reason.as_str().ok_or(ModelFailure::InvalidResponse)?))?;
        }
    }
    let candidates = response["candidates"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    let candidate = match candidates.as_slice() {
        [candidate] => candidate,
        [] => return Err(ModelFailure::EmptyResponse),
        _ => return Err(ModelFailure::InvalidResponse),
    };
    check_finish_reason(candidate["finishReason"].as_str())?;
    let content = &candidate["content"];
    if content["role"] != "model" {
        return Err(ModelFailure::InvalidResponse);
    }
    let parts = content["parts"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    let mut text = String::new();
    for part in parts {
        let part = part.as_object().ok_or(ModelFailure::InvalidResponse)?;
        if part.keys().any(|field| !matches!(field.as_str(), "text" | "thought" | "thoughtSignature")) {
            return Err(ModelFailure::InvalidResponse);
        }
        let thought = match part.get("thought") {
            None => false,
            Some(value) => value.as_bool().ok_or(ModelFailure::InvalidResponse)?,
        };
        if !thought {
            let string = part.get("text").and_then(Value::as_str).ok_or(ModelFailure::InvalidResponse)?;
            text.push_str(string);
        }
    }
    if super::is_blank_model_text(&text) {
        return Err(ModelFailure::EmptyResponse);
    }
    Ok(text)
}

fn check_prompt_block(reason: Option<&str>) -> Result<(), ModelFailure> {
    match reason {
        None | Some("BLOCK_REASON_UNSPECIFIED") => Ok(()),
        Some("") => Err(ModelFailure::InvalidResponse),
        _ => Err(ModelFailure::Refused),
    }
}

fn check_finish_reason(reason: Option<&str>) -> Result<(), ModelFailure> {
    match reason {
        Some("STOP") => Ok(()),
        Some("MAX_TOKENS" | "CONTINUATION") => Err(ModelFailure::Incomplete),
        Some("SAFETY" | "RECITATION" | "LANGUAGE" | "BLOCKLIST" | "PROHIBITED_CONTENT"
            | "SPII" | "IMAGE_SAFETY" | "IMAGE_PROHIBITED_CONTENT" | "IMAGE_RECITATION"
            | "ESCALATION" | "PUP_LIMITED_DISABLED") => Err(ModelFailure::Refused),
        _ => Err(ModelFailure::InvalidResponse),
    }
}

#[cfg(test)]
mod preflight_tests {
    use super::*;
    use crate::model_runtime::{ModelSelection, NetworkConsent};

    #[test]
    fn completed_text_requires_visible_output_without_masking_finish_reasons() {
        let invisible = "\u{200b}\u{2060}\u{feff}\u{200d}";
        let reply = |reason, text| json!({
            "candidates":[{"finishReason":reason, "content":{"role":"model","parts":[{"text":text}]}}]
        });
        let decode = |response: Value| decode_text(response.to_string().as_bytes());
        for (reason, failure) in [
            ("SAFETY", ModelFailure::Refused),
            ("MAX_TOKENS", ModelFailure::Incomplete),
            ("STOP", ModelFailure::EmptyResponse),
        ] {
            assert_eq!(decode(reply(reason, invisible)), Err(failure));
        }
        let mut blocked = reply("STOP", invisible);
        blocked["promptFeedback"] = json!({"blockReason":"SAFETY"});
        assert_eq!(decode(blocked), Err(ModelFailure::Refused));
        let visible = "한글 👩\u{200d}💻";
        assert_eq!(decode(reply("STOP", visible)), Ok(visible.to_owned()));
    }

    #[test]
    fn requires_an_unambiguous_bare_model_slug() {
        for name in ["gemini-2.5-flash", "Gemini_test-5.6-v2", "gemini-flash-latest"] {
            let selection = ModelSelection::gemini(name.to_owned()).unwrap();
            assert_eq!(selection.provider(), ProviderId::GeminiGenerateContent);
            assert_eq!(selection.name(), name);
        }
        for forbidden in ["", "..", ".a", "a.", "-a", "a-", "a__b", "a..b", "models/gemini",
            "x/../../y", "x\\y", "x%2Fy", "x%2Ey", "x?key=y", "x#y", "x:name", "{model}",
            "gemini\u{ff0e}flash", "x y", "x\r\ny", "x\0y"]
        {
            assert_eq!(ModelSelection::gemini(forbidden.to_owned()), Err(ModelFailure::InvalidModel));
        }
        assert_eq!(ModelSelection::gemini("m".repeat(201)), Err(ModelFailure::InvalidModel));
    }

    #[test]
    fn rejects_cross_provider_grants_models_and_preflight_cancellations() {
        let runtime = GeminiGenerateContent::new();
        let model = ModelSelection::gemini("gemini-test".to_owned()).unwrap();
        let other_gemini = ModelSelection::gemini("gemini-other".to_owned()).unwrap();
        let claude = ModelSelection::anthropic("gemini-test".to_owned()).unwrap();
        let timeout = Duration::from_secs(1);
        let key = ApiKey::new("synthetic-gemini-key".to_owned()).unwrap();
        let cancellation = Cancellation::default();
        for wrong in [other_gemini, claude.clone()] {
            let approval = NetworkConsent::from_user_approval(&wrong);
            let request = GenerationRequest { selection: &model, prompt: "한글", consent: Some(&approval) };
            assert_eq!(
                runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
                ModelFailure::ConsentRequired
            );
        }
        let approval = NetworkConsent::from_user_approval(&claude);
        let wrong_provider = GenerationRequest { selection: &claude, prompt: "한글", consent: Some(&approval) };
        assert_eq!(
            runtime.generate(wrong_provider, &key, &cancellation, timeout).unwrap_err(),
            ModelFailure::InvalidModel
        );
        let approval = NetworkConsent::from_user_approval(&model);
        let request = GenerationRequest { selection: &model, prompt: "한글", consent: Some(&approval) };
        cancellation.cancel();
        assert_eq!(
            runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
            ModelFailure::Cancelled
        );
    }

    #[test]
    fn returns_only_complete_model_text_and_types_filtered_or_empty_results() {
        let response = |finish: &str, parts: Value| json!({
            "candidates": [{
                "finishReason": finish,
                "content": { "role": "model", "parts": parts },
            }],
        }).to_string();
        let complete = response("STOP", json!([
            {"thought":true, "text":"inner scratch", "thoughtSignature":"opaque"},
            {"text":"한글 "}, {"text":"응답"},
        ]));
        assert_eq!(decode_text(complete.as_bytes()), Ok("한글 응답".to_owned()));
        assert_eq!(decode_text(br#"{"promptFeedback":{"blockReason":"SAFETY"}}"#),
            Err(ModelFailure::Refused));
        assert_eq!(decode_text(br#"{"candidates":[]}"#), Err(ModelFailure::EmptyResponse));
        for (finish, error) in [
            ("MAX_TOKENS", ModelFailure::Incomplete),
            ("CONTINUATION", ModelFailure::Incomplete),
            ("SAFETY", ModelFailure::Refused),
            ("RECITATION", ModelFailure::Refused),
            ("ESCALATION", ModelFailure::Refused),
            ("OTHER", ModelFailure::InvalidResponse),
            ("UNEXPECTED_TOOL_CALL", ModelFailure::InvalidResponse),
        ] {
            let partial = response(finish, json!([{"text":"partial"}]));
            assert_eq!(decode_text(partial.as_bytes()), Err(error));
        }
        for parts in [json!([]), json!([{"text":" "}]), json!([{"thought":true,"text":"inner"}])] {
            assert_eq!(decode_text(response("STOP", parts).as_bytes()), Err(ModelFailure::EmptyResponse));
        }
        for parts in [
            json!([{"thought":true, "functionCall":{"name":"edit_document"}}]),
            json!([{"text":"text", "inlineData":{"data":"other modality"}}])]
        {
            assert_eq!(decode_text(response("STOP", parts).as_bytes()), Err(ModelFailure::InvalidResponse));
        }
        assert_eq!(decode_text(br#"{"candidates":[{},{}]}"#), Err(ModelFailure::InvalidResponse));
    }
}
