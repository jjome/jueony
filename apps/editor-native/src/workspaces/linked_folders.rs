use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, RawHandle};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};

use serde::{Deserialize, Serialize};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_LIST_DIRECTORY: u32 = 0x0001;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_SHARE_READ: u32 = 0x0001;
const FILE_SHARE_WRITE: u32 = 0x0002;
const FILE_SHARE_DELETE: u32 = 0x0004;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
/// Held directories deny only delete sharing, which is what keeps them from being renamed or
/// removed. Write sharing stays granted: replacing a file by rename opens its parent directory
/// for writing, so a held folder without it refuses every rename into it with a sharing
/// violation, including the workspace store replacing its snapshot in that folder.
const HELD_DIRECTORY_SHARE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;

const MAX_PATH_COMPONENTS: usize = 128;
const MAX_PATH_UNITS: usize = 32_766;
const MAX_ENTRIES: usize = 4096;
const MAX_LINKED_DOCUMENT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct FolderId(pub(super) u64);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkedFolder {
    pub(super) id: FolderId,
    pub(super) directory: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) display_name: Option<String>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct LinkedFileIdentity {
    volume: u64,
    file: [u8; 16],
}

impl LinkedFileIdentity {
    pub(crate) fn read(file: &File) -> io::Result<Self> {
        const FILE_ID_INFO_CLASS: i32 = 18;
        windows::core::link!("kernel32.dll" "system" fn GetFileInformationByHandleEx(
            file: RawHandle, class: i32, info: *mut LinkedFileIdentity, size: u32,
        ) -> windows::core::BOOL);
        let mut identity = Self::default();
        if unsafe { GetFileInformationByHandleEx(
            file.as_raw_handle(), FILE_ID_INFO_CLASS, &mut identity, size_of::<Self>() as u32,
        ) }.as_bool() {
            Ok(identity)
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

impl LinkedFolder {
    pub fn id(&self) -> FolderId {
        self.id
    }

    pub fn display_name(&self) -> Option<&str> { self.display_name.as_deref() }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub(super) fn checked_watch_parent(&self, parent: &Path) -> Result<CheckedDirectory, LinkedFolderError> {
        let root = absolute_parts(&self.directory).ok_or(LinkedFolderError::InvalidRoot)?.0;
        if !is_local_drive(&root) {
            return Err(LinkedFolderError::InvalidRoot);
        }
        CheckedDirectory::open(&self.directory.join(parent))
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
        directory.list(relative, |_| true)
    }

    pub(super) fn read_document(&self, relative: &FolderRelativePath) -> Result<Vec<u8>, LinkedFolderError> {
        self.read_document_snapshot(relative, false).map(|(bytes, _)| bytes)
    }

    pub(super) fn read_document_snapshot(
        &self, relative: &FolderRelativePath, identify: bool,
    ) -> Result<(Vec<u8>, Option<LinkedFileIdentity>), LinkedFolderError> {
        let (bytes, identity, _) = self.read_document_held(relative, identify)?;
        Ok((bytes, identity))
    }

    pub(super) fn read_document_held(
        &self, relative: &FolderRelativePath, identify: bool,
    ) -> Result<(Vec<u8>, Option<LinkedFileIdentity>, LinkedDocumentHold), LinkedFolderError> {
        self.read_document_held_with_budget(relative, identify, None)
    }

    pub(super) fn read_document_held_with_budget(
        &self, relative: &FolderRelativePath, identify: bool, budget: Option<&mut u64>,
    ) -> Result<(Vec<u8>, Option<LinkedFileIdentity>, LinkedDocumentHold), LinkedFolderError> {
        let path = relative.as_path();
        let supported = path.extension().and_then(OsStr::to_str)
            .is_some_and(|ext| ["hwp", "hwpx", "pdf", "docx", "xlsx"].iter().any(|kind| ext.eq_ignore_ascii_case(kind)));
        if !supported {
            return Err(LinkedFolderError::UnsupportedDocument);
        }
        let parent = path.parent().ok_or(LinkedFolderError::InvalidRelativePath)?;
        let name = path.file_name().ok_or(LinkedFolderError::InvalidRelativePath)?;
        let root = absolute_parts(&self.directory).ok_or(LinkedFolderError::InvalidRoot)?.0;
        if !is_local_drive(&root) {
            return Err(LinkedFolderError::InvalidRoot);
        }
        let directory = CheckedDirectory::open(&self.directory.join(parent))?;
        // Keep the ancestors held through the read. The document shares neither writes nor
        // deletion; the ancestors refuse deletion and renaming but let other files be saved.
        let (mut file, metadata) = directory.open_regular_readonly(name)?;
        if metadata.len() == 0 {
            return Err(LinkedFolderError::UnsupportedDocument);
        }
        let limit = document_read_limit(metadata.len(), budget)?;
        let identity = identify.then(|| LinkedFileIdentity::read(&file)).transpose()?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        (&mut file).take(limit).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != metadata.len() {
            return Err(LinkedFolderError::Io(io::Error::new(io::ErrorKind::InvalidData, "document length changed")));
        }
        Ok((bytes, identity, LinkedDocumentHold { _file: file, _directory: directory }))
    }
}

fn document_read_limit(len: u64, budget: Option<&mut u64>) -> Result<u64, LinkedFolderError> {
    if let Some(remaining) = budget {
        if len > MAX_LINKED_DOCUMENT_BYTES.min(*remaining) {
            return Err(LinkedFolderError::AutomaticReadBudgetExceeded);
        }
        // Charge before reading so even a failed or partial read stays within the budget.
        *remaining -= len;
        return Ok(len);
    }
    if len > MAX_LINKED_DOCUMENT_BYTES {
        return Err(LinkedFolderError::DocumentTooLarge);
    }
    Ok(MAX_LINKED_DOCUMENT_BYTES + 1)
}

/// Keeps the verified document open without write or delete sharing, and its ancestors open
/// without delete sharing, so neither can be changed, renamed or replaced. Other files may still
/// be saved into those folders, including by replacement.
pub struct LinkedDocumentHold {
    _file: File,
    _directory: CheckedDirectory,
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
    UnsupportedDocument,
    DocumentTooLarge,
    AutomaticReadBudgetExceeded,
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
            UnsupportedDocument => "내용이 있는 HWP·HWPX, PDF, DOCX 또는 XLSX 파일을 선택하세요.",
            DocumentTooLarge => "32MB 이하의 참고 문서를 선택하세요.",
            AutomaticReadBudgetExceeded => "자동 갱신 읽기 한도를 초과했습니다. 검색 또는 선택 파일 새로고침으로 다시 확인하세요.",
            Io(_) => "연결된 폴더를 읽을 수 없습니다.",
        })
    }
}

