//! Credential session for the editor window (R12).
//!
//! The window does not open the model key store or the Google account store itself. It asks this
//! session, which keeps both stores under the current Windows account's model credential area.

use std::path::{Path, PathBuf};

use jueony_editor_native::model_runtime::{
    Cancellation,
    chatgpt_account::{ChatGptAccountError, revoke_account as revoke_chatgpt_account},
    google_account::{GoogleAccountError, GoogleDesktopRegistration, revoke_account},
    legacy_connections::{LegacyKeyImportReceipt, LegacyKeyPreview, import_previewed_legacy_keys, preview_legacy_keys},
    model_credentials::{
        CredentialStore,
        chatgpt_account_store::{AccountFingerprint, ChatGptAccountRecord, ChatGptAccountStore, ChatGptAgent},
        google_account_store::{GoogleAccountRecord, GoogleAccountStore, GoogleRegistrationSlot, SlotFingerprint},
    },
};

use crate::{
    model_job::google_account::institution_policy_configured,
    profile_directory::{ProfileArea, ProfileDirectory},
};

/// The Google account store and its folder. `create` makes the folder first; otherwise a profile
/// without the folder has no store.
pub(crate) fn open_google_account_store(create: bool) -> Result<Option<(PathBuf, GoogleAccountStore)>, Box<dyn std::error::Error>> {
    let location = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials)?;
    let directory = if create { Some(location.ensure()?) } else { location.existing()? };
    let Some(directory) = directory else { return Ok(None) };
    let store = GoogleAccountStore::open(&directory)?;
    Ok(Some((directory, store)))
}

/// Saves a Google connection only if the slot still holds the record the window saw.
pub(crate) fn save_google_connection(
    directory: &Path, slot: GoogleRegistrationSlot, seen: SlotFingerprint, record: &GoogleAccountRecord,
) -> Result<bool, GoogleAccountError> {
    Ok(GoogleAccountStore::open(directory)?.write_if_unchanged(slot, seen, record)?)
}

/// Removes a Google connection only if the slot still holds the record the window saw.
pub(crate) fn remove_google_connection(
    directory: &Path, slot: GoogleRegistrationSlot, seen: SlotFingerprint,
) -> Result<bool, GoogleAccountError> {
    Ok(GoogleAccountStore::open(directory)?.delete_if_unchanged(slot, seen)?)
}

/// Whether the approved Google revocation also removed the reviewed local slot.
pub(crate) enum GoogleRevocationOutcome {
    RevokedAndRemoved,
    RevocationUnconfirmed(GoogleAccountError),
}

/// Revalidates the reviewed slot under its writer lock before revoking and removing the connection.
pub(crate) fn revoke_reviewed_google_connection(
    directory: &Path, slot: GoogleRegistrationSlot, seen: SlotFingerprint, cancellation: &Cancellation,
) -> Result<GoogleRevocationOutcome, GoogleAccountError> {
    let store = GoogleAccountStore::open(directory)?;
    // Other writers fail immediately. Only this worker holds the slot during the bounded request.
    let lease = store.lock_if_unchanged(slot, seen)?.ok_or(GoogleAccountError::Changed)?;
    let record = lease.read()?.ok_or(GoogleAccountError::Changed)?;
    if cancellation.is_cancelled() { return Err(GoogleAccountError::Cancelled); }
    if institution_policy_configured() { return Err(GoogleAccountError::PolicyBlocked); }
    if GoogleDesktopRegistration::configured()?.map(|registration| registration.slot()) != Some(slot) {
        return Err(GoogleAccountError::Changed);
    }
    match revoke_account(&record, cancellation) {
        Ok(()) if lease.delete()? => Ok(GoogleRevocationOutcome::RevokedAndRemoved),
        Ok(()) => Err(GoogleAccountError::Changed),
        Err(error) => Ok(GoogleRevocationOutcome::RevocationUnconfirmed(error)),
    }
}

