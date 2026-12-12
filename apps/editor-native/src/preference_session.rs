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

/// The view state store of one document in one workspace, inside a resolved profile folder.
pub(crate) fn document(
    directory: &Path, workspace: jueony_editor_native::workspaces::WorkspaceId, canonical_document: &Path,
) -> Result<ViewPreferencesStore, ViewPreferencesError> {
    ViewPreferencesStore::open_document(directory, workspace, canonical_document)
}

/// The window placement store in a resolved profile folder.
pub(crate) fn screen_state_at(
    directory: &Path,
) -> Result<jueony_editor_native::screen_state::ScreenStateStore, jueony_editor_native::screen_state::ScreenStateError> {
    jueony_editor_native::screen_state::ScreenStateStore::open(directory)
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

/// The defaults for new documents, or the built-in defaults before the profile folder exists.
pub(crate) fn new_document_defaults(
    profile: Option<&ProfileDirectory>,
) -> Result<jueony_editor_native::view_preferences::NewDocumentDefaults, Box<dyn Error>> {
    let Some(profile) = profile else { return Ok(Default::default()) };
    let Some(directory) = profile.existing()? else { return Ok(Default::default()) };
    Ok(ViewPreferencesStore::open(&directory)?.load_new_document_defaults()?)
}

/// The store and the defaults revision that a defaults dialog saves over.
pub(crate) fn new_document_defaults_setting(profile: &ProfileDirectory) -> Option<(
    std::path::PathBuf, ViewPreferencesStore, jueony_editor_native::view_preferences::NewDocumentDefaultsSetting,
)> {
    let directory = profile.ensure().ok()?;
    let store = ViewPreferencesStore::open(&directory).ok()?;
    let expected = store.load_new_document_defaults_setting().ok()?;
    Some((directory, store, expected))
}

/// The saved automatic recovery schedule, or the default before the profile folder exists.
pub(crate) fn auto_recovery_schedule(
    profile: &ProfileDirectory,
) -> Result<jueony_editor_native::view_preferences::AutoRecoverySchedule, Box<dyn Error>> {
    use jueony_editor_native::view_preferences::AutoRecoverySchedule;
    let Some(directory) = profile.existing()? else { return Ok(AutoRecoverySchedule::DEFAULT); };
    let store = ViewPreferencesStore::open(&directory)?;
    Ok(store.load_auto_recovery_setting()?.schedule())
}

/// The saved chat pane width revision, or an empty one before the profile folder exists.
pub(crate) fn chat_pane_width_snapshot(
    profile: Option<&ProfileDirectory>,
) -> Option<jueony_editor_native::view_preferences::ChatPaneWidthSnapshot> {
    use jueony_editor_native::view_preferences::ChatPaneWidthSnapshot;
    let Some(profile) = profile else { return Some(ChatPaneWidthSnapshot::default()) };
    let Some(directory) = profile.existing().ok()? else { return Some(ChatPaneWidthSnapshot::default()) };
    ViewPreferencesStore::open(&directory).ok()?.load_chat_pane_width_snapshot().ok()
}

/// Saves the chat pane width over the revision the window observed, when it observed one.
pub(crate) fn save_chat_pane_width(
    profile: &ProfileDirectory, width: i32,
    expected: Option<&jueony_editor_native::view_preferences::ChatPaneWidthSnapshot>,
) -> Result<(), Box<dyn Error>> {
    let store = ViewPreferencesStore::open(&profile.ensure()?)?;
    store.save_chat_pane_width(width, expected)?;
    Ok(())
}

/// The saved chat pane visibility, or an empty revision before the profile folder exists.
pub(crate) fn chat_pane_view(
    profile: &ProfileDirectory,
) -> Result<jueony_editor_native::view_preferences::ChatPaneViewSnapshot, Box<dyn Error>> {
    use jueony_editor_native::view_preferences::ChatPaneViewSnapshot;
    let Some(directory) = profile.existing()? else { return Ok(ChatPaneViewSnapshot::default()) };
    Ok(ViewPreferencesStore::open(&directory)?.load_chat_pane_view()?)
}

/// Saves the chat pane visibility over the observed revision and returns the new revision.
pub(crate) fn save_chat_pane_view(
    profile: &ProfileDirectory, expected: &jueony_editor_native::view_preferences::ChatPaneViewSnapshot, value: &str,
) -> Result<jueony_editor_native::view_preferences::ChatPaneViewSnapshot, Box<dyn Error>> {
    let store = ViewPreferencesStore::open(&profile.ensure()?)?;
    Ok(store.save_chat_pane_view(expected, value)?)
}

/// The recently used body fonts, or none before the profile folder exists.
pub(crate) fn recent_fonts(
    profile: Option<&ProfileDirectory>,
) -> Result<jueony_editor_native::view_preferences::recent_fonts::RecentFonts, Box<dyn Error>> {
    use jueony_editor_native::view_preferences::recent_fonts::RecentFonts;
    let Some(profile) = profile else { return Ok(RecentFonts::default()) };
    let Some(directory) = profile.existing()? else { return Ok(RecentFonts::default()) };
    Ok(ViewPreferencesStore::open(&directory)?.load_recent_fonts()?)
}

/// The saved representative font choice, when the profile folder has one.
pub(crate) fn representative_fonts(
    profile: Option<&ProfileDirectory>,
) -> Result<Option<jueony_editor_native::view_preferences::representative_fonts::RepresentativeFontSnapshot>, Box<dyn Error>> {
    let Some(profile) = profile else { return Ok(None) };
    let Some(directory) = profile.existing()? else { return Ok(None) };
    Ok(ViewPreferencesStore::open(&directory)?.load_representative_fonts()?)
}

/// The last date and time stamp format, or the default before the profile folder exists.
pub(crate) fn calendar_format(
    profile: &ProfileDirectory,
) -> Option<jueony_editor_native::view_preferences::CalendarStampFormat> {
    use jueony_editor_native::view_preferences::CalendarStampFormat;
    match profile.existing().ok()? {
        Some(directory) => ViewPreferencesStore::open(&directory).ok()?.load_calendar_format().ok(),
        None => Some(CalendarStampFormat::default()),
    }
}

/// Saves the last date and time stamp format. False when it could not be saved.
pub(crate) fn save_calendar_format(
    profile: &ProfileDirectory, format: jueony_editor_native::view_preferences::CalendarStampFormat,
) -> bool {
    profile.ensure().ok().and_then(|directory| ViewPreferencesStore::open(&directory).ok())
        .is_some_and(|store| store.save_calendar_format(format).is_ok())
}

/// The 날짜/시간 형식 chosen last: None before one was chosen or when it cannot be read.
pub(crate) fn calendar_style(profile: &ProfileDirectory) -> Option<jueony_editor_native::view_preferences::CalendarDateStyle> {
    ViewPreferencesStore::open(&profile.existing().ok()??).ok()?.load_calendar_style().ok()?
}

/// Saves the 날짜/시간 형식 chosen in Ctrl+K,F. False when it could not be saved.
pub(crate) fn save_calendar_style(profile: &ProfileDirectory, style: jueony_editor_native::view_preferences::CalendarDateStyle) -> bool {
    profile.ensure().ok().and_then(|directory| ViewPreferencesStore::open(&directory).ok())
        .is_some_and(|store| store.save_calendar_style(style).is_ok())
}

/// The common snippet store and the revision a snippet dialog saves over.
pub(crate) fn common_snippets(profile: &ProfileDirectory) -> Option<(
    std::path::PathBuf, ViewPreferencesStore, jueony_editor_native::view_preferences::CommonSnippetSetting,
)> {
    let directory = profile.ensure().ok()?;
    let store = ViewPreferencesStore::open(&directory).ok()?;
    let expected = store.load_common_snippets().ok()?;
    Some((directory, store, expected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_directory::ProfileArea;
    use jueony_editor_native::view_preferences::CalendarStampFormat;

    #[test]
    fn r12_preference_reads_use_defaults_without_creating_the_profile_folder() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        assert_eq!(startup_view(&profile), None);
        assert!(new_document_defaults(None).is_ok());
        assert!(new_document_defaults(Some(&profile)).is_ok());
        assert!(chat_pane_width_snapshot(None).is_some());
        assert!(chat_pane_width_snapshot(Some(&profile)).is_some());
        assert!(chat_pane_view(&profile).is_ok());
        assert!(recent_fonts(Some(&profile)).is_ok());
        assert!(matches!(representative_fonts(Some(&profile)), Ok(None)));
        assert!(calendar_format(&profile) == Some(CalendarStampFormat::default()));
        assert!(auto_recovery_schedule(&profile).is_ok());
        assert!(profile.existing().unwrap().is_none(), "a read must not create the profile folder");
    }

    #[test]
    fn r12_preference_saves_round_trip_through_the_session() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        save_startup_view(&profile, ViewPreferences::ActualSize).unwrap();
        assert_eq!(startup_view(&profile), Some(ViewPreferences::ActualSize));
        assert!(save_calendar_format(&profile, CalendarStampFormat::DateIso));
        assert!(calendar_format(&profile) == Some(CalendarStampFormat::DateIso));
        // The opened store for dialog flows is the same store the session reads.
        let directory = profile.existing().unwrap().unwrap();
        assert!(at(&directory).unwrap().load().unwrap().value() == Some(ViewPreferences::ActualSize));
        assert!(ensure(&profile).is_ok());
    }
}
