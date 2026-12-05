//! Connects a Google desktop account to Gemini requests through the user's browser.
//!
//! OpenAI, Claude and HyperCLOVA X authenticate with provider-issued keys. Google is the one
//! provider here with a supported browser flow for an installed application: a consent link,
//! a single-use loopback redirect with PKCE, and a token exchange. This module owns that flow
//! and hands the result to the registration-bound DPAPI record in `model_credentials`.
use std::{
    fmt,
    fs::File,
    io::Read,
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;
use zeroize::Zeroizing;

use super::{
    ApiKey, Cancellation, ModelFailure, RequestBudget,
    google_desktop_oauth::{self, Pending},
    institutional_policy::has_policy_setting,
    google_desktop_registration::{GEMINI_OAUTH_DESTINATION, check_desktop_registration},
    model_credentials::{
        CredentialError,
        google_account_store::{
            GoogleAccountRecord, GoogleAccountStore, GoogleRegistrationSlot, MAX_ACCESS_LIFETIME,
        },
    },
    winhttp::google_oauth_transport::{FormReply, OAuthEndpoint, post_form},
};

/// The launcher or the user's environment names the desktop registration file here.
pub const REGISTRATION_PATH_VARIABLE: &str = "JUEONY_GOOGLE_DESKTOP_REGISTRATION";
/// The one permission requested from the Google account.
pub const GOOGLE_ACCOUNT_SCOPE: &str = "https://www.googleapis.com/auth/generative-language.retriever";
/// Every destination a connection can contact, for the review shown before it starts.
pub const CONNECTION_DESTINATIONS: [&str; 4] = [
    "https://accounts.google.com/o/oauth2/v2/auth",
    "https://oauth2.googleapis.com/token",
    "https://oauth2.googleapis.com/revoke",
    GEMINI_OAUTH_DESTINATION,
];
/// How long the browser step may take before the loopback receiver closes.
pub const CONSENT_TIME_LIMIT: Duration = Duration::from_secs(180);

const AUTHORIZATION_PREFIX: &str = "https://accounts.google.com/o/oauth2/v2/auth?";
const MAX_REGISTRATION_BYTES: usize = 16 * 1024;
const MAX_REPLY_BYTES: usize = 8192;
const MAX_SECRET_BYTES: usize = 256;
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(30);
/// Renew this long before the lease ends so a request never starts with a token about to lapse.
/// It covers the longest agent run (180 seconds), which keeps one token for all its turns.
const REFRESH_MARGIN: u64 = 300;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GoogleAccountError {
    NotConfigured,
    InvalidConfiguration,
    PolicyBlocked,
    ApprovalRequired,
    Unavailable,
    InvalidCallback,
    Denied,
    Cancelled,
    TimedOut,
    ScopeNotGranted,
    ReconsentRequired,
    /// A lapsed lease is being renewed off the window thread. The next request can use it.
    Renewing,
    Rejected(u16),
    Network(ModelFailure),
    InvalidReply,
    Changed,
    Clock,
    Storage(CredentialError),
}

impl fmt::Display for GoogleAccountError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use GoogleAccountError::*;
        match self {
            NotConfigured => output.write_str("Google 데스크톱 앱 등록이 설정되지 않았습니다."),
            InvalidConfiguration => output.write_str("Google 데스크톱 앱 등록 내용을 확인하세요."),
            PolicyBlocked => output.write_str("기관 전송 정책이 설정된 환경에서는 Google 계정 연결을 사용할 수 없습니다."),
            ApprovalRequired => output.write_str("Google 계정 연결 주소를 먼저 확인해야 합니다."),
            Unavailable => output.write_str("이 PC에서 Google 계정 연결을 시작할 수 없습니다."),
            InvalidCallback => output.write_str("브라우저에서 돌아온 Google 인증 응답을 확인할 수 없습니다."),
            Denied => output.write_str("브라우저에서 Google 계정 연결을 허용하지 않았습니다."),
            Cancelled => output.write_str("Google 계정 연결을 취소했습니다."),
            TimedOut => output.write_str("Google 계정 연결 시간이 초과되었습니다."),
            ScopeNotGranted => output.write_str("Google 계정이 Gemini 사용 권한을 허용하지 않았습니다."),
            ReconsentRequired => output.write_str("Google 계정 연결이 만료되었거나 철회되었습니다. 다시 연결하세요."),
            Renewing => output.write_str("Google 계정 토큰을 갱신하고 있습니다. 잠시 뒤 다시 요청하세요."),
            Rejected(status) => write!(output, "Google 인증 서버가 HTTP {status}로 응답했습니다."),
            Network(failure) => write!(output, "Google 인증 서버에 연결하지 못했습니다. {failure}"),
            InvalidReply => output.write_str("Google 인증 서버의 응답을 해석할 수 없습니다."),
            Changed => output.write_str("다른 창에서 Google 계정 연결이 바뀌어 이번 결과를 저장하지 않았습니다."),
            Clock => output.write_str("이 PC의 시계를 확인할 수 없습니다."),
            Storage(error) => write!(output, "Google 계정 연결을 저장소에서 처리하지 못했습니다. {error}"),
        }
    }
}