/// The ChatGPT account store and its folder. `create` makes the folder first.
pub(crate) fn open_chatgpt_account_store(create: bool) -> Result<Option<(PathBuf, ChatGptAccountStore)>, Box<dyn std::error::Error>> {
    let location = ProfileDirectory::for_current_user(ProfileArea::ModelCredentials)?;
    let directory = if create { Some(location.ensure()?) } else { location.existing()? };
    let Some(directory) = directory else { return Ok(None) };
    let store = ChatGptAccountStore::open(&directory)?;
    Ok(Some((directory, store)))
}

/// Saves a ChatGPT connection only if the account file still holds what the window saw, and
/// keeps the client OpenAI issued with this profile's installation ID for the next sign-in.
pub(crate) fn save_chatgpt_connection(
    directory: &Path, agent: &ChatGptAgent, seen: AccountFingerprint, record: &ChatGptAccountRecord,
) -> Result<bool, ChatGptAccountError> {
    let store = ChatGptAccountStore::open(directory)?;
    if agent.client_id() != Some(record.client_id()) {
        store.save_agent(&ChatGptAgent::new(agent.host_id().to_owned(), Some(record.client_id().to_owned()))?)?;
    }
    Ok(store.write_if_unchanged(seen, record)?)
}

/// Removes a ChatGPT connection only if the account file still holds what the window saw.
pub(crate) fn remove_chatgpt_connection(directory: &Path, seen: AccountFingerprint) -> Result<bool, ChatGptAccountError> {
    Ok(ChatGptAccountStore::open(directory)?.delete_if_unchanged(seen)?)
}

/// Whether the approved ChatGPT revocation also removed the reviewed local record.
pub(crate) enum ChatGptRevocationOutcome {
    RevokedAndRemoved,
    RevocationUnconfirmed(ChatGptAccountError),
}

/// Revalidates the reviewed record under its writer lock before revoking and removing it.
pub(crate) fn revoke_reviewed_chatgpt_connection(
    directory: &Path, seen: AccountFingerprint, cancellation: &Cancellation,
) -> Result<ChatGptRevocationOutcome, ChatGptAccountError> {
    let store = ChatGptAccountStore::open(directory)?;
    let lease = store.lock_if_unchanged(seen)?.ok_or(ChatGptAccountError::Changed)?;
    let record = lease.read()?.ok_or(ChatGptAccountError::Changed)?;
    if cancellation.is_cancelled() { return Err(ChatGptAccountError::Cancelled); }
    if institution_policy_configured() { return Err(ChatGptAccountError::PolicyBlocked); }
    match revoke_chatgpt_account(&record, cancellation) {
        Ok(()) if lease.delete()? => Ok(ChatGptRevocationOutcome::RevokedAndRemoved),
        Ok(()) => Err(ChatGptAccountError::Changed),
        Err(error) => Ok(ChatGptRevocationOutcome::RevocationUnconfirmed(error)),
    }
}

/// Reads both stores without creating the native key folder.
pub(crate) fn review_legacy_keys(location: &ProfileDirectory, source: &Path) -> Result<LegacyKeyPreview, String> {
    let directory = location.existing().map_err(|error| error.to_string())?;
    let store = directory.as_deref().map(CredentialStore::open).transpose().map_err(|error| error.to_string())?;
    preview_legacy_keys(source, store.as_ref()).map_err(|error| error.to_string())
}

/// Creates the key folder only now, after the user approved protected storage.
pub(crate) fn import_legacy_keys(location: &ProfileDirectory, source: &Path, approved: &LegacyKeyPreview) -> Result<LegacyKeyImportReceipt, String> {
    let directory = location.ensure().map_err(|error| error.to_string())?;
    let store = CredentialStore::open(&directory).map_err(|error| error.to_string())?;
    import_previewed_legacy_keys(source, &store, approved).map_err(|error| error.to_string())
}
