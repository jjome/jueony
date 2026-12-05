use std::{
    fmt,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};

use zeroize::Zeroizing;

#[cfg(windows)]
pub mod institutional_policy;

#[cfg(windows)]
mod anthropic;
#[cfg(windows)]
mod candidate_observation;
#[cfg(windows)]
mod chat_model_settings;
#[cfg(windows)]
mod gemini;
#[cfg(windows)]
pub mod chatgpt_account;
#[cfg(windows)]
mod chatgpt_oauth;
#[cfg(windows)]
pub mod google_account;
#[cfg(windows)]
mod google_desktop_oauth;
#[cfg(windows)]
mod google_desktop_registration;
#[cfg(windows)]
mod hyperclova;
#[cfg(windows)]
pub mod live_diagnostics;
#[cfg(windows)]
pub mod tool_support;
#[cfg(windows)]
mod openai;
#[cfg(windows)]
mod openai_compatible;
#[cfg(windows)]
mod reference_data;
#[cfg(windows)]
#[path = "../model_credentials.rs"]
pub mod model_credentials;
#[cfg(windows)]
pub mod legacy_connections;
#[cfg(windows)]
mod winhttp;
#[cfg(windows)]
pub use anthropic::AnthropicMessages;
#[cfg(windows)]
pub use candidate_observation::{
    BODY_CANDIDATE_INPUT_CHARS, BODY_CANDIDATE_OUTPUT_TOKENS_PER_CALL, BODY_CANDIDATE_TIME_LIMIT, CandidateRunEnd, OpenAiUsage,
    body_candidate_output_token_limit,
    check_candidate_input, remaining_candidate_time,
};
#[cfg(windows)]
pub use chat_model_settings::{ChatModelApproval, ChatModelSettings, ChatModelSettingsError};
#[cfg(windows)]
pub use gemini::GeminiGenerateContent;
#[cfg(windows)]
pub use hyperclova::HyperClovaChatCompletions;
#[cfg(windows)]
pub use openai::{OPENAI_BOOKMARK_MODEL, OpenAiResponses, valid_body_draft};
#[cfg(windows)]
pub use openai_compatible::OpenAiCompatibleLoopback;
#[cfg(windows)]
pub use reference_data::ModelReferenceData;
#[cfg(all(test, windows, feature = "model-loopback-tests"))]
mod tests;
#[cfg(all(test, windows))]
mod provider_boundary_tests;

