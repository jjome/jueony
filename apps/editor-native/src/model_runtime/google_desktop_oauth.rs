// No application entry point until desktop registration and policy are configured.
#![allow(dead_code)]
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::google_desktop_registration::{GEMINI_OAUTH_DESTINATION, check_desktop_registration};

const CALLBACK: &str = "/gemini/callback";
const SCOPE: &str = "https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fgenerative-language.retriever";
const TTL: Duration = Duration::from_secs(180);
const READ_LIMIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(10);
const MAX_HEADER: usize = 8192;
pub(super) const SYNTHETIC_PROJECT: &str = "synthetic-quota";
// Fixed pages for the browser tab. The connection closes after the body, so no length is sent.
const RECEIVED_PAGE: &str = "HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\n\
    Content-Type: text/html; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\n\r\n\
    <!doctype html><html lang=\"ko\"><meta charset=\"utf-8\"><title>Jueony</title>\
    <p>Google 계정 확인을 받았습니다. 이 탭을 닫고 Jueony로 돌아가세요.</p></html>";
const DENIED_PAGE: &str = "HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\n\
    Content-Type: text/html; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\n\r\n\
    <!doctype html><html lang=\"ko\"><meta charset=\"utf-8\"><title>Jueony</title>\
    <p>Google 계정 연결을 취소했습니다. 이 탭을 닫아도 됩니다.</p></html>";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Error {
    Configuration,
    ApprovalRequired,
    Entropy,
    Loopback,
    InvalidCallback,
    Denied,
    Closed,
    TimedOut,
}

pub(super) struct Pending {
    client_id: String,
    project: String,
    listener: Option<TcpListener>,
    authority: String,
    state: String,
    verifier: Zeroizing<String>,
    expires_at: Instant,
}

// Preserve duplicate fields for the state and authority checks.
struct Callback<'a> {
    method: &'a str,
    path: &'a str,
    hosts: &'a [&'a str],
    states: &'a [&'a str],
    codes: &'a [&'a str],
    errors: &'a [&'a str],
}

pub(super) struct Grant {
    pub(super) client_id: String,
    pub(super) project: String,
    pub(super) expires_at: Instant,
    pub(super) code: Zeroizing<String>,
    pub(super) verifier: Zeroizing<String>,
    pub(super) redirect_uri: String,
}

struct StartupRegistration<'a> {
    configured: Option<(&'a str, &'a str)>,
    selected_project: &'a str,
    selected_destination: &'a str,
    institution_offline: bool,
}

impl<'a> StartupRegistration<'a> {
    fn synthetic(client_id: Option<&'a str>) -> Self {
        let project = SYNTHETIC_PROJECT;
        Self {
            configured: client_id.map(|id| (id, project)),
            selected_project: project,
            selected_destination: GEMINI_OAUTH_DESTINATION,
            institution_offline: false,
        }
    }
}

impl Pending {
    #[cfg(all(test, feature = "model-loopback-tests"))]
    pub(super) fn inject_synthetic_callback<T>(
        client_id: Option<&str>, approved: bool, bind: impl FnOnce(String, String) -> T,
    ) -> Result<(T, Grant), Error> {
        let (mut pending, _) = Self::begin(StartupRegistration::synthetic(client_id), |_| true, approved, |entropy| {
            entropy[..32].fill(1);
            entropy[32..].fill(2);
            Ok(())
        })?;
        let approval = bind(format!("http://{}{CALLBACK}", pending.authority), challenge(&pending.verifier));
        let request = Zeroizing::new(format!(
            "GET {CALLBACK}?state={}&code=synthetic%2Bcode HTTP/1.1\r\nHost: {}",
            pending.state, pending.authority,
        ));
        pending.receive(request.as_bytes()).map(|grant| (approval, grant))
    }

    pub(super) fn start(client_id: Option<&str>, approved: bool) -> Result<(Self, String), Error> {
        Self::begin(StartupRegistration::synthetic(client_id), |_| true, approved, fill_system_entropy)
    }

