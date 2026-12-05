//! The browser half of "Sign in with ChatGPT": the consent link and the single-use loopback
//! receiver that takes the authorization code back.
//!
//! OpenAI registers the editor as an agent of the user's ChatGPT account on the first sign-in
//! (`client_id=dynamic_agent_client`) and returns the issued client ID with the code. Later
//! sign-ins reuse that ID and the same installation ID. There is no client secret.
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::thread;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use super::google_desktop_oauth::{Error, base64url, challenge, decode, fill_system_entropy};

pub(super) const AUTHORIZE_URL: &str = "https://auth.openai.com/api/accounts/authorize";
/// The callback path of a new registration. An issued client keeps the path it was issued for,
/// and only the port may change between sign-ins.
pub(super) const CALLBACK: &str = "/auth/callback";
pub(super) const DYNAMIC_CLIENT: &str = "dynamic_agent_client";
/// The API the tokens are bound to, sent on the authorization and every token request.
pub(super) const RESOURCE: &str = "https://api.openai.com/v1";
/// The grant that lets requests draw on the user's ChatGPT plan.
pub(super) const PLAN_SCOPE: &str = "chatgpt.tokens.use.direct";
pub(super) const SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// The name OpenAI shows the user for a first registration.
pub(super) const AGENT_NAME: &str = "Jueony";
const TTL: Duration = Duration::from_secs(600);
const READ_LIMIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(10);
const MAX_HEADER: usize = 8192;
const MAX_CLIENT_ID: usize = 256;
const RECEIVED_PAGE: &str = "HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\n\
    Content-Type: text/html; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\n\r\n\
    <!doctype html><html lang=\"ko\"><meta charset=\"utf-8\"><title>Jueony</title>\
    <p>ChatGPT 계정 확인을 받았습니다. 이 탭을 닫고 Jueony로 돌아가세요.</p></html>";
const DENIED_PAGE: &str = "HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\n\
    Content-Type: text/html; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\n\r\n\
    <!doctype html><html lang=\"ko\"><meta charset=\"utf-8\"><title>Jueony</title>\
    <p>ChatGPT 계정 연결을 취소했습니다. 이 탭을 닫아도 됩니다.</p></html>";

/// A client ID or installation ID that can travel in a URL query without escaping.
pub(super) fn valid_identifier(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_CLIENT_ID
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
}

/// A fresh installation ID in the `urn:uuid:` form OpenAI accepts. It is made once per profile.
pub(super) fn new_host_id() -> Result<String, Error> {
    let mut entropy = Zeroizing::new([0_u8; 64]);
    fill_system_entropy(&mut entropy)?;
    Ok(uuid_v4(&entropy[..16]))
}

fn uuid_v4(bytes: &[u8]) -> String {
    let mut id = [0_u8; 16];
    id.copy_from_slice(&bytes[..16]);
    id[6] = (id[6] & 0x0f) | 0x40;
    id[8] = (id[8] & 0x3f) | 0x80;
    let hex: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("urn:uuid:{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

pub(super) struct Pending {
    listener: Option<TcpListener>,
    authority: String,
    state: String,
    verifier: Zeroizing<String>,
    /// The issued client signing in again, or `None` for a new registration.
    client_id: Option<String>,
    expires_at: Instant,
}

pub(super) struct Grant {
    /// The issued client: named by the callback, or the one that signed in again.
    pub(super) client_id: String,
    pub(super) expires_at: Instant,
    pub(super) code: Zeroizing<String>,
    pub(super) verifier: Zeroizing<String>,
    pub(super) redirect_uri: String,
}

struct Callback<'a> {
    method: &'a str,
    path: &'a str,
    hosts: &'a [&'a str],
    states: &'a [&'a str],
    codes: &'a [&'a str],
    clients: &'a [&'a str],
    errors: &'a [&'a str],
}

impl Pending {
    /// Opens the receiver on 127.0.0.1 and returns the consent link for it. `approved` is the
    /// user's answer to the destination review; nothing is generated or opened without it.
    pub(super) fn start(host_id: &str, client_id: Option<&str>, approved: bool) -> Result<(Self, String), Error> {
        Self::begin(host_id, client_id, approved, fill_system_entropy)
    }

