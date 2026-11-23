use std::{ffi::OsString, fmt, fs, io, os::windows::ffi::OsStringExt, path::{Path, PathBuf}};

use jueony_editor_native::{DocumentFormat, DraftRecovery, DraftRecoveryError, DraftSnapshot};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND},
        System::Com::CoTaskMemFree,
        UI::{
            Shell::FOLDERID_LocalAppData,
            WindowsAndMessaging::{
                GetWindowThreadProcessId, IDCANCEL, IDNO, IDYES, MB_DEFBUTTON2, MB_DEFBUTTON3,
                MB_ICONINFORMATION, MB_ICONWARNING, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT,
                MessageBoxW,
            },
        },
    },
    core::{Error, GUID, HRESULT, PCWSTR, PWSTR, w},
};

const STORAGE_DIRECTORIES: [&str; 2] = ["Jueony", "NativeRecovery"];
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

#[derive(Debug)]
pub(crate) enum RecoveryPromptError {
    InvalidOwner,
    InvalidCandidate,
    InvalidDirectory,
    KnownFolder(Error),
    Windows(Error),
    File(io::Error),
    Storage(DraftRecoveryError),
}

impl fmt::Display for RecoveryPromptError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidOwner | Self::Windows(_) => "자동 복구 대화상자를 열 수 없습니다.",
            Self::InvalidCandidate => "자동 복구 목록에서 이 초안을 찾을 수 없습니다.",
            Self::InvalidDirectory | Self::KnownFolder(_) | Self::File(_) | Self::Storage(_) => {
                "자동 복구 저장 폴더를 사용할 수 없습니다."
            }
        })
    }
}

impl std::error::Error for RecoveryPromptError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::KnownFolder(error) | Self::Windows(error) => Some(error),
            Self::File(error) => Some(error),
            Self::Storage(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct RecoveryStoragePath {
    local_app_data: PathBuf,
}

impl RecoveryStoragePath {
    /// Resolves Windows LocalAppData for this profile without creating directories.
    pub(crate) fn for_current_user() -> Result<Self, RecoveryPromptError> {
        windows::core::link!("shell32.dll" "system" fn SHGetKnownFolderPath(
            folder: *const GUID, flags: u32, token: HANDLE, path: *mut PWSTR
        ) -> HRESULT);

        let mut path = KnownFolderAllocation(PWSTR::null());
        // The Shell may return an allocation on failure, too. The guard covers both outcomes.
        unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, HANDLE::default(), &mut path.0) }
            .ok().map_err(RecoveryPromptError::KnownFolder)?;
        if path.0.is_null() {
            return Err(RecoveryPromptError::InvalidDirectory);
        }
        // The Shell returns a NUL-terminated UTF-16 path.
        let local = OsString::from_wide(unsafe { path.0.as_wide() });
        Self::from_local_app_data(Path::new(&local))
    }

    /// Startup discovery leaves the filesystem untouched when recovery has never been enabled.
    pub(crate) fn existing(&self) -> Result<Option<PathBuf>, RecoveryPromptError> {
        self.resolve(false)
    }

    /// Creates only Jueony's dedicated directories beneath the known folder.
    pub(crate) fn ensure(&self) -> Result<PathBuf, RecoveryPromptError> {
        self.resolve(true)?.ok_or(RecoveryPromptError::InvalidDirectory)
    }

    pub(crate) fn from_local_app_data(base: &Path) -> Result<Self, RecoveryPromptError> {
        if !base.is_absolute() {
            return Err(RecoveryPromptError::InvalidDirectory);
        }
        let local_app_data = base.canonicalize().map_err(RecoveryPromptError::File)?;
        if !local_app_data.is_dir() {
            return Err(RecoveryPromptError::InvalidDirectory);
        }
        Ok(Self { local_app_data })
    }

    fn resolve(&self, create: bool) -> Result<Option<PathBuf>, RecoveryPromptError> {
        use std::os::windows::fs::MetadataExt;

        let mut path = self.local_app_data.clone();
        for directory in STORAGE_DIRECTORIES {
            path.push(directory);
            if create {
                match fs::create_dir(&path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(RecoveryPromptError::File(error)),
                }
            }
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.is_dir()
                    && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => {}
                Ok(_) => return Err(RecoveryPromptError::InvalidDirectory),
                Err(error) if error.kind() == io::ErrorKind::NotFound && !create => return Ok(None),
                Err(error) => return Err(RecoveryPromptError::File(error)),
            }
        }
        Ok(Some(path))
    }
}

struct KnownFolderAllocation(PWSTR);

impl Drop for KnownFolderAllocation {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CoTaskMemFree(Some(self.0.0.cast())) };
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecoveryChoice {
    RestoreUntitled,
    Next,
    Later,
}

