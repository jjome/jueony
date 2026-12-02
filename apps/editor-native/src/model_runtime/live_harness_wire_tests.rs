//! N025–N028 local half: the real-account harness's request ID capture and failure classes,
//! checked over WinHTTP to 127.0.0.1 with the same adapters and observation hooks. A real
//! account and the institution network remain the other half (`tests/live_provider_accounts.rs`).
use super::*;
use super::provider_boundary_wire_tests::success_reply;
use crate::model_runtime::{
    GenerationOutcome,
    institutional_policy::{InstitutionalPolicy, PolicyError, UploadClass},
    live_diagnostics::{FailureClass, ResponseObservation, classify_observed, observe_responses, take_response_observation},
};

const PROMPT: &str = "합성 실계정 하네스 요청";

/// Runs one loopback request with the harness capture switched on, as a live run does.
fn observed(
    port: u16, model: &ModelSelection, timeout: Duration,
) -> (Result<GenerationOutcome, ModelFailure>, Option<ResponseObservation>) {
    observe_responses(true);
    let result = generate(port, model, PROMPT, &Cancellation::default(), timeout);
    let observation = take_response_observation();
    observe_responses(false);
    (result, observation)
}

/// What a live run records for one provider: request IDs on success and failure, the body
/// identifier, the account failure classes and a blocked network.
fn records_request_ids_and_classifies_failures(
    model: ModelSelection, header: &'static str, body_id: Option<(&'static str, &'static str)>,
) {
    let provider = model.provider();
    let mut body: Value = serde_json::from_str(&success_reply(provider, "확인")).unwrap();
    if let Some((field, value)) = body_id {
        body[field] = json!(value);
    }
    let (port, server) = mock(move |_, mut stream| {
        reply(&mut stream, "200 OK", &format!("{header}: req-synthetic-200\r\n"), body.to_string().as_bytes()).unwrap();
    });
    let (result, observation) = observed(port, &model, TIMEOUT);
    server.join().unwrap();
    assert_eq!(result.unwrap().text, "확인");
    let observation = observation.expect("the capture was on");
    assert_eq!(observation.http_status, Some(200));
    assert!(!observation.official_tls, "a loopback response cannot verify a live provider account");
    assert_eq!(observation.request_id.as_deref(), Some("req-synthetic-200"));
    assert_eq!(observation.request_id_header, Some(header));
    assert_eq!(observation.response_id.as_deref(), body_id.map(|(_, value)| value));
    assert_eq!(observation.provider_code, None);

    for (status, code, class) in [
        ("401 Unauthorized", 401, FailureClass::AuthenticationFailed),
        ("403 Forbidden", 403, FailureClass::PermissionDenied),
        ("404 Not Found", 404, FailureClass::ModelNotFound),
        ("429 Too Many Requests", 429, FailureClass::QuotaExceeded),
        ("503 Service Unavailable", 503, FailureClass::ProviderUnavailable),
    ] {
        let (port, server) = mock(move |_, mut stream| {
            reply(&mut stream, status, &format!("{header}: req-synthetic-{code}\r\n"), b"{}").unwrap();
        });
        let (result, observation) = observed(port, &model, TIMEOUT);
        server.join().unwrap();
        let failure = result.unwrap_err();
        let observation = observation.expect("a failed reply is observed too");
        assert_eq!(observation.http_status, Some(code));
        assert_eq!(observation.request_id, Some(format!("req-synthetic-{code}")));
        assert_eq!(classify_observed(failure, Some(&observation)), class, "{status}");
    }

    // A closed port stands for a blocked route: nothing answers and nothing is observed.
    let closed = listener().local_addr().unwrap().port();
    let (result, observation) = observed(closed, &model, Duration::from_secs(20));
    let failure = result.unwrap_err();
    assert!(matches!(failure, ModelFailure::Transport(_)), "{failure:?}");
    assert!(observation.is_none());
    assert_eq!(classify_observed(failure, None), FailureClass::NetworkBlocked);

    // Direct adapter callers do not capture metadata unless they ask for it.
    let body = success_reply(provider, "확인");
    let (port, server) = mock(move |_, mut stream| {
        reply(&mut stream, "200 OK", &format!("{header}: req-synthetic-off\r\n"), body.as_bytes()).unwrap();
    });
    generate(port, &model, PROMPT, &Cancellation::default(), TIMEOUT).unwrap();
    server.join().unwrap();
    assert!(take_response_observation().is_none());
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n025_openai_harness_records_request_ids_and_classifies_failures_locally() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    records_request_ids_and_classifies_failures(selected("openai-synthetic"), "x-request-id", Some(("id", "resp_synthetic")));
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n026_claude_harness_records_request_ids_and_classifies_failures_locally() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    records_request_ids_and_classifies_failures(ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
        "request-id", Some(("id", "msg_synthetic")));
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n027_gemini_harness_records_request_ids_and_classifies_failures_locally() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    records_request_ids_and_classifies_failures(ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap(),
        "x-goog-request-id", Some(("responseId", "gemini-synthetic-response")));
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n028_hyperclova_harness_records_request_ids_and_classifies_failures_locally() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    records_request_ids_and_classifies_failures(ModelSelection::hyperclova("HCX-007".to_owned()).unwrap(),
        "x-ncp-clovastudio-request-id", None);
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n028_hyperclova_refusals_inside_a_successful_reply_keep_their_own_class() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let model = ModelSelection::hyperclova("HCX-007".to_owned()).unwrap();
    for (code, class) in [
        ("40100", FailureClass::AuthenticationFailed),
        ("40300", FailureClass::PermissionDenied),
        ("40084", FailureClass::ModelNotFound),
        ("42901", FailureClass::QuotaExceeded),
        ("50000", FailureClass::ProviderUnavailable),
    ] {
        let body = json!({"status":{"code":code,"message":"synthetic provider detail"}}).to_string();
        let (port, server) = mock(move |_, mut stream| {
            reply(&mut stream, "200 OK", &format!("x-ncp-clovastudio-request-id: req-hcx-{code}\r\n"), body.as_bytes()).unwrap();
        });
        let (result, observation) = observed(port, &model, TIMEOUT);
        server.join().unwrap();
        let failure = result.unwrap_err();
        let observation = observation.expect("the reply is observed");
        assert_eq!(observation.provider_code.as_deref(), Some(code));
        assert_eq!(observation.request_id, Some(format!("req-hcx-{code}")));
        assert_eq!(classify_observed(failure, Some(&observation)), class, "{code}");
        assert!(!format!("{failure} {failure:?}").contains("synthetic provider detail"));
    }
    assert_released();
}

