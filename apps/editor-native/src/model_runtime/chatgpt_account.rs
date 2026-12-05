//! Connects a ChatGPT account to OpenAI text requests through OpenAI's "Sign in with ChatGPT".
//!
//! OpenAI offers this flow to open-source tools and personal projects that run locally. The
//! editor registers itself as an agent of the user's ChatGPT account, and its requests draw on
//! that account's ChatGPT plan instead of an API key. The sign-in happens in the user's browser;
//! the editor never sees a password and has no client secret.
//!
//! A plan token reaches only streamed text requests (see `winhttp::post_event_stream`). Tool and
//! structured-output requests keep needing an OpenAI API key.
use std::{
    fmt,
    time::{Duration, Instant},
};

use serde::Deserialize;
use zeroize::Zeroizing;

use super::{
    ApiKey, Cancellation, ModelFailure, RequestBudget,
    chatgpt_oauth::{self, PLAN_SCOPE, Pending, RESOURCE},
    google_account::{Form, Secret, unix_now},
    google_desktop_oauth,
    institutional_policy::has_policy_setting,
    model_credentials::{
        CredentialError,
        chatgpt_account_store::{ChatGptAccountRecord, ChatGptAccountStore, ChatGptAgent, MAX_ACCESS_LIFETIME},
    },
    winhttp::google_oauth_transport::{FormReply, OAuthEndpoint, post_form},
};

/// Every destination a connection or a request can contact, for the review shown before it starts.
pub const CONNECTION_DESTINATIONS: [&str; 4] = [
    chatgpt_oauth::AUTHORIZE_URL,
    "https://auth.openai.com/api/accounts/oauth/token",
    "https://auth.openai.com/api/accounts/oauth/revoke",
    "https://api.openai.com/v1/responses",
];
/// The permissions requested from the ChatGPT account.
pub const CHATGPT_ACCOUNT_SCOPES: &str = chatgpt_oauth::SCOPES;
/// How long the browser step may take before the loopback receiver closes.
pub const CONSENT_TIME_LIMIT: Duration = Duration::from_secs(600);

const MAX_REPLY_BYTES: usize = 16 * 1024;
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(30);
/// OpenAI documents `expires_in` on every token reply. Without it, assume the shortest lease.
const DEFAULT_LIFETIME: u64 = 3600;
/// Renew this long before the lease ends, so a request never starts with a token about to lapse.
const REFRESH_MARGIN: u64 = 300;
/// Refresh errors after which the stored session is of no more use (OpenAI's errors page).
const TERMINAL_GRANT_ERRORS: [&str; 6] = [
    "invalid_grant", "invalid_refresh_token", "token_expired",
    "refresh_token_expired", "refresh_token_invalidated", "refresh_token_reused",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatGptAccountError {
    PolicyBlocked,
    ApprovalRequired,
    Unavailable,
    InvalidCallback,
    Denied,
    Cancelled,
    TimedOut,
    PlanNotGranted,
    /// The session ended at OpenAI (revoked, expired, or disconnected in ChatGPT's settings).
    ReconsentRequired,
    /// A lapsed lease is being renewed off the window thread. The next request can use it.
    Renewing,
    InvalidClient,
    Rejected(u16),
    Network(ModelFailure),
    InvalidReply,
    Changed,
    Clock,
    Storage(CredentialError),
}

impl fmt::Display for ChatGptAccountError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ChatGptAccountError::*;
        match self {
            PolicyBlocked => output.write_str("기관 전송 정책이 설정된 환경에서는 ChatGPT 계정 연결을 사용할 수 없습니다."),
            ApprovalRequired => output.write_str("ChatGPT 계정 연결 주소를 먼저 확인해야 합니다."),
            Unavailable => output.write_str("이 PC에서 ChatGPT 계정 연결을 시작할 수 없습니다."),
            InvalidCallback => output.write_str("브라우저에서 돌아온 ChatGPT 인증 응답을 확인할 수 없습니다."),
            Denied => output.write_str("브라우저에서 ChatGPT 계정 연결을 허용하지 않았습니다."),
            Cancelled => output.write_str("ChatGPT 계정 연결을 취소했습니다."),
            TimedOut => output.write_str("ChatGPT 계정 연결 시간이 초과되었습니다."),
            PlanNotGranted => output.write_str("ChatGPT 요금제 사용 권한을 허용하지 않아 연결을 저장하지 않았습니다."),
            ReconsentRequired => output.write_str("ChatGPT 계정 연결이 만료되었거나 해제되었습니다. 다시 연결하세요."),
            Renewing => output.write_str("ChatGPT 계정 토큰을 갱신하고 있습니다. 잠시 뒤 다시 요청하세요."),
            InvalidClient => output.write_str("OpenAI가 이 PC의 앱 등록을 거절했습니다. 다시 연결하세요."),
            Rejected(status) => write!(output, "OpenAI 인증 서버가 HTTP {status}로 응답했습니다."),
            Network(failure) => write!(output, "OpenAI 인증 서버에 연결하지 못했습니다. {failure}"),
            InvalidReply => output.write_str("OpenAI 인증 서버의 응답을 해석할 수 없습니다."),
            Changed => output.write_str("다른 창에서 ChatGPT 계정 연결이 바뀌어 이번 결과를 저장하지 않았습니다."),
            Clock => output.write_str("이 PC의 시계를 확인할 수 없습니다."),
            Storage(error) => write!(output, "ChatGPT 계정 연결을 저장소에서 처리하지 못했습니다. {error}"),
        }
    }
}