impl std::error::Error for GoogleAccountError {}

impl From<CredentialError> for GoogleAccountError {
    fn from(error: CredentialError) -> Self {
        Self::Storage(error)
    }
}

fn callback_error(error: google_desktop_oauth::Error) -> GoogleAccountError {
    use google_desktop_oauth::Error::*;
    match error {
        Configuration => GoogleAccountError::InvalidConfiguration,
        ApprovalRequired => GoogleAccountError::ApprovalRequired,
        Entropy | Loopback => GoogleAccountError::Unavailable,
        InvalidCallback => GoogleAccountError::InvalidCallback,
        Denied => GoogleAccountError::Denied,
        Closed => GoogleAccountError::Cancelled,
        TimedOut => GoogleAccountError::TimedOut,
    }
}

fn network(failure: ModelFailure) -> GoogleAccountError {
    match failure {
        ModelFailure::Cancelled => GoogleAccountError::Cancelled,
        ModelFailure::TimedOut => GoogleAccountError::TimedOut,
        other => GoogleAccountError::Network(other),
    }
}

/// Window tests drive the editor's own worker threads, so the local stand-in is process wide.
/// It exists only in builds with both test features, which an isolated child process runs.
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
static DESKTOP_TEST_ROUTES: std::sync::Mutex<Option<(u16, u16)>> = std::sync::Mutex::new(None);

/// Sends token exchange and revocation posts to `127.0.0.1` ports `(token, revoke)`, or back
/// to Google with `None`. Isolated desktop test builds only.
#[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
pub fn route_to_loopback_for_desktop_tests(ports: Option<(u16, u16)>) {
    *DESKTOP_TEST_ROUTES.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = ports;
}

fn token_route() -> OAuthEndpoint {
    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    if let Some((port, _)) = *DESKTOP_TEST_ROUTES.lock().unwrap_or_else(std::sync::PoisonError::into_inner) {
        return OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port);
    }
    OAuthEndpoint::TOKEN
}

fn revoke_route() -> OAuthEndpoint {
    #[cfg(all(feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
    if let Some((_, port)) = *DESKTOP_TEST_ROUTES.lock().unwrap_or_else(std::sync::PoisonError::into_inner) {
        return OAuthEndpoint::loopback(OAuthEndpoint::REVOKE, port);
    }
    OAuthEndpoint::REVOKE
}

/// Seconds since the Unix epoch, for token leases that must survive a restart.
pub fn unix_now() -> Result<u64, GoogleAccountError> {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs())
        .map_err(|_| GoogleAccountError::Clock)
}

/// Moves a decoded JSON string into zeroizing storage without copying it.
pub(super) struct Secret(pub(super) Zeroizing<String>);

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|value| Self(Zeroizing::new(value)))
    }
}

/// A desktop application registered in the user's own Google Cloud project.
pub struct GoogleDesktopRegistration {
    client_id: String,
    project: String,
    client_secret: Option<Zeroizing<String>>,
}

