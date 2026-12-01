#![cfg(windows)]
//! NR-13 section layout model contracts over an injected strict tool port.
//!
//! Each contract sends one fixed prompt and one strict tool whose only argument is slot 0.
//! The chosen values never reach the port, and a request with another prompt or model, or a
//! reply with another slot or an extra field, is refused.

use std::{collections::VecDeque, sync::{Arc, Mutex}, time::Duration};

use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation, GenerationRequest, ModelFailure, ModelReferenceData, ModelSelection, NetworkConsent,
    OPENAI_BOOKMARK_MODEL, OpenAiResponses, StrictTool, StrictToolPort,
};

type Contract = fn(&OpenAiResponses, GenerationRequest<'_>, &ApiKey, &Cancellation, Duration) -> Result<(), ModelFailure>;

/// A thread-safe strict tool port that records each call and replies from a script.
#[derive(Default)]
struct ScriptedStrictPort {
    calls: Mutex<Vec<(String, String, serde_json::Value)>>,
    replies: Mutex<VecDeque<Result<String, ModelFailure>>>,
}

impl StrictToolPort for ScriptedStrictPort {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        _: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        assert!(references.is_none());
        assert!(request.consent.is_some_and(|consent| consent.permits(request.selection)));
        assert!(!cancellation.is_cancelled());
        assert!(timeout > Duration::ZERO && timeout <= Duration::from_secs(7));
        self.calls.lock().unwrap().push((request.prompt.to_owned(), tool.name.to_owned(), tool.parameters));
        self.replies.lock().unwrap().pop_front().expect("unscripted strict tool call")
    }
}

/// Checks one contract: its fixed prompt, its tool, its one-slot schema and its refusals.
fn check_contract(prompt: &str, tool: &str, contract: Contract) {
    let port = Arc::new(ScriptedStrictPort::default());
    let contracts = OpenAiResponses::over_strict_port(port.clone());
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.into()).unwrap();
    let consent = NetworkConsent::from_user_approval(&model);
    let key = ApiKey::new("synthetic-key".into()).unwrap();
    let cancel = Cancellation::default();
    let timeout = Duration::from_secs(7);
    let request = |prompt| GenerationRequest { selection: &model, prompt, consent: Some(&consent) };

    *port.replies.lock().unwrap() = [r#"{"slot":0}"#, r#"{"slot":1}"#, r#"{"slot":0,"section":1}"#, "{}"]
        .into_iter().map(|reply| Ok(reply.to_owned())).collect();
    assert_eq!(contract(&contracts, request(prompt), &key, &cancel, timeout), Ok(()), "{tool}");
    for _ in 0..3 {
        assert_eq!(contract(&contracts, request(prompt), &key, &cancel, timeout), Err(ModelFailure::InvalidResponse), "{tool}");
    }
    {
        let calls = port.calls.lock().unwrap();
        assert_eq!(calls.len(), 4, "{tool}");
        for (sent, name, parameters) in calls.iter() {
            assert_eq!((sent.as_str(), name.as_str()), (prompt, tool));
            assert_eq!(parameters["properties"], serde_json::json!({"slot":{"type":"integer","enum":[0]}}), "{tool}");
            assert_eq!(parameters["required"], serde_json::json!(["slot"]), "{tool}");
            assert_eq!(parameters["additionalProperties"], serde_json::json!(false), "{tool}");
        }
    }

    // Another prompt or another model never reaches the port.
    port.calls.lock().unwrap().clear();
    assert_eq!(contract(&contracts, request("다른 지시"), &key, &cancel, timeout), Err(ModelFailure::InvalidPrompt), "{tool}");
    let other = ModelSelection::openai("gpt-other".into()).unwrap();
    let other_consent = NetworkConsent::from_user_approval(&other);
    assert_eq!(contract(&contracts, GenerationRequest { selection: &other, prompt, consent: Some(&other_consent) },
        &key, &cancel, timeout), Err(ModelFailure::InvalidModel), "{tool}");
    assert!(port.calls.lock().unwrap().is_empty(), "{tool}");

    // A port failure reaches the caller unchanged.
    port.replies.lock().unwrap().push_back(Err(ModelFailure::HttpStatus(503)));
    assert_eq!(contract(&contracts, request(prompt), &key, &cancel, timeout), Err(ModelFailure::HttpStatus(503)), "{tool}");
    println!("{tool}: fixed prompt, one-slot schema, forged replies and other requests refused");
}

#[test]
fn g053_agent_page_border_contract_sends_only_the_fixed_prompt_and_slot() {
    check_contract(OpenAiResponses::SECTION_PAGE_BORDER_PROMPT, "set_section_page_border",
        OpenAiResponses::generate_section_page_border);
}

#[test]
fn g054_agent_gradient_contract_sends_only_the_fixed_prompt_and_slot() {
    check_contract(OpenAiResponses::SECTION_GRADIENT_PROMPT, "set_section_page_gradient",
        OpenAiResponses::generate_section_gradient);
}

#[test]
fn g056_agent_section_range_paper_contract_sends_only_the_fixed_prompt_and_slot() {
    check_contract(OpenAiResponses::SECTION_PAPER_RANGE_PROMPT, "set_section_paper_range",
        OpenAiResponses::generate_section_paper_range);
}

#[test]
fn g057_agent_master_position_contract_sends_only_the_fixed_prompt_and_slot() {
    check_contract(OpenAiResponses::MASTER_POSITION_PROMPT, "set_section_master_position",
        OpenAiResponses::generate_master_position);
}
