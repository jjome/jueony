use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};

use serde::{Deserialize, Serialize};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_LIST_DIRECTORY: u32 = 0x0001;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_SHARE_READ: u32 = 0x0001;

const MAX_PATH_COMPONENTS: usize = 128;
const MAX_PATH_UNITS: usize = 32_766;
const MAX_ENTRIES: usize = 4096;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct FolderId(pub(super) u64);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkedFolder {
    pub(super) id: FolderId,
    pub(super) directory: PathBuf,
}

impl LinkedFolder {
    pub fn id(&self) -> FolderId {
        self.id
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub(super) fn is_valid(&self) -> bool {
        let Some((mut path, components)) = absolute_parts(&self.directory) else { return false };
        if !matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_))) {
            return false;
        }
        path.extend(components);
        path.as_os_str() == self.directory.as_os_str()
    }

    pub(super) fn list(&self, relative: &FolderRelativePath) -> Result<FolderListing, LinkedFolderError> {
        let target = self.directory.join(relative.as_path());
        let directory = CheckedDirectory::open(&target)?;
        let path_units = directory.path.as_os_str().encode_wide().count();
        let can_descend = directory.ancestors.len() < MAX_PATH_COMPONENTS;
        let mut entries = Vec::new();
        let mut skipped = 0;
        for (index, entry) in fs::read_dir(&directory.path)?.enumerate() {
            if index >= MAX_ENTRIES {
                return Err(LinkedFolderError::TooManyEntries);
            }
            let entry = entry?;
            // DirEntry metadata on Windows describes the entry itself, including reparse attributes.
            let metadata = entry.metadata()?;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                skipped += 1;
                continue;
            }
            let kind = if metadata.is_dir() {
                FolderEntryKind::Directory
            } else if metadata.is_file() {
                FolderEntryKind::File
            } else {
                skipped += 1;
                continue;
            };
            let name = entry.file_name();
            if !can_descend || path_units + name.encode_wide().count() + 1 > MAX_PATH_UNITS {
                skipped += 1;
                continue;
            }
            let Some(path) = relative.child(&name) else {
                skipped += 1;
                continue;
            };
            entries.push(FolderEntry { kind, path });
        }
        entries.sort_by(|left, right| left.kind.cmp(&right.kind).then_with(|| left.path.0.cmp(&right.path.0)));
        Ok(FolderListing { entries, skipped })
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FolderRelativePath(PathBuf);

impl FolderRelativePath {
    pub fn root() -> Self {
        Self::default()
    }

    pub fn parse(path: &Path) -> Result<Self, LinkedFolderError> {
        let path = path.to_str().ok_or(LinkedFolderError::InvalidRelativePath)?;
        if path.is_empty() {
            return Ok(Self::root());
        }
        if path.encode_utf16().count() > MAX_PATH_UNITS {
            return Err(LinkedFolderError::InvalidRelativePath);
        }
        let mut relative = PathBuf::new();
        for (index, name) in path.split(['/', '\\']).enumerate() {
            if index >= MAX_PATH_COMPONENTS || !safe_component(name) {
                return Err(LinkedFolderError::InvalidRelativePath);
            }
            relative.push(name);
        }
        Ok(Self(relative))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }

    fn child(&self, name: &OsStr) -> Option<Self> {
        if !safe_component(name.to_str()?) {
            return None;
        }
        Self::parse(&self.0.join(name)).ok()
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum FolderEntryKind {
    Directory,
    File,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderEntry {
    pub kind: FolderEntryKind,
    pub path: FolderRelativePath,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FolderListing {
    pub entries: Vec<FolderEntry>,
    pub skipped: usize,
}

#[derive(Debug)]
pub enum LinkedFolderError {
    InvalidRoot,
    InvalidRelativePath,
    ReparsePoint,
    NotDirectory,
    NotAttached,
    TooManyEntries,
    Io(io::Error),
}

impl From<io::Error> for LinkedFolderError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for LinkedFolderError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use LinkedFolderError::*;
        output.write_str(match self {
            InvalidRoot => "Windows 드라이브의 폴더를 선택하세요.",
            InvalidRelativePath => "폴더 안의 상대 경로를 확인하세요.",
            ReparsePoint => "바로 가기나 연결 지점은 열 수 없습니다.",
            NotDirectory => "선택 위치가 폴더가 아닙니다.",
            NotAttached => "이 업무에 연결된 폴더를 찾을 수 없습니다.",
            TooManyEntries => "한 폴더에 표시할 수 있는 항목 수를 초과했습니다.",
            Io(_) => "연결된 폴더를 읽을 수 없습니다.",
        })
    }
}

impl std::error::Error for LinkedFolderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

pub(super) struct CheckedDirectory {
    path: PathBuf,
    ancestors: Vec<File>,
}

impl CheckedDirectory {
    pub(super) fn open(path: &Path) -> Result<Self, LinkedFolderError> {
        let (mut path, components) = absolute_parts(path).ok_or(LinkedFolderError::InvalidRoot)?;
        let mut ancestors = Vec::with_capacity(components.len().max(1));
        if components.is_empty() {
            ancestors.push(open_directory(&path)?);
        }
        for component in components {
            path.push(component);
            ancestors.push(open_directory(&path)?);
        }
        Ok(Self { path, ancestors })
    }

    pub(super) fn canonical_path(&self) -> Result<PathBuf, LinkedFolderError> {
        let path = fs::canonicalize(&self.path)?;
        if absolute_parts(&path).is_none() {
            return Err(LinkedFolderError::InvalidRoot);
        }
        Ok(path)
    }
}

fn open_directory(path: &Path) -> Result<File, LinkedFolderError> {
    // Open the component itself. Keep directory handles live so the components cannot be
    // renamed or replaced through an ordinary open between validation and enumeration.
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let metadata = file.metadata()?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(LinkedFolderError::ReparsePoint);
    }
    if !metadata.is_dir() {
        return Err(LinkedFolderError::NotDirectory);
    }
    Ok(file)
}

fn absolute_parts(path: &Path) -> Option<(PathBuf, Vec<&OsStr>)> {
    if path.to_str()?.encode_utf16().count() > MAX_PATH_UNITS {
        return None;
    }
    let mut parts = path.components();
    let Component::Prefix(prefix) = parts.next()? else { return None };
    if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        || parts.next()? != Component::RootDir
    {
        return None;
    }
    let mut root = PathBuf::from(prefix.as_os_str());
    root.push(r"\");
    let mut components = Vec::new();
    for component in parts {
        let Component::Normal(name) = component else { return None };
        if components.len() >= MAX_PATH_COMPONENTS || !safe_component(name.to_str()?) {
            return None;
        }
        components.push(name);
    }
    Some((root, components))
}

fn safe_component(name: &str) -> bool {
    if name.is_empty() || name.ends_with(['.', ' ']) || name.encode_utf16().count() > 255
        || name.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end_matches(' ').to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return false;
    }
    !stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
}

#[cfg(test)]
#[path = "linked_folder_tests.rs"]
mod tests;