    /// Product entry for a configured desktop registration. The caller has already shown the
    /// four fixed destinations and holds the user's approval for this one attempt.
    pub(super) fn start_registered(
        configured: (&str, &str), institution_offline: bool,
        allows_destination: impl FnMut(&'static str) -> bool, approved: bool,
    ) -> Result<(Self, String), Error> {
        let registration = StartupRegistration {
            configured: Some(configured),
            selected_project: configured.1,
            selected_destination: GEMINI_OAUTH_DESTINATION,
            institution_offline,
        };
        let (pending, mut url) = Self::begin(registration, allows_destination, approved, fill_system_entropy)?;
        // A desktop registration returns a refresh token only for an explicit offline grant.
        url.push_str("&access_type=offline&prompt=consent");
        Ok((pending, url))
    }

    // Run on a worker. The caller owns the cancellation signal.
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
                                    self.check_wait(&cancelled)?;
                                    let result = self.receive(&header[..end]);
                                    self.check_wait(&cancelled)?;
                                    break result;
                                }
                            }
                            Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
                            _ => break Err(Error::InvalidCallback),
                        }
                    };
                    // Best-effort, fixed response. No request values are reflected.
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
        let mut states = Vec::new();
        let mut codes = Vec::new();
        let mut errors = Vec::new();
        for field in query.split('&') {
            let (name, value) = field.split_once('=').ok_or(Error::InvalidCallback)?;
            let name = decode(name)?;
            let value = decode(value)?;
            match name.as_str() {
                "state" => states.push(value),
                "code" => codes.push(value),
                "error" => errors.push(value),
                _ => {}
            }
        }
        self.complete(Instant::now(), Callback {
            method, path, hosts: &hosts,
            states: &states.iter().map(|value| value.as_str()).collect::<Vec<_>>(),
            codes: &codes.iter().map(|value| value.as_str()).collect::<Vec<_>>(),
            errors: &errors.iter().map(|value| value.as_str()).collect::<Vec<_>>(),
        })
    }

    fn begin(
        registration: StartupRegistration<'_>,
        allows_destination: impl FnMut(&'static str) -> bool,
        approved: bool,
        fill_entropy: impl FnOnce(&mut [u8; 64]) -> Result<(), Error>,
    ) -> Result<(Self, String), Error> {
        let confirmed = check_desktop_registration(
            registration.configured, registration.selected_project, registration.selected_destination,
            registration.institution_offline, allows_destination,
        ).map_err(|_| Error::Configuration)?;
        let client_id = confirmed.client_id();
        if !approved {
            return Err(Error::ApprovalRequired);
        }

        // Tests can inject synthetic bytes without touching the Windows random source.
        let mut entropy = Zeroizing::new([0_u8; 64]);
        fill_entropy(&mut entropy)?;
        let state = base64url(&entropy[..32]);
        let verifier = Zeroizing::new(base64url(&entropy[32..]));
        let challenge = challenge(&verifier);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| Error::Loopback)?;
        listener.set_nonblocking(true).map_err(|_| Error::Loopback)?;
        let port = listener.local_addr().map_err(|_| Error::Loopback)?.port();
        let authority = format!("127.0.0.1:{port}");
        let url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={client_id}\
             &redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fgemini%2Fcallback\
             &response_type=code&scope={SCOPE}&state={state}\
             &code_challenge={challenge}&code_challenge_method=S256"
        );
        Ok((Self {
            client_id: client_id.to_owned(),
            project: confirmed.project().to_owned(),
            listener: Some(listener),
            authority,
            state,
            verifier,
            expires_at: Instant::now() + TTL,
        }, url))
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

        match (callback.codes, callback.errors) {
            ([code], []) if !code.is_empty()
                && code.len() <= 4096
                && code.bytes().all(|byte| byte.is_ascii_graphic()) =>
            {
                let grant = Grant {
                    client_id: self.client_id.clone(),
                    project: self.project.clone(),
                    expires_at: self.expires_at,
                    code: Zeroizing::new((*code).to_owned()),
                    verifier: std::mem::take(&mut self.verifier),
                    redirect_uri: format!("http://{}{CALLBACK}", self.authority),
                };
                self.cancel();
                Ok(grant)
            }
            ([], ["access_denied"]) => {
                self.cancel();
                Err(Error::Denied)
            }
            _ => Err(Error::InvalidCallback),
        }
    }
}

