use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    ApiKey, BodyToolArguments, BodyToolCall, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure,
    ModelReferenceData, ModelSelection, ProviderId, ProviderPort, REPLACE_BODY_TOOL, RequestBudget,
    winhttp::{Endpoint, MAX_RESPONSE_BYTES, post_json},
};

const MAX_OUTPUT_TOKENS: u32 = 2048;

#[derive(Deserialize)]
struct ToolResponse {
    status: ResponseStatus,
    result: Option<ToolResult>,
}

#[derive(Deserialize)]
struct ResponseStatus { code: String }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolResult {
    finish_reason: String,
    ai_filter: Option<Value>,
    message: Option<ToolMessage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolMessage { role: String, tool_calls: Vec<ToolCall> }

#[derive(Deserialize)]
struct ToolCall {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    function: ToolFunction,
}

#[derive(Deserialize)]
struct ToolFunction { name: String, arguments: BodyToolArguments }

/// Uses the first-party CLOVA Studio Chat Completions v3 API and its single Bearer key.
pub struct HyperClovaChatCompletions {
    endpoint: Endpoint,
}

impl HyperClovaChatCompletions {
    pub fn new() -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::HyperClovaChatCompletions) }
    }

    pub fn supports_body_tools(selection: &ModelSelection) -> bool {
        selection.provider() == ProviderId::HyperClovaChatCompletions && selection.name() == "HCX-005"
    }

    pub fn generate_body_tools(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<Vec<u8>, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::HyperClovaChatCompletions)?;
        if !Self::supports_body_tools(request.selection) {
            return Err(ModelFailure::InvalidModel);
        }
        let body = serde_json::to_vec(&json!({
            "messages":[{"role":"user","content":request.prompt}],
            "maxTokens":MAX_OUTPUT_TOKENS,
            "tools":[{"type":"function","function":{
                "name":REPLACE_BODY_TOOL,
                "description":"Propose replacement text for the user-selected body range. Local approval is required.",
                "parameters":{
                    "type":"object","properties":{"slot":{"type":"integer","enum":[0]},"replacement":{"type":"string"}},
                    "required":["slot","replacement"],"additionalProperties":false
                }
            }}],
            "toolChoice":{"type":"function","function":{"name":REPLACE_BODY_TOOL}}
        })).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(self.endpoint, request.selection, key, body, &budget)?;
        budget.remaining()?;
        Ok(response)
    }

    pub fn decode_body_tool_response(bytes: &[u8], cancellation: &Cancellation) -> Result<BodyToolCall, ModelFailure> {
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err(ModelFailure::ResponseTooLarge);
        }
        let response: ToolResponse = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
        check_status(&response.status.code)?;
        let result = response.result.ok_or(ModelFailure::InvalidResponse)?;
        if let Some(filters) = result.ai_filter {
            check_ai_filters(&filters)?;
        }
        match result.finish_reason.as_str() {
            "tool_calls" => {}
            "length" => return Err(ModelFailure::Incomplete),
            _ => return Err(ModelFailure::InvalidResponse),
        }
        let message = result.message.ok_or(ModelFailure::InvalidResponse)?;
        let [call] = <[ToolCall; 1]>::try_from(message.tool_calls).map_err(|_| ModelFailure::InvalidResponse)?;
        if message.role != "assistant" || call.kind != "function" || call.function.name != REPLACE_BODY_TOOL
            || call.function.arguments.slot != 0
        {
            return Err(ModelFailure::InvalidResponse);
        }
        if cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        Ok(BodyToolCall { call_id: call.id, slot: 0, replacement: call.function.arguments.replacement })
    }

    #[cfg(all(feature = "model-loopback-tests", any(test, feature = "native-isolated-desktop-tests")))]
    pub fn loopback(port: u16) -> Self {
        Self { endpoint: Endpoint::Loopback(ProviderId::HyperClovaChatCompletions, port) }
    }
}

