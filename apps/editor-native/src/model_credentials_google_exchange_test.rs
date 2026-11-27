use super::*;
use crate::model_runtime::google_desktop_oauth::{self, Grant, Pending, SYNTHETIC_PROJECT};
use serde::Deserialize;
use std::{cell::{Cell, RefCell}, time::Instant};

const CLIENT_A: &str = "100-test-a.apps.googleusercontent.com";
const CLIENT_B: &str = "200-test-b.apps.googleusercontent.com";
const SCOPE: &str = "https://www.googleapis.com/auth/generative-language.retriever";
const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const MAX_RESPONSE_BYTES: usize = 8192;
const MAX_ACCESS_LIFETIME: u64 = 3600;
const FIXTURE_TIME: u64 = 1_800_000_000;

struct ApprovedExchange {
    slot: Approval,
    client_id: &'static str,
    project: &'static str,
    redirect_uri: String,
    challenge: String,
    sent: Cell<bool>,
}

#[derive(Clone, Copy)]
struct CurrentExchange {
    client_id: &'static str,
    project: &'static str,
    endpoint: &'static str,
}

impl ApprovedExchange {
    fn current_fixture(&self) -> CurrentExchange {
        CurrentExchange { client_id: self.client_id, project: self.project, endpoint: TOKEN_ENDPOINT }
    }
}

struct PreparedExchange<'a> {
    approval: &'a ApprovedExchange,
    deadline: Instant,
    form: Zeroizing<String>,
}

impl<'a> PreparedExchange<'a> {
    fn from_grant(approval: &'a ApprovedExchange, grant: Grant) -> Result<Self, ExchangeError> {
        if grant.client_id != approval.client_id || grant.project != approval.project
            || grant.redirect_uri != approval.redirect_uri || Instant::now() >= grant.expires_at
            || google_desktop_oauth::challenge(&grant.verifier) != approval.challenge
        {
            return Err(ExchangeError::InvalidGrant);
        }
        let mut form = Zeroizing::new(String::from("grant_type=authorization_code"));
        form_field(&mut form, "client_id", approval.client_id);
        form_field(&mut form, "redirect_uri", &grant.redirect_uri);
        form_field(&mut form, "code", &grant.code);
        form_field(&mut form, "code_verifier", &grant.verifier);
        Ok(Self { approval, deadline: grant.expires_at, form })
    }

