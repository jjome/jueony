use std::{
    borrow::Cow,
    collections::HashMap,
    ffi::c_void,
    mem::size_of,
    ptr::{self, NonNull},
    slice,
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{ERROR_INVALID_DATA, ERROR_IO_PENDING, GetLastError},
        Networking::WinHttp::{
            ERROR_WINHTTP_TIMEOUT, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
            WINHTTP_ASYNC_RESULT, WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING,
            WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE, WINHTTP_CALLBACK_STATUS_READ_COMPLETE,
            WINHTTP_CALLBACK_STATUS_REQUEST_ERROR, WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE,
            WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_FLAG_ASYNC,
            WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_CONTEXT_VALUE,
            WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER,
            WINHTTP_QUERY_CONTENT_TYPE, WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle,
            WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
            WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetStatusCallback,
            WinHttpSetTimeouts,
        },
    },
    core::{Error, PCWSTR, Result as WindowsResult, w},
};
use zeroize::Zeroizing;

use super::{ApiKey, ModelFailure, ModelSelection, ProviderId, RequestBudget};

#[path = "google_oauth_transport.rs"]
pub(super) mod google_oauth_transport;
#[path = "response_observation.rs"]
pub(super) mod response_observation;

const READ_CHUNK: usize = 8192;
pub(super) const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const CANCEL_POLL: Duration = Duration::from_millis(25);

#[derive(Clone, Copy)]
pub(super) enum Endpoint {
    Official(ProviderId),
    LocalChat(std::num::NonZeroU16),
    #[cfg(any(all(test, feature = "model-loopback-tests"), feature = "native-isolated-desktop-tests"))]
    Loopback(ProviderId, u16),
}

impl Endpoint {
    fn connection(self) -> Result<(&'static str, u16, WINHTTP_OPEN_REQUEST_FLAGS), ModelFailure> {
        Ok(match self {
            Self::Official(provider) => {
                let host = match provider {
                    ProviderId::OpenAiResponses => "api.openai.com",
                    ProviderId::AnthropicMessages => "api.anthropic.com",
                    ProviderId::GeminiGenerateContent => "generativelanguage.googleapis.com",
                    ProviderId::HyperClovaChatCompletions => "clovastudio.stream.ntruss.com",
                    ProviderId::OpenAiCompatibleLoopback(_) => return Err(ModelFailure::InvalidModel),
                };
                (host, 443, WINHTTP_FLAG_SECURE)
            }
            Self::LocalChat(port) => ("127.0.0.1", port.get(), WINHTTP_OPEN_REQUEST_FLAGS(0)),
            #[cfg(any(all(test, feature = "model-loopback-tests"), feature = "native-isolated-desktop-tests"))]
            Self::Loopback(_, port) => ("127.0.0.1", port, WINHTTP_OPEN_REQUEST_FLAGS(0)),
        })
    }

    fn provider(self) -> ProviderId {
        match self {
            Self::Official(provider) => provider,
            Self::LocalChat(port) => ProviderId::OpenAiCompatibleLoopback(port),
            #[cfg(any(all(test, feature = "model-loopback-tests"), feature = "native-isolated-desktop-tests"))]
            Self::Loopback(provider, _) => provider,
        }
    }

    fn path(selection: &ModelSelection) -> Cow<'static, str> {
        match selection.provider() {
            ProviderId::OpenAiResponses => Cow::Borrowed("/v1/responses"),
            ProviderId::OpenAiCompatibleLoopback(_) => Cow::Borrowed("/v1/chat/completions"),
            ProviderId::AnthropicMessages => Cow::Borrowed("/v1/messages"),
            ProviderId::GeminiGenerateContent => Cow::Owned(format!(
                "/v1beta/models/{}:generateContent", selection.name(),
            )),
            ProviderId::HyperClovaChatCompletions => Cow::Owned(format!(
                "/v3/chat-completions/{}", selection.name(),
            )),
        }
    }

    pub(super) fn destination(selection: &ModelSelection) -> String {
        if let ProviderId::OpenAiCompatibleLoopback(port) = selection.provider() {
            return format!("http://127.0.0.1:{port}{}", Self::path(selection));
        }
        let (host, _, _) = Self::Official(selection.provider()).connection().expect("official provider");
        format!("https://{host}{}", Self::path(selection))
    }
}

