use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use super::{OpenAiResponses, request_payload};
use crate::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ProviderId, RequestBudget,
    winhttp::post_tool_json,
};

const TOOL: &str = "add_body_bookmark";
pub const OPENAI_BOOKMARK_MODEL: &str = "gpt-4.1-mini";

#[derive(Deserialize)]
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
    #[serde(rename = "id")]
    _id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BookmarkArguments {
    slot: usize,
    name: String,
}

impl OpenAiResponses {
    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_bookmark_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        Self::loopback(port).generate_bookmark(request, key, cancellation, timeout)
    }

    pub fn generate_bookmark(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.generate_bookmark_name(request, key, cancellation, timeout, TOOL,
            "Propose one point bookmark name at the locally selected body caret.")
    }

    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    pub fn generate_bookmark_rename_loopback(
        port: u16, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        Self::loopback(port).generate_bookmark_name(request, key, cancellation, timeout, "rename_body_bookmark",
            "Propose one new name for the existing point bookmark selected locally.")
    }

    fn generate_bookmark_name(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        tool: &str, description: &str,
    ) -> Result<String, ModelFailure> {
        let budget = RequestBudget::new(cancellation, timeout)?;
        budget.remaining()?;
        request.validate(ProviderId::OpenAiResponses)?;
        if request.selection.name() != OPENAI_BOOKMARK_MODEL {
            return Err(ModelFailure::InvalidModel);
        }
        let mut payload = request_payload(&request, json!(request.prompt));
        payload["tools"] = json!([{
            "type": "function", "name": tool, "strict": true,
            "description": description,
            "parameters": {
                "type": "object",
                "properties": {"slot":{"type":"integer","enum":[0]}, "name":{"type":"string"}},
                "required": ["slot", "name"],
                "additionalProperties": false
            }
        }]);
        payload["tool_choice"] = json!({"type":"function","name":tool});
        payload["parallel_tool_calls"] = json!(false);
        let bytes = serde_json::to_vec(&payload).map_err(|_| ModelFailure::InvalidPrompt)?;
        let response = post_tool_json(
            self.endpoint, request.selection, key, bytes, &budget,
        )?;
        budget.remaining()?;
        decode_bookmark(&response, tool)
    }
}

fn decode_bookmark(bytes: &[u8], tool: &str) -> Result<String, ModelFailure> {
    let response: BookmarkResponse = serde_json::from_slice(bytes).map_err(|_| ModelFailure::InvalidResponse)?;
    complete(&response.status)?;
    let [item] = response.output.as_slice() else { return Err(ModelFailure::InvalidResponse) };
    if item.kind != "function_call" || item.name != tool || item.call_id.is_empty() || item.call_id.len() > 128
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