    fn send(
        self, slots: &RefCell<GoogleSlots>, current: CurrentExchange, cancelled: impl FnOnce() -> bool,
        transport: impl FnOnce(Request<'_>) -> Result<Response, ExchangeError>,
    ) -> Result<Response, ExchangeError> {
        if cancelled() || Instant::now() >= self.deadline || !slots.borrow().is_current(&self.approval.slot) {
            return Err(ExchangeError::Cancelled);
        }
        if current.client_id != self.approval.client_id || current.project != self.approval.project
            || current.endpoint != TOKEN_ENDPOINT
        {
            return Err(ExchangeError::InvalidGrant);
        }
        if self.approval.sent.replace(true) {
            return Err(ExchangeError::Cancelled);
        }
        transport(Request {
            endpoint: TOKEN_ENDPOINT,
            content_type: "application/x-www-form-urlencoded",
            body: self.form.as_bytes(),
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ExchangeError {
    InvalidGrant,
    Cancelled,
    Transport,
    Response,
    Storage,
}

struct Request<'a> {
    endpoint: &'static str,
    content_type: &'static str,
    body: &'a [u8],
}

struct Response {
    status: u16,
    body: Zeroizing<Vec<u8>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccessResponse<'a> {
    access_token: &'a str,
    token_type: &'a str,
    scope: &'a str,
    expires_in: u32,
}

fn start(
    slots: &RefCell<GoogleSlots>, client_id: Option<&'static str>, approved: bool,
) -> Result<(ApprovedExchange, Grant), google_desktop_oauth::Error> {
    let id = client_id.filter(|id| matches!(*id, CLIENT_A | CLIENT_B))
        .ok_or(google_desktop_oauth::Error::Configuration)?;
    Pending::inject_synthetic_callback(Some(id), approved, |redirect_uri, challenge| ApprovedExchange {
        slot: slots.borrow_mut().approve(Registration::synthetic(id)),
        client_id: id, project: SYNTHETIC_PROJECT, redirect_uri, challenge, sent: Cell::new(false),
    })
}

fn exchange(
    slots: &RefCell<GoogleSlots>, approval: &ApprovedExchange, grant: Grant,
    current: CurrentExchange, started_at: u64,
    cancelled: impl Fn() -> bool,
    transport: impl FnOnce(Request<'_>) -> Result<Response, ExchangeError>,
) -> Result<(), ExchangeError> {
    let result = (|| {
        let still_approved = || !cancelled() && slots.borrow().is_current(&approval.slot);
        if !still_approved() {
            return Err(ExchangeError::Cancelled);
        }
        let prepared = PreparedExchange::from_grant(approval, grant)?;
        let deadline = prepared.deadline;
        let response = prepared.send(slots, current, &cancelled, transport);
        if !still_approved() || Instant::now() >= deadline {
            return Err(ExchangeError::Cancelled);
        }
        let response = response?;
        if response.status != 200 || response.body.len() > MAX_RESPONSE_BYTES {
            return Err(ExchangeError::Response);
        }
        let parsed: AccessResponse<'_> = serde_json::from_slice(&response.body).map_err(|_| ExchangeError::Response)?;
        let lifetime = u64::from(parsed.expires_in);
        if parsed.token_type != "Bearer" || parsed.scope != SCOPE
            || parsed.access_token.is_empty() || !(1..=MAX_ACCESS_LIFETIME).contains(&lifetime)
        {
            return Err(ExchangeError::Response);
        }
        // Use the sampled start time so transport latency cannot extend the lease.
        let expires_at = started_at.checked_add(lifetime).ok_or(ExchangeError::Response)?;
        let mut payload = Zeroizing::new(format!("v1:{started_at}:{expires_at}:").into_bytes());
        payload.extend_from_slice(parsed.access_token.as_bytes());
        let token = SyntheticToken::from_bytes(payload)
            .map_err(|_| ExchangeError::Response)?;
        drop(response);
        if cancelled() || Instant::now() >= deadline {
            return Err(ExchangeError::Cancelled);
        }
        match slots.borrow_mut().commit(&approval.slot, token) {
            Ok(true) => Ok(()),
            Ok(false) => Err(ExchangeError::Cancelled),
            Err(_) => Err(ExchangeError::Storage),
        }
    })();
    if result.is_err() {
        let mut slots = slots.borrow_mut();
        if slots.is_current(&approval.slot) {
            slots.active = None;
        }
    }
    result
}

fn read_current_access(
    slots: &GoogleSlots, registration: Registration, now: u64,
) -> Result<Option<SyntheticToken>, CredentialError> {
    let Some(payload) = slots.read(registration)? else { return Ok(None) };
    let encoded = str::from_utf8(payload.0.as_slice()).map_err(|_| CredentialError::Damaged)?;
    let mut parts = encoded.splitn(4, ':');
    let (Some("v1"), Some(start), Some(end), Some(access)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(CredentialError::Damaged);
    };
    let start = start.parse::<u64>().map_err(|_| CredentialError::Damaged)?;
    let end = end.parse::<u64>().map_err(|_| CredentialError::Damaged)?;
    let lifetime = end.checked_sub(start).ok_or(CredentialError::Damaged)?;
    if access.is_empty() || !(1..=MAX_ACCESS_LIFETIME).contains(&lifetime) {
        return Err(CredentialError::Damaged);
    }
    if !(start..end).contains(&now) {
        return Ok(None);
    }
    SyntheticToken::from_bytes(Zeroizing::new(access.as_bytes().to_vec())).map(Some)
}

// Exercise the legacy deletion order with a supplied reply. The fixture stores
// only access records and this path never constructs a revocation request.
fn delete_after_synthetic_revocation(
    slots: &RefCell<GoogleSlots>, approval: &Approval,
    reply: impl FnOnce() -> Result<Response, ExchangeError>,
) -> Result<(), ExchangeError> {
    {
        let slots = slots.borrow();
        if !slots.is_current(approval) {
            return Err(ExchangeError::Cancelled);
        }
        if slots.read(approval.registration).map_err(|_| ExchangeError::Storage)?.is_none() {
            return Err(ExchangeError::Storage);
        }
    }
    let response = reply();
    let mut slots = slots.borrow_mut();
    if !slots.is_current(approval) {
        return Err(ExchangeError::Cancelled);
    }
    slots.active = None;
    let response = response?;
    #[derive(Deserialize)]
    struct RevokeFailure<'a> {
        error: &'a str,
    }
    let confirmed = (200..300).contains(&response.status)
        || (response.status == 400 && response.body.len() <= MAX_RESPONSE_BYTES
            && serde_json::from_slice::<RevokeFailure<'_>>(&response.body)
                .is_ok_and(|failure| failure.error == "invalid_token"));
    if !confirmed {
        return Err(ExchangeError::Response);
    }
    if slots.delete(approval.registration).map_err(|_| ExchangeError::Storage)? {
        Ok(())
    } else {
        Err(ExchangeError::Storage)
    }
}

fn form_field(output: &mut String, name: &str, value: &str) {
    const HEX: &[u8] = b"0123456789ABCDEF";
    output.push('&');
    output.push_str(name);
    output.push('=');
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(char::from(byte));
        } else {
            output.push('%');
            output.push(char::from(HEX[usize::from(byte >> 4)]));
            output.push(char::from(HEX[usize::from(byte & 15)]));
        }
    }
}

fn valid_response() -> Response {
    Response {
        status: 200,
        body: Zeroizing::new(format!(
            r#"{{"token_type":"Bearer","scope":"{SCOPE}","access_token":"synthetic-exchange-token","expires_in":3600}}"#
        ).into_bytes()),
    }
}

#[test]
fn google_desktop_exchange_consumes_callback_and_stores_only_registered_slot() {
    let scratch = tempfile::tempdir().unwrap();
    let slots = RefCell::new(GoogleSlots::open(scratch.path()).unwrap());
    let provider = ProviderId::GeminiGenerateContent;
    let api_path = scratch.path().join(Slot::for_provider(provider).unwrap().filename);
    slots.borrow().files.set(provider, &ApiKey::new("synthetic-api-key".into()).unwrap()).unwrap();
    let old_api = fs::read(&api_path).unwrap();

    for id in [None, Some("placeholder.apps.googleusercontent.com")] {
        assert!(matches!(start(&slots, id, true), Err(google_desktop_oauth::Error::Configuration)));
    }
    assert!(matches!(start(&slots, Some(CLIENT_A), false), Err(google_desktop_oauth::Error::ApprovalRequired)));
    assert!(slots.borrow().active.is_none());
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    let calls = Cell::new(0);
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |request| {
        calls.set(calls.get() + 1);
        assert_eq!(request.endpoint, TOKEN_ENDPOINT);
        assert_eq!(request.content_type, "application/x-www-form-urlencoded");
        let form = str::from_utf8(request.body).unwrap();
        assert!(form.contains("&code=synthetic%2Bcode&code_verifier="));
        assert!(form.contains("&redirect_uri=http%3A%2F%2F127.0.0.1%3A"));
        assert!(form.contains(CLIENT_A));
        assert_eq!(form.split('&').count(), 5);
        Ok(valid_response())
    }), Ok(()));
    assert_eq!(calls.get(), 1);
    let registration = Registration::synthetic(CLIENT_A);
    assert!(read_current_access(&slots.borrow(), registration, FIXTURE_TIME).unwrap().unwrap().0.as_slice()
        == b"synthetic-exchange-token");
    assert!(slots.borrow().read(Registration::synthetic(CLIENT_B)).unwrap().is_none());
    assert!(fs::read(&api_path).unwrap() == old_api);
    let before_retry = fs::read(scratch.path().join(registration.filename())).unwrap();
    let (_, second_grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, second_grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| panic!("unexpected transport")),
        Err(ExchangeError::Cancelled));
    assert!(fs::read(scratch.path().join(registration.filename())).unwrap() == before_retry);
}