pub(super) fn fill_system_entropy(buffer: &mut [u8; 64]) -> Result<(), Error> {
    use windows::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };

    unsafe { BCryptGenRandom(None, buffer, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(|_| Error::Entropy)
}

pub(super) fn decode(value: &str) -> Result<Zeroizing<String>, Error> {
    // Validate every escape, including values of optional provider fields.
    let mut output = Zeroizing::new(Vec::with_capacity(value.len()));
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        let decoded = match byte {
            b'%' => {
                let mut hex = || bytes.next().and_then(|byte| char::from(byte).to_digit(16))
                    .ok_or(Error::InvalidCallback);
                ((hex()? << 4) | hex()?) as u8
            }
            b'+' => b' ',
            byte => byte,
        };
        if decoded.is_ascii_control() {
            return Err(Error::InvalidCallback);
        }
        output.push(decoded);
    }
    std::str::from_utf8(&output)
        .map(|value| Zeroizing::new(value.to_owned()))
        .map_err(|_| Error::InvalidCallback)
}

pub(super) fn challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

pub(super) fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();
    let mut bits = 0_u16;
    let mut remaining = 0;
    for byte in bytes {
        bits = (bits << 8) | u16::from(*byte);
        remaining += 8;
        while remaining >= 6 {
            remaining -= 6;
            output.push(char::from(ALPHABET[usize::from((bits >> remaining) & 63)]));
        }
    }
    if remaining > 0 {
        output.push(char::from(ALPHABET[usize::from((bits << (6 - remaining)) & 63)]));
    }
    output
}