#[cfg(windows)]
fn is_blank_model_text(text: &str) -> bool {
    // Joiners are still part of visible text in emoji sequences and joined scripts.
    text.chars().all(|ch| ch.is_whitespace() || ch.is_control()
        || matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
}

const MAX_PROMPT_BYTES: usize = 128 * 1024;
const MAX_TIMEOUT: Duration = Duration::from_secs(120);

pub const REPLACE_BODY_TOOL: &str = "replace_body_text";
const MAX_BODY_TOOL_CALLS: usize = 32;

pub struct BodyToolCall {
    pub call_id: String,
    pub slot: usize,
    pub replacement: String,
}

pub use BodyToolCall as OpenAiBodyToolCall;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyToolArguments {
    slot: usize,
    replacement: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderId {
    OpenAiResponses,
    AnthropicMessages,
    GeminiGenerateContent,
    HyperClovaChatCompletions,
    OpenAiCompatibleLoopback(std::num::NonZeroU16),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelSelection {
    provider: ProviderId,
    name: String,
}

impl ModelSelection {
    pub fn openai(name: String) -> Result<Self, ModelFailure> {
        Self::for_provider(ProviderId::OpenAiResponses, name)
    }

    pub fn anthropic(name: String) -> Result<Self, ModelFailure> {
        Self::for_provider(ProviderId::AnthropicMessages, name)
    }

    /// Uses a bare Gemini model name as one path segment.
    pub fn gemini(name: String) -> Result<Self, ModelFailure> {
        Self::for_provider(ProviderId::GeminiGenerateContent, name)
    }

    /// Uses an exact built-in CLOVA Studio Chat Completions v3 model ID.
    pub fn hyperclova(name: String) -> Result<Self, ModelFailure> {
        Self::for_provider(ProviderId::HyperClovaChatCompletions, name)
    }

    pub fn openai_compatible_loopback(
        name: String, port: std::num::NonZeroU16,
    ) -> Result<Self, ModelFailure> {
        Self::for_provider(ProviderId::OpenAiCompatibleLoopback(port), name)
    }

    fn for_provider(provider: ProviderId, name: String) -> Result<Self, ModelFailure> {
        if name.is_empty() || name.len() > 200 {
            return Err(ModelFailure::InvalidModel);
        }
        let valid = match provider {
            ProviderId::GeminiGenerateContent => name.split(['-', '_', '.']).all(|segment| {
                !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }),
            ProviderId::HyperClovaChatCompletions => matches!(name.as_str(), "HCX-005" | "HCX-007" | "HCX-DASH-002"),
            _ => name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte)),
        };
        if !valid {
            return Err(ModelFailure::InvalidModel);
        }
        Ok(Self { provider, name })
    }

    pub fn provider(&self) -> ProviderId {
        self.provider
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the official WinHTTP request destination for UI consent.
    #[cfg(windows)]
    pub fn destination(&self) -> String {
        winhttp::Endpoint::destination(self)
    }
}

pub struct ApiKey(Zeroizing<String>, Option<AccountAccess>);

/// Where a connected-account access token came from. Each one goes only to its own provider.
enum AccountAccess {
    /// A Google account token, sent with its registered quota project.
    Google(Box<str>),
    /// A "Sign in with ChatGPT" token that draws on the user's ChatGPT plan. OpenAI accepts it
    /// only on streamed Responses requests without stored state.
    ChatGpt,
}

impl ApiKey {
    pub fn new(value: String) -> Result<Self, ModelFailure> {
        let value = Zeroizing::new(value);
        if value.is_empty() || value.len() > 4096
            || !value.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(ModelFailure::InvalidCredential);
        }
        Ok(Self(value, None))
    }

    /// Wraps a short-lived Google account access token with its quota project.
    /// Only the Gemini transport sends this value, as a bearer credential.
    #[cfg(windows)]
    fn google_account_bearer(token: Zeroizing<String>, project: &str) -> Result<Self, ModelFailure> {
        let valid_project = (6..=30).contains(&project.len())
            && project.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if token.is_empty() || token.len() > 4096 || !token.bytes().all(|byte| byte.is_ascii_graphic())
            || !valid_project
        {
            return Err(ModelFailure::InvalidCredential);
        }
        Ok(Self(token, Some(AccountAccess::Google(project.into()))))
    }

    /// Wraps a ChatGPT account access token. Only the OpenAI streamed text request sends it.
    #[cfg(windows)]
    fn chatgpt_account_bearer(token: Zeroizing<String>) -> Result<Self, ModelFailure> {
        if token.is_empty() || token.len() > 8192 || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(ModelFailure::InvalidCredential);
        }
        Ok(Self(token, Some(AccountAccess::ChatGpt)))
    }

    /// True for a connected-account access token, which is never written to an API key slot.
    pub fn is_account_access(&self) -> bool {
        self.1.is_some()
    }

    /// True for a ChatGPT account token, which draws on the user's ChatGPT plan.
    pub fn is_chatgpt_account(&self) -> bool {
        matches!(self.1, Some(AccountAccess::ChatGpt))
    }

    fn quota_project(&self) -> Option<&str> {
        match &self.1 {
            Some(AccountAccess::Google(project)) => Some(project),
            _ => None,
        }
    }

    fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("ApiKey([redacted])")
    }
}

/// The configuration UI creates this grant after approval for the exact selected model.
pub struct NetworkConsent(ModelSelection);

impl NetworkConsent {
    pub fn from_user_approval(selection: &ModelSelection) -> Self {
        Self(selection.clone())
    }

    pub fn permits(&self, selection: &ModelSelection) -> bool {
        self.0 == *selection
    }
}

pub struct GenerationRequest<'a> {
    pub selection: &'a ModelSelection,
    pub prompt: &'a str,
    pub consent: Option<&'a NetworkConsent>,
}

