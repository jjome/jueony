//! R09 and G131 over real WinHTTP to 127.0.0.1: keys from DPAPI slots reach only their own
//! adapter's header, tool requests stay on the approved route, and refused requests never connect.
use super::*;
use crate::model_runtime::{REPLACE_BODY_TOOL, model_credentials::CredentialStore};
use zeroize::Zeroizing;

const PROMPT: &str = "합성 경계 요청";

/// The request path of the route the user approved, as WinHTTP sends it.
fn approved_path(model: &ModelSelection) -> String {
    let destination = model.destination();
    let after_scheme = &destination[destination.find("://").unwrap() + 3..];
    after_scheme[after_scheme.find('/').unwrap()..].to_owned()
}

pub(super) fn success_reply(provider: ProviderId, text: &str) -> String {
    match provider {
        ProviderId::OpenAiResponses => completion(json!([{"type":"message","role":"assistant","status":"completed",
            "content":[{"type":"output_text","text":text}]}])),
        ProviderId::AnthropicMessages => json!({"type":"message","role":"assistant","stop_reason":"end_turn",
            "content":[{"type":"text","text":text}]}).to_string(),
        ProviderId::GeminiGenerateContent => json!({"candidates":[{"finishReason":"STOP",
            "content":{"role":"model","parts":[{"text":text}]}}]}).to_string(),
        ProviderId::HyperClovaChatCompletions => json!({"status":{"code":"20000"},"result":{"finishReason":"stop",
            "message":{"role":"assistant","content":text},"aiFilter":[{"result":"OK","score":"2"}]}}).to_string(),
        ProviderId::OpenAiCompatibleLoopback(_) => json!({"choices":[{"finish_reason":"stop",
            "message":{"role":"assistant","content":text}}]}).to_string(),
    }
}

fn slot_secret(provider: ProviderId) -> String {
    format!("synthetic-boundary-{}", match provider {
        ProviderId::OpenAiResponses => "openai",
        ProviderId::AnthropicMessages => "claude",
        ProviderId::GeminiGenerateContent => "gemini",
        ProviderId::HyperClovaChatCompletions => "clova",
        ProviderId::OpenAiCompatibleLoopback(_) => "local",
    })
}

fn tool_request(
    selection: &ModelSelection, port: u16, consent: Option<&NetworkConsent>, key: &ApiKey,
) -> Result<Vec<u8>, ModelFailure> {
    let request = GenerationRequest { selection, prompt: PROMPT, consent };
    let cancellation = Cancellation::default();
    match selection.provider() {
        ProviderId::OpenAiResponses => OpenAiResponses::loopback(port).generate_body_tools(request, key, &cancellation, TIMEOUT),
        ProviderId::AnthropicMessages => AnthropicMessages::loopback(port).generate_body_tools(request, key, &cancellation, TIMEOUT),
        ProviderId::GeminiGenerateContent => GeminiGenerateContent::loopback(port).generate_body_tools(request, key, &cancellation, TIMEOUT),
        ProviderId::HyperClovaChatCompletions => HyperClovaChatCompletions::loopback(port).generate_body_tools(request, key, &cancellation, TIMEOUT),
        ProviderId::OpenAiCompatibleLoopback(_) => unreachable!("the local adapter has no tool route"),
    }
}

/// The same provider with another model, for consent that does not cover the selection.
fn other_model(model: &ModelSelection) -> ModelSelection {
    match model.provider() {
        ProviderId::OpenAiResponses => ModelSelection::openai(format!("{}-other", model.name())),
        ProviderId::AnthropicMessages => ModelSelection::anthropic(format!("{}-other", model.name())),
        ProviderId::GeminiGenerateContent => ModelSelection::gemini(format!("{}-other", model.name())),
        ProviderId::HyperClovaChatCompletions => ModelSelection::hyperclova("HCX-007".to_owned()),
        ProviderId::OpenAiCompatibleLoopback(_) => unreachable!("not compared here"),
    }.unwrap()
}