fn is_local_drive(root: &Path) -> bool {
    windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: *const u16) -> u32);
    let Some(Component::Prefix(prefix)) = root.components().next() else { return false };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return false };
    let path = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    // Removable, fixed, optical and RAM disks.
    matches!(unsafe { GetDriveTypeW(path.as_ptr()) }, 2 | 3 | 5 | 6)
}

impl std::error::Error for LinkedFolderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

pub(crate) struct CheckedDirectory {
    path: PathBuf,
    ancestors: Vec<File>,
}

impl CheckedDirectory {
    pub(super) fn open_notification_handle(&self) -> Result<(File, LinkedFileIdentity), LinkedFolderError> {
        let expected = self.identity()?;
        let file = open_directory_with_flags(&self.path,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, FILE_FLAG_OVERLAPPED)?;
        if LinkedFileIdentity::read(&file)? != expected {
            return Err(io::Error::other("notification directory identity changed").into());
        }
        Ok((file, expected))
    }

    pub(super) fn handles(&self) -> &[File] {
        &self.ancestors
    }

    pub(crate) fn open(path: &Path) -> Result<Self, LinkedFolderError> {
        Self::open_shared(path, HELD_DIRECTORY_SHARE)
    }

    pub(crate) fn open_for_store(path: &Path) -> Result<Self, LinkedFolderError> {
        Self::open_shared(path, HELD_DIRECTORY_SHARE)
    }

    pub(crate) fn open_local_for_preview(path: &Path) -> Result<Self, LinkedFolderError> {
        if !is_local_drive(path) {
            return Err(LinkedFolderError::InvalidRoot);
        }
        Self::open_for_store(path)
    }

    fn open_shared(path: &Path, share_mode: u32) -> Result<Self, LinkedFolderError> {
        let (mut path, components) = absolute_parts(path).ok_or(LinkedFolderError::InvalidRoot)?;
        let mut ancestors = Vec::with_capacity(components.len().max(1));
        if components.is_empty() {
            ancestors.push(open_directory(&path, share_mode)?);
        }
        for component in components {
            path.push(component);
            ancestors.push(open_directory(&path, share_mode)?);
        }
        Ok(Self { path, ancestors })
    }

    pub(super) fn list(
        &self, relative: &FolderRelativePath, include_file: impl Fn(&Path) -> bool,
    ) -> Result<FolderListing, LinkedFolderError> {
        let path_units = self.path.as_os_str().encode_wide().count();
        let can_descend = self.ancestors.len() < MAX_PATH_COMPONENTS;
        let mut entries = Vec::new();
        let mut skipped = 0;
        for (index, entry) in fs::read_dir(&self.path)?.enumerate() {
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
            if kind == FolderEntryKind::File && !include_file(Path::new(&name)) {
                continue;
            }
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

    pub(crate) fn open_regular_readonly(&self, name: &OsStr) -> Result<(File, fs::Metadata), LinkedFolderError> {
        let file = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(self.path.join(name))?;
        let metadata = file.metadata()?;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(LinkedFolderError::ReparsePoint);
        }
        if !metadata.is_file() {
            return Err(LinkedFolderError::UnsupportedDocument);
        }
        Ok((file, metadata))
    }

    pub(super) fn identity(&self) -> Result<LinkedFileIdentity, LinkedFolderError> {
        LinkedFileIdentity::read(self.ancestors.last().ok_or(LinkedFolderError::InvalidRoot)?)
            .map_err(LinkedFolderError::Io)
    }

    pub(crate) fn canonical_path(&self) -> Result<PathBuf, LinkedFolderError> {
        let path = fs::canonicalize(&self.path)?;
        if absolute_parts(&path).is_none() {
            return Err(LinkedFolderError::InvalidRoot);
        }
        Ok(path)
    }
}

fn open_directory(path: &Path, share_mode: u32) -> Result<File, LinkedFolderError> {
    open_directory_with_flags(path, share_mode, 0)
}

fn open_directory_with_flags(path: &Path, share_mode: u32, flags: u32) -> Result<File, LinkedFolderError> {
    // Open the component itself. Keep directory handles live so the components cannot be
    // renamed or replaced through an ordinary open between validation and enumeration.
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES)
        .share_mode(share_mode)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS | flags)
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

pub(super) fn absolute_parts(path: &Path) -> Option<(PathBuf, Vec<&OsStr>)> {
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