impl fmt::Debug for GoogleDesktopRegistration {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("GoogleDesktopRegistration")
            .field("client_id", &self.client_id)
            .field("project", &self.project)
            .field("client_secret", &self.client_secret.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

impl GoogleDesktopRegistration {
    pub fn new(
        client_id: String, project: String, client_secret: Option<Zeroizing<String>>,
    ) -> Result<Self, GoogleAccountError> {
        check_desktop_registration(
            Some((client_id.as_str(), project.as_str())), project.as_str(), GEMINI_OAUTH_DESTINATION,
            false, |_| true,
        ).map(|_| ()).map_err(|_| GoogleAccountError::InvalidConfiguration)?;
        let valid_secret = client_secret.as_ref().is_none_or(|secret| {
            !secret.is_empty() && secret.len() <= MAX_SECRET_BYTES
                && secret.bytes().all(|byte| byte.is_ascii_graphic())
        });
        if !valid_secret {
            return Err(GoogleAccountError::InvalidConfiguration);
        }
        Ok(Self { client_id, project, client_secret })
    }

    /// Accepts the small `{client_id, project, client_secret}` form or the JSON file that the
    /// Google Cloud console offers for a desktop client.
    pub fn parse(bytes: &[u8]) -> Result<Self, GoogleAccountError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Flat {
            client_id: String,
            project: String,
            #[serde(default)]
            client_secret: Option<Secret>,
        }
        #[derive(Deserialize)]
        struct Downloaded {
            installed: Installed,
        }
        #[derive(Deserialize)]
        struct Installed {
            client_id: String,
            project_id: String,
            #[serde(default)]
            client_secret: Option<Secret>,
            #[serde(default)]
            auth_uri: Option<String>,
            #[serde(default)]
            token_uri: Option<String>,
        }

        if let Ok(flat) = serde_json::from_slice::<Flat>(bytes) {
            return Self::new(flat.client_id, flat.project, flat.client_secret.map(|secret| secret.0));
        }
        let installed = serde_json::from_slice::<Downloaded>(bytes)
            .map_err(|_| GoogleAccountError::InvalidConfiguration)?.installed;
        // The flow below never follows these fields. A file naming other servers is not ours.
        let known_auth = installed.auth_uri.as_deref().is_none_or(|uri| {
            matches!(uri, "https://accounts.google.com/o/oauth2/auth" | "https://accounts.google.com/o/oauth2/v2/auth")
        });
        let known_token = installed.token_uri.as_deref().is_none_or(|uri| uri == CONNECTION_DESTINATIONS[1]);
        if !known_auth || !known_token {
            return Err(GoogleAccountError::InvalidConfiguration);
        }
        Self::new(installed.client_id, installed.project_id, installed.client_secret.map(|secret| secret.0))
    }

    pub fn load(path: &Path) -> Result<Self, GoogleAccountError> {
        if !path.is_absolute() {
            return Err(GoogleAccountError::InvalidConfiguration);
        }
        let mut bytes = Zeroizing::new(Vec::with_capacity(MAX_REGISTRATION_BYTES + 1));
        File::open(path).map_err(|_| GoogleAccountError::InvalidConfiguration)?
            .take(MAX_REGISTRATION_BYTES as u64 + 1).read_to_end(&mut bytes)
            .map_err(|_| GoogleAccountError::InvalidConfiguration)?;
        if bytes.len() > MAX_REGISTRATION_BYTES {
            return Err(GoogleAccountError::InvalidConfiguration);
        }
        Self::parse(&bytes)
    }

    /// Reads the registration named by `JUEONY_GOOGLE_DESKTOP_REGISTRATION`. An unset or empty
    /// variable means the browser connection is not offered on this PC.
    pub fn configured() -> Result<Option<Self>, GoogleAccountError> {
        match std::env::var_os(REGISTRATION_PATH_VARIABLE) {
            Some(path) if !path.is_empty() => Self::load(Path::new(&path)).map(Some),
            _ => Ok(None),
        }
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    pub fn slot(&self) -> GoogleRegistrationSlot {
        GoogleRegistrationSlot::for_registration(&self.client_id, &self.project)
    }

    fn add_client(&self, form: &mut Form) {
        form.field("client_id", &self.client_id);
        if let Some(secret) = &self.client_secret {
            form.field("client_secret", secret);
        }
    }
}

/// An `application/x-www-form-urlencoded` body kept in zeroizing storage.
pub(super) struct Form(Zeroizing<String>);

impl Form {
    pub(super) fn new() -> Self {
        // Reserve once: an authorization code of the largest accepted size still fits.
        Self(Zeroizing::new(String::with_capacity(16 * 1024)))
    }

    pub(super) fn field(&mut self, name: &str, value: &str) {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        if !self.0.is_empty() {
            self.0.push('&');
        }
        self.0.push_str(name);
        self.0.push('=');
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                self.0.push(char::from(byte));
            } else {
                self.0.push('%');
                self.0.push(char::from(HEX[usize::from(byte >> 4)]));
                self.0.push(char::from(HEX[usize::from(byte & 15)]));
            }
        }
    }