#[test]
fn google_desktop_exchange_refuses_invalid_cancelled_or_stale_results_without_writes() {
    let scratch = tempfile::tempdir().unwrap();
    let slots = RefCell::new(GoogleSlots::open(scratch.path()).unwrap());
    let provider = ProviderId::GeminiGenerateContent;
    let api_path = scratch.path().join(Slot::for_provider(provider).unwrap().filename);
    slots.borrow().files.set(provider, &ApiKey::new("synthetic-api-key".into()).unwrap()).unwrap();
    let old_api = fs::read(&api_path).unwrap();
    for field in ["registration", "project", "redirect", "pkce", "expiry"] {
        let (mut approval, mut grant) = start(&slots, Some(CLIENT_A), true).unwrap();
        match field {
            "registration" => approval.client_id = CLIENT_B,
            "project" => approval.project = "other-quota",
            "redirect" => approval.redirect_uri.push_str("/wrong"),
            "pkce" => approval.challenge.push('x'),
            "expiry" => grant.expires_at = Instant::now(),
            _ => unreachable!(),
        }
        assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| panic!("unexpected transport")),
            Err(ExchangeError::InvalidGrant));
    }
    for body in [
        b"{\"error\":\"synthetic-server-secret\"}".to_vec(),
        format!(r#"{{"token_type":"Bearer","scope":"different","access_token":"synthetic-server-secret","expires_in":10}}"#).into_bytes(),
        format!(r#"{{"token_type":"Basic","scope":"{SCOPE}","access_token":"synthetic-server-secret","expires_in":10}}"#).into_bytes(),
        format!(r#"{{"token_type":"Bearer","scope":"{SCOPE}","access_token":"synthetic-server-secret","expires_in":0}}"#).into_bytes(),
        format!(r#"{{"token_type":"Bearer","scope":"{SCOPE}","access_token":"{}","expires_in":10}}"#, "x".repeat(MAX_KEY_BYTES + 1)).into_bytes(),
        format!(r#"{{"token_type":"Bearer","scope":"{SCOPE}","access_token":"synthetic-server-secret","access_token":"duplicate","expires_in":10}}"#).into_bytes(),
        vec![b'x'; MAX_RESPONSE_BYTES + 1],
    ] {
        let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
        let error = exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| {
            Ok(Response { status: 200, body: Zeroizing::new(body) })
        }).unwrap_err();
        assert_eq!(format!("{error:?}"), "Response");
    }
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| {
        Ok(Response { status: 302, ..valid_response() })
    }), Err(ExchangeError::Response));
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| Err(ExchangeError::Transport)),
        Err(ExchangeError::Transport));
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || true, |_| panic!("unexpected transport")),
        Err(ExchangeError::Cancelled));
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    let cancelled = Cell::new(false);
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || cancelled.get(), |_| {
        cancelled.set(true);
        Ok(valid_response())
    }), Err(ExchangeError::Cancelled));
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| {
        slots.borrow_mut().approve(Registration::synthetic(CLIENT_B));
        Ok(valid_response())
    }), Err(ExchangeError::Cancelled));
    assert!(slots.borrow().active == Some(Registration::synthetic(CLIENT_B)));
    for id in [CLIENT_A, CLIENT_B] {
        assert!(!scratch.path().join(Registration::synthetic(id).filename()).exists());
    }
    assert!(fs::read(api_path).unwrap() == old_api);
}