pub(super) fn post_json(
    endpoint: Endpoint,
    selection: &ModelSelection,
    key: &ApiKey,
    body: Vec<u8>,
    budget: &RequestBudget<'_>,
) -> Result<Vec<u8>, ModelFailure> {
    post(endpoint, selection, Some(key), body, budget, false)
}

/// Posts a streamed Responses request for a ChatGPT account and returns the whole event stream.
/// This is the only route a ChatGPT account token travels on.
pub(super) fn post_event_stream(
    endpoint: Endpoint,
    selection: &ModelSelection,
    key: &ApiKey,
    body: Vec<u8>,
    budget: &RequestBudget<'_>,
) -> Result<Vec<u8>, ModelFailure> {
    post(endpoint, selection, Some(key), body, budget, true)
}

pub(super) fn post_loopback_json(
    selection: &ModelSelection,
    body: Vec<u8>,
    budget: &RequestBudget<'_>,
) -> Result<Vec<u8>, ModelFailure> {
    let ProviderId::OpenAiCompatibleLoopback(port) = selection.provider() else {
        return Err(ModelFailure::InvalidModel);
    };
    post(Endpoint::LocalChat(port), selection, None, body, budget, false)
}

fn post(
    endpoint: Endpoint,
    selection: &ModelSelection,
    key: Option<&ApiKey>,
    body: Vec<u8>,
    budget: &RequestBudget<'_>,
    stream: bool,
) -> Result<Vec<u8>, ModelFailure> {
    let timeout = budget.remaining()?.as_millis().max(1) as i32;
    let local = matches!(endpoint, Endpoint::LocalChat(_));
    if endpoint.provider() != selection.provider() || local != key.is_none() {
        return Err(ModelFailure::InvalidModel);
    }
    // A ChatGPT plan token goes only on the streamed Responses route, and that route carries
    // nothing else. Tool and structured requests stay with API keys.
    if key.is_some_and(ApiKey::is_chatgpt_account) != stream {
        return Err(if stream { ModelFailure::InvalidCredential } else { ModelFailure::AccountUnsupported });
    }
    if stream && endpoint.provider() != ProviderId::OpenAiResponses {
        return Err(ModelFailure::InvalidModel);
    }
    let path: Vec<_> = Endpoint::path(selection).encode_utf16().chain(std::iter::once(0)).collect();
    let session = Handle::new(unsafe {
        WinHttpOpen(w!("Jueony Native"), WINHTTP_ACCESS_TYPE_NO_PROXY,
            PCWSTR::null(), PCWSTR::null(), WINHTTP_FLAG_ASYNC)
    })?;
    unsafe { WinHttpSetTimeouts(session.raw(), timeout, timeout, timeout, timeout) }
        .map_err(window_failure)?;

    let (host, port, flags) = endpoint.connection()?;
    let host: Vec<_> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let connection = Handle::new(unsafe { WinHttpConnect(session.raw(), PCWSTR(host.as_ptr()), port, 0) })?;
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(connection.raw(), w!("POST"), PCWSTR(path.as_ptr()), PCWSTR::null(),
            PCWSTR::null(), ptr::null(), flags)
    })?;
    request.set_option(WINHTTP_OPTION_REDIRECT_POLICY, &WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())?;
    let disabled = WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES;
    request.set_option(WINHTTP_OPTION_DISABLE_FEATURE, &disabled.to_ne_bytes())?;
    add_headers(&request, endpoint.provider(), key, stream)?;

    let (events, callbacks) = mpsc::channel();
    let state = Arc::new(Buffers {
        events,
        body: Zeroizing::new(body),
        read: Mutex::new(Box::new([0; READ_CHUNK])),
    });
    let context = register_callbacks(&request, &state)?;

    budget.remaining()?;
    let length = u32::try_from(state.body.len()).map_err(|_| ModelFailure::InvalidPrompt)?;
    start_async(unsafe {
        WinHttpSendRequest(request.raw(), None, Some(state.body.as_ptr().cast()),
            length, length, context)
    })?;
    if !matches!(wait_for_callback(&callbacks, budget)?, Event::Sent) {
        return Err(invalid_data());
    }

    start_async(unsafe { WinHttpReceiveResponse(request.raw(), ptr::null_mut()) })?;
    if !matches!(wait_for_callback(&callbacks, budget)?, Event::Headers) {
        return Err(invalid_data());
    }
    let status = response_status(&request)?;
    response_observation::record_headers(&request, endpoint, status);
    budget.remaining()?;
    // Failure bodies can echo request data. Return only the typed HTTP status.
    let body = match status {
        200..=299 => {
            require_content_type(&request, if stream { "text/event-stream" } else { "application/json" })?;
            let body = read_body(&request, &state, &callbacks, budget, MAX_RESPONSE_BYTES)?;
            response_observation::record_body(selection, &body);
            body
        }
        401 | 403 => return Err(ModelFailure::Authentication),
        429 => return Err(ModelFailure::RateLimited),
        status => return Err(ModelFailure::HttpStatus(status)),
    };
    budget.remaining()?;
    Ok(body)
}

