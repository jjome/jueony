//! The saved documents a workspace had open in tabs, kept so they can be
//! reopened in the same order with the same active document.
//!
//! Only files are listed. Unsaved changes are kept by automatic recovery, and
//! reopening reads each file as it is on disk.

use std::{
    fmt, fs,
    io::{self, Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::WorkspaceId;

const SCHEMA: u32 = 1;
pub const MAX_OPEN_TABS: usize = 32;
const MAX_BYTES: u64 = 256 * 1024;
const MAX_PATH_UNITS: usize = 32_767;
const REPARSE_POINT: u32 = 0x400;

/// Documents in tab order and the index of the active one among them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OpenTabList {
    pub documents: Vec<PathBuf>,
    pub active: Option<usize>,
}

impl OpenTabList {
    fn is_valid(&self) -> bool {
        self.documents.len() <= MAX_OPEN_TABS
            && self.active.is_none_or(|active| active < self.documents.len())
            && self.documents.iter().all(|path| {
                path.is_absolute() && path.as_os_str().encode_wide().count() <= MAX_PATH_UNITS
            })
            && self.documents.iter().enumerate().all(|(index, path)| !self.documents[..index].contains(path))
    }
}

#[derive(Debug)]
pub enum OpenTabsError {
    InvalidDirectory,
    InvalidList,
    UnsupportedSchema(u32),
    Corrupt,
    TooLarge,
    Io(io::Error),
}

impl fmt::Display for OpenTabsError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::InvalidDirectory | Self::Io(_) => "업무의 탭 기록에 접근할 수 없습니다.",
            Self::InvalidList => "탭 기록에 저장할 수 없는 문서 경로가 있습니다.",
            Self::UnsupportedSchema(_) => "지원하지 않는 탭 기록 형식입니다. 기록은 그대로 두었습니다.",
            Self::Corrupt | Self::TooLarge => "탭 기록을 읽을 수 없습니다. 기록은 그대로 두었습니다.",
        })
    }
}

impl std::error::Error for OpenTabsError {}

impl From<io::Error> for OpenTabsError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Deserialize)]
struct Header {
    schema: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema: u32,
    workspace: u64,
    active: Option<usize>,
    /// UTF-16 code units, so every Windows path is kept exactly.
    documents: Vec<Vec<u16>>,
}

/// The tab list of one workspace in the profile's workspace folder.
pub struct OpenTabStore {
    directory: PathBuf,
    target: PathBuf,
    workspace: WorkspaceId,
}

