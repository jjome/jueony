//! R09 over real WinHTTP to 127.0.0.1: keys from DPAPI slots reach only their own
//! adapter's header, tool requests stay on the approved route, and refused requests never connect.
use super::*;
use crate::model_runtime::model_credentials::CredentialStore;
use zeroize::Zeroizing;

const PROMPT: &str = "합성 경계 요청";

/// The request path of the route the user approved, as WinHTTP sends it.
fn approved_path(model: &ModelSelection) -> String {
    let destination = model.destination();
    let after_scheme = &destination[destination.find("://").unwrap() + 3..];
    after_scheme[after_scheme.find('/').unwrap()..].to_owned()
}

fn success_reply(provider: ProviderId, text: &str) -> String {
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