fn require_content_type(request: &Handle, expected: &str) -> Result<(), ModelFailure> {
    let mut value = [0u16; 256];
    let mut length = size_of_val(&value) as u32;
    unsafe {
        WinHttpQueryHeaders(request.raw(), WINHTTP_QUERY_CONTENT_TYPE, PCWSTR::null(),
            Some(value.as_mut_ptr().cast()), &mut length, ptr::null_mut())
    }.map_err(|_| ModelFailure::InvalidResponse)?;
    let value = String::from_utf16(&value[..length as usize / size_of::<u16>()])
        .map_err(|_| ModelFailure::InvalidResponse)?;
    if !value.split(';').next().is_some_and(|media| media.trim().eq_ignore_ascii_case(expected)) {
        return Err(ModelFailure::InvalidResponse);
    }
    Ok(())
}

fn add_headers(request: &Handle, provider: ProviderId, key: Option<&ApiKey>, stream: bool) -> Result<(), ModelFailure> {
    let mut headers = Zeroizing::new(Vec::new());
    let authentication = match provider {
        ProviderId::OpenAiResponses | ProviderId::HyperClovaChatCompletions => "Authorization: Bearer ",
        ProviderId::AnthropicMessages => "x-api-key: ",
        ProviderId::GeminiGenerateContent => "x-goog-api-key: ",
        ProviderId::OpenAiCompatibleLoopback(_) => "",
    };
    if let Some(key) = key {
        headers.reserve(key.expose().len() + 128);
        match (provider, key.quota_project()) {
            // A connected Google account sends its access token with the registered quota project.
            (ProviderId::GeminiGenerateContent, Some(project)) => {
                headers.extend("Authorization: Bearer ".encode_utf16());
                headers.extend(key.expose().encode_utf16());
                headers.extend("\r\nx-goog-user-project: ".encode_utf16());
                headers.extend(project.encode_utf16());
            }
            (_, Some(_)) => return Err(ModelFailure::InvalidCredential),
            (_, None) => {
                headers.extend(authentication.encode_utf16());
                headers.extend(key.expose().encode_utf16());
            }
        }
        headers.extend("\r\n".encode_utf16());
    }
    if provider == ProviderId::AnthropicMessages {
        headers.extend("anthropic-version: 2026-10-21\r\n".encode_utf16());
    }
    let accept = if stream { "text/event-stream" } else { "application/json" };
    headers.extend(format!("Content-Type: application/json\r\nAccept: {accept}\r\n").encode_utf16());
    unsafe { WinHttpAddRequestHeaders(request.raw(), &headers, WINHTTP_ADDREQ_FLAG_ADD) }
        .map_err(window_failure)
}

