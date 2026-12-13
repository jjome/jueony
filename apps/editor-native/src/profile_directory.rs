use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::os::windows::{ffi::OsStringExt, fs::MetadataExt};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{Foundation::HANDLE, System::Com::CoTaskMemFree, UI::Shell::FOLDERID_LocalAppData},
    core::{Error, GUID, HRESULT, PWSTR},
};

const REPARSE_POINT: u32 = 0x400;

#[derive(Clone, Copy)]
pub(crate) enum ProfileArea {
    Recovery,
    ModelCredentials,
    Workspaces,
    RecentDocuments,
    MacroDefinitions,
    BusinessTemplates,
    ViewPreferences,
    /// 상용구 (saved phrases).
    Phrases,
    /// 쉬운 책갈피 (Ctrl+K,1~0 slots).
    QuickBookmarks,
}

impl ProfileArea {
    fn directory(self) -> &'static str {
        match self {
            Self::Recovery => "NativeRecovery",
            Self::ModelCredentials => "ModelCredentials",
            Self::Workspaces => "Workspaces",
            Self::RecentDocuments => "RecentDocuments",
            Self::MacroDefinitions => "MacroDefinitions",
            Self::BusinessTemplates => "BusinessTemplates",
            Self::ViewPreferences => "ViewPreferences",
            Self::Phrases => "Phrases",
            Self::QuickBookmarks => "QuickBookmarks",
        }
    }
}

#[derive(Debug)]
pub(crate) enum ProfileError {
    InvalidDirectory,
    KnownFolder(Error),
    File(io::Error),
}

impl fmt::Display for ProfileError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("현재 Windows 계정의 앱 저장 폴더를 사용할 수 없습니다.")
    }
}

impl std::error::Error for ProfileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::KnownFolder(error) => Some(error),
            Self::File(error) => Some(error),
            Self::InvalidDirectory => None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct ProfileDirectory {
    local_app_data: PathBuf,
    area: ProfileArea,
    recovery_workspace: Option<u64>,
}

impl ProfileDirectory {
    pub(crate) fn recovery_workspace(&self) -> Option<u64> {
        self.recovery_workspace
    }

    pub(crate) fn with_area(&self, area: ProfileArea) -> Self {
        Self { area, recovery_workspace: None, ..self.clone() }
    }

    /// The recovery folder of one workspace, which need not be the active one.
    pub(crate) fn for_recovery_workspace(&self, workspace: u64) -> Self {
        Self { area: ProfileArea::Recovery, recovery_workspace: Some(workspace), ..self.clone() }
    }

    /// The profile's recovery root, which holds the default store, the workspace stores and
    /// the recovery scope pins.
    pub(crate) fn recovery_root(&self) -> Self {
        Self { area: ProfileArea::Recovery, recovery_workspace: None, ..self.clone() }
    }

    /// Pins a window's recovery root to the active workspace when that window starts.
    pub(crate) fn scope_recovery(self) -> Result<Self, ProfileError> {
        let Some(workspaces) = self.with_area(ProfileArea::Workspaces).existing()? else { return Ok(self) };
        let store = jueony_editor_native::workspaces::WorkspaceStore::open(&workspaces)
            .map_err(|_| ProfileError::InvalidDirectory)?;
        Ok(Self { recovery_workspace: store.state().active_workspace().map(|id| id.get()), ..self })
    }

