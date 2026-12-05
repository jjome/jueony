//! Fixed-destination form posts for the connected-account sign-ins (Google and ChatGPT).
//!
//! The model transport above sends JSON to a provider chosen by the approved model. These
//! routes are constants: a caller cannot supply a host, a path or a header.
use super::*;

const GOOGLE_OAUTH_HOST: &str = "oauth2.googleapis.com";
const CHATGPT_OAUTH_HOST: &str = "auth.openai.com";
const FORM_HEADERS: &str = "Content-Type: application/x-www-form-urlencoded\r\nAccept: application/json\r\n";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::model_runtime) struct OAuthEndpoint {
    host: &'static str,
    port: u16,
    secure: bool,
    path: &'static str,
}

impl OAuthEndpoint {
    pub(in crate::model_runtime) const TOKEN: Self =
        Self { host: GOOGLE_OAUTH_HOST, port: 443, secure: true, path: "/token" };
    pub(in crate::model_runtime) const REVOKE: Self =
        Self { host: GOOGLE_OAUTH_HOST, port: 443, secure: true, path: "/revoke" };
    /// The token and revocation routes OpenAI's discovery document names for "Sign in with ChatGPT".
    pub(in crate::model_runtime) const CHATGPT_TOKEN: Self =
        Self { host: CHATGPT_OAUTH_HOST, port: 443, secure: true, path: "/api/accounts/oauth/token" };
    pub(in crate::model_runtime) const CHATGPT_REVOKE: Self =
        Self { host: CHATGPT_OAUTH_HOST, port: 443, secure: true, path: "/api/accounts/oauth/revoke" };

    /// A test-local stand-in for one of the fixed routes.
    #[cfg(all(feature = "model-loopback-tests", any(test, feature = "native-isolated-desktop-tests")))]
    pub(in crate::model_runtime) fn loopback(official: Self, port: u16) -> Self {
        Self { host: "127.0.0.1", port, secure: false, path: official.path }
    }

    /// The reviewed destination shown before a connection starts.
    pub(in crate::model_runtime) fn destination(self) -> String {
        let scheme = if self.secure { "https" } else { "http" };
        if self.port == 443 && self.secure {
            format!("{scheme}://{}{}", self.host, self.path)
        } else {
            format!("{scheme}://{}:{}{}", self.host, self.port, self.path)
        }
    }
}

pub(in crate::model_runtime) struct FormReply {
    pub(in crate::model_runtime) status: u16,
    pub(in crate::model_runtime) body: Zeroizing<Vec<u8>>,
}

/// Posts one URL-encoded form and returns the status with a bounded reply body.
/// Redirects, cookies and platform authentication stay disabled, as for model requests.
pub(in crate::model_runtime) fn post_form(
    endpoint: OAuthEndpoint,
    form: Zeroizing<Vec<u8>>,
    budget: &RequestBudget<'_>,
    max_reply_bytes: usize,
) -> Result<FormReply, ModelFailure> {
    let timeout = budget.remaining()?.as_millis().clamp(1, i32::MAX as u128) as i32;
    let path: Vec<_> = endpoint.path.encode_utf16().chain(std::iter::once(0)).collect();
    let session = Handle::new(unsafe {
        WinHttpOpen(w!("Jueony Native"), WINHTTP_ACCESS_TYPE_NO_PROXY,
            PCWSTR::null(), PCWSTR::null(), WINHTTP_FLAG_ASYNC)
    })?;
    unsafe { WinHttpSetTimeouts(session.raw(), timeout, timeout, timeout, timeout) }
        .map_err(window_failure)?;

    let host: Vec<_> = endpoint.host.encode_utf16().chain(std::iter::once(0)).collect();
    let connection = Handle::new(unsafe {
        WinHttpConnect(session.raw(), PCWSTR(host.as_ptr()), endpoint.port, 0)
    })?;
    let flags = if endpoint.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(connection.raw(), w!("POST"), PCWSTR(path.as_ptr()), PCWSTR::null(),
            PCWSTR::null(), ptr::null(), flags)
    })?;
    request.set_option(WINHTTP_OPTION_REDIRECT_POLICY, &WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())?;
    let disabled = WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES;
    request.set_option(WINHTTP_OPTION_DISABLE_FEATURE, &disabled.to_ne_bytes())?;
    let headers: Vec<u16> = FORM_HEADERS.encode_utf16().collect();
    unsafe { WinHttpAddRequestHeaders(request.raw(), &headers, WINHTTP_ADDREQ_FLAG_ADD) }
        .map_err(window_failure)?;

    let (events, callbacks) = mpsc::channel();
    let state = Arc::new(Buffers {
        events,
        body: form,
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
    budget.remaining()?;

    // Token replies carry credentials. Reserve once so growth leaves no stale copy behind.
    let mut body = Zeroizing::new(Vec::with_capacity(max_reply_bytes));
    let result = loop {
        if let Err(failure) = budget.remaining() {
            break Err(failure);
        }
        let destination = lock(&state.read).as_mut_ptr();
        // One read is outstanding at a time. The registry keeps the buffer alive until
        // HANDLE_CLOSING, as for the JSON transport.
        if let Err(failure) = start_async(unsafe {
            WinHttpReadData(request.raw(), destination.cast(), READ_CHUNK as u32, ptr::null_mut())
        }) {
            break Err(failure);
        }
        let chunk = match wait_for_callback(&callbacks, budget) {
            Ok(Event::Read(bytes)) => Zeroizing::new(bytes),
            Ok(_) => break Err(invalid_data()),
            Err(failure) => break Err(failure),
        };
        if chunk.is_empty() {
            break Ok(());
        }
        if body.len().checked_add(chunk.len()).is_none_or(|length| length > max_reply_bytes) {
            break Err(ModelFailure::ResponseTooLarge);
        }
        body.extend_from_slice(&chunk);
    };
    // Clear the shared chunk only when no read is outstanding. After a failure WinHTTP may
    // still own it until the request handle closes.
    if result.is_ok() {
        lock(&state.read).fill(0);
    }
    result?;
    budget.remaining()?;
    Ok(FormReply { status, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_routes_are_the_two_fixed_google_destinations() {
        assert_eq!(OAuthEndpoint::TOKEN.destination(), "https://oauth2.googleapis.com/token");
        assert_eq!(OAuthEndpoint::REVOKE.destination(), "https://oauth2.googleapis.com/revoke");
        for endpoint in [OAuthEndpoint::TOKEN, OAuthEndpoint::REVOKE] {
            assert!(endpoint.secure);
            assert_eq!((endpoint.host, endpoint.port), ("oauth2.googleapis.com", 443));
        }
    }

    #[test]
    fn chatgpt_routes_are_the_fixed_openai_sign_in_destinations() {
        assert_eq!(OAuthEndpoint::CHATGPT_TOKEN.destination(), "https://auth.openai.com/api/accounts/oauth/token");
        assert_eq!(OAuthEndpoint::CHATGPT_REVOKE.destination(), "https://auth.openai.com/api/accounts/oauth/revoke");
    }

    #[cfg(feature = "model-loopback-tests")]
    #[test]
    fn loopback_stand_in_keeps_the_official_path() {
        let token = OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, 49152);
        assert_eq!(token.destination(), "http://127.0.0.1:49152/token");
        let revoke = OAuthEndpoint::loopback(OAuthEndpoint::REVOKE, 49153);
        assert_eq!(revoke.destination(), "http://127.0.0.1:49153/revoke");
    }
}