fn response_status(request: &Handle) -> Result<u16, ModelFailure> {
    let mut status = 0_u32;
    let mut length = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(request.raw(), WINHTTP_QUERY_FLAG_NUMBER | WINHTTP_QUERY_STATUS_CODE,
            PCWSTR::null(), Some((&mut status as *mut u32).cast()), &mut length, ptr::null_mut())
    }.map_err(window_failure)?;
    u16::try_from(status).map_err(|_| invalid_data())
}

fn read_body(
    request: &Handle,
    state: &Buffers,
    callbacks: &Receiver<Event>,
    budget: &RequestBudget<'_>,
    max_response_bytes: usize,
) -> Result<Vec<u8>, ModelFailure> {
    let mut body = Vec::new();
    loop {
        budget.remaining()?;
        let destination = lock(&state.read).as_mut_ptr();
        // Only one read is outstanding. The callback registry retains the buffer through
        // HANDLE_CLOSING, including when cancellation abandons this wait.
        start_async(unsafe {
            WinHttpReadData(request.raw(), destination.cast(), READ_CHUNK as u32, ptr::null_mut())
        })?;
        let Event::Read(bytes) = wait_for_callback(callbacks, budget)? else {
            return Err(invalid_data());
        };
        if bytes.is_empty() {
            return Ok(body);
        }
        append_response_chunk(&mut body, &bytes, max_response_bytes)?;
    }
}

fn append_response_chunk(body: &mut Vec<u8>, chunk: &[u8], limit: usize) -> Result<(), ModelFailure> {
    if body.len().checked_add(chunk.len()).is_none_or(|length| length > limit) {
        return Err(ModelFailure::ResponseTooLarge);
    }
    body.extend_from_slice(chunk);
    Ok(())
}

struct Handle(NonNull<c_void>);

impl Handle {
    fn new(value: *mut c_void) -> Result<Self, ModelFailure> {
        NonNull::new(value).map(Self).ok_or_else(|| from_code(unsafe { GetLastError() }.0))
    }

    fn raw(&self) -> *mut c_void {
        self.0.as_ptr()
    }

    fn set_option(&self, option: u32, value: &[u8]) -> Result<(), ModelFailure> {
        unsafe { WinHttpSetOption(Some(self.raw()), option, Some(value)) }.map_err(window_failure)
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Handles close in request, connection, session order. WinHTTP later releases the
        // request's remaining callback state through its final HANDLE_CLOSING callback.
        let _ = unsafe { WinHttpCloseHandle(self.raw()) };
    }
}

enum Event {
    Sent,
    Headers,
    Read(Vec<u8>),
    Failed(u32),
}

struct Buffers {
    events: Sender<Event>,
    body: Zeroizing<Vec<u8>>,
    read: Mutex<Box<[u8; READ_CHUNK]>>,
}

static NEXT_REQUEST: AtomicUsize = AtomicUsize::new(1);
static ACTIVE_REQUESTS: LazyLock<Mutex<HashMap<usize, Arc<Buffers>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn register_callbacks(request: &Handle, state: &Arc<Buffers>) -> Result<usize, ModelFailure> {
    let context = NEXT_REQUEST.fetch_update(Ordering::Relaxed, Ordering::Relaxed,
        |current| current.checked_add(1)).map_err(|_| invalid_data())?;
    request.set_option(WINHTTP_OPTION_CONTEXT_VALUE, &context.to_ne_bytes())?;
    lock(&ACTIVE_REQUESTS).insert(context, Arc::clone(state));
    let statuses = WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
        | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
        | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
        | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR
        | WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING;
    let previous = unsafe { WinHttpSetStatusCallback(request.raw(), Some(callback), statuses, 0) };
    if previous.is_some_and(|function| function as usize == usize::MAX) {
        let error = from_code(unsafe { GetLastError() }.0);
        lock(&ACTIVE_REQUESTS).remove(&context);
        return Err(error);
    }
    Ok(context)
}