    fn begin(
        host_id: &str, client_id: Option<&str>, approved: bool,
        mut fill_entropy: impl FnMut(&mut [u8; 64]) -> Result<(), Error>,
    ) -> Result<(Self, String), Error> {
        if !valid_identifier(host_id) || client_id.is_some_and(|id| !valid_identifier(id) || id == DYNAMIC_CLIENT) {
            return Err(Error::Configuration);
        }
        if !approved {
            return Err(Error::ApprovalRequired);
        }
        let mut entropy = Zeroizing::new([0_u8; 64]);
        fill_entropy(&mut entropy)?;
        let state = base64url(&entropy[..32]);
        let verifier = Zeroizing::new(base64url(&entropy[32..]));
        // The nonce binds an ID token to this attempt. The editor keeps no ID token, but OpenAI
        // asks for a fresh random value on every attempt.
        let mut more = Zeroizing::new([0_u8; 64]);
        fill_entropy(&mut more)?;
        let nonce = base64url(&more[..32]);
        let challenge = challenge(&verifier);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| Error::Loopback)?;
        listener.set_nonblocking(true).map_err(|_| Error::Loopback)?;
        let port = listener.local_addr().map_err(|_| Error::Loopback)?.port();
        let authority = format!("127.0.0.1:{port}");
        let scope = SCOPES.replace(' ', "%20");
        let mut url = format!(
            "{AUTHORIZE_URL}?client_id={}&ext_agent_host_id={}&response_type=code\
             &redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fauth%2Fcallback\
             &scope={scope}&resource=https%3A%2F%2Fapi.openai.com%2Fv1\
             &state={state}&nonce={nonce}&code_challenge_method=S256&code_challenge={challenge}",
            client_id.unwrap_or(DYNAMIC_CLIENT), host_id.replace(':', "%3A"),
        );
        // The name hint belongs to a new registration only.
        if client_id.is_none() {
            url.push_str("&agent_name_hint=");
            url.push_str(AGENT_NAME);
        }
        Ok((Self {
            listener: Some(listener),
            authority,
            state,
            verifier,
            client_id: client_id.map(str::to_owned),
            expires_at: Instant::now() + TTL,
        }, url))
    }

    /// Run on a worker. The caller owns the cancellation signal.
    pub(super) fn wait(mut self, cancelled: impl Fn() -> bool) -> Result<Grant, Error> {
        loop {
            self.check_wait(&cancelled)?;
            match self.listener.as_ref().ok_or(Error::Closed)?.accept() {
                Ok((mut stream, peer)) if peer.ip() == Ipv4Addr::LOCALHOST => {
                    stream.set_nonblocking(true).map_err(|_| Error::Loopback)?;
                    let read_deadline = Instant::now() + READ_LIMIT;
                    let mut header = Zeroizing::new(Vec::with_capacity(MAX_HEADER));
                    let mut chunk = Zeroizing::new([0_u8; 1024]);
                    let result = loop {
                        self.check_wait(&cancelled)?;
                        if Instant::now() >= read_deadline {
                            break Err(Error::InvalidCallback);
                        }
                        match stream.read(chunk.as_mut_slice()) {
                            Ok(count) if count > 0 && header.len() + count <= MAX_HEADER => {
                                header.extend_from_slice(&chunk[..count]);
                                if let Some(end) = header.windows(4).position(|part| part == b"\r\n\r\n") {
                                    break self.receive(&header[..end]);
                                }
                            }
                            Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
                            _ => break Err(Error::InvalidCallback),
                        }
                    };
                    // A fixed response. No request values are reflected.
                    let response = match &result {
                        Ok(_) => RECEIVED_PAGE.as_bytes(),
                        Err(Error::Denied) => DENIED_PAGE.as_bytes(),
                        _ => b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Length: 0\r\n\r\n".as_slice(),
                    };
                    let _ = stream.write_all(response);
                    if !matches!(&result, Err(Error::InvalidCallback)) {
                        return result;
                    }
                }
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
                Err(_) => return Err(Error::Loopback),
            }
        }
    }

    fn check_wait(&self, cancelled: &impl Fn() -> bool) -> Result<(), Error> {
        if cancelled() {
            return Err(Error::Closed);
        }
        if Instant::now() >= self.expires_at {
            return Err(Error::TimedOut);
        }
        Ok(())
    }

    fn receive(&mut self, header: &[u8]) -> Result<Grant, Error> {
        let header = std::str::from_utf8(header).map_err(|_| Error::InvalidCallback)?;
        let mut lines = header.split("\r\n");
        let mut request = lines.next().ok_or(Error::InvalidCallback)?.split(' ');
        let method = request.next().ok_or(Error::InvalidCallback)?;
        let target = request.next().ok_or(Error::InvalidCallback)?;
        if request.next() != Some("HTTP/1.1") || request.next().is_some()
            || !target.bytes().all(|byte| byte.is_ascii_graphic() && byte != b'#')
        {
            return Err(Error::InvalidCallback);
        }
        let (path, query) = target.split_once('?').ok_or(Error::InvalidCallback)?;
        let mut hosts = Vec::new();
        for line in lines {
            let (name, value) = line.split_once(':').ok_or(Error::InvalidCallback)?;
            if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                || !value.bytes().all(|byte| byte == b'\t' || (b' '..=b'~').contains(&byte))
                || name.eq_ignore_ascii_case("Transfer-Encoding")
                || name.eq_ignore_ascii_case("Content-Length")
            {
                return Err(Error::InvalidCallback);
            }
            if name.eq_ignore_ascii_case("Host") {
                hosts.push(value.trim_matches([' ', '\t']));
            }
        }
        let (mut states, mut codes, mut clients, mut errors) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for field in query.split('&') {
            let (name, value) = field.split_once('=').ok_or(Error::InvalidCallback)?;
            let name = decode(name)?;
            let value = decode(value)?;
            match name.as_str() {
                "state" => states.push(value),
                "code" => codes.push(value),
                "client_id" => clients.push(value),
                "error" => errors.push(value),
                _ => {}
            }
        }
        fn view(values: &[Zeroizing<String>]) -> Vec<&str> {
            values.iter().map(|value| value.as_str()).collect()
        }
        let (states, codes, clients, errors) = (view(&states), view(&codes), view(&clients), view(&errors));
        self.complete(Instant::now(), Callback {
            method, path, hosts: &hosts, states: &states, codes: &codes, clients: &clients, errors: &errors,
        })
    }

    fn cancel(&mut self) {
        self.listener.take();
        self.verifier = Zeroizing::new(String::new());
    }

    fn complete(&mut self, now: Instant, callback: Callback<'_>) -> Result<Grant, Error> {
        if self.listener.is_none() || now >= self.expires_at {
            self.cancel();
            return Err(Error::Closed);
        }
        if callback.method != "GET"
            || callback.path != CALLBACK
            || callback.hosts != [self.authority.as_str()]
            || callback.states != [self.state.as_str()]
        {
            return Err(Error::InvalidCallback);
        }
        if let ([], [_]) = (callback.codes, callback.errors) {
            // OpenAI's guide: do not exchange anything after an error callback.
            self.cancel();
            return Err(Error::Denied);
        }
        // A new registration must bring the issued ID. A sign-in again may omit it, and one that
        // names another client is refused.
        let client_id = match (callback.clients, self.client_id.as_deref()) {
            ([named], None) if valid_identifier(named) && *named != DYNAMIC_CLIENT => (*named).to_owned(),
            ([], Some(saved)) => saved.to_owned(),
            ([named], Some(saved)) if *named == saved => saved.to_owned(),
            _ => return Err(Error::InvalidCallback),
        };
        match (callback.codes, callback.errors) {
            ([code], []) if !code.is_empty() && code.len() <= 4096 && code.bytes().all(|byte| byte.is_ascii_graphic()) => {
                let grant = Grant {
                    client_id,
                    expires_at: self.expires_at,
                    code: Zeroizing::new((*code).to_owned()),
                    verifier: std::mem::take(&mut self.verifier),
                    redirect_uri: format!("http://{}{CALLBACK}", self.authority),
                };
                self.cancel();
                Ok(grant)
            }
            _ => Err(Error::InvalidCallback),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "urn:uuid:01234567-89ab-4cde-8f01-23456789abcd";

    fn fixture(client: Option<&str>) -> (Pending, String) {
        Pending::begin(HOST, client, true, |entropy| {
            entropy[..32].fill(1);
            entropy[32..].fill(2);
            Ok(())
        }).unwrap()
    }

    fn callback<'a>(
        hosts: &'a [&'a str], states: &'a [&'a str], codes: &'a [&'a str], clients: &'a [&'a str],
    ) -> Callback<'a> {
        Callback { method: "GET", path: CALLBACK, hosts, states, codes, clients, errors: &[] }
    }

    #[test]
    fn installation_ids_are_version_4_urns() {
        let id = uuid_v4(&[0xff; 16]);
        assert_eq!(id, "urn:uuid:ffffffff-ffff-4fff-bfff-ffffffffffff");
        assert!(valid_identifier(&id));
        let fresh = new_host_id().unwrap();
        assert!(fresh.starts_with("urn:uuid:") && fresh.len() == 45 && fresh != new_host_id().unwrap());
    }

    #[test]
    fn needs_valid_identifiers_and_approval_before_entropy_or_listener() {
        for (host, client, approved, expected) in [
            ("", None, true, Error::Configuration),
            ("bad host", None, true, Error::Configuration),
            (HOST, Some("bad&x=y"), true, Error::Configuration),
            (HOST, Some(DYNAMIC_CLIENT), true, Error::Configuration),
            (HOST, None, false, Error::ApprovalRequired),
        ] {
            assert_eq!(Pending::begin(host, client, approved, |_| panic!("unexpected entropy")).err(), Some(expected));
        }
    }

    #[test]
    fn a_new_registration_link_names_the_dynamic_client_and_the_app() {
        let (pending, url) = fixture(None);
        let port = pending.listener.as_ref().unwrap().local_addr().unwrap().port();
        assert!(url.starts_with("https://auth.openai.com/api/accounts/authorize?client_id=dynamic_agent_client&"));
        assert!(url.contains("&ext_agent_host_id=urn%3Auuid%3A01234567-89ab-4cde-8f01-23456789abcd&"));
        assert!(url.contains(&format!("&redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fauth%2Fcallback&")));
        assert!(url.contains("&scope=openid%20profile%20email%20offline_access%20resource.invoke%20chatgpt.tokens.use.direct&"));
        assert!(url.contains("&resource=https%3A%2F%2Fapi.openai.com%2Fv1&"));
        assert!(url.contains(&format!("&state={}&", pending.state)));
        assert!(url.contains("&nonce="));
        assert!(url.contains(&format!("&code_challenge_method=S256&code_challenge={}", challenge(&pending.verifier))));
        assert!(url.ends_with("&agent_name_hint=Jueony"));
        assert!(!url.contains(pending.verifier.as_str()));

        let (_, again) = fixture(Some("oaiapp_synthetic"));
        assert!(again.contains("?client_id=oaiapp_synthetic&"));
        assert!(!again.contains("agent_name_hint"));
    }

    #[test]
    fn a_new_registration_takes_the_issued_client_from_the_callback() {
        let (mut pending, _) = fixture(None);
        let host = pending.authority.clone();
        let state = pending.state.clone();
        let (hosts, states) = ([host.as_str()], [state.as_str()]);
        for clients in [&[][..], &[DYNAMIC_CLIENT][..], &["bad id"][..], &["a", "b"][..]] {
            let attempt = callback(&hosts, &states, &["code"], clients);
            assert_eq!(pending.complete(Instant::now(), attempt).err(), Some(Error::InvalidCallback), "{clients:?}");
        }
        let attempt = callback(&hosts, &states, &["synthetic-code"], &["oaiapp_issued"]);
        let grant = pending.complete(Instant::now(), attempt).unwrap();
        assert_eq!((grant.client_id.as_str(), grant.code.as_str()), ("oaiapp_issued", "synthetic-code"));
        assert_eq!(grant.redirect_uri, format!("http://{host}{CALLBACK}"));
        assert_eq!(grant.verifier.as_str(), base64url(&[2; 32]));
        let attempt = callback(&hosts, &states, &["synthetic-code"], &["oaiapp_issued"]);
        assert_eq!(pending.complete(Instant::now(), attempt).err(), Some(Error::Closed));
    }

    #[test]
    fn signing_in_again_keeps_the_saved_client_and_refuses_another() {
        let (mut pending, _) = fixture(Some("oaiapp_saved"));
        let host = pending.authority.clone();
        let state = pending.state.clone();
        let (hosts, states) = ([host.as_str()], [state.as_str()]);
        let other = callback(&hosts, &states, &["code"], &["oaiapp_other"]);
        assert_eq!(pending.complete(Instant::now(), other).err(), Some(Error::InvalidCallback));
        let omitted = callback(&hosts, &states, &["code"], &[]);
        assert_eq!(pending.complete(Instant::now(), omitted).unwrap().client_id, "oaiapp_saved");
    }

    #[test]
    fn wrong_request_shapes_are_ignored_and_an_error_callback_ends_the_attempt() {
        let (mut pending, _) = fixture(None);
        let host = pending.authority.clone();
        let state = pending.state.clone();
        for (method, path, hosts, states) in [
            ("POST", CALLBACK, vec![host.as_str()], vec![state.as_str()]),
            ("GET", "/callback", vec![host.as_str()], vec![state.as_str()]),
            ("GET", CALLBACK, vec!["localhost"], vec![state.as_str()]),
            ("GET", CALLBACK, vec![host.as_str()], vec!["wrong"]),
            ("GET", CALLBACK, vec![host.as_str()], vec![state.as_str(), state.as_str()]),
        ] {
            let attempt = Callback { method, path, hosts: &hosts, states: &states, codes: &["c"], clients: &["oaiapp_x"], errors: &[] };
            assert_eq!(pending.complete(Instant::now(), attempt).err(), Some(Error::InvalidCallback));
        }
        let denied = Callback {
            method: "GET", path: CALLBACK, hosts: &[&host], states: &[&state], codes: &[], clients: &[], errors: &["access_denied"],
        };
        assert_eq!(pending.complete(Instant::now(), denied).err(), Some(Error::Denied));
        assert!(pending.listener.is_none() && pending.verifier.is_empty());
    }

    #[cfg(feature = "model-loopback-tests")]
    #[test]
    fn reads_one_http_callback_on_loopback() {
        use std::net::{Shutdown, TcpStream};

        let (pending, _) = Pending::start(HOST, None, true).unwrap();
        let addr = pending.listener.as_ref().unwrap().local_addr().unwrap();
        let state = pending.state.clone();
        let worker = thread::spawn(move || pending.wait(|| false));
        for (query, status) in [
            (format!("code=synthetic&state={state}"), "400"),
            (format!("code=synthetic&state={state}&client_id=oaiapp_x&state=again"), "400"),
            (format!("code=synthetic%2Dcode&state={state}&client_id=oaiapp_issued&scope=x"), "200"),
        ] {
            let mut client = TcpStream::connect_timeout(&addr, READ_LIMIT).unwrap();
            client.set_read_timeout(Some(READ_LIMIT)).unwrap();
            write!(client, "GET {CALLBACK}?{query} HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            assert!(response.starts_with(&format!("HTTP/1.1 {status} ")), "{query}");
            assert!(!response.contains(&state));
        }
        let grant = worker.join().unwrap().unwrap();
        assert_eq!((grant.code.as_str(), grant.client_id.as_str()), ("synthetic-code", "oaiapp_issued"));
    }

    #[test]
    fn wait_closes_when_cancelled_or_timed_out() {
        let (pending, _) = fixture(None);
        assert_eq!(pending.wait(|| true).err(), Some(Error::Closed));
        let (mut pending, _) = fixture(None);
        pending.expires_at = Instant::now();
        assert_eq!(pending.wait(|| false).err(), Some(Error::TimedOut));
    }
}