    pub(super) fn into_bytes(mut self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(std::mem::take(&mut *self.0).into_bytes())
    }
}

fn send(
    endpoint: OAuthEndpoint, form: Form, cancellation: &Cancellation, timeout: Duration,
) -> Result<FormReply, GoogleAccountError> {
    let budget = RequestBudget::new(cancellation, timeout).map_err(network)?;
    // An account approval can outlive a policy change while the browser or worker is waiting.
    if has_policy_setting() {
        return Err(GoogleAccountError::PolicyBlocked);
    }
    post_form(endpoint, form.into_bytes(), &budget, MAX_REPLY_BYTES).map_err(network)
}

struct Tokens {
    access: Zeroizing<String>,
    lifetime: u64,
    refresh: Option<Zeroizing<String>>,
}

impl Tokens {
    /// A refresh reply may omit the grant, which means the stored one stays in force.
    fn into_record(self, issued_at: u64, previous_refresh: Option<&str>) -> Result<GoogleAccountRecord, GoogleAccountError> {
        let refresh = self.refresh
            .or_else(|| previous_refresh.map(|previous| Zeroizing::new(previous.to_owned())));
        GoogleAccountRecord::new(issued_at, self.lifetime, self.access, refresh)
            .map_err(|_| GoogleAccountError::InvalidReply)
    }
}

#[derive(Deserialize)]
struct ErrorReply {
    error: String,
}

fn parse_token_reply(reply: &FormReply, scope_required: bool) -> Result<Tokens, GoogleAccountError> {
    #[derive(Deserialize)]
    struct TokenReply {
        access_token: Secret,
        token_type: String,
        expires_in: u64,
        #[serde(default)]
        scope: Option<String>,
        #[serde(default)]
        refresh_token: Option<Secret>,
    }

    if reply.status != 200 {
        let code = serde_json::from_slice::<ErrorReply>(&reply.body).ok().map(|failure| failure.error);
        return Err(match (reply.status, code.as_deref()) {
            (400 | 401, Some("invalid_grant")) => GoogleAccountError::ReconsentRequired,
            (400 | 401, Some("invalid_client" | "unauthorized_client")) => GoogleAccountError::InvalidConfiguration,
            (status, _) => GoogleAccountError::Rejected(status),
        });
    }
    let parsed: TokenReply = serde_json::from_slice(&reply.body).map_err(|_| GoogleAccountError::InvalidReply)?;
    if parsed.token_type != "Bearer" || !(1..=MAX_ACCESS_LIFETIME).contains(&parsed.expires_in) {
        return Err(GoogleAccountError::InvalidReply);
    }
    match parsed.scope.as_deref() {
        Some(scope) if !scope.split(' ').any(|granted| granted == GOOGLE_ACCOUNT_SCOPE) => {
            return Err(GoogleAccountError::ScopeNotGranted);
        }
        None if scope_required => return Err(GoogleAccountError::InvalidReply),
        _ => {}
    }
    Ok(Tokens {
        access: parsed.access_token.0,
        lifetime: parsed.expires_in,
        refresh: parsed.refresh_token.map(|refresh| refresh.0),
    })
}

/// One approved connection attempt: an open loopback receiver and the consent link for it.
pub struct GoogleConnection {
    pending: Pending,
    authorization_url: String,
    client_id: String,
    project: String,
    client_secret: Option<Zeroizing<String>>,
    token_endpoint: OAuthEndpoint,
}

impl GoogleConnection {
    /// Opens the single-use receiver on 127.0.0.1 and prepares the consent link.
    ///
    /// `approved` is the user's answer to the destination review for this attempt. Nothing is
    /// opened, generated or contacted without it, or while an institutional policy is in force.
    pub fn begin(
        registration: &GoogleDesktopRegistration, institution_policy_configured: bool, approved: bool,
    ) -> Result<Self, GoogleAccountError> {
        if institution_policy_configured || has_policy_setting() {
            return Err(GoogleAccountError::PolicyBlocked);
        }
        let (pending, authorization_url) = Pending::start_registered(
            (registration.client_id(), registration.project()), false, |_| true, approved,
        ).map_err(callback_error)?;
        if !authorization_url.starts_with(AUTHORIZATION_PREFIX) {
            return Err(GoogleAccountError::InvalidConfiguration);
        }
        Ok(Self {
            pending,
            authorization_url,
            client_id: registration.client_id.clone(),
            project: registration.project.clone(),
            client_secret: registration.client_secret.clone(),
            token_endpoint: token_route(),
        })
    }

