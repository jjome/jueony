//! Per-thread response metadata for verification receipts and request fingerprints.
use super::*;
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};

const QUERY_CUSTOM_HEADER: u32 = 65535;
const MAX_IDENTIFIER_CHARS: usize = 128;

/// What one provider reply exposed about itself. Header and body values are identifiers only.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResponseObservation {
    pub http_status: Option<u16>,
    /// The WinHTTP handle that received the headers connected to the fixed official TLS endpoint.
    pub official_tls: bool,
    /// The provider's request identifier header, when it sent one.
    pub request_id: Option<String>,
    /// The header that carried `request_id`.
    pub request_id_header: Option<&'static str>,
    /// The identifier inside a successful reply body, when the provider defines one.
    pub response_id: Option<String>,
    /// Digest of the model field the server supplied, including a snapshot behind an alias.
    pub reported_model_sha256: Option<String>,
    /// Absent if the reply does not name a model (including HyperCLOVA's v3 response).
    pub reported_model_matches_selection: Option<bool>,
    /// A refusal the provider reported inside a successful HTTP reply, such as a
    /// HyperCLOVA X status code other than `20000`.
    pub provider_code: Option<String>,
}

impl ResponseObservation {
    pub fn request_id_sha256(&self) -> Option<String> {
        self.request_id.as_ref().map(|id| format!("{:x}", Sha256::digest(id.as_bytes())))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Capture { Off, Headers, Verification }

thread_local! {
    static CAPTURE: Cell<Capture> = const { Cell::new(Capture::Off) };
    static LAST: RefCell<Option<ResponseObservation>> = const { RefCell::new(None) };
}

/// Turns capture on or off for the calling thread and clears the previous capture.
pub fn observe_responses(enabled: bool) {
    CAPTURE.set(if enabled { Capture::Verification } else { Capture::Off });
    LAST.set(None);
}

/// Enables only header capture on the worker dedicated to one approved provider call.
pub fn observe_request_headers() {
    CAPTURE.set(Capture::Headers);
    LAST.set(None);
}

/// Returns and clears what the last request on this thread observed.
pub fn take_response_observation() -> Option<ResponseObservation> {
    LAST.take()
}

fn request_id_headers(provider: ProviderId) -> &'static [&'static str] {
    match provider {
        ProviderId::OpenAiResponses | ProviderId::OpenAiCompatibleLoopback(_) => &["x-request-id"],
        ProviderId::AnthropicMessages => &["request-id", "x-request-id"],
        ProviderId::GeminiGenerateContent => &["x-goog-request-id", "x-request-id"],
        ProviderId::HyperClovaChatCompletions => &[
            "x-ncp-clovastudio-request-id", "x-ncp-apigw-request-id", "x-ncp-trace-id", "x-request-id",
        ],
    }
}

pub(super) fn record_headers(request: &Handle, endpoint: Endpoint, status: u16) {
    if CAPTURE.get() == Capture::Off {
        return;
    }
    let mut observation = ResponseObservation {
        http_status: Some(status),
        official_tls: matches!(endpoint, Endpoint::Official(_)),
        ..ResponseObservation::default()
    };
    for &name in request_id_headers(endpoint.provider()) {
        if let Some(value) = custom_header(request, name) {
            observation.request_id = Some(value);
            observation.request_id_header = Some(name);
            break;
        }
    }
    LAST.set(Some(observation));
}

pub(super) fn record_body(selection: &ModelSelection, body: &[u8]) {
    if CAPTURE.get() != Capture::Verification {
        return;
    }
    let (response_id, model) = body_identity(selection.provider(), body);
    let code = provider_code(selection.provider(), body);
    LAST.with_borrow_mut(|last| {
        if let Some(observation) = last.as_mut() {
            observation.response_id = response_id;
            observation.reported_model_sha256 = model.as_ref().map(|name| format!("{:x}", Sha256::digest(name.as_bytes())));
            observation.reported_model_matches_selection = model.as_deref().map(|name| name == selection.name());
            observation.provider_code = code;
        }
    });
}

/// HyperCLOVA X answers HTTP 200 with its own status code. Only a refusal is kept.
fn provider_code(provider: ProviderId, body: &[u8]) -> Option<String> {
    if provider != ProviderId::HyperClovaChatCompletions {
        return None;
    }
    let reply: serde_json::Value = serde_json::from_slice(body).ok()?;
    let code = reply["status"]["code"].as_str()?;
    (code.len() == 5 && code.bytes().all(|byte| byte.is_ascii_digit()) && code != "20000")
        .then(|| code.to_owned())
}

fn body_identity(provider: ProviderId, body: &[u8]) -> (Option<String>, Option<String>) {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Identity {
        id: Option<String>,
        response_id: Option<String>,
        model: Option<String>,
        model_version: Option<String>,
    }

    let Ok(identity) = serde_json::from_slice::<Identity>(body) else { return (None, None) };
    let (id, model) = match provider {
        ProviderId::GeminiGenerateContent => (identity.response_id, identity.model_version),
        ProviderId::HyperClovaChatCompletions => (None, None),
        _ => (identity.id, identity.model),
    };
    (id.and_then(identifier), model.filter(|name| !name.is_empty() && name.len() <= 200))
}

fn custom_header(request: &Handle, name: &str) -> Option<String> {
    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut value = [0u16; 192];
    let mut length = size_of_val(&value) as u32;
    unsafe {
        WinHttpQueryHeaders(request.raw(), QUERY_CUSTOM_HEADER, PCWSTR(name.as_ptr()),
            Some(value.as_mut_ptr().cast()), &mut length, ptr::null_mut())
    }.ok()?;
    let count = (length as usize / size_of::<u16>()).min(value.len());
    identifier(String::from_utf16(&value[..count]).ok()?)
}

/// Keeps a short identifier and drops anything that could carry free text.
fn identifier(value: String) -> Option<String> {
    let value = value.trim();
    let valid = (1..=MAX_IDENTIFIER_CHARS).contains(&value.len())
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:/=+".contains(&byte));
    valid.then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_short_tokens_without_free_text() {
        assert_eq!(identifier(" req_synthetic-01.AZ:/=+ ".to_owned()).as_deref(), Some("req_synthetic-01.AZ:/=+"));
        for rejected in ["", "   ", "has space", "줄바꿈", "a\r\nb", "quote\"", &"x".repeat(MAX_IDENTIFIER_CHARS + 1)] {
            assert_eq!(identifier(rejected.to_owned()), None, "{rejected:?}");
        }
    }

    #[test]
    fn body_identifier_reads_only_the_provider_defined_field() {
        let body = br#"{"id":"resp_a","model":"snapshot-a","responseId":"resp_g","modelVersion":"snapshot-g"}"#;
        for (provider, id, model) in [
            (ProviderId::OpenAiResponses, Some("resp_a"), Some("snapshot-a")),
            (ProviderId::AnthropicMessages, Some("resp_a"), Some("snapshot-a")),
            (ProviderId::GeminiGenerateContent, Some("resp_g"), Some("snapshot-g")),
            (ProviderId::HyperClovaChatCompletions, None, None),
        ] {
            let (response_id, reported) = body_identity(provider, body);
            assert_eq!((response_id.as_deref(), reported.as_deref()), (id, model));
        }
        assert_eq!(body_identity(ProviderId::OpenAiResponses, b"not json"), (None, None));
        assert_eq!(body_identity(ProviderId::OpenAiResponses, br#"{"id":"has space"}"#), (None, None));
    }

    #[test]
    fn capture_is_off_by_default_and_cleared_when_toggled() {
        let selection = ModelSelection::openai("requested-model".into()).unwrap();
        observe_responses(false);
        record_body(&selection, br#"{"id":"resp_synthetic","model":"server-snapshot"}"#);
        assert_eq!(take_response_observation(), None);

        observe_request_headers();
        LAST.set(Some(ResponseObservation {
            request_id: Some("req_synthetic".into()), ..ResponseObservation::default()
        }));
        record_body(&selection, br#"{"id":"response","model":"private-model"}"#);
        let header_only = take_response_observation().unwrap();
        assert_eq!(header_only.response_id, None);
        assert_eq!(header_only.reported_model_sha256, None);
        assert_eq!(header_only.request_id_sha256(), Some(format!("{:x}", Sha256::digest(b"req_synthetic"))));

        observe_responses(true);
        LAST.set(Some(ResponseObservation { http_status: Some(200), ..ResponseObservation::default() }));
        record_body(&selection, br#"{"id":"resp_synthetic","model":"server-snapshot"}"#);
        let observed = take_response_observation().unwrap();
        assert_eq!((observed.http_status, observed.response_id.as_deref()), (Some(200), Some("resp_synthetic")));
        assert_eq!(observed.reported_model_sha256, Some(format!("{:x}", Sha256::digest(b"server-snapshot"))));
        assert_eq!(observed.reported_model_matches_selection, Some(false));
        assert_eq!(take_response_observation(), None);
        observe_responses(false);
    }

    #[test]
    fn n028_hyperclova_refusal_codes_are_kept_from_successful_replies() {
        let clova = ProviderId::HyperClovaChatCompletions;
        for (body, expected) in [
            (br#"{"status":{"code":"40300","message":"synthetic"}}"#.as_slice(), Some("40300")),
            (br#"{"status":{"code":"40084"}}"#.as_slice(), Some("40084")),
            (br#"{"status":{"code":"20000"},"result":{}}"#.as_slice(), None),
            (br#"{"status":{"code":"403"}}"#.as_slice(), None),
            (br#"{"status":{"code":40300}}"#.as_slice(), None),
            (b"not json".as_slice(), None),
        ] {
            assert_eq!(provider_code(clova, body).as_deref(), expected);
        }
        assert_eq!(provider_code(ProviderId::OpenAiResponses, br#"{"status":{"code":"40300"}}"#), None);
    }

    #[test]
    fn every_provider_has_a_request_id_header_candidate() {
        for provider in [
            ProviderId::OpenAiResponses, ProviderId::AnthropicMessages,
            ProviderId::GeminiGenerateContent, ProviderId::HyperClovaChatCompletions,
        ] {
            let names = request_id_headers(provider);
            assert!(!names.is_empty());
            assert!(names.iter().all(|name| name.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-')));
        }
    }
}