impl GenerationRequest<'_> {
    fn validate(&self, provider: ProviderId) -> Result<(), ModelFailure> {
        if !self.consent.is_some_and(|approval| approval.permits(self.selection)) {
            return Err(ModelFailure::ConsentRequired);
        }
        if self.prompt.len() > MAX_PROMPT_BYTES || self.prompt.trim().is_empty() {
            return Err(ModelFailure::InvalidPrompt);
        }
        if self.selection.provider != provider {
            return Err(ModelFailure::InvalidModel);
        }
        Ok(())
    }

    #[cfg(windows)]
    fn encode_references(&self, references: Option<ModelReferenceData>) -> Result<Option<String>, ModelFailure> {
        references.map(|references| references.encode(self.selection)).transpose()
    }

    #[cfg(windows)]
    fn user_message_content(&self, references: Option<ModelReferenceData>) -> Result<serde_json::Value, ModelFailure> {
        use serde_json::json;

        Ok(match self.encode_references(references)? {
            None => json!(self.prompt),
            Some(data) => json!([
                { "type": "text", "text": self.prompt },
                { "type": "text", "text": data },
            ]),
        })
    }
}

pub struct GenerationOutcome {
    pub selection: ModelSelection,
    pub text: String,
}

impl fmt::Debug for GenerationOutcome {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("GenerationOutcome").field("selection", &self.selection)
            .field("text", &"[redacted]").finish()
    }
}

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub trait ProviderPort {
    /// Run on a worker. The request contains only the text explicitly supplied by the caller.
    fn generate(
        &self,
        request: GenerationRequest<'_>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure>;

    /// Sends a separately approved set of citations as user-role reference data.
    #[cfg(windows)]
    fn generate_with_references(
        &self,
        _request: GenerationRequest<'_>,
        _references: ModelReferenceData,
        _key: &ApiKey,
        _cancellation: &Cancellation,
        _timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        Err(ModelFailure::ReferenceDataUnsupported)
    }
}

/// One function the provider must call exactly once, with arguments matching `parameters`.
#[cfg(windows)]
pub struct StrictTool<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub parameters: serde_json::Value,
}

/// A provider request whose only accepted reply is one completed call of the given tool.
/// The caller decodes and validates the returned JSON arguments before any local use.
#[cfg(windows)]
pub trait StrictToolPort {
    fn call_strict_tool(
        &self,
        request: GenerationRequest<'_>,
        references: Option<ModelReferenceData>,
        tool: StrictTool<'_>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
    ) -> Result<String, ModelFailure>;

    /// G131: whether this port may be sent a strict tool request for `selection`. A run asks
    /// before every send. Adapters answer from `tool_support`. A port that does not answer is
    /// refused, so a new port cannot reach a model without tool support by omission.
    fn supports_strict_tool(&self, _selection: &ModelSelection) -> bool {
        false
    }
}

#[cfg(windows)]
mod ports;
#[cfg(windows)]
pub use ports::{BodyToolPort, ShapedTextPort, TextShape};

/// Text generation that also reports the provider's token usage (G086 bounded candidates).
#[cfg(windows)]
pub trait UsageTextPort {
    /// `max_output_tokens` caps one bounded candidate request. `None` keeps the adapter default.
    fn generate_counted(
        &self,
        request: GenerationRequest<'_>,
        key: &ApiKey,
        cancellation: &Cancellation,
        timeout: Duration,
        max_output_tokens: Option<u32>,
    ) -> Result<(GenerationOutcome, OpenAiUsage), ModelFailure>;
}

// A shared port is the port it points to. Jobs receive ports as `Arc<dyn … + Send + Sync>`.
impl<T: ProviderPort + ?Sized> ProviderPort for Arc<T> {
    fn generate(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        (**self).generate(request, key, cancellation, timeout)
    }

    #[cfg(windows)]
    fn generate_with_references(
        &self, request: GenerationRequest<'_>, references: ModelReferenceData, key: &ApiKey,
        cancellation: &Cancellation, timeout: Duration,
    ) -> Result<GenerationOutcome, ModelFailure> {
        (**self).generate_with_references(request, references, key, cancellation, timeout)
    }
}

#[cfg(windows)]
impl<T: StrictToolPort + ?Sized> StrictToolPort for Arc<T> {
    fn call_strict_tool(
        &self, request: GenerationRequest<'_>, references: Option<ModelReferenceData>, tool: StrictTool<'_>,
        key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
    ) -> Result<String, ModelFailure> {
        (**self).call_strict_tool(request, references, tool, key, cancellation, timeout)
    }