#[test]
fn google_desktop_exchange_access_expires_on_reopen_without_rewriting_slot() {
    let scratch = tempfile::tempdir().unwrap();
    let registration = Registration::synthetic(CLIENT_A);
    let path = scratch.path().join(registration.filename());
    let slots = RefCell::new(GoogleSlots::open(scratch.path()).unwrap());
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), u64::MAX, || false, |_| Ok(valid_response())),
        Err(ExchangeError::Response));
    assert!(!path.exists());
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |_| Ok(valid_response())), Ok(()));
    let ciphertext = fs::read(&path).unwrap();
    drop(slots);

    let reopened = GoogleSlots::open(scratch.path()).unwrap();
    let expires_at = FIXTURE_TIME + MAX_ACCESS_LIFETIME;
    assert!(read_current_access(&reopened, registration, FIXTURE_TIME - 1).unwrap().is_none());
    assert!(read_current_access(&reopened, registration, expires_at - 1).unwrap().unwrap().0.as_slice()
        == b"synthetic-exchange-token");
    assert!(read_current_access(&reopened, registration, expires_at).unwrap().is_none());
    assert!(read_current_access(&reopened, registration, expires_at + 1).unwrap().is_none());
    assert!(read_current_access(&reopened, Registration::synthetic(CLIENT_B), FIXTURE_TIME).unwrap().is_none());
    assert!(fs::read(path).unwrap() == ciphertext);
}

