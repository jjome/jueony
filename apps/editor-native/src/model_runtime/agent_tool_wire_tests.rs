//! G131 on the agent request paths over real WinHTTP to 127.0.0.1: tool capability is checked
//! before a strict turn is built, every turn stays on its approved address, and a configured
//! institution policy is reread before each send.
use super::*;
use super::provider_boundary_wire_tests::success_reply;
use crate::{
    agent_context::{AGENT_STEP_TOOL, AGENT_STEP_TOOL_DESCRIPTION, step_tool_parameters},
    agent_ports::{AgentModelPort, ApprovedModel, LoopbackTurnPort, OwnedStrictTool, StrictTurnPort, TextTurnPort},
    model_runtime::{OPENAI_BOOKMARK_MODEL, institutional_policy::configured_policy_snapshot},
};
use std::sync::Arc;

const PAYLOAD: &str = "합성 단계 요청";

fn approve(selection: ModelSelection, keyed: bool) -> ApprovedModel {
    let consent = NetworkConsent::from_user_approval(&selection);
    ApprovedModel::new(selection, consent, keyed.then(|| Arc::new(key()))).unwrap()
}

fn step_tool() -> OwnedStrictTool {
    OwnedStrictTool {
        name: AGENT_STEP_TOOL.to_owned(), description: AGENT_STEP_TOOL_DESCRIPTION.to_owned(),
        parameters: step_tool_parameters(),
    }
}