    /// The link to open in the user's browser. It carries the PKCE challenge, never the verifier.
    pub fn authorization_url(&self) -> &str {
        &self.authorization_url
    }

    /// Run on a worker. Waits for the browser to return, then exchanges the code once.
    /// Cancellation closes the receiver and stops before or during the exchange.
    pub fn complete(self, cancellation: &Cancellation) -> Result<GoogleAccountRecord, GoogleAccountError> {
        let Self { pending, client_id, project, client_secret, token_endpoint, .. } = self;
        let grant = pending.wait(|| cancellation.is_cancelled()).map_err(callback_error)?;
        if grant.client_id != client_id || grant.project != project {
            return Err(GoogleAccountError::InvalidCallback);
        }
        let remaining = grant.expires_at.checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero()).ok_or(GoogleAccountError::TimedOut)?;
        let mut form = Form::new();
        form.field("grant_type", "authorization_code");
        form.field("client_id", &client_id);
        form.field("redirect_uri", &grant.redirect_uri);
        form.field("code", &grant.code);
        form.field("code_verifier", &grant.verifier);
        if let Some(secret) = &client_secret {
            form.field("client_secret", secret);
        }
        drop(grant);
        // Sample the lease start before the request so transport time cannot extend it.
        let issued_at = unix_now()?;
        let reply = send(token_endpoint, form, cancellation, remaining.min(EXCHANGE_TIMEOUT))?;
        if cancellation.is_cancelled() {
            return Err(GoogleAccountError::Cancelled);
        }
        parse_token_reply(&reply, true)?.into_record(issued_at, None)
    }
}

/// Exchanges the stored grant for a new access token. A rotated grant replaces the stored one.
pub fn refresh_account(
    registration: &GoogleDesktopRegistration, record: &GoogleAccountRecord, cancellation: &Cancellation,
) -> Result<GoogleAccountRecord, GoogleAccountError> {
    refresh_at(token_route(), registration, record, cancellation)
}

fn refresh_at(
    endpoint: OAuthEndpoint, registration: &GoogleDesktopRegistration, record: &GoogleAccountRecord,
    cancellation: &Cancellation,
) -> Result<GoogleAccountRecord, GoogleAccountError> {
    let refresh = record.refresh_token().ok_or(GoogleAccountError::ReconsentRequired)?;
    let mut form = Form::new();
    form.field("grant_type", "refresh_token");
    form.field("refresh_token", refresh);
    registration.add_client(&mut form);
    let issued_at = unix_now()?;
    let reply = send(endpoint, form, cancellation, EXCHANGE_TIMEOUT)?;
    parse_token_reply(&reply, false)?.into_record(issued_at, Some(refresh))
}

/// Asks Google to withdraw the stored grant. A token Google already considers invalid counts
/// as withdrawn, so the local record can be removed afterwards.
pub fn revoke_account(record: &GoogleAccountRecord, cancellation: &Cancellation) -> Result<(), GoogleAccountError> {
    revoke_at(revoke_route(), record, cancellation)
}

fn revoke_at(
    endpoint: OAuthEndpoint, record: &GoogleAccountRecord, cancellation: &Cancellation,
) -> Result<(), GoogleAccountError> {
    let mut form = Form::new();
    form.field("token", record.revocable_token());
    let reply = send(endpoint, form, cancellation, EXCHANGE_TIMEOUT)?;
    let already_invalid = reply.status == 400
        && serde_json::from_slice::<ErrorReply>(&reply.body).is_ok_and(|failure| failure.error == "invalid_token");
    if (200..300).contains(&reply.status) || already_invalid {
        Ok(())
    } else {
        Err(GoogleAccountError::Rejected(reply.status))
    }
}

/// What the stored record says without contacting Google.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionStatus {
    NotConnected,
    /// The access token is usable until `expires_at`. `renewable` means a grant is stored.
    Connected { expires_at: u64, renewable: bool },
    /// The access token lapsed. `renewable` tells whether it can be renewed without the browser.
    Expired { renewable: bool },
}

