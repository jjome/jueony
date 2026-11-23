use std::time::Duration;

use serde_json::{Value, json};

use super::{
    ApiKey, Cancellation, GenerationOutcome, GenerationRequest, ModelFailure, ModelReferenceData, ProviderId,
    ProviderPort, RequestBudget,
    winhttp::{Endpoint, post_json},
};

const MAX_OUTPUT_TOKENS: u32 = 2048;

pub struct OpenAiResponses {
    endpoint: Endpoint,
}

impl OpenAiResponses {
    pub fn new() -> Self {
        Self { endpoint: Endpoint::Official(ProviderId::OpenAiResponses) }
    }

    #[cfg(all(test, feature = "model-loopback-tests"))]
    pub(super) fn loopback(port: u16) -> Self {
        Self { endpoint: Endpoint::Loopback(ProviderId::OpenAiResponses, port) }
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

impl OpenAiResponses {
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
        request.validate(ProviderId::OpenAiResponses)?;
        let input = match request.encode_references(references)? {
            None => json!(request.prompt),
            Some(data) => json!([{
                "type": "message",
                "role": "user",
                "content": [
                    { "type": "input_text", "text": request.prompt },
                    { "type": "input_text", "text": data },
                ],
            }]),
        };
        let payload = serde_json::to_vec(&json!({
            "model": request.selection.name(),
            "input": input,
            "store": false,
            "stream": false,
            "max_output_tokens": MAX_OUTPUT_TOKENS,
        })).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_json(self.endpoint, request.selection, key, payload, &budget)?;
        let text = decode_text(&response)?;
        budget.remaining()?;
        Ok(GenerationOutcome { selection: request.selection.clone(), text })
    }
}

fn decode_text(bytes: &[u8]) -> Result<String, ModelFailure> {
    let response: Value = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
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
    if text.trim().is_empty() {
        return Err(ModelFailure::InvalidResponse);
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
        }).to_string();
        assert_eq!(decode_text(response.as_bytes()).unwrap(), "한글 응답");
        assert_eq!(decode_text(br#"{"status":"incomplete"}"#), Err(ModelFailure::Incomplete));
        assert_eq!(decode_text(br#"{"status":"completed","output":[{"type":"function_call"}]}"#),
            Err(ModelFailure::InvalidResponse));
    }
}
