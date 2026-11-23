use std::time::Duration;

use serde_json::{Value, json};

use super::{
    ApiKey, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ModelReferenceData, ProviderId,
    ProviderPort, RequestBudget, winhttp::{Endpoint, post_json},
};

const MAX_OUTPUT_TOKENS: u32 = 2048;

pub struct GeminiGenerateContent {
    endpoint: Endpoint,
}

impl GeminiGenerateContent {
    pub fn new() -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::GeminiGenerateContent) }
    }

    #[cfg(all(test, feature = "model-loopback-tests"))]
    pub(super) fn loopback(port: u16) -> Self {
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
        let mut parts = vec![json!({ "text": request.prompt })];
        if let Some(data) = request.encode_references(references)? {
            parts.push(json!({ "text": data }));
        }
        let payload = serde_json::to_vec(&json!({
            "contents": [{ "role": "user", "parts": parts }],
            "generationConfig": { "candidateCount": 1, "maxOutputTokens": MAX_OUTPUT_TOKENS },
        })).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(self.endpoint, request.selection, key, payload, &budget)?;
        let text = decode_text(&response)?;
        budget.remaining()?;
        Ok(GenerationOutcome { selection: request.selection.clone(), text })
    }
}

fn decode_text(bytes: &[u8]) -> Result<String, ModelFailure> {
    let response: Value = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    if let Some(feedback) = response.get("promptFeedback") {
        let feedback = feedback.as_object().ok_or(ModelFailure::InvalidResponse)?;
        if let Some(reason) = feedback.get("blockReason") {
            match reason.as_str() {
                Some("BLOCK_REASON_UNSPECIFIED") => {}
                Some(reason) if !reason.is_empty() => return Err(ModelFailure::Refused),
                _ => return Err(ModelFailure::InvalidResponse),
            }
        }
    }
    let candidates = response["candidates"].as_array().ok_or(ModelFailure::InvalidResponse)?;
    let candidate = match candidates.as_slice() {
        [candidate] => candidate,
        [] => return Err(ModelFailure::EmptyResponse),
        _ => return Err(ModelFailure::InvalidResponse),
    };
    match candidate["finishReason"].as_str() {
        Some("STOP") => {}
        Some("MAX_TOKENS" | "CONTINUATION") => return Err(ModelFailure::Incomplete),
        Some("SAFETY" | "RECITATION" | "LANGUAGE" | "BLOCKLIST" | "PROHIBITED_CONTENT"
            | "SPII" | "IMAGE_SAFETY" | "IMAGE_PROHIBITED_CONTENT" | "IMAGE_RECITATION"
            | "ESCALATION" | "PUP_LIMITED_DISABLED") => return Err(ModelFailure::Refused),
        _ => return Err(ModelFailure::InvalidResponse),
    }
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
    if text.trim().is_empty() {
        return Err(ModelFailure::EmptyResponse);
    }
    Ok(text)
}

#[cfg(test)]
mod preflight_tests {
    use super::*;
    use crate::model_runtime::{ModelSelection, NetworkConsent};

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