impl OpenTabStore {
    pub fn open(directory: &Path, workspace: WorkspaceId) -> Result<Self, OpenTabsError> {
        let metadata = fs::symlink_metadata(directory).map_err(|_| OpenTabsError::InvalidDirectory)?;
        if !directory.is_absolute() || !metadata.is_dir() || metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(OpenTabsError::InvalidDirectory);
        }
        let target = directory.join(format!("open-tabs-{}.json", workspace.get()));
        Ok(Self { directory: directory.to_owned(), target, workspace })
    }

    /// Reads the list. A workspace that never recorded tabs has none.
    pub fn load(&self) -> Result<Option<OpenTabList>, OpenTabsError> {
        let Some(bytes) = self.read()? else { return Ok(None) };
        let header: Header = serde_json::from_slice(&bytes).map_err(|_| OpenTabsError::Corrupt)?;
        if header.schema != SCHEMA {
            return Err(OpenTabsError::UnsupportedSchema(header.schema));
        }
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| OpenTabsError::Corrupt)?;
        if record.workspace != self.workspace.get() {
            return Err(OpenTabsError::Corrupt);
        }
        let list = OpenTabList {
            documents: record.documents.into_iter()
                .map(|units| PathBuf::from(std::ffi::OsString::from_wide(&units))).collect(),
            active: record.active,
        };
        if !list.is_valid() {
            return Err(OpenTabsError::Corrupt);
        }
        Ok(Some(list))
    }

    /// Replaces the list. A newer or unreadable list is left as it is.
    pub fn save(&self, list: &OpenTabList) -> Result<(), OpenTabsError> {
        if let Err(error) = self.load() {
            return Err(error);
        }
        self.publish(list, true).map(|_| ())
    }

    /// Writes the list only while the workspace has none, as when importing.
    /// Returns whether it was written.
    pub fn save_if_absent(&self, list: &OpenTabList) -> Result<bool, OpenTabsError> {
        self.publish(list, false)
    }

    fn publish(&self, list: &OpenTabList, replace: bool) -> Result<bool, OpenTabsError> {
        if !list.is_valid() {
            return Err(OpenTabsError::InvalidList);
        }
        let record = Record {
            schema: SCHEMA,
            workspace: self.workspace.get(),
            active: list.active,
            documents: list.documents.iter().map(|path| path.as_os_str().encode_wide().collect()).collect(),
        };
        let bytes = serde_json::to_vec(&record).map_err(|_| OpenTabsError::InvalidList)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(OpenTabsError::TooLarge);
        }
        let mut stage = tempfile::Builder::new().prefix(".open-tabs-").tempfile_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if replace {
            stage.persist(&self.target).map_err(|error| error.error)?;
            return Ok(true);
        }
        match stage.persist_noclobber(&self.target) {
            Ok(_) => Ok(true),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(error.error.into()),
        }
    }

    fn read(&self) -> Result<Option<Vec<u8>>, OpenTabsError> {
        match fs::symlink_metadata(&self.target) {
            Ok(metadata) if metadata.is_file() && metadata.file_attributes() & REPARSE_POINT == 0 => {}
            Ok(_) => return Err(OpenTabsError::Corrupt),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        let mut bytes = Vec::new();
        fs::File::open(&self.target)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(OpenTabsError::TooLarge);
        }
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceCommand, WorkspaceStore};

    fn workspaces(root: &Path) -> (WorkspaceId, WorkspaceId) {
        let mut store = WorkspaceStore::open(root).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "첫 업무" }).unwrap();
        let first = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "둘째 업무" }).unwrap();
        (first, store.state().active_workspace().unwrap())
    }

    #[test]
    fn r14_open_tabs_round_trip_per_workspace_and_keep_exact_paths() {
        let scratch = tempfile::tempdir().unwrap();
        let (first, second) = workspaces(scratch.path());
        let store = OpenTabStore::open(scratch.path(), first).unwrap();
        assert_eq!(store.load().unwrap(), None);
        let list = OpenTabList {
            documents: vec![scratch.path().join("가 문서.hwp"), scratch.path().join("b 😀.hwpx")],
            active: Some(1),
        };
        store.save(&list).unwrap();
        assert_eq!(OpenTabStore::open(scratch.path(), first).unwrap().load().unwrap(), Some(list.clone()));
        assert_eq!(OpenTabStore::open(scratch.path(), second).unwrap().load().unwrap(), None);

        let reordered = OpenTabList { documents: list.documents.iter().rev().cloned().collect(), active: Some(0) };
        store.save(&reordered).unwrap();
        assert_eq!(store.load().unwrap(), Some(reordered.clone()));
        // An import never replaces the list the native editor already keeps.
        assert!(!store.save_if_absent(&list).unwrap());
        assert_eq!(store.load().unwrap(), Some(reordered));
        let other = OpenTabStore::open(scratch.path(), second).unwrap();
        assert!(other.save_if_absent(&list).unwrap());
        assert_eq!(other.load().unwrap(), Some(list));
    }

    #[test]
    fn r14_invalid_lists_and_newer_or_damaged_records_are_refused_without_rewrite() {
        let scratch = tempfile::tempdir().unwrap();
        let (first, second) = workspaces(scratch.path());
        let store = OpenTabStore::open(scratch.path(), first).unwrap();
        let path = scratch.path().join("a.hwpx");
        for invalid in [
            OpenTabList { documents: vec![PathBuf::from("relative.hwp")], active: None },
            OpenTabList { documents: vec![path.clone()], active: Some(1) },
            OpenTabList { documents: vec![path.clone(), path.clone()], active: None },
            OpenTabList { documents: (0..=MAX_OPEN_TABS).map(|index| scratch.path().join(format!("{index}.hwp"))).collect(), active: None },
        ] {
            assert!(matches!(store.save(&invalid), Err(OpenTabsError::InvalidList)));
        }
        assert!(!store.target.exists());

        let newer = br#"{"schema":2,"workspace":1,"documents":[]}"#;
        fs::write(&store.target, newer).unwrap();
        assert!(matches!(store.load(), Err(OpenTabsError::UnsupportedSchema(2))));
        assert!(matches!(store.save(&OpenTabList::default()), Err(OpenTabsError::UnsupportedSchema(2))));
        assert_eq!(fs::read(&store.target).unwrap(), newer);

        // A record copied from another workspace is not read as this one's.
        let other = OpenTabStore::open(scratch.path(), second).unwrap();
        other.save(&OpenTabList { documents: vec![path], active: Some(0) }).unwrap();
        fs::copy(&other.target, &store.target).unwrap();
        assert!(matches!(store.load(), Err(OpenTabsError::Corrupt)));
        fs::write(&store.target, b"not json").unwrap();
        assert!(matches!(store.load(), Err(OpenTabsError::Corrupt)));
        assert!(matches!(OpenTabStore::open(Path::new("relative"), first), Err(OpenTabsError::InvalidDirectory)));
    }
}
