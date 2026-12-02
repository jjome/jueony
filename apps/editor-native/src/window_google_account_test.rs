//! N024 menu flow on an isolated Win32 desktop: the real menu handlers, their message boxes,
//! the 127.0.0.1 browser return and the editor's worker threads. Google's token and revocation
//! routes are replaced by a local stand-in, so no request leaves the computer.
use super::*;
use crate::model_job::load_saved_key;
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use jueony_editor_native::{
    model_runtime::{
        ProviderId,
        google_account::{refresh_account, route_to_loopback_for_desktop_tests, unix_now},
        institutional_policy::{POLICY_PATH_VARIABLE, POLICY_SHA256_VARIABLE},
        model_credentials::{CredentialStore, google_account_store::GoogleAccountStore},
    },
    workspaces::{WorkspaceCommand, WorkspaceStore},
};
use std::{
    cell::Cell,
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU16, Ordering},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_OWNER, GetClassNameW, GetDlgItem, GetWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IDCANCEL, IDNO, IsWindow, MSG, PM_REMOVE, PeekMessageW, SW_SHOWNOACTIVATE, SendMessageW,
        ShowWindow, WM_CLOSE, WM_COMMAND, WM_QUIT,
    },
};
use windows::core::BOOL;
use zeroize::Zeroizing;

const CLIENT: &str = "100-synthetic-desktop.apps.googleusercontent.com";
const PROJECT: &str = "synthetic-quota";
const SECRET: &str = "synthetic-desktop-secret";
const CONNECT: &str = "Google 계정 연결";
const DISCONNECT: &str = "Google 계정 연결 해제";
const DRIVER_TIMER: usize = 0x4E32_0241;
const WAIT: Duration = Duration::from_secs(10);

// ---- Message box driver ------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Yes,
    No,
    CancelModelInput,
}

thread_local! {
    static SCRIPT: RefCell<VecDeque<(&'static str, Reply)>> = const { RefCell::new(VecDeque::new()) };
    static SHOWN: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static UNEXPECTED: Cell<bool> = const { Cell::new(false) };
    static CHANGE_DURING_REVIEW: RefCell<Option<Box<dyn FnOnce() -> bool>>> = const { RefCell::new(None) };
}

/// Answers the next owned message boxes, in order, by title. The timer fires inside their modal loops.
fn answer(owner: HWND, replies: &[(&'static str, Reply)]) {
    SCRIPT.with_borrow_mut(|script| script.extend(replies.iter().copied()));
    DEADLINE.set(Some(Instant::now() + WAIT));
    assert_ne!(unsafe { SetTimer(Some(owner), DRIVER_TIMER, 15, Some(answer_dialog)) }, 0);
}

/// Every scripted message box appeared and nothing else did.
fn answered(owner: HWND) {
    let _ = unsafe { KillTimer(Some(owner), DRIVER_TIMER) };
    let left = SCRIPT.with_borrow_mut(std::mem::take);
    assert!(left.is_empty(), "message boxes that never appeared: {left:?}");
    assert!(!UNEXPECTED.replace(false), "an unexpected message box was closed by the driver");
}

fn last_shown() -> (String, String) {
    SHOWN.with_borrow(|shown| shown.last().cloned()).expect("a message box was shown")
}

unsafe extern "system" fn answer_dialog(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((title, reply)) = SCRIPT.with_borrow(|script| script.front().copied()) else {
        let _ = unsafe { KillTimer(Some(owner), timer) };
        return;
    };
    if let Some(dialog) = owned_dialog(owner, Some(title)) {
        let (text_id, command) = match reply {
            Reply::Yes => (0xFFFF, IDYES),
            Reply::No => (0xFFFF, IDNO),
            Reply::CancelModelInput => {
                let empty = unsafe { GetDlgItem(Some(dialog), i32::from(crate::model_dialog::KEY)) }
                    .is_ok_and(|field| unsafe { GetWindowTextLengthW(field) } == 0);
                if !empty { UNEXPECTED.set(true); }
                (i32::from(crate::model_dialog::KEY_HINT), IDCANCEL)
            }
        };
        SHOWN.with_borrow_mut(|shown| shown.push((title.to_owned(), control_text(dialog, text_id))));
        SCRIPT.with_borrow_mut(VecDeque::pop_front);
        if CHANGE_DURING_REVIEW.with_borrow_mut(Option::take).is_some_and(|change| !change()) {
            UNEXPECTED.set(true);
        }
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
    } else if DEADLINE.get().is_some_and(|deadline| Instant::now() >= deadline) {
        // A different box is up. Close it so the test fails instead of waiting forever.
        if let Some(dialog) = owned_dialog(owner, None) {
            UNEXPECTED.set(true);
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDNO.0 as usize)), None) };
        }
    }
}

