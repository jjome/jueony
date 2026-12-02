//! Opt-in checks against real provider accounts and networks (N024–N028).
//!
//! Every test is ignored by default and also returns at once unless `JUEONY_LIVE_ACCOUNT`
//! names its provider. This file holds no credential. Keys are read from the editor's DPAPI
//! folder for the current Windows account, and a Google account from its registration-bound
//! record. Results go to the JSON-lines file named by `JUEONY_LIVE_EVIDENCE`, with request
//! identifier digests and failure classes. Reply text and credentials stay out of these records.
//!
//! Run through `scripts/Invoke-NativeLiveProviderCheck.ps1`, which sets the variables, runs one
//! test at a time and checks the output for credential-shaped text.
#![cfg(windows)]

use std::{
    env,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::OnceLock,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use jueony_editor_native::model_runtime::{
    AnthropicMessages, ApiKey, Cancellation, GeminiGenerateContent, GenerationOutcome, GenerationRequest,
    HyperClovaChatCompletions, ModelFailure, ModelSelection, NetworkConsent, OpenAiResponses, ProviderId,
    ProviderPort,
    google_account::{
        ConnectionStatus, GoogleAccountError, GoogleDesktopRegistration, connection_status, refresh_account,
        revoke_account, stored_access, unix_now,
    },
    institutional_policy::{
        DispatchError, InstitutionalPolicy, InstitutionalRequest, POLICY_PATH_VARIABLE, PolicyError, UploadClass,
    },
    live_diagnostics::{
        FailureClass, ResponseObservation, classify_observed, observe_responses, take_response_observation,
        transport_reason,
    },
    model_credentials::{CredentialStore, google_account_store::GoogleAccountStore},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ACCOUNT_VARIABLE: &str = "JUEONY_LIVE_ACCOUNT";
const MODEL_VARIABLE: &str = "JUEONY_LIVE_MODEL";
const TOOL_MODEL_VARIABLE: &str = "JUEONY_LIVE_TOOL_MODEL";
const CREDENTIAL_VARIABLE: &str = "JUEONY_LIVE_CREDENTIAL";
const CREDENTIAL_DIRECTORY_VARIABLE: &str = "JUEONY_LIVE_CREDENTIAL_DIR";
const EVIDENCE_VARIABLE: &str = "JUEONY_LIVE_EVIDENCE";
const UNAUTHORIZED_MODEL_VARIABLE: &str = "JUEONY_LIVE_UNAUTHORIZED_MODEL";
const BLOCKED_PROBE_VARIABLE: &str = "JUEONY_LIVE_BLOCKED_PROBES";
const REVOKE_VARIABLE: &str = "JUEONY_LIVE_REVOKE";

const TIMEOUT: Duration = Duration::from_secs(60);
const CHECK_PROMPT: &str = "Jueony 실계정 연결 확인입니다. '확인'이라고만 답하세요.";
const LONG_PROMPT: &str = "1부터 400까지의 정수를 쉼표로 구분해 한 줄에 모두 적으세요.";
const TOOL_PROMPT: &str = "선택 본문 '회의는 3시에 시작합니다.'를 공문 문체로 바꾼 교체 문구를 슬롯 0에 제안하세요.";
/// Synthetic values. A provider must refuse them.
const INVALID_KEY: &str = "jueony-live-check-invalid-key-0000";
const MISSING_MODEL: &str = "jueony-live-check-missing-model";

struct Live {
    provider: ProviderId,
    label: &'static str,
    model: String,
}

fn provider_label(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::OpenAiResponses => "openai",
        ProviderId::AnthropicMessages => "claude",
        ProviderId::GeminiGenerateContent => "gemini",
        ProviderId::HyperClovaChatCompletions => "hyperclova",
        ProviderId::OpenAiCompatibleLoopback(_) => "loopback",
    }
}

/// The run settings, or `None` when this provider was not chosen for a live run.
fn live(provider: ProviderId) -> Option<Live> {
    let label = provider_label(provider);
    let Ok(wanted) = env::var(ACCOUNT_VARIABLE) else {
        eprintln!("skipped: {ACCOUNT_VARIABLE} is not set");
        return None;
    };
    if !wanted.eq_ignore_ascii_case(label) {
        eprintln!("skipped: {ACCOUNT_VARIABLE} names another provider");
        return None;
    }
    assert!(env::var_os(EVIDENCE_VARIABLE).is_some(), "{EVIDENCE_VARIABLE} must name the evidence file");
    let model = env::var(MODEL_VARIABLE).unwrap_or_else(|_| panic!("{MODEL_VARIABLE} must name the exact model ID"));
    Some(Live { provider, label, model })
}

fn select(provider: ProviderId, name: &str) -> ModelSelection {
    let name = name.to_owned();
    match provider {
        ProviderId::OpenAiResponses => ModelSelection::openai(name),
        ProviderId::AnthropicMessages => ModelSelection::anthropic(name),
        ProviderId::GeminiGenerateContent => ModelSelection::gemini(name),
        ProviderId::HyperClovaChatCompletions => ModelSelection::hyperclova(name),
        ProviderId::OpenAiCompatibleLoopback(_) => unreachable!("not a live provider"),
    }.expect("the model ID is accepted by the editor")
}

fn adapter(provider: ProviderId) -> Box<dyn ProviderPort> {
    match provider {
        ProviderId::OpenAiResponses => Box::new(OpenAiResponses::new()),
        ProviderId::AnthropicMessages => Box::new(AnthropicMessages::new()),
        ProviderId::GeminiGenerateContent => Box::new(GeminiGenerateContent::new()),
        ProviderId::HyperClovaChatCompletions => Box::new(HyperClovaChatCompletions::new()),
        ProviderId::OpenAiCompatibleLoopback(_) => unreachable!("not a live provider"),
    }
}

fn credential_directory() -> PathBuf {
    if let Some(directory) = env::var_os(CREDENTIAL_DIRECTORY_VARIABLE) {
        return PathBuf::from(directory);
    }
    let local = env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA names the profile folder");
    PathBuf::from(local).join("Jueony").join("ModelCredentials")
}

fn uses_google_account() -> bool {
    env::var(CREDENTIAL_VARIABLE).is_ok_and(|kind| kind == "google-account")
}

fn google_registration() -> GoogleDesktopRegistration {
    GoogleDesktopRegistration::configured().expect("the desktop registration file is readable")
        .expect("JUEONY_GOOGLE_DESKTOP_REGISTRATION must name the desktop registration file")
}

/// The credential the editor saved for this provider on this Windows account.
fn saved_credential(live: &Live) -> ApiKey {
    let directory = credential_directory();
    if uses_google_account() {
        assert_eq!(live.provider, ProviderId::GeminiGenerateContent, "a Google account serves Gemini only");
        let store = GoogleAccountStore::open(&directory).expect("open the model credential folder");
        return stored_access(&store, &google_registration(), false, &Cancellation::default())
            .expect("read the connected Google account")
            .expect("connect the Google account from the editor menu first");
    }
    CredentialStore::open(&directory).expect("open the model credential folder")
        .get(live.provider).expect("read the saved key")
        .unwrap_or_else(|| panic!("save a {} key from the editor first", live.label))
}

fn run_id() -> u64 {
    static RUN: OnceLock<u64> = OnceLock::new();
    *RUN.get_or_init(|| SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or(0))
}

fn evidence_path() -> PathBuf {
    env::var_os(EVIDENCE_VARIABLE).map(PathBuf::from).expect("the evidence file is named")
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Appends one evidence row. Provider text and raw request/response identifiers stay out of the log.
fn record(live: &Live, case: &str, mut row: Value) {
    row["run"] = json!(run_id());
    row["id"] = json!(test_id(live.provider));
    row["provider"] = json!(live.label);
    row["case"] = json!(case);
    row["credential"] = json!(if uses_google_account() { "google-account" } else { "api-key" });
    let mut file = OpenOptions::new().create(true).append(true).open(evidence_path())
        .expect("open the evidence file");
    writeln!(file, "{row}").expect("append the evidence row");
    println!("LIVE {row}");
}

fn test_id(provider: ProviderId) -> &'static str {
    match provider {
        ProviderId::OpenAiResponses => "N025",
        ProviderId::AnthropicMessages => "N026",
        ProviderId::GeminiGenerateContent if uses_google_account() => "N024/N027",
        ProviderId::GeminiGenerateContent => "N027",
        ProviderId::HyperClovaChatCompletions => "N028",
        ProviderId::OpenAiCompatibleLoopback(_) => "local",
    }
}

/// Runs one call with response capture on this thread.
fn observe<T, E>(call: impl FnOnce() -> Result<T, E>) -> (Result<T, E>, Option<ResponseObservation>, Duration) {
    observe_responses(true);
    let started = Instant::now();
    let result = call();
    let elapsed = started.elapsed();
    let observation = take_response_observation();
    observe_responses(false);
    (result, observation, elapsed)
}

fn describe(failure: Option<ModelFailure>, observation: Option<&ResponseObservation>, elapsed: Duration) -> Value {
    let mut row = json!({ "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX) });
    match failure {
        None => row["outcome"] = json!("ok"),
        Some(failure) => {
            let class = classify_observed(failure, observation);
            row["outcome"] = json!(class.label());
            row["failure"] = json!(format!("{failure:?}"));
            row["guidance"] = json!(class.guidance());
            if let ModelFailure::Transport(code) = failure {
                row["transport"] = json!(transport_reason(code));
            }
        }
    }
    row["http_response_observed"] = json!(observation.is_some());
    if let Some(observed) = observation {
        row["official_tls"] = json!(observed.official_tls);
        row["http_status"] = json!(observed.http_status);
        row["request_id_sha256"] = json!(observed.request_id.as_ref().map(|id| hex(Sha256::digest(id.as_bytes()))));
        row["request_id_header"] = json!(observed.request_id_header);
        row["response_id_sha256"] = json!(observed.response_id.as_ref().map(|id| hex(Sha256::digest(id.as_bytes()))));
        row["provider_code"] = json!(observed.provider_code);
        row["reported_model_sha256"] = json!(observed.reported_model_sha256);
        row["reported_model_matches_selection"] = json!(observed.reported_model_matches_selection);
    }
    row
}

fn class_of(failure: Option<ModelFailure>, observation: Option<&ResponseObservation>) -> Option<FailureClass> {
    failure.map(|failure| classify_observed(failure, observation))
}

fn with_reply(mut row: Value, outcome: &GenerationOutcome, selection: &ModelSelection) -> Value {
    row["reply_chars"] = json!(outcome.text.chars().count());
    row["reply_sha256"] = json!(hex(Sha256::digest(outcome.text.as_bytes())));
    row["selection_matches"] = json!(outcome.selection == *selection);
    row
}

fn generate(
    provider: ProviderId, selection: &ModelSelection, prompt: &str, key: &ApiKey,
    cancellation: &Cancellation, timeout: Duration,
) -> Result<GenerationOutcome, ModelFailure> {
    let consent = NetworkConsent::from_user_approval(selection);
    let request = GenerationRequest { selection, prompt, consent: Some(&consent) };
    adapter(provider).generate(request, key, cancellation, timeout)
}

// ---- Shared checks, one set per provider -------------------------------------------------

/// Captures a minimal reply, the selected route and any model identity reported by the server.
fn minimal_reply(provider: ProviderId) {
    let Some(live) = live(provider) else { return };
    let key = saved_credential(&live);
    let selection = select(provider, &live.model);
    let (result, observation, elapsed) = observe(|| {
        generate(provider, &selection, CHECK_PROMPT, &key, &Cancellation::default(), TIMEOUT)
    });
    let mut row = describe(result.as_ref().err().copied(), observation.as_ref(), elapsed);
    row["model"] = json!(live.model);
    row["destination"] = json!(selection.destination());
    if let Ok(outcome) = &result {
        row = with_reply(row, outcome, &selection);
    }
    record(&live, "minimal_reply", row);
    let outcome = result.unwrap_or_else(|failure| {
        panic!("{} did not answer: {:?}", live.label, class_of(Some(failure), observation.as_ref()))
    });
    assert_eq!(outcome.selection, selection);
    assert!(!outcome.text.trim().is_empty());
}

/// The structured replacement call used by editing requests returns one slot-0 proposal.
fn structured_reply(provider: ProviderId) {
    let Some(live) = live(provider) else { return };
    let model = env::var(TOOL_MODEL_VARIABLE).unwrap_or_else(|_| live.model.clone());
    let selection = select(provider, &model);
    if provider == ProviderId::HyperClovaChatCompletions && !HyperClovaChatCompletions::supports_body_tools(&selection) {
        record(&live, "structured_reply", json!({
            "model": model, "outcome": "not_applicable", "reason": "structured tools need HCX-005",
        }));
        return;
    }
    let key = saved_credential(&live);
    let consent = NetworkConsent::from_user_approval(&selection);
    let cancellation = Cancellation::default();
    let (result, observation, elapsed) = observe(|| -> Result<Vec<(usize, usize)>, ModelFailure> {
        let request = GenerationRequest { selection: &selection, prompt: TOOL_PROMPT, consent: Some(&consent) };
        let summary = |slot: usize, replacement: &str| (slot, replacement.chars().count());
        Ok(match provider {
            ProviderId::OpenAiResponses => {
                let bytes = OpenAiResponses::new().generate_body_tools(request, &key, &cancellation, TIMEOUT)?;
                OpenAiResponses::decode_body_tool_response(&bytes, &cancellation)?
                    .iter().map(|call| summary(call.slot, &call.replacement)).collect()
            }
            ProviderId::AnthropicMessages => {
                let bytes = AnthropicMessages::new().generate_body_tools(request, &key, &cancellation, TIMEOUT)?;
                AnthropicMessages::decode_body_tool_response(&bytes, &cancellation)?
                    .iter().map(|call| summary(call.slot, &call.replacement)).collect()
            }
            ProviderId::GeminiGenerateContent => {
                let bytes = GeminiGenerateContent::new().generate_body_tools(request, &key, &cancellation, TIMEOUT)?;
                let call = GeminiGenerateContent::decode_body_tool_response(&bytes, &cancellation, "live-0")?;
                vec![summary(call.slot, &call.replacement)]
            }
            ProviderId::HyperClovaChatCompletions => {
                let bytes = HyperClovaChatCompletions::new().generate_body_tools(request, &key, &cancellation, TIMEOUT)?;
                let call = HyperClovaChatCompletions::decode_body_tool_response(&bytes, &cancellation)?;
                vec![summary(call.slot, &call.replacement)]
            }
            ProviderId::OpenAiCompatibleLoopback(_) => unreachable!("not a live provider"),
        })
    });
    let mut row = describe(result.as_ref().err().copied(), observation.as_ref(), elapsed);
    row["model"] = json!(model);
    row["destination"] = json!(selection.destination());
    if let Ok(calls) = &result {
        row["tool_calls"] = json!(calls.iter().map(|(slot, chars)| json!({"slot": slot, "replacement_chars": chars}))
            .collect::<Vec<_>>());
    }
    record(&live, "structured_reply", row);
    let calls = result.unwrap_or_else(|failure| {
        panic!("{} structured call failed: {:?}", live.label, class_of(Some(failure), observation.as_ref()))
    });
    assert!(!calls.is_empty());
    assert!(calls.iter().all(|(slot, chars)| *slot == 0 && *chars > 0));
}

/// A refused key, an unknown model and an empty request each end in their own class.
fn classified_errors(provider: ProviderId) {
    let Some(live) = live(provider) else { return };
    let selection = select(provider, &live.model);

    // A synthetic key. The provider must refuse it and say so with an account status.
    let invalid = ApiKey::new(INVALID_KEY.to_owned()).unwrap();
    let (result, observation, elapsed) = observe(|| {
        generate(provider, &selection, CHECK_PROMPT, &invalid, &Cancellation::default(), TIMEOUT)
    });
    let failure = result.as_ref().err().copied();
    let mut row = describe(failure, observation.as_ref(), elapsed);
    row["model"] = json!(live.model);
    record(&live, "invalid_key", row);
    let class = class_of(failure, observation.as_ref());
    let accepted: &[FailureClass] = match provider {
        // Gemini reports an unknown API key as an invalid argument.
        ProviderId::GeminiGenerateContent => &[
            FailureClass::AuthenticationFailed, FailureClass::PermissionDenied, FailureClass::RequestRejected,
        ],
        _ => &[FailureClass::AuthenticationFailed, FailureClass::PermissionDenied],
    };
    assert!(class.is_some_and(|class| accepted.contains(&class)), "{} invalid key: {class:?}", live.label);

    let key = saved_credential(&live);
    // HyperCLOVA X model IDs are a closed set, so an unknown name never leaves the editor.
    if provider == ProviderId::HyperClovaChatCompletions {
        assert!(ModelSelection::hyperclova(MISSING_MODEL.to_owned()).is_err());
        record(&live, "unknown_model", json!({"outcome": "local_configuration", "network_used": false,
            "reason": "closed model ID set"}));
    } else {
        let missing = select(provider, MISSING_MODEL);
        let (result, observation, elapsed) = observe(|| {
            generate(provider, &missing, CHECK_PROMPT, &key, &Cancellation::default(), TIMEOUT)
        });
        let failure = result.as_ref().err().copied();
        let mut row = describe(failure, observation.as_ref(), elapsed);
        row["model"] = json!(MISSING_MODEL);
        record(&live, "unknown_model", row);
        let class = class_of(failure, observation.as_ref());
        assert!(matches!(class, Some(FailureClass::ModelNotFound | FailureClass::RequestRejected)),
            "{} unknown model: {class:?}", live.label);
    }

    // An empty request stops before any network use.
    let (result, observation, elapsed) = observe(|| {
        generate(provider, &selection, "   ", &key, &Cancellation::default(), TIMEOUT)
    });
    let failure = result.as_ref().err().copied();
    record(&live, "empty_request", describe(failure, observation.as_ref(), elapsed));
    assert_eq!(failure, Some(ModelFailure::InvalidPrompt));
    assert!(observation.is_none());
}

/// Cancelling before sending, while waiting and through a short time limit.
fn cancellation(provider: ProviderId) {
    let Some(live) = live(provider) else { return };
    let key = saved_credential(&live);
    let selection = select(provider, &live.model);

    let cancelled = Cancellation::default();
    cancelled.cancel();
    let (result, observation, elapsed) = observe(|| generate(provider, &selection, CHECK_PROMPT, &key, &cancelled, TIMEOUT));
    let failure = result.as_ref().err().copied();
    record(&live, "cancel_before_send", describe(failure, observation.as_ref(), elapsed));
    assert_eq!(failure, Some(ModelFailure::Cancelled));
    assert!(observation.is_none());

    let cancellation = Cancellation::default();
    let delay = Duration::from_millis(400);
    let canceller = {
        let cancellation = cancellation.clone();
        thread::spawn(move || {
            thread::sleep(delay);
            cancellation.cancel();
        })
    };
    let (result, observation, elapsed) = observe(|| generate(provider, &selection, LONG_PROMPT, &key, &cancellation, TIMEOUT));
    canceller.join().unwrap();
    let failure = result.as_ref().err().copied();
    let mut row = describe(failure, observation.as_ref(), elapsed);
    row["cancel_after_ms"] = json!(400);
    record(&live, "cancel_while_waiting", row);
    match failure {
        // The worker notices cancellation within one 25 ms poll of the WinHTTP wait.
        Some(ModelFailure::Cancelled) => assert!(elapsed < delay + Duration::from_secs(2), "{elapsed:?}"),
        None => eprintln!("the reply arrived before the cancellation; recorded as ok"),
        other => panic!("{} cancellation ended as {other:?}", live.label),
    }

    let limit = Duration::from_millis(300);
    let (result, observation, elapsed) = observe(|| {
        generate(provider, &selection, LONG_PROMPT, &key, &Cancellation::default(), limit)
    });
    let failure = result.as_ref().err().copied();
    let mut row = describe(failure, observation.as_ref(), elapsed);
    row["time_limit_ms"] = json!(300);
    record(&live, "time_limit", row);
    assert!(matches!(failure, None | Some(ModelFailure::TimedOut)), "{failure:?}");
    assert!(elapsed < limit + Duration::from_secs(2), "{elapsed:?}");
}

// ---- N025 GPT ---------------------------------------------------------------------------

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n025_openai_minimal_reply() {
    minimal_reply(ProviderId::OpenAiResponses);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n025_openai_structured_reply() {
    structured_reply(ProviderId::OpenAiResponses);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n025_openai_classified_errors() {
    classified_errors(ProviderId::OpenAiResponses);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n025_openai_cancellation() {
    cancellation(ProviderId::OpenAiResponses);
}

// ---- N026 Claude ------------------------------------------------------------------------

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n026_claude_minimal_reply() {
    minimal_reply(ProviderId::AnthropicMessages);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n026_claude_structured_reply() {
    structured_reply(ProviderId::AnthropicMessages);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n026_claude_classified_errors() {
    classified_errors(ProviderId::AnthropicMessages);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n026_claude_cancellation() {
    cancellation(ProviderId::AnthropicMessages);
}

// ---- N027 Gemini ------------------------------------------------------------------------

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n027_gemini_minimal_reply() {
    minimal_reply(ProviderId::GeminiGenerateContent);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n027_gemini_structured_reply() {
    structured_reply(ProviderId::GeminiGenerateContent);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n027_gemini_classified_errors() {
    classified_errors(ProviderId::GeminiGenerateContent);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n027_gemini_cancellation() {
    cancellation(ProviderId::GeminiGenerateContent);
}

// ---- N028 HyperCLOVA X ------------------------------------------------------------------

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n028_hyperclova_minimal_reply() {
    minimal_reply(ProviderId::HyperClovaChatCompletions);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n028_hyperclova_structured_reply() {
    structured_reply(ProviderId::HyperClovaChatCompletions);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n028_hyperclova_classified_errors() {
    classified_errors(ProviderId::HyperClovaChatCompletions);
}

#[test]
#[ignore = "real account; run scripts/Invoke-NativeLiveProviderCheck.ps1"]
fn n028_hyperclova_cancellation() {
    cancellation(ProviderId::HyperClovaChatCompletions);
}

fn managed(
    policy: &InstitutionalPolicy, selection: &ModelSelection, key: &ApiKey, cancellation: &Cancellation,
) -> (Result<GenerationOutcome, DispatchError>, Option<ResponseObservation>, Duration) {
    let consent = NetworkConsent::from_user_approval(selection);
    let destination = selection.destination();
    observe(|| policy.generate(InstitutionalRequest {
        generation: GenerationRequest { selection, prompt: CHECK_PROMPT, consent: Some(&consent) },
        reviewed_destination: &destination,
        includes_selected_body: false,
        references: None,
    }, key, cancellation, TIMEOUT))
}

fn describe_dispatch(
    result: &Result<GenerationOutcome, DispatchError>, observation: Option<&ResponseObservation>, elapsed: Duration,
) -> Value {
    match result {
        Err(DispatchError::Policy(denied)) => json!({
            "outcome": "policy_denied", "policy": format!("{denied:?}"), "network_used": observation.is_some(),
            "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        }),
        Err(DispatchError::Model(failure)) => describe(Some(*failure), observation, elapsed),
        Ok(_) => describe(None, observation, elapsed),
    }
}

/// On the institution network: the approved route answers, routes outside the policy stop
/// before any request, a model the key lacks is refused, and other providers are unreachable.
#[test]
#[ignore = "institution network; run scripts/Invoke-NativeLiveProviderCheck.ps1 -InstitutionPolicy"]
fn n028_institution_route_permission_and_blocked_destinations() {
    let Some(live) = live(ProviderId::HyperClovaChatCompletions) else { return };
    let Some(policy_path) = env::var_os(POLICY_PATH_VARIABLE).map(PathBuf::from) else {
        record(&live, "institution_route", json!({"outcome": "not_applicable",
            "reason": "JUEONY_INSTITUTION_POLICY is not set"}));
        return;
    };
    let policy = InstitutionalPolicy::read(fs::File::open(&policy_path).expect("open the institution policy"))
        .expect("the institution policy decodes");
    let policy_sha256 = hex(Sha256::digest(fs::read(&policy_path).expect("read the institution policy")));
    let key = saved_credential(&live);

    // 1. The approved model and address through the managed dispatch.
    let selection = select(live.provider, &live.model);
    let (result, observation, elapsed) = managed(&policy, &selection, &key, &Cancellation::default());
    let mut row = describe_dispatch(&result, observation.as_ref(), elapsed);
    row["model"] = json!(live.model);
    row["destination"] = json!(selection.destination());
    row["policy_sha256"] = json!(policy_sha256);
    if let Ok(outcome) = &result {
        row = with_reply(row, outcome, &selection);
    }
    record(&live, "institution_approved_route", row);
    assert!(result.is_ok(), "the approved route did not answer: {:?}",
        result.as_ref().err().map(|error| format!("{error:?}")));

    // 2. Every built-in model outside the policy stops before a request is prepared.
    for model in ["HCX-005", "HCX-007", "HCX-DASH-002"] {
        let other = select(live.provider, model);
        let consent = NetworkConsent::from_user_approval(&other);
        let allowed = policy.authorize(&other, &other.destination(), &[UploadClass::Prompt], CHECK_PROMPT, Some(&consent));
        if allowed.is_ok() {
            continue;
        }
        let (result, observation, elapsed) = managed(&policy, &other, &key, &Cancellation::default());
        let mut row = describe_dispatch(&result, observation.as_ref(), elapsed);
        row["model"] = json!(model);
        record(&live, "institution_route_outside_policy", row);
        assert!(matches!(result, Err(DispatchError::Policy(PolicyError::DestinationDenied))));
        assert!(observation.is_none());
    }

    // 3. A model the institution key may not use is refused by the provider.
    if let Ok(model) = env::var(UNAUTHORIZED_MODEL_VARIABLE) {
        let other = select(live.provider, &model);
        let (result, observation, elapsed) = observe(|| {
            generate(live.provider, &other, CHECK_PROMPT, &key, &Cancellation::default(), TIMEOUT)
        });
        let failure = result.as_ref().err().copied();
        let mut row = describe(failure, observation.as_ref(), elapsed);
        row["model"] = json!(model);
        record(&live, "institution_unauthorized_model", row);
        let class = class_of(failure, observation.as_ref());
        assert!(matches!(class, Some(FailureClass::PermissionDenied | FailureClass::AuthenticationFailed
            | FailureClass::ModelNotFound)), "unauthorized model: {class:?}");
    }

    // 4. Addresses the institution network should block. A synthetic key is enough: a blocked
    //    route fails before any provider can read it.
    let probes = env::var(BLOCKED_PROBE_VARIABLE).unwrap_or_default();
    for probe in probes.split(',').map(str::trim).filter(|probe| !probe.is_empty()) {
        let (provider, model) = match probe {
            "openai" => (ProviderId::OpenAiResponses, MISSING_MODEL),
            "claude" => (ProviderId::AnthropicMessages, MISSING_MODEL),
            "gemini" => (ProviderId::GeminiGenerateContent, MISSING_MODEL),
            other => panic!("unknown blocked-route probe {other}"),
        };
        let blocked = select(provider, model);
        let invalid = ApiKey::new(INVALID_KEY.to_owned()).unwrap();
        let (result, observation, elapsed) = observe(|| {
            generate(provider, &blocked, CHECK_PROMPT, &invalid, &Cancellation::default(), Duration::from_secs(20))
        });
        let failure = result.as_ref().err().copied();
        let mut row = describe(failure, observation.as_ref(), elapsed);
        row["probe"] = json!(probe);
        row["destination"] = json!(blocked.destination());
        record(&live, "institution_blocked_destination", row);
        let class = class_of(failure, observation.as_ref());
        assert!(matches!(class, Some(FailureClass::NetworkBlocked | FailureClass::TimedOut)),
            "{probe} is reachable from this network: {class:?}");
    }

    // 5. Cancelling a managed request while it waits.
    let cancellation = Cancellation::default();
    let canceller = {
        let cancellation = cancellation.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            cancellation.cancel();
        })
    };
    let (result, observation, elapsed) = managed(&policy, &selection, &key, &cancellation);
    canceller.join().unwrap();
    record(&live, "institution_cancel_while_waiting", describe_dispatch(&result, observation.as_ref(), elapsed));
    assert!(matches!(result, Ok(_) | Err(DispatchError::Model(ModelFailure::Cancelled))));
}

// ---- N024 Google account ------------------------------------------------------------------

/// After the user connected the account from the editor menu: requests with the stored lease,
/// a forced token replacement, a reopen, and optionally revocation. No token reaches the log.
#[test]
#[ignore = "connected Google account; run scripts/Invoke-NativeLiveProviderCheck.ps1 -Credential google-account"]
fn n024_google_account_lease_replacement_reopen_and_revocation() {
    let Some(live) = live(ProviderId::GeminiGenerateContent) else { return };
    if !uses_google_account() {
        eprintln!("skipped: {CREDENTIAL_VARIABLE} is not google-account");
        return;
    }
    let registration = google_registration();
    let slot = registration.slot();
    let directory = credential_directory();
    let store = GoogleAccountStore::open(&directory).expect("open the model credential folder");
    let now = unix_now().expect("clock");
    let status = connection_status(&store, &registration, now).expect("read the connection");
    let (state, renewable) = match status {
        ConnectionStatus::NotConnected => panic!("connect the Google account from the editor menu first"),
        ConnectionStatus::Connected { renewable, .. } => ("connected", renewable),
        ConnectionStatus::Expired { renewable } => ("expired", renewable),
    };
    record(&live, "account_status", json!({"outcome": state, "renewable": renewable, "network_used": false}));
    let original = store.read(slot).expect("read the record").expect("a stored record");
    let mut secrets: Vec<String> = original.access_at(original.issued_at()).into_iter()
        .chain(original.refresh_token()).map(str::to_owned).collect();

    // 1. A request with the stored lease, renewed first when it lapsed.
    let selection = select(live.provider, &live.model);
    let key = stored_access(&store, &registration, false, &Cancellation::default()).expect("lease").expect("record");
    assert!(key.is_account_access());
    let (result, observation, elapsed) = observe(|| {
        generate(live.provider, &selection, CHECK_PROMPT, &key, &Cancellation::default(), TIMEOUT)
    });
    let mut row = describe(result.as_ref().err().copied(), observation.as_ref(), elapsed);
    if let Ok(outcome) = &result {
        row = with_reply(row, outcome, &selection);
    }
    record(&live, "account_request", row);
    assert!(result.is_ok(), "the connected account did not answer");

    // 2. Replace the token with the stored grant, then reopen the folder as a restart would.
    let mut verified_slot = None;
    let seen = store.fingerprint(slot).expect("fingerprint");
    if let Some(current) = store.read(slot).expect("read the record") {
        if current.refresh_token().is_some() {
            let (renewed, _, elapsed) = observe(|| refresh_account(&registration, &current, &Cancellation::default()));
            let renewed = renewed.expect("the stored grant renews the access token");
            secrets.extend(renewed.access_at(renewed.issued_at()).into_iter().chain(renewed.refresh_token()).map(str::to_owned));
            let replaced = renewed.access_at(renewed.issued_at()) != current.access_at(renewed.issued_at());
            assert!(store.write_if_unchanged(slot, seen, &renewed).expect("save the renewed record"));
            record(&live, "account_token_replacement", json!({
                "outcome": "ok", "access_replaced": replaced,
                "refresh_rotated": renewed.refresh_token() != current.refresh_token(),
                "lease_seconds": renewed.expires_at() - renewed.issued_at(),
                "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            }));
            drop(store);
            let reopened = GoogleAccountStore::open(&directory).expect("reopen the folder");
            let key = stored_access(&reopened, &registration, false, &Cancellation::default())
                .expect("lease after reopen").expect("record after reopen");
            let (result, observation, elapsed) = observe(|| {
                generate(live.provider, &selection, CHECK_PROMPT, &key, &Cancellation::default(), TIMEOUT)
            });
            record(&live, "account_request_after_reopen",
                describe(result.as_ref().err().copied(), observation.as_ref(), elapsed));
            assert!(result.is_ok(), "the reopened connection did not answer");
            let seen = reopened.fingerprint(slot).expect("read the verified fingerprint");
            let lease = reopened.lock_if_unchanged(slot, seen).expect("reserve the slot").expect("unchanged slot");
            let verified = lease.read().expect("read verified slot").expect("stored account");
            assert!(verified.refresh_token() == renewed.refresh_token()
                && verified.access_at(verified.issued_at()) == renewed.access_at(renewed.issued_at()),
                "the account changed after the successful reopen");
            verified_slot = seen;
        } else {
            record(&live, "account_token_replacement", json!({"outcome": "not_applicable",
                "reason": "the connection holds no refresh grant"}));
        }
    }

    // 3. Optionally withdraw the grant at Google and remove the local record.
    if env::var(REVOKE_VARIABLE).is_ok_and(|value| value == "1") {
        let store = GoogleAccountStore::open(&directory).expect("open the folder");
        assert!(verified_slot.is_some(), "revocation requires a verified refresh grant and reopened account");
        let lease = store.lock_if_unchanged(slot, verified_slot).expect("reserve the verified account")
            .expect("the account changed before revocation");
        let current = lease.read().expect("read the verified account").expect("a stored record");
        let (revoked, _, elapsed) = observe(|| revoke_account(&current, &Cancellation::default()));
        revoked.expect("Google accepts the revocation");
        assert!(lease.delete().expect("remove the verified record"));
        let refused = refresh_account(&registration, &current, &Cancellation::default()).err();
        assert_eq!(refused, Some(GoogleAccountError::ReconsentRequired));
        record(&live, "account_revocation", json!({
            "outcome": "ok", "record_removed": store.read(slot).expect("read").is_none(),
            "renewal_after_revocation": refused.map(|error| format!("{error:?}")),
            "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        }));
    }

    // 4. The evidence file holds no token text.
    let evidence = fs::read_to_string(evidence_path()).expect("read the evidence");
    assert!(secrets.iter().all(|secret| !evidence.contains(secret.as_str())), "the evidence must not contain token text");
}

#[test]
fn account_receipt_omits_provider_text_and_raw_ids() {
    let selection = select(ProviderId::OpenAiResponses, "requested-model");
    let outcome = GenerationOutcome { selection: selection.clone(), text: "private provider output".into() };
    let observed = ResponseObservation {
        http_status: Some(200),
        request_id: Some("private-request-id".into()),
        response_id: Some("private-response-id".into()),
        ..ResponseObservation::default()
    };
    let row = with_reply(describe(None, Some(&observed), Duration::ZERO), &outcome, &selection);
    for name in ["reply_sha256", "request_id_sha256", "response_id_sha256"] {
        assert_eq!(row[name].as_str().unwrap().len(), 64);
    }
    assert!(!row.to_string().contains("private"));
    assert!(row["reported_model_matches_selection"].is_null());
}

#[test]
fn live_checks_stay_off_without_an_explicit_provider() {
    // The default test run never reaches a provider: without the variable every check returns.
    if env::var_os(ACCOUNT_VARIABLE).is_none() {
        for provider in [
            ProviderId::OpenAiResponses, ProviderId::AnthropicMessages,
            ProviderId::GeminiGenerateContent, ProviderId::HyperClovaChatCompletions,
        ] {
            assert!(live(provider).is_none());
        }
    }
}
