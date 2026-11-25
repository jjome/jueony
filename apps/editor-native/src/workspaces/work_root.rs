use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::path::{Component, Path, PathBuf, Prefix};

use serde::{Deserialize, Serialize};

use super::linked_folders::{CheckedDirectory, FolderListing, FolderRelativePath, LinkedFileIdentity, LinkedFolderError, absolute_parts};

/// A user-selected working directory, separate from read-only reference links.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceRoot {
    directory: PathBuf,
    identity: LinkedFileIdentity,
}

impl WorkspaceRoot {
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub(super) fn capture(path: &Path) -> Result<(Self, CheckedDirectory), LinkedFolderError> {
        let held = CheckedDirectory::open_local_for_preview(path)?;
        let root = Self { directory: held.canonical_path()?, identity: held.identity()? };
        if !root.is_valid() {
            return Err(LinkedFolderError::InvalidRoot);
        }
        Ok((root, held))
    }

    pub(super) fn is_valid(&self) -> bool {
        let Some((mut path, components)) = absolute_parts(&self.directory) else { return false };
        if !matches!(path.components().next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_))) {
            return false;
        }
        path.extend(components);
        path.as_os_str() == self.directory.as_os_str() && self.identity != LinkedFileIdentity::default()
    }

    pub(super) fn overlaps(&self, other: &Self) -> bool {
        fn prefix(path: &Path, root: &Path) -> bool {
            let mut path = path.components();
            root.components().all(|part| path.next().is_some_and(|candidate| {
                // Compare the canonical path on Windows without depending on locale.
                let left = part.as_os_str().to_string_lossy().to_uppercase();
                let right = candidate.as_os_str().to_string_lossy().to_uppercase();
                left == right
            }))
        }
        self.identity == other.identity || prefix(&self.directory, &other.directory)
            || prefix(&other.directory, &self.directory)
    }

    pub(super) fn list(&self, relative: &FolderRelativePath) -> Result<FolderListing, WorkspaceRootError> {
        let directory = self.resolve(relative)?;
        Ok(directory._target.list(relative, |name| {
            name.extension().and_then(OsStr::to_str).is_some_and(|extension| {
                extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx")
            })
        })?)
    }

    pub(super) fn open_file(&self, relative: &FolderRelativePath) -> Result<OpenedWorkspaceFile, WorkspaceRootError> {
        let path = relative.as_path();
        let name = path.file_name().ok_or(LinkedFolderError::InvalidRelativePath)?;
        let parent = FolderRelativePath::parse(path.parent().ok_or(LinkedFolderError::InvalidRelativePath)?)?;
        let directory = self.resolve(&parent)?;
        let (file, _) = directory._target.open_regular_readonly(name)?;
        Ok(OpenedWorkspaceFile { path: directory.path.join(name), file, _directory: directory })
    }

    pub(super) fn resolve(&self, relative: &FolderRelativePath) -> Result<ResolvedWorkspaceDirectory, WorkspaceRootError> {
        self.resolve_save_parent(&self.directory.join(relative.as_path()))
    }

    pub(super) fn resolve_save_parent(
        &self, selected_parent: &Path,
    ) -> Result<ResolvedWorkspaceDirectory, WorkspaceRootError> {
        let root = CheckedDirectory::open_local_for_preview(&self.directory)?;
        if root.identity()? != self.identity {
            return Err(WorkspaceRootError::IdentityChanged);
        }
        let root_path = root.canonical_path()?;
        // Open the selected spelling before canonicalization so junctions cannot hide in its chain.
        let target = CheckedDirectory::open_local_for_preview(selected_parent)?;
        let path = target.canonical_path()?;
        if !path.starts_with(&root_path) {
            return Err(WorkspaceRootError::OutsideRoot);
        }
        Ok(ResolvedWorkspaceDirectory { path, _root: root, _target: target })
    }
}

/// Holds the validated directory and its ancestors open during use.
pub struct ResolvedWorkspaceDirectory {
    path: PathBuf,
    _root: CheckedDirectory,
    _target: CheckedDirectory,
}

impl ResolvedWorkspaceDirectory {
    pub(super) fn target_handle(&self) -> Result<&File, LinkedFolderError> {
        self._target.handles().last().ok_or(LinkedFolderError::InvalidRoot)
    }

    pub(super) fn mutation_scopes(&self) -> Result<Vec<LinkedFileIdentity>, LinkedFolderError> {
        let root_index = self._root.handles().len() - 1;
        let mut scopes = self._target.handles().get(root_index..).ok_or(LinkedFolderError::InvalidRoot)?
            .iter().rev().map(LinkedFileIdentity::read).collect::<std::io::Result<Vec<_>>>()?;
        let root = self._root.identity()?;
        if scopes.last() != Some(&root) {
            // A drive-root handle is held separately from its descendants.
            scopes.push(root);
        }
        Ok(scopes)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The checked file and ancestor handles; read from this handle instead of reopening the path.
pub struct OpenedWorkspaceFile {
    path: PathBuf,
    file: File,
    _directory: ResolvedWorkspaceDirectory,
}

impl OpenedWorkspaceFile {
    pub(super) fn release_file(self) -> ResolvedWorkspaceDirectory {
        self._directory
    }

    pub(super) fn directory(&self) -> &ResolvedWorkspaceDirectory { &self._directory }

    pub fn path(&self) -> &Path { &self.path }

    pub fn file(&self) -> &File { &self.file }

    pub fn identity(&self) -> Result<LinkedFileIdentity, WorkspaceRootError> {
        LinkedFileIdentity::read(&self.file).map_err(|error| LinkedFolderError::Io(error).into())
    }
}

#[derive(Debug)]
pub enum WorkspaceRootError {
    NotAssigned,
    IdentityChanged,
    OutsideRoot,
    Store(super::store::WorkspaceStoreError),
    Folder(LinkedFolderError),
}

impl From<LinkedFolderError> for WorkspaceRootError {
    fn from(error: LinkedFolderError) -> Self {
        Self::Folder(error)
    }
}

impl fmt::Display for WorkspaceRootError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAssigned => output.write_str("업무 작업 폴더가 연결되지 않았습니다."),
            Self::IdentityChanged => output.write_str("연결한 업무 작업 폴더가 변경되었습니다."),
            Self::OutsideRoot => output.write_str("업무 작업 폴더 안의 저장 위치를 선택하세요."),
            Self::Folder(error) => error.fmt(output),
            Self::Store(error) => error.fmt(output),
        }
    }
}

impl std::error::Error for WorkspaceRootError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Folder(error) => Some(error),
            Self::Store(error) => Some(error),
            _ => None,
        }
    }
}
