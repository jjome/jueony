//! Profile glue between the model key folder and a connected Google account.
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation,
    google_account::{
        GoogleAccountError, GoogleDesktopRegistration, LeasedAccess, leased_access, stored_access, unix_now,
    },
    institutional_policy::POLICY_PATH_VARIABLE,
    model_credentials::google_account_store::{GoogleAccountStore, GoogleRegistrationSlot},
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
};

/// Background renewal state of one stored account: its key folder and registration slot. Each
/// account renews on its own, and a failure is reported only to requests for the account it was
/// about, so one registration's renewal never answers for another.
struct Renewal {
    directory: PathBuf,
    slot: GoogleRegistrationSlot,
    /// One renewal at a time for this account. Other windows see `Renewing` meanwhile.
    running: bool,
    /// The outcome of a failed background renewal, reported once by the next request.
    failure: Option<GoogleAccountError>,
}

/// The accounts with a renewal in flight or a failure to report. Settled entries are removed.
static RENEWALS: Mutex<Vec<Renewal>> = Mutex::new(Vec::new());

/// Runs `change` on the renewal state of one account under the lock.
fn with_renewal<T>(directory: &Path, slot: GoogleRegistrationSlot, change: impl FnOnce(&mut Renewal) -> T) -> T {
    let mut renewals = RENEWALS.lock().unwrap_or_else(PoisonError::into_inner);
    let index = match renewals.iter().position(|renewal| renewal.slot == slot && renewal.directory.as_path() == directory) {
        Some(index) => index,
        None => {
            renewals.push(Renewal { directory: directory.to_owned(), slot, running: false, failure: None });
            renewals.len() - 1
        }
    };
    let result = change(&mut renewals[index]);
    if !renewals[index].running && renewals[index].failure.is_none() {
        renewals.swap_remove(index);
    }
    result
}

/// Account connection contacts Google's sign-in servers, which an institutional transfer
/// policy cannot list. A configured policy therefore turns the connection off.
pub(crate) fn institution_policy_configured() -> bool {
    std::env::var_os(POLICY_PATH_VARIABLE).is_some()
}

/// The bearer credential of the connected account for a Gemini request, when one is stored
/// for the configured desktop registration.
///
/// Runs on the window thread, so it never waits on the network. A lease that needs renewal
/// starts one background renewal and asks the user to send the request again.
pub(crate) fn saved_access(directory: &Path) -> Result<Option<ApiKey>, Box<dyn std::error::Error>> {
    if institution_policy_configured() {
        return Ok(None);
    }
    let Some(registration) = GoogleDesktopRegistration::configured()? else { return Ok(None) };
    access_for(directory, registration)
}

/// The window-thread lease check for one registration. It never waits on the network.
fn access_for(
    directory: &Path, registration: GoogleDesktopRegistration,
) -> Result<Option<ApiKey>, Box<dyn std::error::Error>> {
    let store = GoogleAccountStore::open(directory)?;
    let slot = registration.slot();
    let leased = leased_access(&store, &registration, unix_now()?);
    if !matches!(leased, Ok(LeasedAccess::RenewalNeeded)) {
        // A ready lease, a removed record or a record whose refused grant was dropped answers
        // for itself, so an earlier renewal failure is no longer news.
        with_renewal(directory, slot, |renewal| renewal.failure = None);
    }
    match leased? {
        LeasedAccess::NotConnected => Ok(None),
        LeasedAccess::Ready(key) => Ok(Some(key)),
        LeasedAccess::RenewalNeeded => {
            if let Some(failure) = with_renewal(directory, slot, |renewal| renewal.failure.take()) {
                return Err(Box::new(failure));
            }
            start_renewal(directory.to_owned(), registration);
            Err(Box::new(GoogleAccountError::Renewing))
        }
    }
}

fn start_renewal(directory: PathBuf, registration: GoogleDesktopRegistration) {
    let slot = registration.slot();
    if with_renewal(&directory, slot, |renewal| std::mem::replace(&mut renewal.running, true)) {
        return;
    }
    let folder = directory.clone();
    let spawned = thread::Builder::new().name("jueony-google-account-renewal".into()).spawn(move || {
        let outcome = GoogleAccountStore::open(&folder).map_err(GoogleAccountError::from)
            .and_then(|store| stored_access(&store, &registration, false, &Cancellation::default()));
        with_renewal(&folder, slot, |renewal| {
            renewal.failure = outcome.err();
            renewal.running = false;
        });
    });
    if spawned.is_err() {
        with_renewal(&directory, slot, |renewal| renewal.running = false);
    }
}

