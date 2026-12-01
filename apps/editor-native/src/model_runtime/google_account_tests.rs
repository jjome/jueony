use super::*;

const CLIENT: &str = "100-synthetic.apps.googleusercontent.com";
const PROJECT: &str = "synthetic-quota";
const SECRET: &str = "synthetic-client-secret";
const ACCESS: &str = "synthetic-access-token";
const REFRESH: &str = "synthetic-refresh-token";

fn registration(secret: Option<&str>) -> GoogleDesktopRegistration {
    GoogleDesktopRegistration::new(CLIENT.to_owned(), PROJECT.to_owned(),
        secret.map(|value| Zeroizing::new(value.to_owned()))).unwrap()
}

fn reply(status: u16, body: &str) -> FormReply {
    FormReply { status, body: Zeroizing::new(body.as_bytes().to_vec()) }
}

fn token_body(extra: &str) -> String {
    format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":3599,"scope":"{GOOGLE_ACCOUNT_SCOPE}"{extra}}}"#)
}

#[test]
fn registration_accepts_the_small_form_and_the_console_download() {
    let flat = format!(r#"{{"client_id":"{CLIENT}","project":"{PROJECT}"}}"#);
    let parsed = GoogleDesktopRegistration::parse(flat.as_bytes()).unwrap();
    assert_eq!((parsed.client_id(), parsed.project()), (CLIENT, PROJECT));
    assert!(parsed.client_secret.is_none());

    let downloaded = format!(
        r#"{{"installed":{{"client_id":"{CLIENT}","project_id":"{PROJECT}","client_secret":"{SECRET}",
        "auth_uri":"https://accounts.google.com/o/oauth2/auth","token_uri":"https://oauth2.googleapis.com/token",
        "auth_provider_x509_cert_url":"https://www.googleapis.com/oauth2/v1/certs","redirect_uris":["http://localhost"]}}}}"#
    );
    let parsed = GoogleDesktopRegistration::parse(downloaded.as_bytes()).unwrap();
    assert_eq!(parsed.client_secret.as_ref().map(|secret| secret.as_str()), Some(SECRET));
    assert_eq!(parsed.slot(), registration(None).slot());
    assert!(!format!("{parsed:?}").contains(SECRET));
}