impl Default for HyperClovaChatCompletions {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderPort for HyperClovaChatCompletions {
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

impl HyperClovaChatCompletions {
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
        request.validate(ProviderId::HyperClovaChatCompletions)?;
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
    let content = request.user_message_content(references)?;
    let mut payload = json!({
        "messages": [{ "role": "user", "content": content }],
        "includeAiFilters": true,
    });
    match request.selection.name() {
        "HCX-005" | "HCX-DASH-002" => payload["maxTokens"] = MAX_OUTPUT_TOKENS.into(),
        "HCX-007" => {
            payload["maxCompletionTokens"] = MAX_OUTPUT_TOKENS.into();
            payload["thinking"] = json!({ "effort": "none" });
        }
        _ => return Err(ModelFailure::InvalidModel),
    }
    Ok(payload)
}

fn decode_text(bytes: &[u8]) -> Result<String, ModelFailure> {
    if bytes.is_empty() {
        return Err(ModelFailure::EmptyResponse);
    }
    let response: Value = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    let code = response["status"]["code"].as_str().ok_or(ModelFailure::InvalidResponse)?;
    check_status(code)?;
    let result = &response["result"];
    if let Some(filters) = result.get("aiFilter") {
        check_ai_filters(filters)?;
    }
    match result["finishReason"].as_str() {
        Some("stop") => {}
        Some("length") => return Err(ModelFailure::Incomplete),
        _ => return Err(ModelFailure::InvalidResponse),
    }
    let message = &result["message"];
    if message["role"] != "assistant"
        || !matches!(&message["toolCalls"], Value::Null)
            && !message["toolCalls"].as_array().is_some_and(Vec::is_empty)
    {
        return Err(ModelFailure::InvalidResponse);
    }
    let text = message["content"].as_str().ok_or(ModelFailure::InvalidResponse)?;
    if super::is_blank_model_text(text) {
        return Err(ModelFailure::EmptyResponse);
    }
    Ok(text.to_owned())
}

fn check_status(code: &str) -> Result<(), ModelFailure> {
    if code.len() != 5 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ModelFailure::InvalidResponse);
    }
    let code: u32 = code.parse().map_err(|_| ModelFailure::InvalidResponse)?;
    match code {
        20000 => Ok(()),
        20400 => Err(ModelFailure::EmptyResponse),
        40003 | 40004 => Err(ModelFailure::InvalidPrompt),
        40080 | 40082 | 40084 => Err(ModelFailure::InvalidModel),
        40100..=40199 | 40300..=40399 => Err(ModelFailure::Authentication),
        42900..=42999 => Err(ModelFailure::RateLimited),
        code => Err(ModelFailure::ProviderStatus(code)),
    }
}

fn check_ai_filters(filters: &Value) -> Result<(), ModelFailure> {
    let filters = filters.as_array().ok_or(ModelFailure::InvalidResponse)?;
    for filter in filters {
        match (filter["result"].as_str(), filter["score"].as_str()) {
            (Some("OK"), Some("0")) => return Err(ModelFailure::Refused),
            (Some("OK"), Some("1" | "2")) => {}
            _ => return Err(ModelFailure::InvalidResponse),
        }
    }
    Ok(())
}

#[cfg(test)]
mod preflight_tests {
    use super::*;
    use crate::model_runtime::{ModelSelection, NetworkConsent};

    #[test]
    fn accepts_only_documented_v3_built_in_models() {
        for name in ["HCX-005", "HCX-007", "HCX-DASH-002"] {
            let model = ModelSelection::hyperclova(name.to_owned()).unwrap();
            assert_eq!(model.name(), name);
            assert_eq!(model.provider(), ProviderId::HyperClovaChatCompletions);
            assert_eq!(model.destination(), format!("https://clovastudio.stream.ntruss.com/v3/chat-completions/{name}"));
        }
        for name in ["hcx-005", "HCX-003", "HCX-007 ", "testapp/HCX-007", "HCX-005?key=x", "HCX%2D005"] {
            assert_eq!(ModelSelection::hyperclova(name.to_owned()), Err(ModelFailure::InvalidModel));
        }
    }