unsafe extern "system" fn callback(
    _request: *mut c_void,
    context: usize,
    status: u32,
    information: *mut c_void,
    length: u32,
) {
    if status == WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING {
        lock(&ACTIVE_REQUESTS).remove(&context);
        return;
    }
    let Some(state) = lock(&ACTIVE_REQUESTS).get(&context).cloned() else { return };
    let event = match status {
        WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE => Event::Sent,
        WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE => Event::Headers,
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE if length == 0 => Event::Read(Vec::new()),
        WINHTTP_CALLBACK_STATUS_READ_COMPLETE if !information.is_null() && length as usize <= READ_CHUNK => {
            // At READ_COMPLETE the reported bytes remain valid until this callback returns.
            Event::Read(unsafe { slice::from_raw_parts(information.cast(), length as usize) }.to_vec())
        }
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR if !information.is_null()
            && length as usize >= size_of::<WINHTTP_ASYNC_RESULT>() =>
        {
            let result = unsafe { information.cast::<WINHTTP_ASYNC_RESULT>().read_unaligned() };
            Event::Failed(result.dwError)
        }
        WINHTTP_CALLBACK_STATUS_REQUEST_ERROR | WINHTTP_CALLBACK_STATUS_READ_COMPLETE => {
            Event::Failed(ERROR_INVALID_DATA.0)
        }
        _ => return,
    };
    let _ = state.events.send(event);
}