    fn supports_strict_tool(&self, selection: &ModelSelection) -> bool {
        (**self).supports_strict_tool(selection)
    }
}

#[cfg(windows)]
impl<T: UsageTextPort + ?Sized> UsageTextPort for Arc<T> {
    fn generate_counted(
        &self, request: GenerationRequest<'_>, key: &ApiKey, cancellation: &Cancellation, timeout: Duration,
        max_output_tokens: Option<u32>,
    ) -> Result<(GenerationOutcome, OpenAiUsage), ModelFailure> {
        (**self).generate_counted(request, key, cancellation, timeout, max_output_tokens)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelFailure {
    InvalidModel,
    InvalidCredential,
    ConsentRequired,
    ReferenceApprovalMismatch,
    ReferenceDataUnsupported,
    InvalidReferenceData,
    InvalidPrompt,
    InvalidTimeout,
    Cancelled,
    TimedOut,
    Authentication,
    RateLimited,
    HttpStatus(u16),
    ProviderStatus(u32),
    Transport(u32),
    ResponseTooLarge,
    EmptyResponse,
    InvalidResponse,
    Incomplete,
    Refused,
    /// The request needs a feature a ChatGPT plan connection does not offer, such as tools.
    AccountUnsupported,
}

impl fmt::Display for ModelFailure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ModelFailure::*;
        match self {
            InvalidModel => output.write_str("선택한 모델 이름을 확인하세요."),
            InvalidCredential => output.write_str("API 키 형식을 확인하세요."),
            ConsentRequired => output.write_str("선택한 모델의 외부 연결을 승인해야 합니다."),
            ReferenceApprovalMismatch => output.write_str("모델과 전송 주소의 인용문 승인을 다시 확인하세요."),
            ReferenceDataUnsupported => output.write_str("선택한 모델 연결은 참고 자료 인용문을 지원하지 않습니다."),
            InvalidReferenceData => output.write_str("승인한 인용문을 모델 요청 형식으로 준비할 수 없습니다."),
            InvalidPrompt => output.write_str("요청 내용과 크기를 확인하세요."),
            InvalidTimeout => output.write_str("모델 요청 시간 제한이 올바르지 않습니다."),
            Cancelled => output.write_str("모델 요청을 취소했습니다."),
            TimedOut => output.write_str("모델 응답 시간이 초과되었습니다."),
            Authentication => output.write_str("모델 연결의 인증 또는 권한을 확인하세요."),
            RateLimited => output.write_str("모델의 요청 한도에 도달했습니다."),
            HttpStatus(code) => write!(output, "모델 제공자가 HTTP {code}로 응답했습니다."),
            ProviderStatus(code) => write!(output, "모델 제공자가 상태 코드 {code}로 응답했습니다."),
            Transport(code) => write!(output, "모델 제공자에 연결할 수 없습니다. ({code})"),
            ResponseTooLarge => output.write_str("모델 응답이 허용 크기를 초과했습니다."),
            EmptyResponse => output.write_str("모델 응답에 표시할 문장이 없습니다."),
            InvalidResponse => output.write_str("모델 응답을 해석할 수 없습니다."),
            Incomplete => output.write_str("모델 응답이 완료되지 않았습니다."),
            Refused => output.write_str("모델이 응답을 거절했습니다."),
            AccountUnsupported => output.write_str(
                "ChatGPT 계정 연결로는 이 기능을 쓸 수 없습니다. 이 기능에는 OpenAI API 키를 입력하세요.",
            ),
        }
    }
}

impl std::error::Error for ModelFailure {}

struct RequestBudget<'a> {
    cancellation: &'a Cancellation,
    deadline: Instant,
}

impl<'a> RequestBudget<'a> {
    fn new(cancellation: &'a Cancellation, timeout: Duration) -> Result<Self, ModelFailure> {
        if timeout.is_zero() || timeout > MAX_TIMEOUT {
            return Err(ModelFailure::InvalidTimeout);
        }
        Ok(Self { cancellation, deadline: Instant::now() + timeout })
    }

    fn remaining(&self) -> Result<Duration, ModelFailure> {
        if self.cancellation.is_cancelled() {
            return Err(ModelFailure::Cancelled);
        }
        self.deadline.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())
            .ok_or(ModelFailure::TimedOut)
    }
}