    /// Resolves the current Windows profile without creating directories.
    pub(crate) fn for_current_user(area: ProfileArea) -> Result<Self, ProfileError> {
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if let Some(root) = MACRO_TEST_PROFILE.with_borrow(Clone::clone) {
            return Self::from_local_app_data(&root, area);
        }
        windows::core::link!("shell32.dll" "system" fn SHGetKnownFolderPath(
            folder: *const GUID, flags: u32, token: HANDLE, path: *mut PWSTR
        ) -> HRESULT);

        let mut path = KnownFolderAllocation(PWSTR::null());
        unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, HANDLE::default(), &mut path.0) }
            .ok().map_err(ProfileError::KnownFolder)?;
        if path.0.is_null() {
            return Err(ProfileError::InvalidDirectory);
        }
        let local = OsString::from_wide(unsafe { path.0.as_wide() });
        Self::from_local_app_data(Path::new(&local), area)
    }

    pub(crate) fn from_local_app_data(base: &Path, area: ProfileArea) -> Result<Self, ProfileError> {
        if !base.is_absolute() {
            return Err(ProfileError::InvalidDirectory);
        }
        let local_app_data = base.canonicalize().map_err(ProfileError::File)?;
        if !local_app_data.is_dir() {
            return Err(ProfileError::InvalidDirectory);
        }
        Ok(Self { local_app_data, area, recovery_workspace: None })
    }

    /// Where the previous launcher kept its remembered model connections. The
    /// path is only computed; nothing is created and the file may be absent.
    pub(crate) fn legacy_connections_file(&self) -> PathBuf {
        self.local_app_data.join("Jueony")
            .join(jueony_editor_native::model_runtime::legacy_connections::LEGACY_CONNECTIONS_FILE)
    }

    pub(crate) fn existing(&self) -> Result<Option<PathBuf>, ProfileError> {
        self.resolve(false)
    }

    pub(crate) fn ensure(&self) -> Result<PathBuf, ProfileError> {
        self.resolve(true)?.ok_or(ProfileError::InvalidDirectory)
    }

    fn resolve(&self, create: bool) -> Result<Option<PathBuf>, ProfileError> {
        let mut path = self.local_app_data.clone();
        let workspace = self.recovery_workspace.map(|id| format!("workspace-{id}"));
        for directory in ["Jueony", self.area.directory()].into_iter().chain(workspace.as_deref()) {
            path.push(directory);
            if create {
                match fs::create_dir(&path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(ProfileError::File(error)),
                }
            }
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.is_dir() && metadata.file_attributes() & REPARSE_POINT == 0 => {}
                Ok(_) => return Err(ProfileError::InvalidDirectory),
                Err(error) if error.kind() == io::ErrorKind::NotFound && !create => return Ok(None),
                Err(error) => return Err(ProfileError::File(error)),
            }
        }
        Ok(Some(path))
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static MACRO_TEST_PROFILE: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

struct KnownFolderAllocation(PWSTR);

impl Drop for KnownFolderAllocation {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CoTaskMemFree(Some(self.0.0.cast())) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_and_creation_are_separate_and_each_feature_has_its_own_directory() {
        let scratch = tempfile::tempdir().unwrap();
        let recovery = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
        let credentials = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ModelCredentials).unwrap();
        assert!(recovery.existing().unwrap().is_none());
        assert!(credentials.existing().unwrap().is_none());
        assert!(fs::read_dir(scratch.path()).unwrap().next().is_none());
        let directory = credentials.ensure().unwrap();
        assert_eq!(directory, scratch.path().canonicalize().unwrap().join("Jueony/ModelCredentials"));
        assert_eq!(credentials.existing().unwrap().as_deref(), Some(directory.as_path()));
        assert!(recovery.existing().unwrap().is_none());
        assert_ne!(directory, recovery.ensure().unwrap());
    }

    #[test]
    fn unexpected_files_and_relative_roots_are_rejected() {
        let scratch = tempfile::tempdir().unwrap();
        let location = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
        let occupied = scratch.path().join("Jueony");
        fs::write(&occupied, b"existing user data").unwrap();
        assert!(matches!(location.existing(), Err(ProfileError::InvalidDirectory)));
        assert!(matches!(location.ensure(), Err(ProfileError::InvalidDirectory)));
        assert_eq!(fs::read(occupied).unwrap(), b"existing user data");
        assert!(matches!(
            ProfileDirectory::from_local_app_data(Path::new("relative"), ProfileArea::Recovery),
            Err(ProfileError::InvalidDirectory)
        ));
    }
}