pub fn connection_status(
    store: &GoogleAccountStore, registration: &GoogleDesktopRegistration, now: u64,
) -> Result<ConnectionStatus, GoogleAccountError> {
    let Some(record) = store.read(registration.slot())? else { return Ok(ConnectionStatus::NotConnected) };
    let renewable = record.refresh_token().is_some();
    Ok(match record.access_at(now) {
        Some(_) => ConnectionStatus::Connected { expires_at: record.expires_at(), renewable },
        None => ConnectionStatus::Expired { renewable },
    })
}

/// Returns the bearer credential for a Gemini request, or `None` when no account is connected.
///
/// A token inside its lease is returned without any network use. A lapsed one is renewed once
/// with the stored grant and saved, unless another window changed the record meanwhile.
/// Renewal waits on the network, so a window thread uses `leased_access` instead.
pub fn stored_access(
    store: &GoogleAccountStore, registration: &GoogleDesktopRegistration,
    institution_policy_configured: bool, cancellation: &Cancellation,
) -> Result<Option<ApiKey>, GoogleAccountError> {
    access_at(token_route(), store, registration, institution_policy_configured, cancellation, unix_now()?)
}

/// What a window can use right now without any network request.
pub enum LeasedAccess {
    NotConnected,
    Ready(ApiKey),
    /// The lease is ending and a stored grant can renew it. Call `stored_access` off the
    /// window thread to renew it.
    RenewalNeeded,
}

/// Reads the stored lease only. A lapsed lease without a grant asks for the browser again.
pub fn leased_access(
    store: &GoogleAccountStore, registration: &GoogleDesktopRegistration, now: u64,
) -> Result<LeasedAccess, GoogleAccountError> {
    let Some(record) = store.read(registration.slot())? else { return Ok(LeasedAccess::NotConnected) };
    if let Some(token) = live_token(&record, now) {
        return bearer(registration, token).map(LeasedAccess::Ready);
    }
    if record.refresh_token().is_none() {
        return Err(GoogleAccountError::ReconsentRequired);
    }
    Ok(LeasedAccess::RenewalNeeded)
}

/// The access token while it stays valid for at least the renewal margin.
fn live_token(record: &GoogleAccountRecord, now: u64) -> Option<&str> {
    record.access_at(now.saturating_add(REFRESH_MARGIN))?;
    record.access_at(now)
}

fn bearer(registration: &GoogleDesktopRegistration, token: &str) -> Result<ApiKey, GoogleAccountError> {
    ApiKey::google_account_bearer(Zeroizing::new(token.to_owned()), registration.project())
        .map_err(|_| GoogleAccountError::InvalidReply)
}

fn access_at(
    endpoint: OAuthEndpoint, store: &GoogleAccountStore, registration: &GoogleDesktopRegistration,
    institution_policy_configured: bool, cancellation: &Cancellation, now: u64,
) -> Result<Option<ApiKey>, GoogleAccountError> {
    let slot = registration.slot();
    let seen = store.fingerprint(slot)?;
    let Some(record) = store.read(slot)? else { return Ok(None) };
    if let Some(token) = live_token(&record, now) {
        return bearer(registration, token).map(Some);
    }
    if institution_policy_configured {
        return Err(GoogleAccountError::PolicyBlocked);
    }
    let renewed = match refresh_at(endpoint, registration, &record, cancellation) {
        Ok(renewed) => renewed,
        Err(GoogleAccountError::ReconsentRequired) if record.refresh_token().is_some() => {
            // Google refused the stored grant. The record keeps its lease without the grant, so
            // no window renews it again until the user connects in the browser. A record another
            // window replaced meanwhile, such as a new connection, is left as it is.
            if !store.write_if_unchanged(slot, seen, &record.without_grant())? {
                return Err(GoogleAccountError::Changed);
            }
            return Err(GoogleAccountError::ReconsentRequired);
        }
        Err(failure) => return Err(failure),
    };
    if !store.write_if_unchanged(slot, seen, &renewed)? {
        return Err(GoogleAccountError::Changed);
    }
    let token = renewed.access_at(renewed.issued_at()).ok_or(GoogleAccountError::InvalidReply)?;
    bearer(registration, token).map(Some)
}

#[cfg(test)]
#[path = "google_account_tests.rs"]
mod tests;