    #[test]
    fn preflight_rejects_legacy_or_different_model_grants_and_cancelled_calls() {
        let runtime = HyperClovaChatCompletions::new();
        let selected = ModelSelection::hyperclova("HCX-007".to_owned()).unwrap();
        let other = ModelSelection::hyperclova("HCX-005".to_owned()).unwrap();
        let same_name = ModelSelection::openai("HCX-007".to_owned()).unwrap();
        let timeout = Duration::from_secs(1);
        let key = ApiKey::new("nv-synthetic-credential".to_owned()).unwrap();
        let cancellation = Cancellation::default();
        for wrong in [other, same_name.clone()] {
            let grant = NetworkConsent::from_user_approval(&wrong);
            let request = GenerationRequest { selection: &selected, prompt: "한글", consent: Some(&grant) };
            assert_eq!(
                runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
                ModelFailure::ConsentRequired
            );
        }
        let grant = NetworkConsent::from_user_approval(&same_name);
        let request = GenerationRequest { selection: &same_name, prompt: "한글", consent: Some(&grant) };
        assert_eq!(
            runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
            ModelFailure::InvalidModel
        );
        let grant = NetworkConsent::from_user_approval(&selected);
        let request = GenerationRequest { selection: &selected, prompt: "한글", consent: Some(&grant) };
        cancellation.cancel();
        assert_eq!(
            runtime.generate(request, &key, &cancellation, timeout).unwrap_err(),
            ModelFailure::Cancelled
        );
    }

    #[test]
    fn returns_only_complete_text_and_distinguishes_status_filters_and_tools() {
        let response = |finish: &str, text: &str, filters: Value| json!({
            "status": { "code": "20000" },
            "result": {
                "finishReason": finish,
                "message": { "role": "assistant", "content": text },
                "aiFilter": filters,
            },
        }).to_string();
        let safe_filters = json!([{"result":"OK","score":"2"}]);
        let visible = "한글 응답 👩\u{200d}💻";
        let invisible = " \u{200b}\u{2060}\u{feff}";
        let complete = response("stop", visible, safe_filters.clone());
        assert_eq!(decode_text(complete.as_bytes()), Ok(visible.to_owned()));
        let unsafe_filter = json!([{"result":"OK","score":"0"}]);
        for (data, failure) in [
            (response("length", invisible, safe_filters.clone()), ModelFailure::Incomplete),
            (response("tool_calls", "tool", safe_filters.clone()), ModelFailure::InvalidResponse),
            (response("stop", invisible, unsafe_filter), ModelFailure::Refused),
            (response("stop", "unverified", json!([{"result":"ERROR","score":"-1"}])),
                ModelFailure::InvalidResponse),
            (response("stop", " ", safe_filters), ModelFailure::EmptyResponse),
            (response("stop", invisible, json!([])), ModelFailure::EmptyResponse),
        ] {
            assert_eq!(decode_text(data.as_bytes()), Err(failure));
        }
        let tool_in_stop = br#"{"status":{"code":"20000"},"result":{"finishReason":"stop","message":{"role":"assistant","content":"x","toolCalls":[{}]}}}"#;
        assert_eq!(decode_text(tool_in_stop), Err(ModelFailure::InvalidResponse));
        for (code, expected) in [
            ("20400", ModelFailure::EmptyResponse),
            ("40003", ModelFailure::InvalidPrompt),
            ("40084", ModelFailure::InvalidModel),
            ("40104", ModelFailure::Authentication),
            ("42901", ModelFailure::RateLimited),
            ("50000", ModelFailure::ProviderStatus(50000)),
            ("untrusted data", ModelFailure::InvalidResponse),
        ] {
            let data = json!({"status":{"code":code,"message":"sensitive provider echo"}}).to_string();
            let failure = decode_text(data.as_bytes()).unwrap_err();
            assert_eq!(failure, expected);
            assert!(!format!("{failure:?} {failure}").contains("sensitive provider echo"));
        }
    }
}