impl std::error::Error for ChatGptAccountError {}

impl From<CredentialError> for ChatGptAccountError {
    fn from(error: CredentialError) -> Self {
        Self::Storage(error)
    }
}

fn callback_error(error: google_desktop_oauth::Error) -> ChatGptAccountError {
    use google_desktop_oauth::Error::*;
    match error {
        Configuration | Entropy | Loopback => ChatGptAccountError::Unavailable,
        ApprovalRequired => ChatGptAccountError::ApprovalRequired,
        InvalidCallback => ChatGptAccountError::InvalidCallback,
        Denied => ChatGptAccountError::Denied,
        Closed => ChatGptAccountError::Cancelled,
        TimedOut => ChatGptAccountError::TimedOut,
    }
}

fn network(failure: ModelFailure) -> ChatGptAccountError {
    match failure {
        ModelFailure::Cancelled => ChatGptAccountError::Cancelled,
        ModelFailure::TimedOut => ChatGptAccountError::TimedOut,
        other => ChatGptAccountError::Network(other),
    }
}

fn clock() -> Result<u64, ChatGptAccountError> {
    unix_now().map_err(|_| ChatGptAccountError::Clock)
}

/// Returns this profile's agent identity, creating and saving a new installation ID the first
/// time. The installation ID is kept across disconnects so OpenAI sees one installation.
pub fn agent_identity(store: &ChatGptAccountStore) -> Result<ChatGptAgent, ChatGptAccountError> {
    if let Some(agent) = store.agent()? {
        return Ok(agent);
    }
    let host_id = chatgpt_oauth::new_host_id().map_err(callback_error)?;
    let agent = ChatGptAgent::new(host_id, None)?;
    match store.save_agent(&agent) {
        // Another window may have saved its own ID first. That ID wins.
        Ok(()) | Err(CredentialError::InvalidEntry) => {}
        Err(error) => return Err(error.into()),
    }
    store.agent()?.ok_or(ChatGptAccountError::Changed)
}

fn send(
    endpoint: OAuthEndpoint, form: Form, cancellation: &Cancellation, timeout: Duration,
) -> Result<FormReply, ChatGptAccountError> {
    let budget = RequestBudget::new(cancellation, timeout).map_err(network)?;
    // An approval can outlive a policy change while the browser or worker is waiting.
    if has_policy_setting() {
        return Err(ChatGptAccountError::PolicyBlocked);
    }
    post_form(endpoint, form.into_bytes(), &budget, MAX_REPLY_BYTES).map_err(network)
}

#[derive(Deserialize)]
struct ErrorReply {
    error: String,
}

fn error_code(reply: &FormReply) -> Option<String> {
    serde_json::from_slice::<ErrorReply>(&reply.body).ok().map(|failure| failure.error)
}