fn owned_dialog(owner: HWND, title: Option<&str>) -> Option<HWND> {
    struct Search<'a> {
        owner: HWND,
        title: Option<&'a str>,
        found: Option<HWND>,
    }

    unsafe extern "system" fn visit(popup: HWND, context: LPARAM) -> BOOL {
        // EnumThreadWindows calls this synchronously with the live stack-local search.
        let search = unsafe { &mut *(context.0 as *mut Search<'_>) };
        if popup == search.owner || unsafe { GetWindow(popup, GW_OWNER) }.ok() != Some(search.owner) {
            return true.into();
        }
        let mut class = [0; 32];
        let count = unsafe { GetClassNameW(popup, &mut class) }.max(0) as usize;
        if !class[..count].iter().copied().eq("#32770".encode_utf16()) {
            return true.into();
        }
        let mut caption = [0; 128];
        let count = unsafe { GetWindowTextW(popup, &mut caption) }.max(0) as usize;
        if search.title.is_none_or(|title| caption[..count].iter().copied().eq(title.encode_utf16())) {
            search.found = Some(popup);
            return false.into();
        }
        true.into()
    }

    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    if thread == 0 {
        return None;
    }
    let mut search = Search { owner, title, found: None };
    let _ = unsafe { EnumThreadWindows(thread, Some(visit), LPARAM((&raw mut search) as isize)) };
    search.found
}

fn control_text(dialog: HWND, id: i32) -> String {
    let Ok(text) = (unsafe { GetDlgItem(Some(dialog), id) }) else { return String::new() };
    let mut buffer = vec![0_u16; 4096];
    let count = unsafe { GetWindowTextW(text, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..count])
}

// ---- Google stand-in on 127.0.0.1 ----------------------------------------------------------

#[derive(Clone, Debug)]
struct Seen {
    path: String,
    form: Vec<(String, String)>,
}

impl Seen {
    fn value(&self, name: &str) -> Option<&str> {
        self.form.iter().find(|(field, _)| field == name).map(|(_, value)| value.as_str())
    }
}

/// Serves `/token` and `/revoke` like Google, one connection at a time, until dropped.
struct OAuthStandIn {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
    revoke_status: Arc<AtomicU16>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl OAuthStandIn {
    fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let revoke_status = Arc::new(AtomicU16::new(200));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (seen, revoke_status, stop) = (Arc::clone(&seen), Arc::clone(&revoke_status), Arc::clone(&stop));
            thread::spawn(move || {
                let mut issued = 0;
                let mut active = Vec::new();
                while !stop.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, peer)) => {
                            assert!(peer.ip().is_loopback());
                            serve(stream, &mut issued, &mut active, &seen, &revoke_status);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(error) => panic!("stand-in accept failed: {error}"),
                    }
                }
            })
        };
        Self { port, seen, revoke_status, stop, thread: Some(thread) }
    }

    fn requests(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    fn wait_for(&self, count: usize) -> Vec<Seen> {
        let deadline = Instant::now() + WAIT;
        loop {
            let requests = self.requests();
            if requests.len() >= count {
                return requests;
            }
            assert!(Instant::now() < deadline, "the stand-in saw {} of {count} requests", requests.len());
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for OAuthStandIn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(
    mut stream: TcpStream, issued: &mut u32, active: &mut Vec<String>, seen: &Mutex<Vec<Seen>>, revoke_status: &AtomicU16,
) {
    stream.set_nonblocking(false).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    let mut incoming = BufReader::new(&stream);
    let mut line = String::new();
    incoming.read_line(&mut line).unwrap();
    let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
    let mut length = 0_usize;
    loop {
        let mut header = String::new();
        incoming.read_line(&mut header).unwrap();
        if header == "\r\n" || header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap();
            }
        }
    }
    let mut body = vec![0; length];
    incoming.read_exact(&mut body).unwrap();
    let form = std::str::from_utf8(&body).unwrap().split('&').filter(|field| !field.is_empty()).map(|field| {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        (decode(name), decode(value))
    }).collect();
    let request = Seen { path: path.clone(), form };
    let (status, reply) = match path.as_str() {
        "/token" if request.value("grant_type") == Some("refresh_token") => {
            if active.iter().any(|token| Some(token.as_str()) == request.value("refresh_token")) {
                ("200 OK", format!(r#"{{"access_token":"synthetic-refreshed-access","token_type":"Bearer","expires_in":3599,"scope":"{GOOGLE_ACCOUNT_SCOPE}"}}"#))
            } else {
                ("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_owned())
            }
        }
        "/token" => {
            *issued += 1;
            active.push(format!("synthetic-desktop-refresh-{issued}"));
            ("200 OK", format!(
                r#"{{"access_token":"synthetic-desktop-access-{issued}","token_type":"Bearer","expires_in":3599,"scope":"{GOOGLE_ACCOUNT_SCOPE}","refresh_token":"synthetic-desktop-refresh-{issued}"}}"#
            ))
        }
        "/revoke" if revoke_status.load(Ordering::Acquire) == 200 => {
            // All grants here belong to one fixture user and project, as on a same-account relink.
            active.clear();
            ("200 OK", "{}".to_owned())
        }
        "/revoke" => ("503 Service Unavailable", "{}".to_owned()),
        _ => ("404 Not Found", "{}".to_owned()),
    };
    seen.lock().unwrap().push(request);
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()).unwrap();
    let _ = stream.shutdown(Shutdown::Write);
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

// ---- Browser stand-in --------------------------------------------------------------------

fn query_value<'a>(url: &'a str, name: &str) -> &'a str {
    let (_, query) = url.split_once('?').unwrap();
    query.split('&').find_map(|field| field.strip_prefix(name).and_then(|rest| rest.strip_prefix('='))).unwrap()
}

fn redirect_address(url: &str) -> SocketAddr {
    let redirect = decode(query_value(url, "redirect_uri"));
    redirect.strip_prefix("http://").unwrap().strip_suffix("/gemini/callback").unwrap().parse().unwrap()
}

/// Returns to the editor's one-time redirect as the browser would after the consent page.
fn browser_returns(url: &str, query: &str) -> String {
    let address = redirect_address(url);
    assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
    let mut client = TcpStream::connect_timeout(&address, WAIT).unwrap();
    client.set_read_timeout(Some(WAIT)).unwrap();
    write!(client, "GET /gemini/callback?{query} HTTP/1.1\r\nHost: {address}\r\n\r\n").unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    let mut page = String::new();
    client.read_to_string(&mut page).unwrap();
    page
}

fn take_opened_url() -> String {
    let opened = BROWSER_OPENED.with_borrow_mut(std::mem::take);
    assert_eq!(opened.len(), 1, "one consent link per approved attempt");
    let url = opened.into_iter().next().unwrap();
    assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
    assert_eq!(query_value(&url, "client_id"), CLIENT);
    assert!(!url.contains(SECRET));
    url
}

// ---- Window helpers ----------------------------------------------------------------------

fn open_window(profile: &ProfileDirectory) -> super::super::Window {
    let window = super::super::Window::create().unwrap();
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
    window.state.load_view_profile(profile.clone());
    window.state.enable_document_tabs(window.hwnd).unwrap();
    window
}

fn notice(state: &WindowState) -> String {
    state.preview.borrow().notice().unwrap_or_default().to_owned()
}

/// Lets the attempt's worker finish, as the window timer would.
fn settle(state: &WindowState, hwnd: HWND) {
    let deadline = Instant::now() + WAIT;
    while has_pending_link(hwnd) {
        assert!(Instant::now() < deadline, "the Google account worker did not finish");
        state.finish_google_account_link_if_ready(hwnd);
        thread::sleep(Duration::from_millis(10));
    }
}

fn approve_connection(state: &WindowState, hwnd: HWND) -> String {
    answer(hwnd, &[(CONNECT, Reply::Yes)]);
    state.connect_google_account(hwnd);
    answered(hwnd);
    assert!(has_pending_link(hwnd));
    take_opened_url()
}

#[test]
#[ignore = "requires an inactive Win32 desktop and localhost WinHTTP"]
fn n024_google_account_menu_connects_cancels_restarts_and_disconnects() {
    super::super::window_tabs_test::on_ignored_worker_desktop(
        "n024_google_account_menu_connects_cancels_restarts_and_disconnects", run);
}

fn run() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
    let registration_path = root.join("google-desktop.json");
    std::fs::write(&registration_path,
        format!(r#"{{"client_id":"{CLIENT}","project":"{PROJECT}","client_secret":"{SECRET}"}}"#)).unwrap();
    // The isolated child process runs this test alone, so its environment is its own.
    unsafe {
        std::env::set_var(REGISTRATION_PATH_VARIABLE, &registration_path);
        std::env::remove_var(POLICY_PATH_VARIABLE);
        std::env::remove_var(POLICY_SHA256_VARIABLE);
    }
    let oauth = OAuthStandIn::start();
    route_to_loopback_for_desktop_tests(Some((oauth.port, oauth.port)));
    let registration = GoogleDesktopRegistration::configured().unwrap().unwrap();
    let slot = registration.slot();
    let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "N024 계정 연결" }).unwrap();
    let credentials = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials).unwrap().ensure().unwrap();
    let accounts = GoogleAccountStore::open(&credentials).unwrap();
    let gemini = ProviderId::GeminiGenerateContent;

    let window = open_window(&profile);
    let (hwnd, state) = (window.hwnd, &window.state);
    // A box the script does not answer is cancelled after 20 s instead of hanging the child process.
    let watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "N024 Google account steps".to_owned());

    // 1. Declining the address review opens no browser and no receiver.
    answer(hwnd, &[(CONNECT, Reply::No)]);
    state.connect_google_account(hwnd);
    answered(hwnd);
    let (_, review) = last_shown();
    for expected in [CLIENT, PROJECT, GOOGLE_ACCOUNT_SCOPE].into_iter().chain(CONNECTION_DESTINATIONS) {
        assert!(review.contains(expected), "review lacks {expected}");
    }
    assert!(!review.contains(SECRET));
    assert!(!has_pending_link(hwnd) && BROWSER_OPENED.with_borrow(Vec::is_empty));
    assert_eq!(notice(state), "Google 계정 연결을 시작하지 않았습니다.");

    // A pin arriving while the browser is open stops the pending exchange. With only the
    // pin set, another connect must also stop before opening a browser or loopback receiver.
    let url = approve_connection(state, hwnd);
    unsafe { std::env::set_var(POLICY_SHA256_VARIABLE, "ab".repeat(32)) };
    let page = browser_returns(&url, &format!("state={}&code=synthetic-managed", query_value(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200 "));
    settle(state, hwnd);
    assert_eq!(notice(state), GoogleAccountError::PolicyBlocked.to_string());
    state.connect_google_account(hwnd);
    assert_eq!(notice(state), GoogleAccountError::PolicyBlocked.to_string());
    assert!(!has_pending_link(hwnd) && BROWSER_OPENED.with_borrow(Vec::is_empty));
    assert_eq!(accounts.fingerprint(slot).unwrap(), None);
    assert!(oauth.requests().is_empty());
    unsafe { std::env::remove_var(POLICY_SHA256_VARIABLE) };

    // 2. Cancelling from the editor while the browser is open closes the receiver.
    let url = approve_connection(state, hwnd);
    answer(hwnd, &[(CONNECT, Reply::Yes)]);
    state.connect_google_account(hwnd);
    answered(hwnd);
    assert!(last_shown().1.contains("취소할까요"));
    settle(state, hwnd);
    assert_eq!(notice(state), GoogleAccountError::Cancelled.to_string());
    assert!(TcpStream::connect_timeout(&redirect_address(&url), Duration::from_millis(500)).is_err());

    // 3. Denying on the consent page stores nothing.
    let url = approve_connection(state, hwnd);
    let page = browser_returns(&url, &format!("state={}&error=access_denied", query_value(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200 ") && page.contains("취소했습니다"), "{page}");
    settle(state, hwnd);
    assert_eq!(notice(state), GoogleAccountError::Denied.to_string());
    assert_eq!(accounts.fingerprint(slot).unwrap(), None);
    assert!(oauth.requests().is_empty(), "cancel and denial reach no token route");

    // 4. Another window connects first. The late result cannot overwrite or revoke its grant.
    let url = approve_connection(state, hwnd);
    let other = GoogleAccountRecord::new(unix_now().unwrap(), 3600,
        Zeroizing::new("synthetic-other-window-access".to_owned()), None).unwrap();
    assert!(accounts.write_if_unchanged(slot, None, &other).unwrap());
    let newer = accounts.fingerprint(slot).unwrap();
    let page = browser_returns(&url, &format!("state={}&code=synthetic-code-4", query_value(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200 ") && page.contains("확인을 받았습니다"), "{page}");
    settle(state, hwnd);
    assert_eq!(notice(state), GoogleAccountError::Changed.to_string());
    assert_eq!(accounts.fingerprint(slot).unwrap(), newer);
    let requests = oauth.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!((requests[0].path.as_str(), requests[0].value("code")), ("/token", Some("synthetic-code-4")));
    assert!(accounts.delete(slot).unwrap());

    // 5. A completed connection is stored under DPAPI and serves Gemini without a key.
    let url = approve_connection(state, hwnd);
    let page = browser_returns(&url, &format!("state={}&code=synthetic-code-5", query_value(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200 "));
    settle(state, hwnd);
    assert_eq!(notice(state), "Google 계정을 Gemini에 연결했습니다. 만료되면 다음 요청 때 자동으로 갱신합니다.");
    let exchange = &oauth.wait_for(2)[1];
    assert_eq!(exchange.path, "/token");
    assert_eq!(exchange.value("grant_type"), Some("authorization_code"));
    assert_eq!((exchange.value("client_id"), exchange.value("client_secret")), (Some(CLIENT), Some(SECRET)));
    assert_eq!(exchange.value("code"), Some("synthetic-code-5"));
    assert_eq!(exchange.value("code_verifier").map(str::len), Some(43));
    assert!(exchange.value("redirect_uri").is_some_and(|uri| uri.starts_with("http://127.0.0.1:")));
    let record = accounts.read(slot).unwrap().unwrap();
    assert_eq!(record.access_at(record.issued_at()), Some("synthetic-desktop-access-2"));
    assert_eq!(record.refresh_token(), Some("synthetic-desktop-refresh-2"));
    for entry in std::fs::read_dir(&credentials).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        for hidden in ["synthetic-desktop-access-2", "synthetic-desktop-refresh-2", SECRET] {
            assert!(!bytes.windows(hidden.len()).any(|window| window == hidden.as_bytes()));
        }
    }
    let key = load_saved_key(gemini).unwrap().expect("the connected account serves Gemini");
    assert!(key.is_account_access());
    assert!(CredentialStore::open(&credentials).unwrap().get(gemini).unwrap().is_none());
    assert!(load_saved_key(ProviderId::OpenAiResponses).unwrap().is_none());
    let connected = accounts.fingerprint(slot).unwrap();

    // 6. Changing tabs abandons the new record without revoking the existing connection.
    let url = approve_connection(state, hwnd);
    assert!(state.create_document_tab(hwnd, None));
    let page = browser_returns(&url, &format!("state={}&code=synthetic-code-6", query_value(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200 "));
    settle(state, hwnd);
    assert_eq!(notice(state), "연결을 시작한 탭이나 업무가 바뀌어 Google 계정 연결을 저장하지 않았습니다. 다시 연결하세요.");
    let requests = oauth.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!((requests[2].path.as_str(), requests[2].value("code")), ("/token", Some("synthetic-code-6")));
    assert_eq!(accounts.fingerprint(slot).unwrap(), connected);

    // The token exchange can finish before the window's poll timer commits the result.
    // Cancelling in that interval keeps the previous connection, including after restart.
    let url = approve_connection(state, hwnd);
    let page = browser_returns(&url, &format!("state={}&code=synthetic-late-cancel", query_value(&url, "state")));
    assert!(page.starts_with("HTTP/1.1 200 "));
    let deadline = Instant::now() + WAIT;
    while !LINKS.with_borrow(|links| links[&link_key(hwnd)].work.is_finished()) {
        assert!(Instant::now() < deadline, "the token exchange did not finish");
        thread::sleep(Duration::from_millis(10));
    }
    answer(hwnd, &[(CONNECT, Reply::Yes)]);
    state.connect_google_account(hwnd);
    answered(hwnd);
    settle(state, hwnd);
    assert_eq!(notice(state), GoogleAccountError::Cancelled.to_string());
    let requests = oauth.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!((requests[3].path.as_str(), requests[3].value("code")), ("/token", Some("synthetic-late-cancel")));
    assert_eq!(accounts.fingerprint(slot).unwrap(), connected);

    // 7. Restart: a new window uses the stored connection without connecting again.
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None) };
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    // Closing the window posts WM_QUIT (WM_DESTROY of a window that is not being dropped). Left in
    // the queue, it would end the next message box's modal loop before the driver answers it.
    let mut quit = MSG::default();
    assert!(unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());
    drop(watchdog);
    drop(window);
    let window = open_window(&profile);
    let (hwnd, state) = (window.hwnd, &window.state);
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, || "N024 Google account steps after the restart".to_owned());
    assert!(load_saved_key(gemini).unwrap().is_some_and(|key| key.is_account_access()));
    assert_eq!(accounts.fingerprint(slot).unwrap(), connected);

    let requests_before = oauth.requests().len();
    answer(hwnd, &[("Gemini 요청", Reply::CancelModelInput)]);
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(crate::document_menu::MenuCommand::ModelGemini as usize)), None); }
    answered(hwnd);
    assert_eq!(last_shown().1, "연결한 Google 계정을 사용하려면 비워 두세요. 이번 요청에 API 키를 쓸 때 입력하세요.");
    assert!(!state.model_session.has_request());
    assert_eq!(oauth.requests().len(), requests_before);
    assert_eq!(accounts.fingerprint(slot).unwrap(), connected);

    // The local fixture accepts a refresh using the record actually read back after restart.
    let stored = accounts.read(slot).unwrap().unwrap();
    unsafe { std::env::set_var(POLICY_SHA256_VARIABLE, "ab".repeat(32)) };
    assert!(load_saved_key(gemini).unwrap().is_none());
    assert!(matches!(refresh_account(&registration, &stored, &Cancellation::default()), Err(GoogleAccountError::PolicyBlocked)));
    answer(hwnd, &[(DISCONNECT, Reply::No)]);
    state.disconnect_google_account(hwnd);
    answered(hwnd);
    assert!(last_shown().1.contains("이 PC에 저장된 Google 계정 연결만 삭제"));
    assert_eq!(accounts.fingerprint(slot).unwrap(), connected);
    assert_eq!(oauth.requests().len(), 4);
    unsafe { std::env::remove_var(POLICY_SHA256_VARIABLE) };
    let renewed = refresh_account(&registration, &stored, &Cancellation::default()).unwrap();
    assert_eq!(renewed.access_at(renewed.issued_at()), Some("synthetic-refreshed-access"));

    // 8. Declining the disconnect keeps the connection and contacts nobody.
    answer(hwnd, &[(DISCONNECT, Reply::No)]);
    state.disconnect_google_account(hwnd);
    answered(hwnd);
    assert!(last_shown().1.contains("철회를 요청한 뒤"));
    assert_eq!(notice(state), "Google 계정 연결을 유지했습니다.");
    assert_eq!(oauth.requests().len(), 5);

    // Another window refreshes the same account while the actual confirmation box is open.
    // No provider request may use the old review, even if the user answers yes.
    let other_window = GoogleAccountStore::open(&credentials).unwrap();
    CHANGE_DURING_REVIEW.with_borrow_mut(|hook| *hook = Some(Box::new(move || {
        matches!(other_window.write_if_unchanged(slot, connected, &renewed), Ok(true))
    })));
    answer(hwnd, &[(DISCONNECT, Reply::Yes)]);
    state.disconnect_google_account(hwnd);
    answered(hwnd);
    settle(state, hwnd);
    assert_eq!(notice(state), GoogleAccountError::Changed.to_string());
    assert_eq!(oauth.requests().len(), 5);
    let current = accounts.fingerprint(slot).unwrap();
    assert!(current.is_some() && current != connected);
    let connected = current;
    let refreshed = accounts.read(slot).unwrap().unwrap();
    assert_eq!(refreshed.access_at(refreshed.issued_at()), Some("synthetic-refreshed-access"));

    // 9. An unconfirmed revocation asks before removing only the local record.
    oauth.revoke_status.store(503, Ordering::Release);
    answer(hwnd, &[(DISCONNECT, Reply::Yes), (DISCONNECT, Reply::No)]);
    state.disconnect_google_account(hwnd);
    settle(state, hwnd);
    answered(hwnd);
    assert!(last_shown().1.contains("철회 응답을 확인하지 못했습니다"));
    assert_eq!(notice(state), "Google 계정 연결을 유지했습니다.");
    let requests = oauth.wait_for(6);
    assert_eq!((requests[5].path.as_str(), requests[5].value("token")), ("/revoke", Some("synthetic-desktop-refresh-2")));
    assert_eq!(accounts.fingerprint(slot).unwrap(), connected);

    // 10. A confirmed revocation removes the record, and Gemini has no credential again.
    oauth.revoke_status.store(200, Ordering::Release);
    answer(hwnd, &[(DISCONNECT, Reply::Yes)]);
    state.disconnect_google_account(hwnd);
    answered(hwnd);
    settle(state, hwnd);
    assert_eq!(notice(state), "Google 계정 연결을 해제하고 저장된 토큰을 삭제했습니다.");
    assert_eq!(oauth.wait_for(7)[6].value("token"), Some("synthetic-desktop-refresh-2"));
    assert!(matches!(refresh_account(&registration, &stored, &Cancellation::default()),
        Err(GoogleAccountError::ReconsentRequired)));
    assert_eq!(accounts.fingerprint(slot).unwrap(), None);
    assert!(load_saved_key(gemini).unwrap().is_none());

    // 11. With nothing connected the menu says so without a dialog.
    state.disconnect_google_account(hwnd);
    assert_eq!(notice(state), "Gemini에 연결된 Google 계정이 없습니다.");
    assert_eq!(oauth.requests().len(), 8);

    route_to_loopback_for_desktop_tests(None);
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None) };
}