#[test]
fn registration_rejects_other_servers_bad_identifiers_and_unknown_fields() {
    for body in [
        String::new(),
        "[]".to_owned(),
        format!(r#"{{"client_id":"{CLIENT}"}}"#),
        format!(r#"{{"client_id":"{CLIENT}","project":"{PROJECT}","endpoint":"https://example.invalid"}}"#),
        format!(r#"{{"client_id":"bad&state=x.apps.googleusercontent.com","project":"{PROJECT}"}}"#),
        format!(r#"{{"client_id":"{CLIENT}","project":"Bad_Project"}}"#),
        format!(r#"{{"client_id":"{CLIENT}","project":"{PROJECT}","client_secret":""}}"#),
        format!(r#"{{"client_id":"{CLIENT}","project":"{PROJECT}","client_secret":"has space"}}"#),
        format!(r#"{{"installed":{{"client_id":"{CLIENT}","project_id":"{PROJECT}","token_uri":"https://example.invalid/token"}}}}"#),
        format!(r#"{{"installed":{{"client_id":"{CLIENT}","project_id":"{PROJECT}","auth_uri":"https://example.invalid/auth"}}}}"#),
        format!(r#"{{"web":{{"client_id":"{CLIENT}","project_id":"{PROJECT}"}}}}"#),
    ] {
        assert_eq!(GoogleDesktopRegistration::parse(body.as_bytes()).err(),
            Some(GoogleAccountError::InvalidConfiguration), "{body}");
    }
    let long_secret = Zeroizing::new("s".repeat(MAX_SECRET_BYTES + 1));
    assert!(GoogleDesktopRegistration::new(CLIENT.to_owned(), PROJECT.to_owned(), Some(long_secret)).is_err());
}

#[test]
fn registration_file_must_be_an_absolute_bounded_path() {
    assert_eq!(GoogleDesktopRegistration::load(Path::new("relative.json")).err(),
        Some(GoogleAccountError::InvalidConfiguration));
    let scratch = tempfile::tempdir().unwrap();
    let missing = scratch.path().join("missing.json");
    assert_eq!(GoogleDesktopRegistration::load(&missing).err(), Some(GoogleAccountError::InvalidConfiguration));

    let path = scratch.path().join("registration.json");
    std::fs::write(&path, format!(r#"{{"client_id":"{CLIENT}","project":"{PROJECT}","client_secret":"{SECRET}"}}"#)).unwrap();
    let loaded = GoogleDesktopRegistration::load(&path).unwrap();
    assert_eq!((loaded.client_id(), loaded.project()), (CLIENT, PROJECT));

    let oversized = scratch.path().join("oversized.json");
    std::fs::write(&oversized, vec![b' '; MAX_REGISTRATION_BYTES + 1]).unwrap();
    assert_eq!(GoogleDesktopRegistration::load(&oversized).err(), Some(GoogleAccountError::InvalidConfiguration));
}

#[test]
fn form_fields_are_percent_encoded_and_the_client_secret_is_optional() {
    let mut form = Form::new();
    form.field("grant_type", "refresh_token");
    form.field("refresh_token", "1//synthetic+value&x=y z");
    registration(None).add_client(&mut form);
    let bytes = form.into_bytes();
    assert_eq!(std::str::from_utf8(&bytes).unwrap(),
        format!("grant_type=refresh_token&refresh_token=1%2F%2Fsynthetic%2Bvalue%26x%3Dy%20z&client_id={CLIENT}"));

    let mut form = Form::new();
    registration(Some(SECRET)).add_client(&mut form);
    let bytes = form.into_bytes();
    assert_eq!(std::str::from_utf8(&bytes).unwrap(), format!("client_id={CLIENT}&client_secret={SECRET}"));
}

#[test]
fn token_reply_requires_bearer_lease_and_the_requested_scope() {
    let tokens = parse_token_reply(&reply(200, &token_body(&format!(r#","refresh_token":"{REFRESH}","id_token":"ignored""#))), true).unwrap();
    assert_eq!((tokens.access.as_str(), tokens.lifetime), (ACCESS, 3599));
    assert_eq!(tokens.refresh.as_ref().map(|refresh| refresh.as_str()), Some(REFRESH));
    let record = tokens.into_record(1_800_000_000, None).unwrap();
    assert_eq!(record.access_at(1_800_000_000), Some(ACCESS));
    assert_eq!(record.access_at(1_800_003_599), None);
    assert_eq!(record.refresh_token(), Some(REFRESH));

    let several = format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":60,"scope":"openid {GOOGLE_ACCOUNT_SCOPE} email"}}"#);
    assert!(parse_token_reply(&reply(200, &several), true).is_ok());

    use GoogleAccountError::{InvalidReply, ScopeNotGranted};
    for (body, scope_required, expected) in [
        (format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":60,"scope":"openid email"}}"#), true, ScopeNotGranted),
        (format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":60}}"#), true, InvalidReply),
        (format!(r#"{{"access_token":"{ACCESS}","token_type":"Basic","expires_in":60,"scope":"{GOOGLE_ACCOUNT_SCOPE}"}}"#), true, InvalidReply),
        (format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":0,"scope":"{GOOGLE_ACCOUNT_SCOPE}"}}"#), true, InvalidReply),
        (format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":3601,"scope":"{GOOGLE_ACCOUNT_SCOPE}"}}"#), true, InvalidReply),
        (format!(r#"{{"access_token":"{ACCESS}","access_token":"duplicate","token_type":"Bearer","expires_in":60}}"#), false, InvalidReply),
        (format!(r#"{{"token_type":"Bearer","expires_in":60}}"#), false, InvalidReply),
        ("not json".to_owned(), false, InvalidReply),
    ] {
        assert_eq!(parse_token_reply(&reply(200, &body), scope_required).err(), Some(expected), "{body}");
    }
    // A refresh reply may omit the scope and the grant. The stored grant then stays in force.
    let refreshed = parse_token_reply(&reply(200, &format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":60}}"#)), false).unwrap();
    assert!(refreshed.refresh.is_none());
    assert_eq!(refreshed.into_record(10, Some(REFRESH)).unwrap().refresh_token(), Some(REFRESH));
    // Token text that cannot be stored is refused instead of being truncated.
    let spaced = parse_token_reply(&reply(200, r#"{"access_token":"has space","token_type":"Bearer","expires_in":60}"#), false).unwrap();
    assert_eq!(spaced.into_record(10, None).err(), Some(GoogleAccountError::InvalidReply));
}

#[test]
fn token_rejections_are_classified_without_echoing_the_server_text() {
    use GoogleAccountError::*;
    for (status, body, expected) in [
        (400, r#"{"error":"invalid_grant","error_description":"synthetic-server-detail"}"#, ReconsentRequired),
        (401, r#"{"error":"invalid_client","error_description":"synthetic-server-detail"}"#, InvalidConfiguration),
        (400, r#"{"error":"unauthorized_client"}"#, InvalidConfiguration),
        (400, r#"{"error":"invalid_request","error_description":"synthetic-server-detail"}"#, Rejected(400)),
        (403, r#"{"error":"invalid_grant"}"#, Rejected(403)),
        (500, "synthetic-server-detail", Rejected(500)),
        (302, "", Rejected(302)),
    ] {
        let failure = parse_token_reply(&reply(status, body), true).err().unwrap();
        assert_eq!(failure, expected);
        assert!(!format!("{failure} {failure:?}").contains("synthetic-server-detail"));
    }
}

#[test]
fn every_failure_has_a_message_without_configuration_or_token_text() {
    use GoogleAccountError::*;
    for failure in [
        NotConfigured, InvalidConfiguration, PolicyBlocked, ApprovalRequired, Unavailable, InvalidCallback,
        Denied, Cancelled, TimedOut, ScopeNotGranted, ReconsentRequired, Renewing, Rejected(400),
        Network(ModelFailure::Transport(12029)), InvalidReply, Changed, Clock,
        Storage(CredentialError::Damaged),
    ] {
        let message = failure.to_string();
        assert!(!message.is_empty());
        for hidden in [CLIENT, PROJECT, SECRET, ACCESS, REFRESH] {
            assert!(!message.contains(hidden));
        }
    }
    assert_eq!(network(ModelFailure::Cancelled), Cancelled);
    assert_eq!(network(ModelFailure::TimedOut), TimedOut);
    assert_eq!(network(ModelFailure::HttpStatus(500)), Network(ModelFailure::HttpStatus(500)));
}

#[test]
fn connection_never_starts_under_a_policy_or_without_approval() {
    let registration = registration(Some(SECRET));
    assert_eq!(GoogleConnection::begin(&registration, true, true).err(), Some(GoogleAccountError::PolicyBlocked));
    assert_eq!(GoogleConnection::begin(&registration, true, false).err(), Some(GoogleAccountError::PolicyBlocked));
    assert_eq!(GoogleConnection::begin(&registration, false, false).err(), Some(GoogleAccountError::ApprovalRequired));
}

#[test]
fn stored_access_is_served_from_the_lease_without_any_network_use() {
    let scratch = tempfile::tempdir().unwrap();
    let store = GoogleAccountStore::open(scratch.path()).unwrap();
    let registration = registration(None);
    let cancellation = Cancellation::default();
    // Every path below returns before a request is prepared, so the route is never contacted.
    let unreachable = OAuthEndpoint::TOKEN;
    assert!(access_at(unreachable, &store, &registration, false, &cancellation, 100).unwrap().is_none());
    assert_eq!(connection_status(&store, &registration, 100), Ok(ConnectionStatus::NotConnected));

    let issued = 1_800_000_000;
    let record = GoogleAccountRecord::new(issued, 3600, Zeroizing::new(ACCESS.to_owned()), None).unwrap();
    assert_eq!(store.write_if_unchanged(registration.slot(), None, &record), Ok(true));
    let ciphertext = std::fs::read_dir(scratch.path()).unwrap().next().unwrap().unwrap().path();
    let before = std::fs::read(&ciphertext).unwrap();

    let key = access_at(unreachable, &store, &registration, true, &cancellation, issued + 10).unwrap().unwrap();
    assert!(key.is_account_access());
    assert_eq!(key.expose(), ACCESS);
    assert_eq!(key.quota_project(), Some(PROJECT));
    assert!(!format!("{key:?}").contains(ACCESS));
    assert_eq!(connection_status(&store, &registration, issued + 10),
        Ok(ConnectionStatus::Connected { expires_at: issued + 3600, renewable: false }));

    // Inside the renewal margin, a record without a grant asks for the browser again.
    let late = issued + 3600 - REFRESH_MARGIN;
    assert_eq!(access_at(unreachable, &store, &registration, false, &cancellation, late).err(),
        Some(GoogleAccountError::ReconsentRequired));
    // An institutional policy stops renewal before any request is prepared.
    assert_eq!(access_at(unreachable, &store, &registration, true, &cancellation, late).err(),
        Some(GoogleAccountError::PolicyBlocked));
    assert_eq!(connection_status(&store, &registration, issued + 3600),
        Ok(ConnectionStatus::Expired { renewable: false }));
    assert_eq!(std::fs::read(&ciphertext).unwrap(), before);

    // Another registration never sees this record.
    let other = GoogleDesktopRegistration::new(CLIENT.to_owned(), "other-quota".to_owned(), None).unwrap();
    assert!(access_at(unreachable, &store, &other, false, &cancellation, issued + 10).unwrap().is_none());
}

#[test]
fn window_lease_check_never_renews_and_names_what_is_needed() {
    let scratch = tempfile::tempdir().unwrap();
    let store = GoogleAccountStore::open(scratch.path()).unwrap();
    let registration = registration(None);
    let issued = 1_800_000_000;
    assert!(matches!(leased_access(&store, &registration, issued), Ok(LeasedAccess::NotConnected)));

    let renewable = GoogleAccountRecord::new(issued, 3600, Zeroizing::new(ACCESS.to_owned()),
        Some(Zeroizing::new(REFRESH.to_owned()))).unwrap();
    assert_eq!(store.write_if_unchanged(registration.slot(), None, &renewable), Ok(true));
    let before = store.fingerprint(registration.slot()).unwrap();
    let Ok(LeasedAccess::Ready(key)) = leased_access(&store, &registration, issued + 10) else {
        panic!("a live lease is ready without renewal");
    };
    assert_eq!((key.expose(), key.quota_project()), (ACCESS, Some(PROJECT)));
    let late = issued + 3600 - REFRESH_MARGIN;
    assert!(matches!(leased_access(&store, &registration, late), Ok(LeasedAccess::RenewalNeeded)));
    assert!(matches!(leased_access(&store, &registration, issued + 7200), Ok(LeasedAccess::RenewalNeeded)));
    assert_eq!(store.fingerprint(registration.slot()).unwrap(), before);

    let access_only = GoogleAccountRecord::new(issued, 3600, Zeroizing::new(ACCESS.to_owned()), None).unwrap();
    assert_eq!(store.write_if_unchanged(registration.slot(), before, &access_only), Ok(true));
    assert!(matches!(leased_access(&store, &registration, issued + 10), Ok(LeasedAccess::Ready(_))));
    assert!(matches!(leased_access(&store, &registration, late), Err(GoogleAccountError::ReconsentRequired)));
}

#[test]
fn consent_destinations_match_the_fixed_transport_routes() {
    assert_eq!(CONNECTION_DESTINATIONS[1], OAuthEndpoint::TOKEN.destination());
    assert_eq!(CONNECTION_DESTINATIONS[2], OAuthEndpoint::REVOKE.destination());
    assert!(CONNECTION_DESTINATIONS[0].starts_with(AUTHORIZATION_PREFIX.trim_end_matches('?')));
    assert_eq!(CONNECTION_DESTINATIONS[3], "https://generativelanguage.googleapis.com/v1beta");
}

#[cfg(feature = "model-loopback-tests")]
mod loopback {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
        thread::{self, JoinHandle},
    };

    const TIMEOUT: Duration = Duration::from_secs(4);

    struct Observed {
        line: String,
        content_type: String,
        authorization: Option<String>,
        form: Vec<(String, String)>,
    }

    impl Observed {
        fn value(&self, name: &str) -> Option<&str> {
            let mut matches = self.form.iter().filter(|(field, _)| field == name);
            let first = matches.next().map(|(_, value)| value.as_str());
            assert!(matches.next().is_none(), "duplicate form field {name}");
            first
        }
    }

    fn decode(value: &str) -> String {
        let mut bytes = Vec::new();
        let mut input = value.bytes();
        while let Some(byte) = input.next() {
            bytes.push(match byte {
                b'%' => {
                    let hex: Vec<u8> = input.by_ref().take(2).collect();
                    u8::from_str_radix(std::str::from_utf8(&hex).unwrap(), 16).unwrap()
                }
                byte => byte,
            });
        }
        String::from_utf8(bytes).unwrap()
    }

    /// Serves exactly one form post on 127.0.0.1 and returns the scripted JSON reply.
    fn mock(reply: impl FnOnce(Observed) -> (&'static str, String) + Send + 'static) -> (u16, JoinHandle<()>) {
        mock_raw(move |request| {
            let (status, body) = reply(request);
            format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len())
        })
    }

    /// Reads one whole form post, then writes the scripted response bytes as they are.
    fn mock_raw(reply: impl FnOnce(Observed) -> String + Send + 'static) -> (u16, JoinHandle<()>) {
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        let thread = thread::spawn(move || {
            let (mut stream, peer) = server.accept().unwrap();
            assert!(peer.ip().is_loopback());
            stream.set_read_timeout(Some(TIMEOUT)).unwrap();
            stream.set_write_timeout(Some(TIMEOUT)).unwrap();
            let mut incoming = BufReader::new(&mut stream);
            let mut line = String::new();
            assert_ne!(incoming.read_line(&mut line).unwrap(), 0);
            let (mut length, mut content_type, mut authorization) = (0_usize, String::new(), None);
            loop {
                let mut header = String::new();
                assert_ne!(incoming.read_line(&mut header).unwrap(), 0);
                if header == "\r\n" {
                    break;
                }
                let (name, value) = header.split_once(':').unwrap();
                let value = value.trim();
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.parse().unwrap();
                } else if name.eq_ignore_ascii_case("content-type") {
                    content_type = value.to_owned();
                } else if name.eq_ignore_ascii_case("authorization") {
                    authorization = Some(value.to_owned());
                }
            }
            let mut body = vec![0; length];
            incoming.read_exact(&mut body).unwrap();
            let form = std::str::from_utf8(&body).unwrap().split('&').map(|field| {
                let (name, value) = field.split_once('=').unwrap();
                (decode(name), decode(value))
            }).collect();
            let response = reply(Observed {
                line: line.trim_end().to_owned(), content_type, authorization, form,
            });
            stream.write_all(response.as_bytes()).unwrap();
            let _ = stream.shutdown(Shutdown::Write);
        });
        (port, thread)
    }

    fn query_value<'a>(url: &'a str, name: &str) -> &'a str {
        let (_, query) = url.split_once('?').unwrap();
        query.split('&').find_map(|field| field.strip_prefix(name).and_then(|rest| rest.strip_prefix('='))).unwrap()
    }

    /// Stands in for the browser returning to the loopback redirect.
    fn browser_returns(url: &str, query: &str) -> String {
        let redirect = decode(query_value(url, "redirect_uri"));
        let authority = redirect.strip_prefix("http://").unwrap().strip_suffix("/gemini/callback").unwrap();
        let address: SocketAddr = authority.parse().unwrap();
        assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
        let mut client = TcpStream::connect_timeout(&address, TIMEOUT).unwrap();
        client.set_read_timeout(Some(TIMEOUT)).unwrap();
        write!(client, "GET /gemini/callback?{query} HTTP/1.1\r\nHost: {authority}\r\n\r\n").unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        response
    }

    fn connection(registration: &GoogleDesktopRegistration, token_port: u16) -> GoogleConnection {
        let mut connection = GoogleConnection::begin(registration, false, true).unwrap();
        connection.token_endpoint = OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, token_port);
        connection
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn browser_consent_is_exchanged_once_with_pkce_and_stored_under_dpapi() {
        let registration = registration(Some(SECRET));
        let (token_port, token_server) = mock(|request| {
            assert_eq!(request.line, "POST /token HTTP/1.1");
            assert_eq!(request.content_type, "application/x-www-form-urlencoded");
            assert!(request.authorization.is_none());
            assert_eq!(request.value("grant_type"), Some("authorization_code"));
            assert_eq!(request.value("client_id"), Some(CLIENT));
            assert_eq!(request.value("client_secret"), Some(SECRET));
            assert_eq!(request.value("code"), Some("synthetic/code+1"));
            assert!(request.value("redirect_uri").unwrap().starts_with("http://127.0.0.1:"));
            assert_eq!(request.value("code_verifier").unwrap().len(), 43);
            assert_eq!(request.form.len(), 6);
            ("200 OK", token_body(&format!(r#","refresh_token":"{REFRESH}""#)))
        });
        let connection = connection(&registration, token_port);
        let url = connection.authorization_url().to_owned();
        assert!(url.starts_with(AUTHORIZATION_PREFIX));
        assert_eq!(query_value(&url, "client_id"), CLIENT);
        assert_eq!(query_value(&url, "response_type"), "code");
        assert_eq!(query_value(&url, "code_challenge_method"), "S256");
        assert_eq!(query_value(&url, "access_type"), "offline");
        assert_eq!(query_value(&url, "prompt"), "consent");
        assert_eq!(decode(query_value(&url, "scope")), GOOGLE_ACCOUNT_SCOPE);
        assert!(!url.contains(SECRET));
        let state = query_value(&url, "state").to_owned();

        let cancellation = Cancellation::default();
        let worker = {
            let cancellation = cancellation.clone();
            thread::spawn(move || connection.complete(&cancellation))
        };
        // A forged state is refused and the receiver keeps waiting for the real return.
        assert!(browser_returns(&url, "state=forged&code=other").starts_with("HTTP/1.1 400 "));
        let accepted = browser_returns(&url, &format!("state={state}&code=synthetic%2Fcode%2B1&scope=fixture"));
        assert!(accepted.starts_with("HTTP/1.1 200 "));
        assert!(!accepted.contains(&state) && !accepted.contains("synthetic/code"));
        let record = worker.join().unwrap().unwrap();
        token_server.join().unwrap();
        assert_eq!(record.refresh_token(), Some(REFRESH));
        assert_eq!(record.access_at(record.issued_at()), Some(ACCESS));

        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        assert_eq!(store.write_if_unchanged(registration.slot(), None, &record), Ok(true));
        let stored = std::fs::read(std::fs::read_dir(scratch.path()).unwrap().next().unwrap().unwrap().path()).unwrap();
        for hidden in [ACCESS, REFRESH, SECRET, CLIENT] {
            assert!(!stored.windows(hidden.len()).any(|window| window == hidden.as_bytes()));
        }
        let key = access_at(OAuthEndpoint::TOKEN, &store, &registration, false, &cancellation, record.issued_at())
            .unwrap().unwrap();
        assert_eq!((key.expose(), key.quota_project()), (ACCESS, Some(PROJECT)));
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn denied_cancelled_and_rejected_attempts_return_no_record() {
        let registration = registration(None);
        let unused = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        unused.set_nonblocking(true).unwrap();
        let unused_port = unused.local_addr().unwrap().port();

        // The user declines in the browser.
        let attempt = connection(&registration, unused_port);
        let url = attempt.authorization_url().to_owned();
        let state = query_value(&url, "state").to_owned();
        let worker = thread::spawn(move || attempt.complete(&Cancellation::default()));
        assert!(browser_returns(&url, &format!("state={state}&error=access_denied")).starts_with("HTTP/1.1 200 "));
        assert_eq!(worker.join().unwrap().err(), Some(GoogleAccountError::Denied));

        // The user cancels in the editor while the browser is still open.
        let attempt = connection(&registration, unused_port);
        let cancellation = Cancellation::default();
        cancellation.cancel();
        assert_eq!(attempt.complete(&cancellation).err(), Some(GoogleAccountError::Cancelled));
        assert!(matches!(unused.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));

        // Google refuses the code, for example after it was already used.
        let (token_port, token_server) = mock(|request| {
            assert_eq!(request.value("client_secret"), None);
            assert_eq!(request.form.len(), 5);
            ("400 Bad Request", r#"{"error":"invalid_grant","error_description":"synthetic-server-detail"}"#.to_owned())
        });
        let attempt = connection(&registration, token_port);
        let url = attempt.authorization_url().to_owned();
        let state = query_value(&url, "state").to_owned();
        let worker = thread::spawn(move || attempt.complete(&Cancellation::default()));
        assert!(browser_returns(&url, &format!("state={state}&code=synthetic-used")).starts_with("HTTP/1.1 200 "));
        assert_eq!(worker.join().unwrap().err(), Some(GoogleAccountError::ReconsentRequired));
        token_server.join().unwrap();
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn lapsed_access_is_renewed_rotated_and_saved_once() {
        let registration = registration(Some(SECRET));
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let cancellation = Cancellation::default();
        let stale = GoogleAccountRecord::new(1_000, 3600, Zeroizing::new("synthetic-lapsed-access".to_owned()),
            Some(Zeroizing::new(REFRESH.to_owned()))).unwrap();
        assert_eq!(store.write_if_unchanged(registration.slot(), None, &stale), Ok(true));
        let before = store.fingerprint(registration.slot()).unwrap();

        let (port, server) = mock(|request| {
            assert_eq!(request.line, "POST /token HTTP/1.1");
            assert_eq!(request.value("grant_type"), Some("refresh_token"));
            assert_eq!(request.value("refresh_token"), Some(REFRESH));
            assert_eq!(request.value("client_id"), Some(CLIENT));
            assert_eq!(request.value("client_secret"), Some(SECRET));
            assert_eq!(request.form.len(), 4);
            ("200 OK", r#"{"access_token":"synthetic-renewed-access","token_type":"Bearer","expires_in":3599,"refresh_token":"synthetic-rotated-refresh"}"#.to_owned())
        });
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port);
        let now = unix_now().unwrap();
        let key = access_at(endpoint, &store, &registration, false, &cancellation, now).unwrap().unwrap();
        server.join().unwrap();
        assert_eq!(key.expose(), "synthetic-renewed-access");
        assert_ne!(store.fingerprint(registration.slot()).unwrap(), before);
        let saved = store.read(registration.slot()).unwrap().unwrap();
        assert_eq!(saved.refresh_token(), Some("synthetic-rotated-refresh"));
        assert_eq!(saved.access_at(saved.issued_at()), Some("synthetic-renewed-access"));

        // The renewed lease is served again without another request.
        let closed = OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port);
        let again = access_at(closed, &store, &registration, false, &cancellation, saved.issued_at()).unwrap().unwrap();
        assert_eq!(again.expose(), "synthetic-renewed-access");
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn withdrawn_grant_keeps_the_record_and_asks_for_the_browser_again() {
        let registration = registration(None);
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let stale = GoogleAccountRecord::new(1_000, 60, Zeroizing::new(ACCESS.to_owned()),
            Some(Zeroizing::new(REFRESH.to_owned()))).unwrap();
        assert_eq!(store.write_if_unchanged(registration.slot(), None, &stale), Ok(true));
        let before = store.fingerprint(registration.slot()).unwrap();
        let (port, server) = mock(|_| ("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_owned()));
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port);
        let result = access_at(endpoint, &store, &registration, false, &Cancellation::default(), unix_now().unwrap());
        server.join().unwrap();
        assert_eq!(result.err(), Some(GoogleAccountError::ReconsentRequired));
        // The record stays with its lease and without the refused grant.
        assert_ne!(store.fingerprint(registration.slot()).unwrap(), before);
        let kept = store.read(registration.slot()).unwrap().unwrap();
        assert_eq!(kept.refresh_token(), None);
        assert_eq!(kept.access_at(1_000), Some(ACCESS));
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn n024_refused_grant_stops_renewal_until_the_user_connects_again() {
        let registration = registration(None);
        let scratch = tempfile::tempdir().unwrap();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        let slot = registration.slot();
        let cancellation = Cancellation::default();
        let lapsed = |refresh: &str| GoogleAccountRecord::new(1_000, 60, Zeroizing::new(ACCESS.to_owned()),
            Some(Zeroizing::new(refresh.to_owned()))).unwrap();
        assert_eq!(store.write_if_unchanged(slot, None, &lapsed(REFRESH)), Ok(true));

        // One refused renewal drops the grant from the record.
        let (port, server) = mock(|request| {
            assert_eq!(request.value("refresh_token"), Some(REFRESH));
            ("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_owned())
        });
        let now = unix_now().unwrap();
        let refused = access_at(OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port), &store, &registration, false,
            &cancellation, now);
        server.join().unwrap();
        assert_eq!(refused.err(), Some(GoogleAccountError::ReconsentRequired));
        assert_eq!(store.read(slot).unwrap().unwrap().refresh_token(), None);

        // From then on nothing renews it: the window lease check asks for the browser, the status
        // says the connection cannot be renewed, and access stops before any request.
        assert!(matches!(leased_access(&store, &registration, now), Err(GoogleAccountError::ReconsentRequired)));
        assert_eq!(connection_status(&store, &registration, now), Ok(ConnectionStatus::Expired { renewable: false }));
        let marked = store.fingerprint(slot).unwrap();
        let closed = OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port);
        assert_eq!(access_at(closed, &store, &registration, false, &cancellation, now).err(),
            Some(GoogleAccountError::ReconsentRequired));
        assert_eq!(store.fingerprint(slot).unwrap(), marked);

        // Connecting again stores a new grant, and renewal resumes with it.
        assert_eq!(store.write_if_unchanged(slot, marked, &lapsed("synthetic-reconnected-refresh")), Ok(true));
        assert!(matches!(leased_access(&store, &registration, now), Ok(LeasedAccess::RenewalNeeded)));

        // A connection made while a refused renewal was in flight is kept as it is.
        let directory = scratch.path().to_owned();
        let (port, server) = mock(move |request| {
            assert_eq!(request.value("refresh_token"), Some("synthetic-reconnected-refresh"));
            let store = GoogleAccountStore::open(&directory).unwrap();
            let seen = store.fingerprint(slot).unwrap();
            let newest = GoogleAccountRecord::new(1_000, 60, Zeroizing::new(ACCESS.to_owned()),
                Some(Zeroizing::new("synthetic-newest-refresh".to_owned()))).unwrap();
            assert_eq!(store.write_if_unchanged(slot, seen, &newest), Ok(true));
            ("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_owned())
        });
        let raced = access_at(OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port), &store, &registration, false,
            &cancellation, now);
        server.join().unwrap();
        assert_eq!(raced.err(), Some(GoogleAccountError::Changed));
        assert_eq!(store.read(slot).unwrap().unwrap().refresh_token(), Some("synthetic-newest-refresh"));
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn revocation_names_the_grant_and_accepts_an_already_invalid_token() {
        let cancellation = Cancellation::default();
        let with_grant = GoogleAccountRecord::new(1_000, 60, Zeroizing::new(ACCESS.to_owned()),
            Some(Zeroizing::new(REFRESH.to_owned()))).unwrap();
        let access_only = GoogleAccountRecord::new(1_000, 60, Zeroizing::new(ACCESS.to_owned()), None).unwrap();
        for (record, token, status, body, expected) in [
            (&with_grant, REFRESH, "200 OK", "{}", Ok(())),
            (&access_only, ACCESS, "400 Bad Request", r#"{"error":"invalid_token"}"#, Ok(())),
            (&with_grant, REFRESH, "400 Bad Request", r#"{"error":"invalid_request"}"#, Err(GoogleAccountError::Rejected(400))),
            (&with_grant, REFRESH, "503 Service Unavailable", "{}", Err(GoogleAccountError::Rejected(503))),
        ] {
            let (port, server) = mock(move |request| {
                assert_eq!(request.line, "POST /revoke HTTP/1.1");
                assert_eq!(request.value("token"), Some(token));
                assert_eq!(request.form.len(), 1);
                (status, body.to_owned())
            });
            let result = revoke_at(OAuthEndpoint::loopback(OAuthEndpoint::REVOKE, port), record, &cancellation);
            server.join().unwrap();
            assert_eq!(result, expected);
        }
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn redirects_and_oversized_replies_from_the_token_route_are_refused() {
        let registration = registration(None);
        let record = GoogleAccountRecord::new(1_000, 60, Zeroizing::new(ACCESS.to_owned()),
            Some(Zeroizing::new(REFRESH.to_owned()))).unwrap();
        let cancellation = Cancellation::default();
        let elsewhere = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let elsewhere_port = elsewhere.local_addr().unwrap().port();

        let (port, redirecting) = mock_raw(move |_| format!(
            "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:{elsewhere_port}/token\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ));
        let result = refresh_at(OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port), &registration, &record, &cancellation);
        redirecting.join().unwrap();
        assert_eq!(result.err(), Some(GoogleAccountError::Rejected(307)));
        assert!(matches!(elsewhere.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock));

        let (port, server) = mock(|_| ("200 OK", format!(r#"{{"access_token":"{}","token_type":"Bearer","expires_in":60}}"#, "a".repeat(MAX_REPLY_BYTES))));
        let result = refresh_at(OAuthEndpoint::loopback(OAuthEndpoint::TOKEN, port), &registration, &record, &cancellation);
        server.join().unwrap();
        assert_eq!(result.err(), Some(GoogleAccountError::Network(ModelFailure::ResponseTooLarge)));
    }
}