#[test]
#[ignore = "requires Windows loopback access"]
fn r09_each_provider_adapter_sends_its_slot_key_and_reads_its_own_reply() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = tempfile::tempdir().unwrap();
    let store = CredentialStore::open(scratch.path()).unwrap();
    for model in test_models() {
        store.set(model.provider(), &ApiKey::new(slot_secret(model.provider())).unwrap()).unwrap();
    }
    for model in test_models() {
        let provider = model.provider();
        let secret = slot_secret(provider);
        let line = format!("POST {} HTTP/1.1", approved_path(&model));
        let body = success_reply(provider, "경계 응답");
        let (port, server) = mock(move |request, mut stream| {
            assert_eq!(request.line, line);
            match provider {
                ProviderId::OpenAiResponses | ProviderId::HyperClovaChatCompletions => {
                    assert_eq!(request.authorization, Some(format!("Bearer {secret}")));
                    assert!(request.anthropic_key.is_none() && request.google_key.is_none());
                }
                ProviderId::AnthropicMessages => {
                    assert_eq!(request.anthropic_key, Some(secret));
                    assert!(request.anthropic_version.is_some());
                    assert!(request.authorization.is_none() && request.google_key.is_none());
                }
                ProviderId::GeminiGenerateContent => {
                    assert_eq!(request.google_key, Some(secret));
                    assert!(request.authorization.is_none() && request.anthropic_key.is_none());
                    assert!(request.google_project.is_none());
                }
                ProviderId::OpenAiCompatibleLoopback(_) => unreachable!(),
            }
            assert!(!request.legacy_clova_auth);
            assert!(request.body.to_string().contains(PROMPT));
            reply(&mut stream, "200 OK", "", body.as_bytes()).unwrap();
        });
        let stored = store.get(provider).unwrap().expect("the provider slot holds its key");
        let consent = NetworkConsent::from_user_approval(&model);
        let request = GenerationRequest { selection: &model, prompt: PROMPT, consent: Some(&consent) };
        let outcome = test_provider(provider, port).generate(request, &stored, &Cancellation::default(), TIMEOUT).unwrap();
        server.join().unwrap();
        assert_eq!(outcome.selection, model);
        assert_eq!(outcome.text, "경계 응답");
    }

    // The local compatible adapter uses no slot and sends no credential.
    let body = success_reply(ProviderId::OpenAiCompatibleLoopback(std::num::NonZeroU16::MIN), "로컬 응답");
    let (port, server) = mock(move |request, mut stream| {
        assert_eq!(request.line, "POST /v1/chat/completions HTTP/1.1");
        assert!(request.authorization.is_none() && request.anthropic_key.is_none() && request.google_key.is_none());
        reply(&mut stream, "200 OK", "", body.as_bytes()).unwrap();
    });
    let local = ModelSelection::openai_compatible_loopback("synthetic-local".to_owned(), port.try_into().unwrap()).unwrap();
    let consent = NetworkConsent::from_user_approval(&local);
    let request = GenerationRequest { selection: &local, prompt: PROMPT, consent: Some(&consent) };
    let outcome = OpenAiCompatibleLoopback::generate(request, None, &Cancellation::default(), TIMEOUT).unwrap();
    server.join().unwrap();
    assert_eq!(outcome.text, "로컬 응답");
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn r09_adapters_refuse_another_providers_selection_and_misplaced_account_tokens() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let idle = listener();
    idle.set_nonblocking(true).unwrap();
    let idle_port = idle.local_addr().unwrap().port();
    let models = test_models();
    for (index, model) in models.iter().enumerate() {
        // Each adapter receives the next provider's selection with consent for that selection.
        let foreign = &models[(index + 1) % models.len()];
        let consent = NetworkConsent::from_user_approval(foreign);
        let request = GenerationRequest { selection: foreign, prompt: PROMPT, consent: Some(&consent) };
        assert_eq!(test_provider(model.provider(), idle_port).generate(request, &key(), &Cancellation::default(), TIMEOUT)
            .unwrap_err(), ModelFailure::InvalidModel);
    }
    let account = || ApiKey::google_account_bearer(Zeroizing::new("synthetic-boundary-account".to_owned()), "synthetic-quota").unwrap();
    for model in models.iter().filter(|model| model.provider() != ProviderId::GeminiGenerateContent) {
        let consent = NetworkConsent::from_user_approval(model);
        let request = GenerationRequest { selection: model, prompt: PROMPT, consent: Some(&consent) };
        assert_eq!(test_provider(model.provider(), idle_port).generate(request, &account(), &Cancellation::default(), TIMEOUT)
            .unwrap_err(), ModelFailure::InvalidCredential);
    }
    assert!(matches!(idle.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));

    // Gemini sends a connected account as a bearer token with its quota project, never as an API key.
    let gemini = models.iter().find(|model| model.provider() == ProviderId::GeminiGenerateContent).unwrap().clone();
    let body = success_reply(ProviderId::GeminiGenerateContent, "계정 응답");
    let line = format!("POST {} HTTP/1.1", approved_path(&gemini));
    let (port, server) = mock(move |request, mut stream| {
        assert_eq!(request.line, line);
        assert_eq!(request.authorization.as_deref(), Some("Bearer synthetic-boundary-account"));
        assert_eq!(request.google_project.as_deref(), Some("synthetic-quota"));
        assert!(request.google_key.is_none() && request.anthropic_key.is_none());
        reply(&mut stream, "200 OK", "", body.as_bytes()).unwrap();
    });
    let consent = NetworkConsent::from_user_approval(&gemini);
    let request = GenerationRequest { selection: &gemini, prompt: PROMPT, consent: Some(&consent) };
    let outcome = test_provider(ProviderId::GeminiGenerateContent, port)
        .generate(request, &account(), &Cancellation::default(), TIMEOUT).unwrap();
    server.join().unwrap();
    assert_eq!(outcome.text, "계정 응답");
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn g131_tool_request_uses_the_slot_key_on_the_approved_route_only() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = tempfile::tempdir().unwrap();
    let store = CredentialStore::open(scratch.path()).unwrap();
    let provider = ProviderId::HyperClovaChatCompletions;
    store.set(provider, &ApiKey::new("synthetic-g131-clova-key".to_owned()).unwrap()).unwrap();
    let stored = store.get(provider).unwrap().unwrap();
    let model = ModelSelection::hyperclova("HCX-005".to_owned()).unwrap();
    assert!(HyperClovaChatCompletions::supports_body_tools(&model));
    let line = format!("POST {} HTTP/1.1", approved_path(&model));
    let (port, server) = mock(move |request, mut stream| {
        assert_eq!(request.line, line);
        assert_eq!(request.authorization.as_deref(), Some("Bearer synthetic-g131-clova-key"));
        assert!(request.google_key.is_none() && request.anthropic_key.is_none() && !request.legacy_clova_auth);
        let tools = request.body["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0]["function"]["name"], REPLACE_BODY_TOOL);
        assert_eq!(request.body["toolChoice"]["function"]["name"], REPLACE_BODY_TOOL);
        let body = json!({"status":{"code":"20000"},"result":{"finishReason":"tool_calls",
            "message":{"role":"assistant","toolCalls":[{"id":"synthetic-g131","type":"function",
                "function":{"name":REPLACE_BODY_TOOL,"arguments":{"slot":0,"replacement":"G131 교체"}}}]}}});
        reply(&mut stream, "200 OK", "", body.to_string().as_bytes()).unwrap();
    });
    let consent = NetworkConsent::from_user_approval(&model);
    let bytes = tool_request(&model, port, Some(&consent), &stored).unwrap();
    server.join().unwrap();
    let call = HyperClovaChatCompletions::decode_body_tool_response(&bytes, &Cancellation::default()).unwrap();
    assert_eq!((call.slot, call.replacement.as_str()), (0, "G131 교체"));
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn g131_tool_requests_never_reach_another_origin_or_an_unapproved_model() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let elsewhere = listener();
    elsewhere.set_nonblocking(true).unwrap();
    let elsewhere_port = elsewhere.local_addr().unwrap().port();
    for model in test_models() {
        // A redirect is returned as a status. The other origin is never contacted.
        for (status, code) in [("307 Temporary Redirect", 307), ("308 Permanent Redirect", 308)] {
            let (port, server) = mock(move |_, mut stream| {
                let header = format!("Location: http://127.0.0.1:{elsewhere_port}/elsewhere\r\n");
                reply(&mut stream, status, &header, b"").unwrap();
            });
            let consent = NetworkConsent::from_user_approval(&model);
            assert_eq!(tool_request(&model, port, Some(&consent), &key()).unwrap_err(), ModelFailure::HttpStatus(code));
            server.join().unwrap();
        }
        // Consent for another model, or none, stops the tool request before it connects.
        let other_consent = NetworkConsent::from_user_approval(&other_model(&model));
        for consent in [None, Some(&other_consent)] {
            assert_eq!(tool_request(&model, elsewhere_port, consent, &key()).unwrap_err(), ModelFailure::ConsentRequired);
        }
    }
    for name in ["HCX-007", "HCX-DASH-002"] {
        let unsupported = ModelSelection::hyperclova(name.to_owned()).unwrap();
        let consent = NetworkConsent::from_user_approval(&unsupported);
        assert_eq!(tool_request(&unsupported, elsewhere_port, Some(&consent), &key()).unwrap_err(), ModelFailure::InvalidModel);
    }
    assert!(matches!(elsewhere.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n024_chatgpt_account_streams_text_and_never_reaches_a_json_route() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let account = || ApiKey::chatgpt_account_bearer(Zeroizing::new("synthetic-plan-account".to_owned())).unwrap();
    let openai = selected("openai-synthetic");

    // A text request streams with the plan token as the bearer, and the completed response is read.
    let completed = json!({"type": "response.completed", "response": {"status": "completed", "output": [{
        "type": "message", "role": "assistant", "status": "completed",
        "content": [{"type": "output_text", "text": "요금제 응답"}]}]}});
    let events = format!(
        "data: {{\"type\":\"response.created\"}}\n\ndata: {{\"type\":\"response.output_text.delta\",\"delta\":\"요금제\"}}\n\ndata: {completed}\n\n"
    );
    let line = format!("POST {} HTTP/1.1", approved_path(&openai));
    let (port, server) = mock(move |request, mut stream| {
        assert_eq!(request.line, line);
        assert_eq!(request.authorization.as_deref(), Some("Bearer synthetic-plan-account"));
        assert_eq!(request.accept.as_deref(), Some("text/event-stream"));
        assert_eq!((request.body["stream"].clone(), request.body["store"].clone()), (json!(true), json!(false)));
        assert!(request.body.get("max_output_tokens").is_none() && request.body.get("tools").is_none());
        assert_eq!(request.body["input"][0]["content"][0]["text"], PROMPT);
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{events}",
            events.len()).unwrap();
    });
    let consent = NetworkConsent::from_user_approval(&openai);
    let request = GenerationRequest { selection: &openai, prompt: PROMPT, consent: Some(&consent) };
    let outcome = OpenAiResponses::loopback(port).generate(request, &account(), &Cancellation::default(), TIMEOUT).unwrap();
    server.join().unwrap();
    assert_eq!(outcome.text, "요금제 응답");

    // Tool requests and every other provider refuse the plan token before connecting.
    let idle = listener();
    idle.set_nonblocking(true).unwrap();
    let idle_port = idle.local_addr().unwrap().port();
    assert_eq!(tool_request(&openai, idle_port, Some(&consent), &account()).unwrap_err(), ModelFailure::AccountUnsupported);
    for model in test_models().iter().filter(|model| model.provider() != ProviderId::OpenAiResponses) {
        let consent = NetworkConsent::from_user_approval(model);
        let request = GenerationRequest { selection: model, prompt: PROMPT, consent: Some(&consent) };
        assert_eq!(test_provider(model.provider(), idle_port).generate(request, &account(), &Cancellation::default(), TIMEOUT)
            .unwrap_err(), ModelFailure::AccountUnsupported);
    }
    assert!(matches!(idle.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    assert_released();
}
