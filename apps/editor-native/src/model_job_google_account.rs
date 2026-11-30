//! Profile glue between the model key folder and a connected Google account.
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation,
    google_account::{
        GoogleAccountError, GoogleDesktopRegistration, LeasedAccess, leased_access, stored_access, unix_now,
    },
    institutional_policy::POLICY_PATH_VARIABLE,
    model_credentials::google_account_store::GoogleAccountStore,
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError, atomic::{AtomicBool, Ordering}},
    thread,
};

/// One renewal at a time for this process. Other windows see `Renewing` meanwhile.
static RENEWING: AtomicBool = AtomicBool::new(false);
/// The outcome of a failed background renewal, reported once by the next request.
static RENEWAL_FAILURE: Mutex<Option<GoogleAccountError>> = Mutex::new(None);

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
    let store = GoogleAccountStore::open(directory)?;
    match leased_access(&store, &registration, unix_now()?)? {
        LeasedAccess::NotConnected => Ok(None),
        LeasedAccess::Ready(key) => Ok(Some(key)),
        LeasedAccess::RenewalNeeded => {
            if let Some(failure) = RENEWAL_FAILURE.lock().unwrap_or_else(PoisonError::into_inner).take() {
                return Err(Box::new(failure));
            }
            start_renewal(directory.to_owned(), registration);
            Err(Box::new(GoogleAccountError::Renewing))
        }
    }
}

fn start_renewal(directory: PathBuf, registration: GoogleDesktopRegistration) {
    if RENEWING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = thread::Builder::new().name("jueony-google-account-renewal".into()).spawn(move || {
        let outcome = GoogleAccountStore::open(&directory).map_err(GoogleAccountError::from)
            .and_then(|store| stored_access(&store, &registration, false, &Cancellation::default()));
        if let Err(failure) = outcome {
            *RENEWAL_FAILURE.lock().unwrap_or_else(PoisonError::into_inner) = Some(failure);
        }
        RENEWING.store(false, Ordering::Release);
    });
    if spawned.is_err() {
        RENEWING.store(false, Ordering::Release);
    }
}
