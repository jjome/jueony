use super::*;

const CLIENT: &str = "oaiapp_synthetic";
const ACCESS: &str = "synthetic-chatgpt-access";
const REFRESH: &str = "synthetic-chatgpt-refresh";
const ISSUED: u64 = 1_800_000_000;

fn reply(status: u16, body: &str) -> FormReply {
    FormReply { status, body: Zeroizing::new(body.as_bytes().to_vec()) }
}

fn record(lifetime: u64) -> ChatGptAccountRecord {
    ChatGptAccountRecord::new(ISSUED, lifetime, CLIENT.to_owned(), Zeroizing::new(ACCESS.to_owned()),
        Zeroizing::new(REFRESH.to_owned())).unwrap()
}

#[test]
fn a_sign_in_reply_must_grant_plan_usage_and_a_refresh_token() {
    let granted = format!(
        r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","id_token":"x.y.z","expires_in":864000,"token_type":"Bearer","scope":"openid offline_access resource.invoke {PLAN_SCOPE}"}}"#
    );
    let parsed = parse_token_reply(&reply(200, &granted), CLIENT, ISSUED, None).unwrap();
    assert_eq!((parsed.access_at(ISSUED), parsed.refresh_token(), parsed.client_id()), (Some(ACCESS), REFRESH, CLIENT));
    assert_eq!(parsed.expires_at(), ISSUED + 864_000);

    let no_plan = format!(r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","expires_in":3600,"scope":"openid offline_access"}}"#);
    assert_eq!(parse_token_reply(&reply(200, &no_plan), CLIENT, ISSUED, None).err(), Some(ChatGptAccountError::PlanNotGranted));
    let unnamed = format!(r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","expires_in":3600}}"#);
    assert_eq!(parse_token_reply(&reply(200, &unnamed), CLIENT, ISSUED, None).err(), Some(ChatGptAccountError::PlanNotGranted));
    let no_refresh = format!(r#"{{"access_token":"{ACCESS}","expires_in":3600,"scope":"{PLAN_SCOPE}"}}"#);
    assert_eq!(parse_token_reply(&reply(200, &no_refresh), CLIENT, ISSUED, None).err(), Some(ChatGptAccountError::InvalidReply));
    let default_lease = format!(r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","scope":"{PLAN_SCOPE}"}}"#);
    assert_eq!(parse_token_reply(&reply(200, &default_lease), CLIENT, ISSUED, None).unwrap().expires_at(), ISSUED + 3600);
    for bad in [
        format!(r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","expires_in":0,"scope":"{PLAN_SCOPE}"}}"#),
        format!(r#"{{"access_token":"has space","refresh_token":"{REFRESH}","scope":"{PLAN_SCOPE}"}}"#),
        "not json".to_owned(),
    ] {
        assert_eq!(parse_token_reply(&reply(200, &bad), CLIENT, ISSUED, None).err(), Some(ChatGptAccountError::InvalidReply), "{bad}");
    }
}

#[test]
fn a_renewal_keeps_the_stored_grant_when_the_reply_omits_it() {
    let previous = record(3600);
    let rotated = r#"{"access_token":"synthetic-new-access","refresh_token":"synthetic-rotated","expires_in":3600}"#;
    let renewed = parse_token_reply(&reply(200, rotated), CLIENT, ISSUED + 10, Some(&previous)).unwrap();
    assert_eq!((renewed.access_at(ISSUED + 10), renewed.refresh_token()), (Some("synthetic-new-access"), "synthetic-rotated"));
    let kept = r#"{"access_token":"synthetic-new-access","expires_in":3600}"#;
    assert_eq!(parse_token_reply(&reply(200, kept), CLIENT, ISSUED, Some(&previous)).unwrap().refresh_token(), REFRESH);
}

#[test]
fn token_errors_tell_a_finished_session_from_a_passing_failure() {
    let previous = record(3600);
    for code in TERMINAL_GRANT_ERRORS {
        let body = format!(r#"{{"error":"{code}"}}"#);
        assert_eq!(parse_token_reply(&reply(400, &body), CLIENT, ISSUED, Some(&previous)).err(),
            Some(ChatGptAccountError::ReconsentRequired), "{code}");
    }
    assert_eq!(parse_token_reply(&reply(401, "{}"), CLIENT, ISSUED, Some(&previous)).err(),
        Some(ChatGptAccountError::ReconsentRequired));
    assert_eq!(parse_token_reply(&reply(400, r#"{"error":"invalid_client"}"#), CLIENT, ISSUED, None).err(),
        Some(ChatGptAccountError::InvalidClient));
    // An unknown 4xx or a server error is no proof the session is gone.
    assert_eq!(parse_token_reply(&reply(429, "{}"), CLIENT, ISSUED, Some(&previous)).err(), Some(ChatGptAccountError::Rejected(429)));
    assert_eq!(parse_token_reply(&reply(503, "{}"), CLIENT, ISSUED, Some(&previous)).err(), Some(ChatGptAccountError::Rejected(503)));
}

#[test]
fn a_window_uses_a_live_lease_and_asks_for_renewal_near_its_end() {
    let scratch = tempfile::tempdir().unwrap();
    let store = ChatGptAccountStore::open(scratch.path()).unwrap();
    assert!(matches!(leased_access(&store, ISSUED), Ok(LeasedAccess::NotConnected)));
    store.write_if_unchanged(None, &record(3600)).unwrap();
    match leased_access(&store, ISSUED).unwrap() {
        LeasedAccess::Ready(key) => assert!(key.is_chatgpt_account() && key.is_account_access() && key.expose() == ACCESS),
        _ => panic!("expected a ready lease"),
    }
    assert!(matches!(leased_access(&store, ISSUED + 3600 - REFRESH_MARGIN), Ok(LeasedAccess::RenewalNeeded)));
    assert!(matches!(leased_access(&store, ISSUED + 3600), Ok(LeasedAccess::RenewalNeeded)));
    // A live lease needs no network, so no endpoint is contacted.
    let unused = OAuthEndpoint::CHATGPT_TOKEN;
    assert!(access_at(unused, &store, true, &Cancellation::default(), ISSUED).unwrap().is_some());
    assert_eq!(access_at(unused, &store, true, &Cancellation::default(), ISSUED + 3600).err(),
        Some(ChatGptAccountError::PolicyBlocked));
}

#[test]
fn the_agent_identity_is_made_once_and_reused() {
    let scratch = tempfile::tempdir().unwrap();
    let store = ChatGptAccountStore::open(scratch.path()).unwrap();
    let first = agent_identity(&store).unwrap();
    assert!(first.host_id().starts_with("urn:uuid:") && first.client_id().is_none());
    assert_eq!(agent_identity(&store).unwrap(), first);

    // A window that made its own ID after another saved one keeps the saved ID.
    let other = tempfile::tempdir().unwrap();
    let store = ChatGptAccountStore::open(other.path()).unwrap();
    let saved = ChatGptAgent::new("urn:uuid:ffffffff-ffff-4fff-bfff-ffffffffffff".to_owned(), None).unwrap();
    store.save_agent(&saved).unwrap();
    assert_eq!(store.save_agent(&first), Err(CredentialError::InvalidEntry));
    assert_eq!(agent_identity(&store).unwrap(), saved);
}

#[test]
fn destinations_name_only_openai_hosts() {
    for destination in CONNECTION_DESTINATIONS {
        assert!(destination.starts_with("https://auth.openai.com/") || destination == "https://api.openai.com/v1/responses");
    }
    assert_eq!(CONNECTION_DESTINATIONS[1], OAuthEndpoint::CHATGPT_TOKEN.destination());
    assert_eq!(CONNECTION_DESTINATIONS[2], OAuthEndpoint::CHATGPT_REVOKE.destination());
}

#[cfg(feature = "model-loopback-tests")]
mod loopback {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{Ipv4Addr, Shutdown, TcpListener},
        thread::{self, JoinHandle},
    };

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

    /// Serves one form post on 127.0.0.1 and answers with the scripted status and JSON.
    fn mock(reply: impl FnOnce(String, Vec<(String, String)>) -> (&'static str, String) + Send + 'static) -> (u16, JoinHandle<()>) {
        let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        let thread = thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
            let mut incoming = BufReader::new(&mut stream);
            let mut line = String::new();
            incoming.read_line(&mut line).unwrap();
            let mut length = 0;
            loop {
                let mut header = String::new();
                incoming.read_line(&mut header).unwrap();
                if header == "\r\n" {
                    break;
                }
                let (name, value) = header.split_once(':').unwrap();
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            incoming.read_exact(&mut body).unwrap();
            let form = std::str::from_utf8(&body).unwrap().split('&').map(|field| {
                let (name, value) = field.split_once('=').unwrap();
                (decode(name), decode(value))
            }).collect();
            let (status, body) = reply(line.trim_end().to_owned(), form);
            let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            stream.write_all(response.as_bytes()).unwrap();
            let _ = stream.shutdown(Shutdown::Write);
        });
        (port, thread)
    }

    fn field<'a>(form: &'a [(String, String)], name: &str) -> Option<&'a str> {
        form.iter().find(|(field, _)| field == name).map(|(_, value)| value.as_str())
    }

    #[test]
    fn renewal_posts_the_issued_client_and_saves_the_rotated_grant() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ChatGptAccountStore::open(scratch.path()).unwrap();
        store.write_if_unchanged(None, &record(3600)).unwrap();
        let (port, server) = mock(|line, form| {
            assert_eq!(line, "POST /api/accounts/oauth/token HTTP/1.1");
            assert_eq!(field(&form, "grant_type"), Some("refresh_token"));
            assert_eq!(field(&form, "client_id"), Some(CLIENT));
            assert_eq!(field(&form, "refresh_token"), Some(REFRESH));
            assert_eq!(field(&form, "resource"), Some(RESOURCE));
            assert_eq!(field(&form, "scope"), None);
            ("200 OK", r#"{"access_token":"synthetic-renewed","refresh_token":"synthetic-rotated","expires_in":3600}"#.to_owned())
        });
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::CHATGPT_TOKEN, port);
        let now = unix_now().unwrap();
        let key = access_at(endpoint, &store, false, &Cancellation::default(), now.max(ISSUED + 3600)).unwrap().unwrap();
        server.join().unwrap();
        assert_eq!(key.expose(), "synthetic-renewed");
        let saved = store.read().unwrap().unwrap();
        assert_eq!((saved.refresh_token(), saved.client_id()), ("synthetic-rotated", CLIENT));
    }

    #[test]
    fn a_session_openai_ended_is_removed_on_renewal() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ChatGptAccountStore::open(scratch.path()).unwrap();
        store.write_if_unchanged(None, &record(3600)).unwrap();
        let (port, server) = mock(|_, _| ("400 Bad Request", r#"{"error":"refresh_token_reused"}"#.to_owned()));
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::CHATGPT_TOKEN, port);
        assert_eq!(access_at(endpoint, &store, false, &Cancellation::default(), ISSUED + 3600).err(),
            Some(ChatGptAccountError::ReconsentRequired));
        server.join().unwrap();
        assert!(store.read().unwrap().is_none());
    }

    #[test]
    fn a_passing_renewal_failure_keeps_the_stored_session() {
        let scratch = tempfile::tempdir().unwrap();
        let store = ChatGptAccountStore::open(scratch.path()).unwrap();
        store.write_if_unchanged(None, &record(3600)).unwrap();
        let (port, server) = mock(|_, _| ("503 Service Unavailable", "{}".to_owned()));
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::CHATGPT_TOKEN, port);
        assert_eq!(access_at(endpoint, &store, false, &Cancellation::default(), ISSUED + 3600).err(),
            Some(ChatGptAccountError::Rejected(503)));
        server.join().unwrap();
        assert_eq!(store.read().unwrap().unwrap().refresh_token(), REFRESH);
    }

    #[test]
    fn revocation_names_the_refresh_token_and_its_client() {
        let (port, server) = mock(|line, form| {
            assert_eq!(line, "POST /api/accounts/oauth/revoke HTTP/1.1");
            assert_eq!(field(&form, "token"), Some(REFRESH));
            assert_eq!(field(&form, "token_type_hint"), Some("refresh_token"));
            assert_eq!(field(&form, "client_id"), Some(CLIENT));
            ("200 OK", String::new())
        });
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::CHATGPT_REVOKE, port);
        assert_eq!(revoke_at(endpoint, &record(3600), &Cancellation::default()), Ok(()));
        server.join().unwrap();
        let (port, server) = mock(|_, _| ("500 Internal Server Error", "{}".to_owned()));
        let endpoint = OAuthEndpoint::loopback(OAuthEndpoint::CHATGPT_REVOKE, port);
        assert_eq!(revoke_at(endpoint, &record(3600), &Cancellation::default()), Err(ChatGptAccountError::Rejected(500)));
        server.join().unwrap();
    }

    #[test]
    fn a_browser_return_is_exchanged_once_with_the_verifier_and_resource() {
        use std::net::TcpStream;

        let agent = ChatGptAgent::new("urn:uuid:01234567-89ab-4cde-8f01-23456789abcd".to_owned(), None).unwrap();
        let mut connection = ChatGptConnection::begin(&agent, false, true).unwrap();
        let (port, server) = mock(|line, form| {
            assert_eq!(line, "POST /api/accounts/oauth/token HTTP/1.1");
            assert_eq!(field(&form, "grant_type"), Some("authorization_code"));
            assert_eq!(field(&form, "code"), Some("synthetic-code"));
            assert_eq!(field(&form, "client_id"), Some(CLIENT));
            assert_eq!(field(&form, "resource"), Some(RESOURCE));
            assert!(field(&form, "code_verifier").is_some_and(|verifier| verifier.len() == 43));
            assert!(field(&form, "redirect_uri").is_some_and(|uri| uri.starts_with("http://127.0.0.1:") && uri.ends_with("/auth/callback")));
            ("200 OK", format!(r#"{{"access_token":"{ACCESS}","refresh_token":"{REFRESH}","expires_in":3600,"scope":"{PLAN_SCOPE}"}}"#))
        });
        connection.token_endpoint = OAuthEndpoint::loopback(OAuthEndpoint::CHATGPT_TOKEN, port);
        let url = connection.authorization_url().to_owned();
        let state = url.split("&state=").nth(1).unwrap().split('&').next().unwrap().to_owned();
        let redirect = url.split("redirect_uri=http%3A%2F%2F127.0.0.1%3A").nth(1).unwrap().split('%').next().unwrap().to_owned();
        let worker = thread::spawn(move || connection.complete(&Cancellation::default()));
        let mut browser = TcpStream::connect(("127.0.0.1", redirect.parse::<u16>().unwrap())).unwrap();
        write!(browser, "GET /auth/callback?code=synthetic-code&state={state}&client_id={CLIENT} HTTP/1.1\r\nHost: 127.0.0.1:{redirect}\r\n\r\n").unwrap();
        let mut page = String::new();
        browser.read_to_string(&mut page).unwrap();
        assert!(page.starts_with("HTTP/1.1 200 "));
        let saved = worker.join().unwrap().unwrap();
        server.join().unwrap();
        assert_eq!((saved.client_id(), saved.refresh_token()), (CLIENT, REFRESH));
    }
}