#[cfg(test)]
mod n024_renewal_scope_tests {
    use super::*;

    fn slot(project: &str) -> GoogleRegistrationSlot {
        let registration = format!(r#"{{"client_id":"100-synthetic.apps.googleusercontent.com","project":"{project}"}}"#);
        GoogleDesktopRegistration::parse(registration.as_bytes()).unwrap().slot()
    }

    fn busy(directory: &Path, slot: GoogleRegistrationSlot) -> bool {
        with_renewal(directory, slot, |renewal| renewal.running || renewal.failure.is_some())
    }

    #[test]
    fn n024_renewal_state_belongs_to_one_folder_and_registration() {
        let (first, second) = (Path::new(r"C:\synthetic-n024\first"), Path::new(r"C:\synthetic-n024\second"));
        let (account, other) = (slot("synthetic-quota"), slot("synthetic-other-quota"));
        assert!(account != other);

        // A renewal in flight and its failure for one account answer for no other account.
        assert!(!with_renewal(first, account, |renewal| std::mem::replace(&mut renewal.running, true)));
        assert!(with_renewal(first, account, |renewal| std::mem::replace(&mut renewal.running, true)));
        with_renewal(first, account, |renewal| renewal.failure = Some(GoogleAccountError::ReconsentRequired));
        assert!(!busy(second, account), "another key folder");
        assert!(!busy(first, other), "another registration");

        // The failure is reported once to its own account, and the settled entry is removed.
        with_renewal(first, account, |renewal| renewal.running = false);
        assert_eq!(with_renewal(first, account, |renewal| renewal.failure.take()), Some(GoogleAccountError::ReconsentRequired));
        assert_eq!(with_renewal(first, account, |renewal| renewal.failure.take()), None);
        assert!(RENEWALS.lock().unwrap_or_else(PoisonError::into_inner).iter()
            .all(|renewal| renewal.directory.as_path() != first && renewal.directory.as_path() != second));
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests", feature = "model-loopback-tests"))]
mod n024_window_renewal_tests {
    use super::*;
    use jueony_editor_native::model_runtime::{
        google_account::route_to_loopback_for_desktop_tests,
        model_credentials::google_account_store::GoogleAccountRecord,
    };
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{Ipv4Addr, Shutdown, TcpListener},
        sync::{Arc, atomic::{AtomicUsize, Ordering}, mpsc},
        time::{Duration, Instant},
    };
    use zeroize::Zeroizing;

    const WAIT: Duration = Duration::from_secs(10);

    fn registration() -> GoogleDesktopRegistration {
        GoogleDesktopRegistration::parse(
            br#"{"client_id":"100-synthetic.apps.googleusercontent.com","project":"synthetic-quota"}"#,
        ).unwrap()
    }

    fn lapsed(refresh: &str) -> GoogleAccountRecord {
        GoogleAccountRecord::new(1_000, 3600, Zeroizing::new("synthetic-lapsed-access".to_owned()),
            Some(Zeroizing::new(refresh.to_owned()))).unwrap()
    }

    fn account_error(result: Result<Option<ApiKey>, Box<dyn std::error::Error>>) -> Option<GoogleAccountError> {
        result.err().and_then(|error| error.downcast_ref::<GoogleAccountError>().copied())
    }

    /// Whether a renewal of this test's account is in flight.
    fn renewing(directory: &Path) -> bool {
        with_renewal(directory, registration().slot(), |renewal| renewal.running)
    }

    fn wait_until(condition: impl Fn() -> bool, what: &str) {
        let deadline = Instant::now() + WAIT;
        while !condition() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Serves `/token` posts one at a time and holds each reply until the test sends it.
    fn held_token_route(replies: usize) -> (u16, Arc<AtomicUsize>, mpsc::Sender<(&'static str, String)>, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepted = Arc::new(AtomicUsize::new(0));
        let (release, released) = mpsc::channel::<(&'static str, String)>();
        let counter = Arc::clone(&accepted);
        let server = std::thread::spawn(move || {
            for _ in 0..replies {
                let (mut stream, peer) = listener.accept().unwrap();
                assert!(peer.ip().is_loopback());
                stream.set_read_timeout(Some(WAIT)).unwrap();
                let mut incoming = BufReader::new(&stream);
                let mut line = String::new();
                incoming.read_line(&mut line).unwrap();
                assert!(line.starts_with("POST /token "), "{line}");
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
                assert!(std::str::from_utf8(&body).unwrap().contains("grant_type=refresh_token"));
                counter.fetch_add(1, Ordering::AcqRel);
                let (status, reply) = released.recv_timeout(WAIT).unwrap();
                write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()).unwrap();
                let _ = stream.shutdown(Shutdown::Write);
            }
        });
        (port, accepted, release, server)
    }

    #[test]
    #[ignore = "requires Windows loopback access"]
    fn n024_window_renewal_runs_once_off_thread_and_reports_a_failure_once() {
        let scratch = tempfile::tempdir().unwrap();
        let slot = registration().slot();
        let store = GoogleAccountStore::open(scratch.path()).unwrap();
        assert!(account_error(access_for(scratch.path(), registration())).is_none());
        assert!(store.write_if_unchanged(slot, None, &lapsed("synthetic-refresh-1")).unwrap());
        let (port, accepted, release, server) = held_token_route(2);
        route_to_loopback_for_desktop_tests(Some((port, port)));

        // A lapsed lease starts one renewal and the window call returns at once.
        let started = Instant::now();
        assert_eq!(account_error(access_for(scratch.path(), registration())), Some(GoogleAccountError::Renewing));
        assert!(started.elapsed() < Duration::from_secs(1));
        wait_until(|| accepted.load(Ordering::Acquire) == 1, "the renewal request");
        // While it waits, another request does not start a second renewal.
        assert_eq!(account_error(access_for(scratch.path(), registration())), Some(GoogleAccountError::Renewing));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(accepted.load(Ordering::Acquire), 1);
        release.send(("200 OK", r#"{"access_token":"synthetic-renewed-access","token_type":"Bearer","expires_in":3599,"refresh_token":"synthetic-refresh-2"}"#.to_owned())).unwrap();
        wait_until(|| !renewing(scratch.path()), "the renewal to finish");
        let key = access_for(scratch.path(), registration()).unwrap().expect("the renewed lease is ready");
        assert!(key.is_account_access());
        let record = store.read(slot).unwrap().unwrap();
        assert_eq!(record.access_at(record.issued_at()), Some("synthetic-renewed-access"));
        assert_eq!(record.refresh_token(), Some("synthetic-refresh-2"));

        // A refused grant is dropped from the record, so every later request asks for the browser
        // and no further renewal starts until the user connects again.
        let current = store.fingerprint(slot).unwrap();
        assert!(store.write_if_unchanged(slot, current, &lapsed("synthetic-refresh-withdrawn")).unwrap());
        let withdrawn = store.fingerprint(slot).unwrap();
        assert_eq!(account_error(access_for(scratch.path(), registration())), Some(GoogleAccountError::Renewing));
        wait_until(|| accepted.load(Ordering::Acquire) == 2, "the second renewal request");
        release.send(("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_owned())).unwrap();
        wait_until(|| !renewing(scratch.path()), "the failed renewal to finish");
        server.join().unwrap();
        for _ in 0..2 {
            assert_eq!(account_error(access_for(scratch.path(), registration())), Some(GoogleAccountError::ReconsentRequired));
            assert!(!renewing(scratch.path()), "no renewal starts for a refused grant");
        }
        assert!(with_renewal(scratch.path(), slot, |renewal| renewal.failure.is_none()), "the failure was reported once");
        assert_ne!(store.fingerprint(slot).unwrap(), withdrawn);
        let kept = store.read(slot).unwrap().unwrap();
        assert_eq!(kept.refresh_token(), None);
        assert_eq!(kept.access_at(1_000), Some("synthetic-lapsed-access"));

        // Connecting again brings the account back without a renewal.
        let reconnected = GoogleAccountRecord::new(unix_now().unwrap(), 3600,
            Zeroizing::new("synthetic-reconnected-access".to_owned()), Some(Zeroizing::new("synthetic-refresh-3".to_owned()))).unwrap();
        assert!(store.write_if_unchanged(slot, store.fingerprint(slot).unwrap(), &reconnected).unwrap());
        assert!(access_for(scratch.path(), registration()).unwrap().is_some_and(|key| key.is_account_access()));

        // Without a record the account is simply not connected.
        assert!(store.delete(slot).unwrap());
        assert!(access_for(scratch.path(), registration()).unwrap().is_none());
        route_to_loopback_for_desktop_tests(None);
    }
}
