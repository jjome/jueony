//! Credential session for the editor window (R12).
//!
//! The window does not open the model key store or the Google account store itself. It asks this
//! session, which keeps both stores under the current Windows account's model credential area.

use std::path::{Path, PathBuf};

use jueony_editor_native::model_runtime::{
    google_account::GoogleAccountError,
    legacy_connections::{LegacyKeyImportReceipt, LegacyKeyPreview, import_previewed_legacy_keys, preview_legacy_keys},
    model_credentials::{
        CredentialStore,
        google_account_store::{GoogleAccountRecord, GoogleAccountStore, GoogleRegistrationSlot, SlotFingerprint},
    },
};

use crate::profile_directory::{ProfileArea, ProfileDirectory};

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
