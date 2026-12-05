//! Profile glue between the model key folder and a connected ChatGPT account.
use jueony_editor_native::model_runtime::{
    ApiKey, Cancellation,
    chatgpt_account::{ChatGptAccountError, LeasedAccess, leased_access, stored_access},
    google_account::unix_now,
    model_credentials::chatgpt_account_store::ChatGptAccountStore,
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
};

use super::google_account::institution_policy_configured;

/// Background renewal of the account stored in one key folder.
struct Renewal {
    directory: PathBuf,
    /// One renewal at a time. OpenAI rotates the refresh token, so two at once would end the session.
    running: bool,
    /// The outcome of a failed background renewal, reported once by the next request.
    failure: Option<ChatGptAccountError>,
}

static RENEWALS: Mutex<Vec<Renewal>> = Mutex::new(Vec::new());

fn with_renewal<T>(directory: &Path, change: impl FnOnce(&mut Renewal) -> T) -> T {
    let mut renewals = RENEWALS.lock().unwrap_or_else(PoisonError::into_inner);
    let index = match renewals.iter().position(|renewal| renewal.directory.as_path() == directory) {
        Some(index) => index,
        None => {
            renewals.push(Renewal { directory: directory.to_owned(), running: false, failure: None });
            renewals.len() - 1
        }
    };
    let result = change(&mut renewals[index]);
    if !renewals[index].running && renewals[index].failure.is_none() {
        renewals.swap_remove(index);
    }
    result
}

/// The bearer credential of the connected ChatGPT account for an OpenAI request.
///
/// Runs on the window thread, so it never waits on the network. A lease that needs renewal
/// starts one background renewal and asks the user to send the request again.
pub(crate) fn saved_access(directory: &Path) -> Result<Option<ApiKey>, Box<dyn std::error::Error>> {
    if institution_policy_configured() {
        return Ok(None);
    }
    let store = ChatGptAccountStore::open(directory)?;
    let leased = leased_access(&store, unix_now()?);
    if !matches!(leased, Ok(LeasedAccess::RenewalNeeded)) {
        with_renewal(directory, |renewal| renewal.failure = None);
    }
    match leased? {
        LeasedAccess::NotConnected => Ok(None),
        LeasedAccess::Ready(key) => Ok(Some(key)),
        LeasedAccess::RenewalNeeded => {
            if let Some(failure) = with_renewal(directory, |renewal| renewal.failure.take()) {
                return Err(Box::new(failure));
            }
            start_renewal(directory.to_owned());
            Err(Box::new(ChatGptAccountError::Renewing))
        }
    }
}

fn start_renewal(directory: PathBuf) {
    if with_renewal(&directory, |renewal| std::mem::replace(&mut renewal.running, true)) {
        return;
    }
    let folder = directory.clone();
    let spawned = thread::Builder::new().name("jueony-chatgpt-account-renewal".into()).spawn(move || {
        let outcome = ChatGptAccountStore::open(&folder).map_err(ChatGptAccountError::from)
            .and_then(|store| stored_access(&store, institution_policy_configured(), &Cancellation::default()));
        with_renewal(&folder, |renewal| {
            renewal.failure = outcome.err();
            renewal.running = false;
        });
    });
    if spawned.is_err() {
        with_renewal(&directory, |renewal| renewal.running = false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renewal_failure_is_reported_once_for_its_own_folder() {
        let (first, second) = (Path::new(r"C:\synthetic-chatgpt\first"), Path::new(r"C:\synthetic-chatgpt\second"));
        assert!(!with_renewal(first, |renewal| std::mem::replace(&mut renewal.running, true)));
        assert!(with_renewal(first, |renewal| std::mem::replace(&mut renewal.running, true)));
        with_renewal(first, |renewal| renewal.failure = Some(ChatGptAccountError::ReconsentRequired));
        assert!(!with_renewal(second, |renewal| renewal.running || renewal.failure.is_some()));
        with_renewal(first, |renewal| renewal.running = false);
        assert_eq!(with_renewal(first, |renewal| renewal.failure.take()), Some(ChatGptAccountError::ReconsentRequired));
        assert_eq!(with_renewal(first, |renewal| renewal.failure.take()), None);
    }

    #[test]
    fn an_empty_key_folder_has_no_chatgpt_access() {
        let scratch = tempfile::tempdir().unwrap();
        assert!(saved_access(scratch.path()).unwrap().is_none());
    }
}