/// Reads a token reply. `previous` is the stored record of a renewal: a reply without a new
/// refresh token keeps the stored one.
fn parse_token_reply(
    reply: &FormReply, client_id: &str, issued_at: u64, previous: Option<&ChatGptAccountRecord>,
) -> Result<ChatGptAccountRecord, ChatGptAccountError> {
    #[derive(Deserialize)]
    struct TokenReply {
        access_token: Secret,
        #[serde(default)]
        refresh_token: Option<Secret>,
        #[serde(default)]
        expires_in: Option<u64>,
        #[serde(default)]
        scope: Option<String>,
    }

    if reply.status != 200 {
        let code = error_code(reply);
        return Err(match (reply.status, code.as_deref()) {
            (400..=499, Some(code)) if TERMINAL_GRANT_ERRORS.contains(&code) => ChatGptAccountError::ReconsentRequired,
            (401, _) if previous.is_some() => ChatGptAccountError::ReconsentRequired,
            (400 | 401, Some("invalid_client" | "unauthorized_client")) => ChatGptAccountError::InvalidClient,
            (status, _) => ChatGptAccountError::Rejected(status),
        });
    }
    let parsed: TokenReply = serde_json::from_slice(&reply.body).map_err(|_| ChatGptAccountError::InvalidReply)?;
    let lifetime = parsed.expires_in.unwrap_or(DEFAULT_LIFETIME);
    if !(1..=MAX_ACCESS_LIFETIME).contains(&lifetime) {
        return Err(ChatGptAccountError::InvalidReply);
    }
    // A sign-in must grant plan usage. A renewal that names scopes must still include it; one
    // that names none keeps the grant (OpenAI: omit `scope` to retain it).
    match parsed.scope.as_deref() {
        Some(scope) if !scope.split_ascii_whitespace().any(|granted| granted == PLAN_SCOPE) => {
            return Err(ChatGptAccountError::PlanNotGranted);
        }
        None if previous.is_none() => return Err(ChatGptAccountError::PlanNotGranted),
        _ => {}
    }
    let refresh = match (parsed.refresh_token, previous) {
        (Some(refresh), _) => refresh.0,
        (None, Some(previous)) => Zeroizing::new(previous.refresh_token().to_owned()),
        (None, None) => return Err(ChatGptAccountError::InvalidReply),
    };
    ChatGptAccountRecord::new(issued_at, lifetime, client_id.to_owned(), parsed.access_token.0, refresh)
        .map_err(|_| ChatGptAccountError::InvalidReply)
}

/// One approved sign-in attempt: an open loopback receiver and the consent link for it.
pub struct ChatGptConnection {
    pending: Pending,
    authorization_url: String,
    token_endpoint: OAuthEndpoint,
}

impl ChatGptConnection {
    /// Opens the single-use receiver on 127.0.0.1 and prepares the consent link.
    ///
    /// `approved` is the user's answer to the destination review for this attempt. Nothing is
    /// opened, generated or contacted without it, or while an institutional policy is in force.
    pub fn begin(
        agent: &ChatGptAgent, institution_policy_configured: bool, approved: bool,
    ) -> Result<Self, ChatGptAccountError> {
        if institution_policy_configured || has_policy_setting() {
            return Err(ChatGptAccountError::PolicyBlocked);
        }
        let (pending, authorization_url) =
            Pending::start(agent.host_id(), agent.client_id(), approved).map_err(callback_error)?;
        Ok(Self { pending, authorization_url, token_endpoint: OAuthEndpoint::CHATGPT_TOKEN })
    }

    /// The link to open in the user's browser. It carries the PKCE challenge, never the verifier.
    pub fn authorization_url(&self) -> &str {
        &self.authorization_url
    }

    /// Run on a worker. Waits for the browser to return, then exchanges the code once. The
    /// record names the client OpenAI issued, which the caller saves with the agent identity.
    pub fn complete(self, cancellation: &Cancellation) -> Result<ChatGptAccountRecord, ChatGptAccountError> {
        let Self { pending, token_endpoint, .. } = self;
        let grant = pending.wait(|| cancellation.is_cancelled()).map_err(callback_error)?;
        let remaining = grant.expires_at.checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero()).ok_or(ChatGptAccountError::TimedOut)?;
        let mut form = Form::new();
        form.field("grant_type", "authorization_code");
        form.field("code", &grant.code);
        form.field("client_id", &grant.client_id);
        form.field("code_verifier", &grant.verifier);
        form.field("redirect_uri", &grant.redirect_uri);
        form.field("resource", RESOURCE);
        let client_id = grant.client_id.clone();
        drop(grant);
        // Sample the lease start before the request so transport time cannot extend it.
        let issued_at = clock()?;
        let reply = send(token_endpoint, form, cancellation, remaining.min(EXCHANGE_TIMEOUT))?;
        if cancellation.is_cancelled() {
            return Err(ChatGptAccountError::Cancelled);
        }
        parse_token_reply(&reply, &client_id, issued_at, None)
    }
}

/// Exchanges the stored refresh token for new tokens. OpenAI rotates the refresh token, so the
/// result must replace the stored record before anyone renews again.
pub fn refresh_account(
    record: &ChatGptAccountRecord, cancellation: &Cancellation,
) -> Result<ChatGptAccountRecord, ChatGptAccountError> {
    refresh_at(OAuthEndpoint::CHATGPT_TOKEN, record, cancellation)
}