#[test]
#[ignore = "requires Windows loopback access"]
fn n028_managed_route_answers_only_inside_the_policy_and_cancels_while_waiting() {
    let _gate = NETWORK_TEST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let approved = ModelSelection::hyperclova("HCX-007".to_owned()).unwrap();
    let policy = InstitutionalPolicy::read(json!({"version":1,"rules":[{"provider":"hyper_clova","model":"HCX-007",
        "destination":approved.destination(),"uploads":["prompt"]}]}).to_string().as_bytes()).unwrap();
    let consent = NetworkConsent::from_user_approval(&approved);
    let destination = approved.destination();

    // The approved model and address pass the policy and reach the adapter.
    let body = success_reply(ProviderId::HyperClovaChatCompletions, "기관 응답");
    let (port, server) = mock(move |request, mut stream| {
        assert_eq!(request.line, "POST /v3/chat-completions/HCX-007 HTTP/1.1");
        assert_eq!(request.authorization.as_deref(), Some("Bearer synthetic-local-test-secret"));
        reply(&mut stream, "200 OK", "x-ncp-clovastudio-request-id: req-institution\r\n", body.as_bytes()).unwrap();
    });
    let request = policy.authorize(&approved, &destination, &[UploadClass::Prompt], PROMPT, Some(&consent)).unwrap();
    observe_responses(true);
    let outcome = HyperClovaChatCompletions::loopback(port).generate(request, &key(), &Cancellation::default(), TIMEOUT);
    let observation = take_response_observation();
    observe_responses(false);
    server.join().unwrap();
    assert_eq!(outcome.unwrap().text, "기관 응답");
    assert_eq!(observation.and_then(|observed| observed.request_id).as_deref(), Some("req-institution"));

    // Models outside the policy and a body upload are refused before a request exists.
    for name in ["HCX-005", "HCX-DASH-002"] {
        let other = ModelSelection::hyperclova(name.to_owned()).unwrap();
        let other_consent = NetworkConsent::from_user_approval(&other);
        assert_eq!(policy.authorize(&other, &other.destination(), &[UploadClass::Prompt], PROMPT, Some(&other_consent)).err(),
            Some(PolicyError::DestinationDenied));
    }
    assert_eq!(policy.authorize(&approved, &destination, &[UploadClass::Prompt, UploadClass::SelectedBody], PROMPT, Some(&consent)).err(),
        Some(PolicyError::UploadDenied));

    // Cancelling a managed request while it waits closes the connection.
    let (port, server) = mock(|_, mut stream| assert_disconnected(&mut stream));
    let cancellation = Cancellation::default();
    let canceller = {
        let cancellation = cancellation.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            cancellation.cancel();
        })
    };
    let request = policy.authorize(&approved, &destination, &[UploadClass::Prompt], PROMPT, Some(&consent)).unwrap();
    let started = Instant::now();
    let result = HyperClovaChatCompletions::loopback(port).generate(request, &key(), &cancellation, TIMEOUT);
    canceller.join().unwrap();
    server.join().unwrap();
    assert_eq!(result.unwrap_err(), ModelFailure::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_released();
}
