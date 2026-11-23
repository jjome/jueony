use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::workspaces::{CheckedDirectory, LinkedFolderError, WorkspaceId};

const SCHEMA: u32 = 1;
const SNAPSHOT_FILE: &str = "view-preferences.json";
const LOCK_FILE: &str = "view-preferences.lock";
const MAX_BYTES: u64 = 512;
const REPARSE_POINT: u32 = 0x0400;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;
const SHARE_DELETE: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "u16")]
pub struct ZoomPercent(u16);

impl ZoomPercent {
    pub const fn new(percent: u16) -> Option<Self> {
        if percent >= 15 && percent <= 300 { Some(Self(percent)) } else { None }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for ZoomPercent {
    type Error = &'static str;

    fn try_from(percent: u16) -> Result<Self, Self::Error> {
        Self::new(percent).ok_or("zoom percent must be between 15 and 300")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredView", into = "StoredView")]
pub enum ViewPreferences {
    FitPage,
    ActualSize,
    Percent(ZoomPercent),
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum StoredView {
    FitPage {},
    ActualSize {},
    Percent { percent: ZoomPercent },
}

impl From<StoredView> for ViewPreferences {
    fn from(view: StoredView) -> Self {
        match view {
            StoredView::FitPage {} => Self::FitPage,
            StoredView::ActualSize {} => Self::ActualSize,
            StoredView::Percent { percent } => Self::Percent(percent),
        }
    }
}

impl From<ViewPreferences> for StoredView {
    fn from(view: ViewPreferences) -> Self {
        match view {
            ViewPreferences::FitPage => Self::FitPage {},
            ViewPreferences::ActualSize => Self::ActualSize {},
            ViewPreferences::Percent(percent) => Self::Percent { percent },
        }
    }
}

#[derive(Clone)]
pub struct VersionedViewPreferences {
    target: PathBuf,
    current: Option<Snapshot>,
    bytes: Option<Vec<u8>>,
}

impl VersionedViewPreferences {
    pub fn value(&self) -> Option<ViewPreferences> {
        self.current.map(|snapshot| snapshot.view)
    }
}

impl fmt::Debug for VersionedViewPreferences {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("VersionedViewPreferences").field("value", &self.value()).finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum ViewPreferencesError {
    InvalidDirectory,
    InvalidEntry,
    UnsupportedSchema(u32),
    CorruptSnapshot,
    TooLarge,
    GenerationExhausted,
    Busy,
    Conflict,
    Io(io::Error),
}

impl fmt::Display for ViewPreferencesError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ViewPreferencesError::*;
        output.write_str(match self {
            InvalidDirectory | InvalidEntry => "보기 설정을 저장할 로컬 폴더나 파일을 확인하세요.",
            UnsupportedSchema(_) => "이 버전의 보기 설정 파일을 열 수 없습니다.",
            CorruptSnapshot | TooLarge => "보기 설정 파일을 읽을 수 없습니다.",
            GenerationExhausted => "보기 설정의 저장 한도에 도달했습니다.",
            Busy => "다른 창에서 보기 설정을 사용하고 있습니다.",
            Conflict => "다른 창의 보기 설정이 변경되었습니다.",
            Io(_) => "보기 설정을 읽거나 저장할 수 없습니다.",
        })
    }
}

impl std::error::Error for ViewPreferencesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ViewPreferencesError {
    fn from(error: io::Error) -> Self {
        // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
        match error.raw_os_error() {
            Some(32 | 33) => Self::Busy,
            _ => Self::Io(error),
        }
    }
}

#[derive(Deserialize)]
struct SnapshotHeader {
    schema: u32,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    generation: NonZeroU64,
    view: ViewPreferences,
}

pub struct ViewPreferencesStore {
    directory: PathBuf,
    target: PathBuf,
    lock: PathBuf,
}

impl ViewPreferencesStore {
    /// Binds to an existing application-owned profile directory.
    pub fn open(directory: &Path) -> Result<Self, ViewPreferencesError> {
        let checked = checked_directory(directory)?;
        let directory = checked.canonical_path().map_err(directory_error)?;
        Ok(Self { target: directory.join(SNAPSHOT_FILE), lock: directory.join(LOCK_FILE), directory })
    }

    /// Uses a separate snapshot for a document in a workspace. The caller supplies
    /// the canonical document path used by the editor for that open document.
    pub fn open_document(
        directory: &Path,
        workspace: WorkspaceId,
        canonical_document: &Path,
    ) -> Result<Self, ViewPreferencesError> {
        use std::os::windows::ffi::OsStrExt;

        if !canonical_document.is_absolute() || canonical_document.file_name().is_none() {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        let mut store = Self::open(directory)?;
        let mut digest = Sha256::new();
        digest.update(workspace.get().to_le_bytes());
        for unit in canonical_document.as_os_str().encode_wide() {
            digest.update(unit.to_le_bytes());
        }
        let key = format!("document-view-{:x}", digest.finalize());
        store.target = store.directory.join(format!("{key}.json"));
        store.lock = store.directory.join(format!("{key}.lock"));
        Ok(store)
    }

    /// Reads a preference and its revision without creating any files.
    pub fn load(&self) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let _directory = checked_directory(&self.directory)?;
        self.observe()
    }

    /// Saves the selected setting if the loaded revision is still current.
    pub fn save(
        &self,
        expected: &VersionedViewPreferences,
        value: ViewPreferences,
    ) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        if expected.target != self.target {
            return Err(ViewPreferencesError::Conflict);
        }
        let _directory = checked_directory(&self.directory)?;
        let target = &self.target;
        let observed = self.observe()?;
        if expected.bytes != observed.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if observed.value() == Some(value) {
            return Ok(observed);
        }

        let generation = match observed.current {
            Some(snapshot) => snapshot.generation.checked_add(1).ok_or(ViewPreferencesError::GenerationExhausted)?,
            None => NonZeroU64::MIN,
        };
        let updated = Snapshot { schema: SCHEMA, generation, view: value };
        let bytes = serde_json::to_vec(&updated).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        let _writer = lock_writers(&self.lock)?;
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        let file = stage.as_file_mut();
        file.write_all(&bytes)?;
        file.sync_all()?;
        file.seek(SeekFrom::Start(0))?;
        let staged = read_bounded(file)?;
        if staged != bytes || decode(&staged)? != updated {
            return Err(ViewPreferencesError::CorruptSnapshot);
        }

        if snapshot_bytes(target)? != observed.bytes {
            return Err(ViewPreferencesError::Conflict);
        }
        if observed.bytes.is_some() {
            stage.persist(target).map_err(|error| error.error)?;
        } else {
            stage.persist_noclobber(target).map_err(|error| {
                match error.error.kind() {
                    io::ErrorKind::AlreadyExists => ViewPreferencesError::Conflict,
                    _ => error.error.into(),
                }
            })?;
        }
        Ok(VersionedViewPreferences { target: self.target.clone(), current: Some(updated), bytes: Some(bytes) })
    }

    fn observe(&self) -> Result<VersionedViewPreferences, ViewPreferencesError> {
        let bytes = snapshot_bytes(&self.target)?;
        let current = bytes.as_deref().map(decode).transpose()?;
        Ok(VersionedViewPreferences { target: self.target.clone(), current, bytes })
    }
}

fn checked_directory(path: &Path) -> Result<CheckedDirectory, ViewPreferencesError> {
    let (Some(Component::Prefix(prefix)), Some(_)) = (path.components().next(), path.parent()) else {
        return Err(ViewPreferencesError::InvalidDirectory);
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return Err(ViewPreferencesError::InvalidDirectory);
    };
    windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: *const u16) -> u32);
    let drive = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 5 | 6) {
        return Err(ViewPreferencesError::InvalidDirectory);
    }
    CheckedDirectory::open_for_store(path).map_err(directory_error)
}