fn idle() -> (TcpListener, u16) {
    let listener = listener();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

fn untouched(listener: &TcpListener) -> bool {
    matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
}

/// Writes an institution policy that lists one model address with the given upload classes.
fn write_policy(path: &std::path::Path, provider: &str, model: &ModelSelection, uploads: &[&str]) {
    std::fs::write(path, json!({"version":1,"rules":[{"provider":provider,"model":model.name(),
        "destination":model.destination(),"uploads":uploads}]}).to_string()).unwrap();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn g131_agent_strict_turn_refuses_models_without_tool_support_before_connecting() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (listener, port) = idle();
    for selection in [
        ModelSelection::openai("gpt-synthetic-text".to_owned()).unwrap(),
        ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
        ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap(),
        ModelSelection::hyperclova("HCX-005".to_owned()).unwrap(),
    ] {
        let turn = StrictTurnPort::new(OpenAiResponses::loopback(port), Arc::new(approve(selection.clone(), true)), step_tool());
        assert_eq!(turn.turn(PAYLOAD, &Cancellation::default(), TIMEOUT), Err(ModelFailure::InvalidModel), "{selection:?}");
    }
    assert!(untouched(&listener));
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn g131_agent_turns_reach_only_the_approved_route() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let model = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.to_owned()).unwrap();
    let (port, server) = mock(|request, mut stream| {
        assert_eq!(request.line, "POST /v1/responses HTTP/1.1");
        assert_eq!(request.authorization.as_deref(), Some("Bearer synthetic-local-test-secret"));
        assert_eq!(request.body["model"], OPENAI_BOOKMARK_MODEL);
        let tools = request.body["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!((tools[0]["name"].as_str(), tools[0]["strict"].as_bool()), (Some(AGENT_STEP_TOOL), Some(true)));
        assert_eq!(request.body["tool_choice"]["name"], AGENT_STEP_TOOL);
        assert_eq!(request.body["parallel_tool_calls"], false);
        let body = json!({"status":"completed","output":[{"type":"function_call","status":"completed",
            "name":AGENT_STEP_TOOL,"call_id":"call_g131","arguments":"{\"action\":\"complete\"}"}]});
        reply(&mut stream, "200 OK", "", body.to_string().as_bytes()).unwrap();
    });
    let strict = StrictTurnPort::new(OpenAiResponses::loopback(port), Arc::new(approve(model.clone(), true)), step_tool());
    assert_eq!(strict.turn(PAYLOAD, &Cancellation::default(), TIMEOUT), Ok(r#"{"action":"complete"}"#.to_owned()));
    server.join().unwrap();

    // A redirect from the approved route is a status, for strict and text turns alike.
    let (elsewhere, elsewhere_port) = idle();
    let gemini = ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap();
    for strict_turn in [true, false] {
        let (port, server) = mock(move |_, mut stream| {
            let header = format!("Location: http://127.0.0.1:{elsewhere_port}/elsewhere\r\n");
            reply(&mut stream, "307 Temporary Redirect", &header, b"").unwrap();
        });
        let result = if strict_turn {
            StrictTurnPort::new(OpenAiResponses::loopback(port), Arc::new(approve(model.clone(), true)), step_tool())
                .turn(PAYLOAD, &Cancellation::default(), TIMEOUT)
        } else {
            TextTurnPort::new(GeminiGenerateContent::loopback(port), Arc::new(approve(gemini.clone(), true)))
                .turn(PAYLOAD, &Cancellation::default(), TIMEOUT)
        };
        server.join().unwrap();
        assert_eq!(result, Err(ModelFailure::HttpStatus(307)));
    }
    assert!(untouched(&elsewhere));
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn g131_agent_turns_recheck_the_transmission_policy_before_every_send() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("policy.json");
    let model = ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap();
    let snapshot = || configured_policy_snapshot(Some(Some(path.clone().into_os_string()))).unwrap();
    let send = |run: &Arc<ApprovedModel>, text: &'static str| {
        let body = success_reply(ProviderId::AnthropicMessages, text);
        let (port, server) = mock(move |request, mut stream| {
            assert_eq!(request.line, "POST /v1/messages HTTP/1.1");
            reply(&mut stream, "200 OK", "", body.as_bytes()).unwrap();
        });
        let result = TextTurnPort::new(AnthropicMessages::loopback(port), Arc::clone(run))
            .turn(PAYLOAD, &Cancellation::default(), TIMEOUT);
        server.join().unwrap();
        result
    };
    let (listener, idle_port) = idle();
    let refused = |run: &Arc<ApprovedModel>| {
        TextTurnPort::new(AnthropicMessages::loopback(idle_port), Arc::clone(run)).turn(PAYLOAD, &Cancellation::default(), TIMEOUT)
    };

    // The reviewed policy lists this model's address for prompts and selected body text.
    write_policy(&path, "anthropic", &model, &["prompt", "selected_body"]);
    let reviewed = snapshot();
    assert!(reviewed.is_some());
    let run = Arc::new(approve(model.clone(), true).with_transmission_policy(reviewed, true));
    assert_eq!(send(&run, "첫 단계"), Ok("첫 단계".to_owned()));

    // Changed bytes stop the next turn of the same run before it connects.
    write_policy(&path, "anthropic", &model, &["prompt"]);
    assert_eq!(refused(&run), Err(ModelFailure::ConsentRequired));
    // Under the new bytes a run carrying body text is refused, and a prompt-only run is sent.
    let current = snapshot();
    let body_run = Arc::new(approve(model.clone(), true).with_transmission_policy(current.clone(), true));
    assert_eq!(refused(&body_run), Err(ModelFailure::ConsentRequired));
    let prompt_run = Arc::new(approve(model.clone(), true).with_transmission_policy(current.clone(), false));
    assert_eq!(send(&prompt_run, "요청만"), Ok("요청만".to_owned()));
    // A policy that lists another model's address admits no turn of this one.
    let other = ModelSelection::anthropic("claude-synthetic-other".to_owned()).unwrap();
    write_policy(&path, "anthropic", &other, &["prompt", "selected_body"]);
    let elsewhere_run = Arc::new(approve(model.clone(), true).with_transmission_policy(snapshot(), false));
    assert_eq!(refused(&elsewhere_run), Err(ModelFailure::ConsentRequired));
    // A removed policy file stops a run that was reviewed under it.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(refused(&prompt_run), Err(ModelFailure::ConsentRequired));
    assert!(untouched(&listener));

    // Without a configured policy the turn is sent as before.
    let open = Arc::new(approve(model, true).with_transmission_policy(None, true));
    assert_eq!(send(&open, "정책 없음"), Ok("정책 없음".to_owned()));
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn g131_agent_local_turns_stay_on_the_approved_loopback_port() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (other_listener, other_port) = idle();
    let body = success_reply(ProviderId::OpenAiCompatibleLoopback(std::num::NonZeroU16::MIN), "로컬 단계");
    let (port, server) = mock(move |request, mut stream| {
        assert_eq!(request.line, "POST /v1/chat/completions HTTP/1.1");
        assert!(request.authorization.is_none() && request.anthropic_key.is_none() && request.google_key.is_none());
        reply(&mut stream, "200 OK", "", body.as_bytes()).unwrap();
    });
    let local = |port: u16| ModelSelection::openai_compatible_loopback("synthetic-local".to_owned(), port.try_into().unwrap()).unwrap();
    let approved = local(port);
    let turn = LoopbackTurnPort::new(Arc::new(approve(approved.clone(), false))).unwrap();
    assert_eq!(turn.turn(PAYLOAD, &Cancellation::default(), TIMEOUT), Ok("로컬 단계".to_owned()));
    server.join().unwrap();

    // Consent names the port, so approval of one local port is not approval of another.
    assert!(matches!(ApprovedModel::new(local(other_port), NetworkConsent::from_user_approval(&approved), None),
        Err(ModelFailure::ConsentRequired)));
    // A hosted model never runs through the local port.
    let hosted = ModelSelection::openai(OPENAI_BOOKMARK_MODEL.to_owned()).unwrap();
    assert!(matches!(LoopbackTurnPort::new(Arc::new(approve(hosted, true))), Err(ModelFailure::InvalidModel)));
    // A configured institution policy has no rule for a local address, so local turns stop.
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("policy.json");
    let claude = ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap();
    write_policy(&path, "anthropic", &claude, &["prompt", "selected_body"]);
    let snapshot = configured_policy_snapshot(Some(Some(path.into_os_string()))).unwrap();
    let managed = Arc::new(approve(local(other_port), false).with_transmission_policy(snapshot, true));
    assert_eq!(LoopbackTurnPort::new(managed).unwrap().turn(PAYLOAD, &Cancellation::default(), TIMEOUT),
        Err(ModelFailure::ConsentRequired));
    assert!(untouched(&other_listener));
    assert_released();
}
