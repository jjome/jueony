use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use super::{OpenAiResponses, request_payload};
use crate::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ProviderId, RequestBudget,
    winhttp::{Endpoint, post_tool_json},
};

const TOOL: &str = "add_body_bookmark";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BookmarkResponse {
    status: String,
    output: Vec<BookmarkOutput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BookmarkOutput {
    #[serde(rename = "type")]
    kind: String,
    status: String,
    name: String,
    call_id: String,
    arguments: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BookmarkArguments {
    slot: usize,
    name: String,
}

impl OpenAiResponses {
    /// Synthetic transport entry point. It can only construct a loopback endpoint.
    pub fn generate_bookmark_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::OpenAiResponses)?;
        let mut payload = request_payload(&request, json!(request.prompt));
        payload["tools"] = json!([{
            "type": "function", "name": TOOL, "strict": true,
            "description": "Propose one point bookmark name at the locally selected body caret.",
            "parameters": {
                "type": "object",
                "properties": {"slot":{"type":"integer","enum":[0]}, "name":{"type":"string"}},
                "required": ["slot", "name"],
                "additionalProperties": false
            }
        }]);
        payload["tool_choice"] = json!({"type":"function","name":TOOL});
        payload["parallel_tool_calls"] = json!(false);
        let bytes = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_tool_json(
            Endpoint::Loopback(ProviderId::OpenAiResponses, port), request.selection, key, bytes, &budget,
        )?;
        budget.remaining()?;
        decode_bookmark(&response)
    }
}

fn decode_bookmark(bytes: &[u8]) -> Result<String, ModelFailure> {
    let response: BookmarkResponse = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    complete(&response.status)?;
    let [item] = response.output.as_slice() else { return Err(ModelFailure::InvalidResponse) };
    if item.kind != "function_call" || item.name != TOOL || item.call_id.is_empty() || item.call_id.len() > 128
        || !item.call_id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
    {
        return Err(ModelFailure::InvalidResponse);
    }
    complete(&item.status)?;
    let BookmarkArguments { slot: 0, name } = serde_json::from_str(&item.arguments)
        .map_err(|_| ModelFailure::InvalidResponse)?
    else { return Err(ModelFailure::InvalidResponse) };
    Ok(name)
}

fn complete(status: &str) -> Result<(), ModelFailure> {
    match status {
        "completed" => Ok(()),
        "incomplete" | "queued" | "in_progress" => Err(ModelFailure::Incomplete),
        _ => Err(ModelFailure::InvalidResponse),
    }
}