#[derive(Default)]
pub(crate) struct StartupDraft {
    pub(crate) snapshot: Option<DraftSnapshot>,
    pub(crate) skipped_unreadable: bool,
}

pub(crate) fn startup_draft(owner: HWND, location: &RecoveryStoragePath) -> Result<StartupDraft, RecoveryPromptError> {
    let Some(directory) = location.existing()? else {
        return Ok(StartupDraft::default());
    };
    let store = DraftRecovery::open(&directory).map_err(RecoveryPromptError::Storage)?;
    choose_draft(&store, |format, index, count| offer_recovery(owner, format, index, count))
}

fn choose_draft(
    store: &DraftRecovery,
    mut offer: impl FnMut(DocumentFormat, usize, usize) -> Result<RecoveryChoice, RecoveryPromptError>,
) -> Result<StartupDraft, RecoveryPromptError> {
    let drafts = store.drafts().map_err(RecoveryPromptError::Storage)?;
    let mut result = StartupDraft::default();
    for (index, id) in drafts.iter().enumerate() {
        let snapshot = match store.read(id) {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => continue,
            Err(_) => {
                result.skipped_unreadable = true;
                continue;
            }
        };
        match offer(snapshot.format(), index, drafts.len())? {
            RecoveryChoice::RestoreUntitled => {
                result.snapshot = Some(snapshot);
                break;
            }
            RecoveryChoice::Next => {}
            RecoveryChoice::Later => break,
        }
    }
    Ok(result)
}

/// Shows one verified recovery candidate from the editor's UI thread.
pub(crate) fn offer_recovery(
    owner: HWND,
    format: DocumentFormat,
    index: usize,
    count: usize,
) -> Result<RecoveryChoice, RecoveryPromptError> {
    let message = offer_text(format, index, count)?;
    verify_owner(owner)?;
    // The owning window and UTF-16 string live for this synchronous call.
    let result = unsafe {
        MessageBoxW(Some(owner), PCWSTR(message.as_ptr()), w!("Jueony 자동 복구"),
            MB_YESNOCANCEL | MB_DEFBUTTON3 | MB_ICONINFORMATION)
    };
    recovery_choice(result)
}