fn wait_for_callback(callbacks: &Receiver<Event>, budget: &RequestBudget<'_>) -> Result<Event, ModelFailure> {
    loop {
        match callbacks.recv_timeout(budget.remaining()?.min(CANCEL_POLL)) {
            Ok(event) => {
                budget.remaining()?;
                return match event {
                    Event::Failed(code) => Err(from_code(code)),
                    event => Ok(event),
                };
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(invalid_data()),
        }
    }
}

fn start_async(result: WindowsResult<()>) -> Result<(), ModelFailure> {
    match result {
        Ok(()) => Ok(()),
        Err(error) if error_code(&error) == ERROR_IO_PENDING.0 => Ok(()),
        Err(error) => Err(window_failure(error)),
    }
}

fn window_failure(error: Error) -> ModelFailure {
    from_code(error_code(&error))
}

fn error_code(error: &Error) -> u32 {
    let result = error.code().0 as u32;
    if result & 0xffff_0000 == 0x8007_0000 { result & 0xffff } else { result }
}

fn from_code(code: u32) -> ModelFailure {
    if code == ERROR_WINHTTP_TIMEOUT { ModelFailure::TimedOut } else { ModelFailure::Transport(code) }
}

fn invalid_data() -> ModelFailure {
    from_code(ERROR_INVALID_DATA.0)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(all(test, feature = "model-loopback-tests"))]
pub(super) fn active_test_requests() -> usize {
    lock(&ACTIVE_REQUESTS).len()
}

#[cfg(test)]
mod destination_tests {
    use super::*;
    use crate::model_runtime::{Cancellation, GenerationRequest, NetworkConsent};

    #[test]
    fn model_fields_cannot_supply_a_server_or_escape_a_route() {
        for invalid in [
            "https://example.invalid/model", "//example.invalid", "api.openai.com@other.invalid",
            "model/../other", "model\\other", "model%2fother", "model?key=x", "model#fragment",
            "model\r\nHost: other.invalid",
        ] {
            for select in [ModelSelection::openai, ModelSelection::anthropic,
                ModelSelection::gemini, ModelSelection::hyperclova] {
                assert_eq!(select(invalid.to_owned()), Err(ModelFailure::InvalidModel));
            }
        }
    }

    #[test]
    fn consent_cannot_be_reused_after_switching_provider_or_model() {
        let approved = ModelSelection::openai("synthetic-model".to_owned()).unwrap();
        let consent = NetworkConsent::from_user_approval(&approved);
        for selection in [
            ModelSelection::openai("other-model".to_owned()).unwrap(),
            ModelSelection::anthropic(approved.name().to_owned()).unwrap(),
        ] {
            let request = GenerationRequest { selection: &selection, prompt: "test", consent: Some(&consent) };
            assert_eq!(request.validate(selection.provider()), Err(ModelFailure::ConsentRequired));
        }
    }

    #[test]
    fn mismatched_transport_provider_stops_before_opening_winhttp() {
        let selection = ModelSelection::gemini("gemini-synthetic".to_owned()).unwrap();
        let key = ApiKey::new("synthetic-key".to_owned()).unwrap();
        let cancellation = Cancellation::default();
        let budget = RequestBudget::new(&cancellation, Duration::from_secs(30)).unwrap();
        assert_eq!(
            post_json(Endpoint::Official(ProviderId::OpenAiResponses), &selection, &key, vec![], &budget),
            Err(ModelFailure::InvalidModel),
        );
    }

    #[test]
    fn winhttp_environment_errors_keep_typed_codes_without_os_messages() {
        use windows::Win32::Networking::WinHttp::{
            ERROR_WINHTTP_CANNOT_CONNECT, ERROR_WINHTTP_NAME_NOT_RESOLVED, ERROR_WINHTTP_SECURE_FAILURE,
        };
        assert_eq!(from_code(ERROR_WINHTTP_TIMEOUT), ModelFailure::TimedOut);
        for code in [ERROR_WINHTTP_CANNOT_CONNECT, ERROR_WINHTTP_NAME_NOT_RESOLVED, ERROR_WINHTTP_SECURE_FAILURE] {
            let error = Error::new(windows::core::HRESULT((0x8007_0000 | code) as i32), "synthetic environment detail");
            let failure = window_failure(error);
            assert_eq!(failure, ModelFailure::Transport(code));
            assert!(!format!("{failure} {failure:?}").contains("synthetic environment detail"));
        }
    }

    #[test]
    fn official_consent_urls_share_the_four_transport_routes() {
        let selections = [
            (ModelSelection::openai("openai-synthetic".to_owned()).unwrap(),
                "https://api.openai.com/v1/responses"),
            (ModelSelection::anthropic("claude-synthetic".to_owned()).unwrap(),
                "https://api.anthropic.com/v1/messages"),
            (ModelSelection::gemini("Gemini-3.8-synthetic_v2".to_owned()).unwrap(),
                "https://generativelanguage.googleapis.com/v1beta/models/Gemini-3.8-synthetic_v2:generateContent"),
            (ModelSelection::hyperclova("HCX-007".to_owned()).unwrap(),
                "https://clovastudio.stream.ntruss.com/v3/chat-completions/HCX-007"),
        ];
        for (selection, expected) in selections {
            assert_eq!(selection.destination(), expected);
            let (_, port, flags) = Endpoint::Official(selection.provider()).connection().unwrap();
            assert_eq!(port, 443);
            assert_eq!(flags, WINHTTP_FLAG_SECURE);
        }
    }
}

#[cfg(test)]
mod response_body_tests {
    use super::*;

    #[test]
    fn response_limit_rejects_overflow_before_growing_the_body() {
        const LIMIT: usize = 8 * 1024;
        let mut body = Vec::new();
        assert_eq!(append_response_chunk(&mut body, &[0; LIMIT + 1], LIMIT),
            Err(ModelFailure::ResponseTooLarge));
        assert_eq!(body.capacity(), 0);

        append_response_chunk(&mut body, &[1; LIMIT - 1], LIMIT).unwrap();
        append_response_chunk(&mut body, &[2], LIMIT).unwrap();
        assert_eq!(body.len(), LIMIT);
        assert_eq!(body.last(), Some(&2));
        let capacity = body.capacity();
        assert_eq!(append_response_chunk(&mut body, &[3], LIMIT), Err(ModelFailure::ResponseTooLarge));
        assert_eq!(body.capacity(), capacity);
        assert_eq!(&body[..LIMIT - 1], &[1; LIMIT - 1]);
        assert_eq!(body.last(), Some(&2));
    }
}
