//! Credential session for the editor window (R12).
//!
//! The window does not open the model key store or the Google account store itself. It asks this
//! session, which keeps both stores under the current Windows account's model credential area.

use std::path::PathBuf;

use jueony_editor_native::model_runtime::model_credentials::google_account_store::GoogleAccountStore;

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