/// Use only after a separately selected request to discard exactly one snapshot.
pub(crate) fn confirm_discard(owner: HWND) -> Result<bool, RecoveryPromptError> {
    verify_owner(owner)?;
    let result = unsafe {
        MessageBoxW(Some(owner), w!("선택한 자동 복구 초안을 폐기할까요? 폐기하면 복구 목록에서 제거됩니다."),
            w!("자동 복구본 폐기"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING)
    };
    match result {
        IDYES => Ok(true),
        IDNO | IDCANCEL => Ok(false),
        _ => Err(RecoveryPromptError::Windows(Error::from_thread())),
    }
}

fn verify_owner(owner: HWND) -> Result<(), RecoveryPromptError> {
    let mut pid = 0;
    let tid = unsafe { GetWindowThreadProcessId(owner, Some(&mut pid)) };
    if tid == 0 || pid != std::process::id() {
        return Err(RecoveryPromptError::InvalidOwner);
    }
    Ok(())
}

fn offer_text(format: DocumentFormat, index: usize, count: usize) -> Result<Vec<u16>, RecoveryPromptError> {
    if index >= count {
        return Err(RecoveryPromptError::InvalidCandidate);
    }
    let format = match format {
        DocumentFormat::Hwp => "HWP",
        DocumentFormat::Hwpx => "HWPX",
    };
    let text = format!(
        concat!(
            "자동 복구에 저장된 {format} 초안이 있습니다. ({number}/{count})\n\n",
            "예를 누르면 제목 없는 문서로 엽니다.\n",
            "아니요를 누르면 이 초안을 건너뜁니다.\n",
            "취소를 누르면 복구 확인을 마칩니다.",
        ),
        number = index + 1,
        format = format,
        count = count,
    );
    Ok(text.encode_utf16().chain(std::iter::once(0)).collect())
}

fn recovery_choice(result: MESSAGEBOX_RESULT) -> Result<RecoveryChoice, RecoveryPromptError> {
    match result {
        IDYES => Ok(RecoveryChoice::RestoreUntitled),
        IDNO => Ok(RecoveryChoice::Next),
        IDCANCEL => Ok(RecoveryChoice::Later),
        _ => Err(RecoveryPromptError::Windows(Error::from_thread())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovering_recovery_never_creates_app_folders() {
        let scratch = tempfile::tempdir().unwrap();
        let paths = RecoveryStoragePath::from_local_app_data(scratch.path()).unwrap();
        assert!(paths.existing().unwrap().is_none());
        assert!(fs::read_dir(scratch.path()).unwrap().next().is_none());

        let directory = paths.ensure().unwrap();
        assert_eq!(directory, scratch.path().canonicalize().unwrap().join("Jueony/NativeRecovery"));
        assert!(directory.is_dir());
        assert_eq!(paths.existing().unwrap(), Some(directory.clone()));
        assert_eq!(paths.ensure().unwrap(), directory);
    }

    #[test]
    fn unexpected_files_in_the_recovery_path_are_kept() {
        let scratch = tempfile::tempdir().unwrap();
        let paths = RecoveryStoragePath::from_local_app_data(scratch.path()).unwrap();
        let occupied = scratch.path().join("Jueony");
        fs::write(&occupied, b"existing user data").unwrap();
        assert!(matches!(paths.existing(), Err(RecoveryPromptError::InvalidDirectory)));
        assert!(matches!(paths.ensure(), Err(RecoveryPromptError::InvalidDirectory)));
        assert_eq!(fs::read(occupied).unwrap(), b"existing user data");
        assert!(matches!(
            RecoveryStoragePath::from_local_app_data(Path::new("relative")),
            Err(RecoveryPromptError::InvalidDirectory)
        ));
    }

    #[test]
    fn every_startup_choice_leaves_discard_as_an_independent_action() {
        assert_eq!(recovery_choice(IDYES).unwrap(), RecoveryChoice::RestoreUntitled);
        assert_eq!(recovery_choice(IDNO).unwrap(), RecoveryChoice::Next);
        assert_eq!(recovery_choice(IDCANCEL).unwrap(), RecoveryChoice::Later);
        assert!(matches!(recovery_choice(MESSAGEBOX_RESULT(0)), Err(RecoveryPromptError::Windows(_))));

        let message = offer_text(DocumentFormat::Hwpx, 1, 3).unwrap();
        let text = String::from_utf16(&message[..message.len() - 1]).unwrap();
        assert!(text.contains("HWPX"));
        assert!(text.contains("(2/3)"));
        assert!(text.contains("제목 없는 문서"));
        assert_eq!(text.lines().nth(2), Some("예를 누르면 제목 없는 문서로 엽니다."));
        assert_eq!(message.last(), Some(&0));
        assert!(matches!(offer_text(DocumentFormat::Hwp, 0, 0), Err(RecoveryPromptError::InvalidCandidate)));
        assert!(matches!(
            offer_recovery(HWND::default(), DocumentFormat::Hwp, 0, 1),
            Err(RecoveryPromptError::InvalidOwner)
        ));
        assert!(matches!(confirm_discard(HWND::default()), Err(RecoveryPromptError::InvalidOwner)));
    }

    #[test]
    fn startup_offers_verified_drafts_without_removing_any_entry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = DraftRecovery::open(scratch.path()).unwrap();
        let mut editor = jueony_editor_native::open();
        let version = editor.create_document().unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let snapshot = DraftSnapshot::capture(&editor, version, format).unwrap();
            store.publish(None, &snapshot).unwrap();
        }
        let original = store.drafts().unwrap();
        let mut offered = Vec::new();
        let recovered = choose_draft(&store, |format, index, count| {
            assert_eq!(count, 2);
            offered.push(format);
            Ok(if index == 0 { RecoveryChoice::Next } else { RecoveryChoice::RestoreUntitled })
        }).unwrap();
        assert!(!recovered.skipped_unreadable);
        assert_eq!(offered.len(), 2);
        assert_eq!(recovered.snapshot.unwrap().format(), offered[1]);
        assert_eq!(store.drafts().unwrap(), original);

        let deferred = choose_draft(&store, |_, index, _| {
            assert_eq!(index, 0);
            Ok(RecoveryChoice::Later)
        }).unwrap();
        assert!(deferred.snapshot.is_none());
        assert_eq!(store.drafts().unwrap(), original);
    }

    #[test]
    fn startup_does_not_offer_or_discard_a_damaged_entry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = DraftRecovery::open(scratch.path()).unwrap();
        let mut editor = jueony_editor_native::open();
        let version = editor.create_document().unwrap();
        let snapshot = DraftSnapshot::capture(&editor, version, DocumentFormat::Hwp).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let entry = fs::read_dir(scratch.path()).unwrap().next().unwrap().unwrap().path();
        fs::write(&entry, b"damaged snapshot").unwrap();
        let found = choose_draft(&store, |_, _, _| panic!("damaged entry offered")).unwrap();
        assert!(found.skipped_unreadable);
        assert!(found.snapshot.is_none());
        assert_eq!(store.drafts().unwrap(), vec![id]);
        assert_eq!(fs::read(entry).unwrap(), b"damaged snapshot");
    }
}
