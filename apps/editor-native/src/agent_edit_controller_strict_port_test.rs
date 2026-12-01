//! A strict tool port for Agent tests that need no network or desktop: it
//! records each call and replies from a script. The model contracts still own
//! the prompt, consent, tool name, schema and argument checks.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort,
};

#[derive(Default)]
pub(crate) struct ScriptedStrictPort {
    /// Prompt, tool name and parameter schema of each call that reached the port.
    pub(crate) calls: Mutex<Vec<(String, String, serde_json::Value)>>,
    pub(crate) replies: Mutex<VecDeque<Result<String, ModelFailure>>>,
}

impl StrictToolPort for ScriptedStrictPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled());
        assert!(timeout > Duration::ZERO);
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        self.replies.lock().unwrap().pop_front().expect("unscripted strict tool call")
    }

    /// The script stands in for a tool-capable model, whichever model the test approved.
    fn supports_strict_tool(&self, _selection: &ModelSelection) -> bool {
        true
    }
}

/// Shares one scripted port with a turn port that owns its provider.
pub(crate) struct SharedScriptedPort(pub(crate) Arc<ScriptedStrictPort>);

impl StrictToolPort for SharedScriptedPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        self.0.call_strict_tool(request, references, tool, key, cancellation, timeout)
    }

    fn supports_strict_tool(&self, selection: &ModelSelection) -> bool {
        self.0.supports_strict_tool(selection)
    }
}

type SingleSlotContract =
    fn(&OpenAiResponses, GenerationRequest<'_>, &ApiKey, &Cancellation, Duration) -> Result<(), ModelFailure>;

/// Runs a fixed-prompt, single-slot edit contract over a scripted port.
/// `{"slot":0}` is the only accepted reply. A forged slot, an extra field and
/// another prompt are refused, and the last never reaches the port.
/// Returns the tool name and parameter schema the model was given.
pub(crate) fn single_slot_contract(contract: SingleSlotContract, prompt: &str) -> (String, serde_json::Value) {
    let port = Arc::new(ScriptedStrictPort::default());
    *port.replies.lock().unwrap() = [r#"{"slot":0}"#, r#"{"slot":1}"#, r#"{"slot":0,"extra":true}"#]
        .into_iter().map(|reply| Ok(reply.to_owned())).collect();
    let contracts = OpenAiResponses::over_strict_port(port.clone());
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let key = ApiKey::new("synthetic-key".into()).unwrap();
    let cancel = Cancellation::default();
    let timeout = Duration::from_secs(7);
    let request = |prompt| GenerationRequest { selection: &model, prompt, consent: Some(&consent) };
    assert_eq!(contract(&contracts, request(prompt), &key, &cancel, timeout), Ok(()));
    for _ in 0..2 {
        assert_eq!(contract(&contracts, request(prompt), &key, &cancel, timeout), Err(ModelFailure::InvalidResponse));
    }
    assert_eq!(contract(&contracts, request("다른 지시"), &key, &cancel, timeout), Err(ModelFailure::InvalidPrompt));
    let calls = std::mem::take(&mut *port.calls.lock().unwrap());
    assert_eq!(calls.len(), 3);
    let (_, tool, schema) = calls[0].clone();
    assert!(calls.iter().all(|(sent, name, _)| sent == prompt && *name == tool));
    assert_eq!(schema["properties"]["slot"]["enum"], serde_json::json!([0]));
    assert_eq!(schema["additionalProperties"], serde_json::json!(false));
    (tool, schema)
}
