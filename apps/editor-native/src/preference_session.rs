//! View preference session for the editor window (R12).
//!
//! The window does not open the view preference store itself. It asks this session for a value,
//! or for an opened store when one flow reads an expected revision, shows a dialog and then saves
//! over that revision.

use std::error::Error;
use std::path::Path;

use jueony_editor_native::view_preferences::{ViewPreferences, ViewPreferencesError, ViewPreferencesStore};

use crate::profile_directory::ProfileDirectory;

/// The store in a folder that the caller already resolved.
pub(crate) fn at(directory: &Path) -> Result<ViewPreferencesStore, ViewPreferencesError> {
    ViewPreferencesStore::open(directory)
}

/// The store in the profile folder, creating the folder first.
pub(crate) fn ensure(profile: &ProfileDirectory) -> Result<ViewPreferencesStore, Box<dyn Error>> {
    Ok(ViewPreferencesStore::open(&profile.ensure()?)?)
}

/// The saved startup view, when the profile folder and a readable choice exist.
pub(crate) fn startup_view(profile: &ProfileDirectory) -> Option<ViewPreferences> {
    profile.existing().ok().flatten()
        .and_then(|directory| ViewPreferencesStore::open(&directory).ok())
        .and_then(|store| store.load().ok())
        .and_then(|snapshot| snapshot.value())
}

/// Saves the startup view over the revision read just before.
pub(crate) fn save_startup_view(profile: &ProfileDirectory, preference: ViewPreferences) -> Result<(), Box<dyn Error>> {
    let store = ViewPreferencesStore::open(&profile.ensure()?)?;
    store.save(&store.load()?, preference)?;
    Ok(())
}