fn refresh_at(
    endpoint: OAuthEndpoint, record: &ChatGptAccountRecord, cancellation: &Cancellation,
) -> Result<ChatGptAccountRecord, ChatGptAccountError> {
    let mut form = Form::new();
    form.field("grant_type", "refresh_token");
    form.field("client_id", record.client_id());
    form.field("refresh_token", record.refresh_token());
    form.field("resource", RESOURCE);
    let issued_at = clock()?;
    let reply = send(endpoint, form, cancellation, EXCHANGE_TIMEOUT)?;
    parse_token_reply(&reply, record.client_id(), issued_at, Some(record))
}

/// Asks OpenAI to end the stored session. OpenAI answers 200 also for a token that is already
/// invalid, so success means the session is gone either way.
pub fn revoke_account(record: &ChatGptAccountRecord, cancellation: &Cancellation) -> Result<(), ChatGptAccountError> {
    revoke_at(OAuthEndpoint::CHATGPT_REVOKE, record, cancellation)
}

fn revoke_at(
    endpoint: OAuthEndpoint, record: &ChatGptAccountRecord, cancellation: &Cancellation,
) -> Result<(), ChatGptAccountError> {
    let mut form = Form::new();
    form.field("token", record.refresh_token());
    form.field("token_type_hint", "refresh_token");
    form.field("client_id", record.client_id());
    let reply = send(endpoint, form, cancellation, EXCHANGE_TIMEOUT)?;
    if (200..300).contains(&reply.status) {
        Ok(())
    } else {
        Err(ChatGptAccountError::Rejected(reply.status))
    }
}

/// What a window can use right now without any network request.
pub enum LeasedAccess {
    NotConnected,
    Ready(ApiKey),
    /// The lease is ending. Call `stored_access` off the window thread to renew it.
    RenewalNeeded,
}

fn bearer(token: &str) -> Result<ApiKey, ChatGptAccountError> {
    ApiKey::chatgpt_account_bearer(Zeroizing::new(token.to_owned())).map_err(|_| ChatGptAccountError::InvalidReply)
}

/// The access token while it stays valid for at least the renewal margin.
fn live_token(record: &ChatGptAccountRecord, now: u64) -> Option<&str> {
    record.access_at(now.saturating_add(REFRESH_MARGIN))?;
    record.access_at(now)
}

/// Reads the stored lease only.
pub fn leased_access(store: &ChatGptAccountStore, now: u64) -> Result<LeasedAccess, ChatGptAccountError> {
    let Some(record) = store.read()? else { return Ok(LeasedAccess::NotConnected) };
    match live_token(&record, now) {
        Some(token) => bearer(token).map(LeasedAccess::Ready),
        None => Ok(LeasedAccess::RenewalNeeded),
    }
}

/// Returns the bearer credential for an OpenAI text request, or `None` when no account is
/// connected. A token inside its lease is returned without any network use; a lapsed one is
/// renewed once and saved, unless another window changed the record meanwhile. A session OpenAI
/// ended is removed, so the user connects again in the browser.
pub fn stored_access(
    store: &ChatGptAccountStore, institution_policy_configured: bool, cancellation: &Cancellation,
) -> Result<Option<ApiKey>, ChatGptAccountError> {
    access_at(OAuthEndpoint::CHATGPT_TOKEN, store, institution_policy_configured, cancellation, clock()?)
}

fn access_at(
    endpoint: OAuthEndpoint, store: &ChatGptAccountStore, institution_policy_configured: bool,
    cancellation: &Cancellation, now: u64,
) -> Result<Option<ApiKey>, ChatGptAccountError> {
    let seen = store.fingerprint()?;
    let Some(record) = store.read()? else { return Ok(None) };
    if let Some(token) = live_token(&record, now) {
        return bearer(token).map(Some);
    }
    if institution_policy_configured {
        return Err(ChatGptAccountError::PolicyBlocked);
    }
    let renewed = match refresh_at(endpoint, &record, cancellation) {
        Ok(renewed) => renewed,
        Err(ChatGptAccountError::ReconsentRequired) => {
            // A record another window replaced meanwhile, such as a new connection, stays.
            store.delete_if_unchanged(seen)?;
            return Err(ChatGptAccountError::ReconsentRequired);
        }
        Err(failure) => return Err(failure),
    };
    if !store.write_if_unchanged(seen, &renewed)? {
        return Err(ChatGptAccountError::Changed);
    }
    let token = renewed.access_at(renewed.issued_at()).ok_or(ChatGptAccountError::InvalidReply)?;
    bearer(token).map(Some)
}

#[cfg(test)]
#[path = "chatgpt_account_tests.rs"]
mod tests;