fn directory_error(error: LinkedFolderError) -> ViewPreferencesError {
    match error {
        LinkedFolderError::Io(error) if error.kind() != io::ErrorKind::NotFound => error.into(),
        _ => ViewPreferencesError::InvalidDirectory,
    }
}

fn lock_writers(path: &Path) -> Result<File, ViewPreferencesError> {
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(SHARE_READ | SHARE_WRITE).custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)?;
    if regular_length(&file)? != 0 {
        return Err(ViewPreferencesError::InvalidEntry);
    }
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(ViewPreferencesError::Busy),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn regular_length(file: &File) -> Result<u64, ViewPreferencesError> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 {
        return Err(ViewPreferencesError::InvalidEntry);
    }
    Ok(metadata.len())
}

fn snapshot_bytes(path: &Path) -> Result<Option<Vec<u8>>, ViewPreferencesError> {
    let file = match OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_DELETE)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if regular_length(&file)? > MAX_BYTES {
        return Err(ViewPreferencesError::TooLarge);
    }
    read_bounded(file).map(Some)
}

fn read_bounded(file: impl Read) -> Result<Vec<u8>, ViewPreferencesError> {
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ViewPreferencesError::TooLarge);
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<Snapshot, ViewPreferencesError> {
    let invalid = |_| ViewPreferencesError::CorruptSnapshot;
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
    if header.schema != SCHEMA {
        return Err(ViewPreferencesError::UnsupportedSchema(header.schema));
    }
    serde_json::from_slice(bytes).map_err(invalid)
}

#[cfg(test)]
#[path = "view_preferences_tests.rs"]
mod tests;