#[test]
fn google_desktop_synthetic_revocation_deletes_only_after_current_confirmed_reply() {
    let scratch = tempfile::tempdir().unwrap();
    let slots = RefCell::new(GoogleSlots::open(scratch.path()).unwrap());
    let a = Registration::synthetic(CLIENT_A);
    let b = Registration::synthetic(CLIENT_B);
    let a_path = scratch.path().join(a.filename());
    let b_path = scratch.path().join(b.filename());
    let provider = ProviderId::GeminiGenerateContent;
    let api_path = scratch.path().join(Slot::for_provider(provider).unwrap().filename);
    slots.borrow().files.set(provider, &ApiKey::new("synthetic-api-key".into()).unwrap()).unwrap();
    let save = |id, time| {
        let (approval, grant) = start(&slots, Some(id), true).unwrap();
        exchange(&slots, &approval, grant, approval.current_fixture(), time, || false, |_| Ok(valid_response())).unwrap();
    };
    save(CLIENT_A, FIXTURE_TIME);
    save(CLIENT_B, FIXTURE_TIME);
    let original_a = fs::read(&a_path).unwrap();
    let original_b = fs::read(&b_path).unwrap();
    let original_api = fs::read(&api_path).unwrap();
    let reply = |status, body: &[u8]| Ok(Response { status, body: Zeroizing::new(body.to_vec()) });

    for (status, body) in [(503, b"" as &[u8]), (400, br#"{"error":"invalid_request"}"#)] {
        let approval = slots.borrow_mut().approve(a);
        assert_eq!(delete_after_synthetic_revocation(&slots, &approval, || reply(status, body)),
            Err(ExchangeError::Response));
        assert!(fs::read(&a_path).unwrap() == original_a);
        assert_eq!(delete_after_synthetic_revocation(&slots, &approval, || panic!("unexpected replay")),
            Err(ExchangeError::Cancelled));
    }
    let stale = slots.borrow_mut().approve(a);
    assert_eq!(delete_after_synthetic_revocation(&slots, &stale, || {
        save(CLIENT_A, FIXTURE_TIME + 1);
        reply(200, b"")
    }), Err(ExchangeError::Cancelled));
    assert!(read_current_access(&slots.borrow(), a, FIXTURE_TIME).unwrap().is_none());
    assert!(read_current_access(&slots.borrow(), a, FIXTURE_TIME + 1).unwrap().is_some());

    for (status, body) in [(200, b"" as &[u8]), (400, br#"{"error":"invalid_token"}"#)] {
        save(CLIENT_A, FIXTURE_TIME);
        let expired = FIXTURE_TIME + MAX_ACCESS_LIFETIME;
        assert!(read_current_access(&slots.borrow(), a, expired).unwrap().is_none());
        let approval = slots.borrow_mut().approve(a);
        assert_eq!(delete_after_synthetic_revocation(&slots, &approval, || reply(status, body)), Ok(()));
        assert!(!a_path.exists());
        assert!(fs::read(&b_path).unwrap() == original_b);
        assert!(fs::read(&api_path).unwrap() == original_api);
    }
}

#[test]
fn prepared_google_exchange_rechecks_current_approval_before_transport() {
    let scratch = tempfile::tempdir().unwrap();
    let slots = RefCell::new(GoogleSlots::open(scratch.path()).unwrap());
    let calls = Cell::new(0);
    for change in ["cancel", "registration", "project", "destination", "generation"] {
        let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
        let mut current = approval.current_fixture();
        let prepared = PreparedExchange::from_grant(&approval, grant).unwrap();
        let expected = match change {
            "cancel" => ExchangeError::Cancelled,
            "registration" => {
                current.client_id = CLIENT_B;
                ExchangeError::InvalidGrant
            }
            "project" => {
                current.project = "other-quota";
                ExchangeError::InvalidGrant
            }
            "destination" => {
                current.endpoint = "https://oauth2.googleapis.com/revoke";
                ExchangeError::InvalidGrant
            }
            "generation" => {
                slots.borrow_mut().approve(Registration::synthetic(CLIENT_A));
                ExchangeError::Cancelled
            }
            _ => unreachable!(),
        };
        let result = prepared.send(&slots, current, || change == "cancel", |_| {
            calls.set(calls.get() + 1);
            Ok(valid_response())
        });
        assert_eq!(result.err(), Some(expected));
        assert_eq!(calls.get(), 0);
    }
    assert!(!scratch.path().join(Registration::synthetic(CLIENT_A).filename()).exists());
    let (approval, grant) = start(&slots, Some(CLIENT_A), true).unwrap();
    assert_eq!(exchange(&slots, &approval, grant, approval.current_fixture(), FIXTURE_TIME, || false, |request| {
        calls.set(calls.get() + 1);
        assert_eq!(request.endpoint, TOKEN_ENDPOINT);
        Ok(valid_response())
    }), Ok(()));
    assert_eq!(calls.get(), 1);
}