#[cfg(all(test, feature = "model-loopback-tests"))]
fn fixture() -> (Pending, String) {
    Pending::begin(StartupRegistration::synthetic(Some("123-fixture.apps.googleusercontent.com")), |_| true, true, |entropy| {
        entropy[..32].fill(1);
        entropy[32..].fill(2);
        Ok(())
    }).unwrap()
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn requires_configuration_and_approval_before_entropy_or_listener() {
    for (id, approved, expected) in [
        (None, true, Error::Configuration),
        (Some("bad&state=x.apps.googleusercontent.com"), true, Error::Configuration),
        (Some("123-fixture.apps.googleusercontent.com"), false, Error::ApprovalRequired),
    ] {
        assert_eq!(Pending::begin(StartupRegistration::synthetic(id), |_| true, approved,
            |_| panic!("unexpected entropy")).err(), Some(expected));
    }
    assert_eq!(
        Pending::begin(StartupRegistration::synthetic(Some("123-fixture.apps.googleusercontent.com")),
            |_| true, true, |_| Err(Error::Entropy)).err(),
        Some(Error::Entropy)
    );
}

#[test]
fn registration_gate_fails_closed_before_callback_resources() {
    let unconfigured = StartupRegistration::synthetic(None);
    assert_eq!(Pending::begin(unconfigured, |_| panic!("unexpected policy lookup"), true,
        |_| panic!("unexpected entropy")).err(), Some(Error::Configuration));

    let configured = StartupRegistration::synthetic(Some("123-fixture.apps.googleusercontent.com"));
    let mut checked = Vec::new();
    let denied = "https://oauth2.googleapis.com/token";
    let result = Pending::begin(configured, |destination| {
        checked.push(destination);
        destination != denied
    }, true, |_| panic!("unexpected entropy"));
    assert_eq!(result.err(), Some(Error::Configuration));
    assert_eq!(checked.last().copied(), Some(denied));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn pkce_matches_rfc_and_callback_is_bound_once() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let (mut pending, url) = fixture();
    let addr = pending.listener.as_ref().unwrap().local_addr().unwrap();
    assert_eq!(addr.ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(addr.port(), 0);
    let host = pending.authority.clone();
    let state = pending.state.clone();
    assert!(url.contains(&format!("state={state}")));
    assert!(url.contains(&format!("code_challenge={}", challenge(&pending.verifier))));
    assert!(!url.contains(pending.verifier.as_str()));

    for (method, path, hosts, states, codes, errors) in [
        ("POST", CALLBACK, vec![host.as_str()], vec![state.as_str()], vec!["code"], vec![]),
        ("GET", "/other", vec![host.as_str()], vec![state.as_str()], vec!["code"], vec![]),
        ("GET", CALLBACK, vec!["localhost"], vec![state.as_str()], vec!["code"], vec![]),
        ("GET", CALLBACK, vec![host.as_str(), host.as_str()], vec![state.as_str()], vec!["code"], vec![]),
        ("GET", CALLBACK, vec![host.as_str()], vec!["wrong"], vec!["code"], vec![]),
        ("GET", CALLBACK, vec![host.as_str()], vec![state.as_str(), state.as_str()], vec!["code"], vec![]),
        ("GET", CALLBACK, vec![host.as_str()], vec![state.as_str()], vec!["code", "code"], vec![]),
        ("GET", CALLBACK, vec![host.as_str()], vec![state.as_str()], vec!["code"], vec!["access_denied"]),
    ] {
        let callback = Callback { method, path, hosts: &hosts, states: &states, codes: &codes, errors: &errors };
        assert_eq!(pending.complete(Instant::now(), callback).err(), Some(Error::InvalidCallback));
    }

    let hosts = [host.as_str()];
    let states = [state.as_str()];
    let callback = || Callback {
        method: "GET", path: CALLBACK, hosts: &hosts,
        states: &states, codes: &["synthetic-code"], errors: &[],
    };
    let grant = pending.complete(Instant::now(), callback()).unwrap();
    assert_eq!(grant.code.as_str(), "synthetic-code");
    assert_eq!(grant.verifier.as_str(), base64url(&[2; 32]));
    assert_eq!(grant.redirect_uri, format!("http://{host}{CALLBACK}"));
    assert_eq!(pending.complete(Instant::now(), callback()).err(), Some(Error::Closed));
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn cancellation_expiry_and_denial_close_the_listener_and_erase_verifier() {
    for (index, expected) in [Error::Closed, Error::Closed, Error::Denied].into_iter().enumerate() {
        let (mut pending, _) = fixture();
        let host = pending.authority.clone();
        let state = pending.state.clone();
        let mut now = Instant::now();
        if index == 0 {
            pending.cancel();
        } else if index == 1 {
            now = pending.expires_at;
        }
        let callback = Callback {
            method: "GET", path: CALLBACK, hosts: &[&host], states: &[&state],
            codes: &[], errors: &["access_denied"],
        };
        assert_eq!(pending.complete(now, callback).err(), Some(expected));
        assert!(pending.listener.is_none());
        assert!(pending.verifier.is_empty());
    }
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn reads_one_http_callback_using_system_entropy_on_loopback() {
    use std::net::{Shutdown, TcpStream};

    let (pending, url) = Pending::start(Some("123-fixture.apps.googleusercontent.com"), true).unwrap();
    let addr = pending.listener.as_ref().unwrap().local_addr().unwrap();
    let state = pending.state.clone();
    assert_eq!(state.len(), 43);
    assert_ne!(state, pending.verifier.as_str());
    assert!(!url.contains(pending.verifier.as_str()));

    let worker = thread::spawn(move || pending.wait(|| false));
    for (query, status) in [
        (format!("code=synthetic&state={state}&%73tate=duplicate"), "400"),
        (format!("code=bad%xx&state={state}"), "400"),
        (format!("code=synthetic%2Dcode&state={state}&scope=fixture"), "200"),
    ] {
        let mut client = TcpStream::connect_timeout(&addr, READ_LIMIT).unwrap();
        client.set_read_timeout(Some(READ_LIMIT)).unwrap();
        write!(client, "GET {CALLBACK}?{query} HTTP/1.1\r\nHost: {addr}\r\n\r\n").unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with(&format!("HTTP/1.1 {status} ")));
        assert!(!response.contains(&state));
    }
    assert_eq!(worker.join().unwrap().unwrap().code.as_str(), "synthetic-code");
}

#[cfg(feature = "model-loopback-tests")]
#[test]
fn wait_closes_when_cancelled_or_timed_out() {
    let (pending, _) = fixture();
    assert_eq!(pending.wait(|| true).err(), Some(Error::Closed));

    let (mut pending, _) = fixture();
    pending.expires_at = Instant::now();
    assert_eq!(pending.wait(|| false).err(), Some(Error::TimedOut));
}
