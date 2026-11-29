use std::{fs::File, path::{Component, Path, PathBuf, Prefix}};

use serde::{Deserialize, Serialize};

use super::BusinessFormTemplate;
use crate::{
    FileError,
    view_preferences::{DocumentContentFingerprint, ViewSourceGeneration},
    workspaces::{CheckedDirectory, FolderRelativePath},
};

/// The last file identity and exact saved bytes explicitly linked to a local definition.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LocalBusinessFormBinding {
    path: PathBuf,
    content: DocumentContentFingerprint,
    generation: ViewSourceGeneration,
}

impl LocalBusinessFormBinding {
    pub fn path(&self) -> &Path { &self.path }

    pub(crate) fn valid(&self) -> bool {
        let path = &self.path;
        path.is_absolute() && path.to_str().is_some()
            && matches!(path.components().next(), Some(Component::Prefix(prefix))
                if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            && path.file_name().is_some_and(|name| FolderRelativePath::parse(Path::new(name)).is_ok())
            && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("hwp") || ext.eq_ignore_ascii_case("hwpx"))
    }
}

impl BusinessFormTemplate {
    pub fn local_binding(&self) -> Result<LocalBusinessFormBinding, FileError> {
        self.source.validate_format(&self.bytes)?;
        crate::open().open_document(&self.bytes).map_err(|_| FileError::ReadFailed)?;
        self.checked_local_binding().map(|(binding, _)| binding)
    }

    pub fn open_registered(binding: &LocalBusinessFormBinding) -> Result<Self, FileError> {
        if !binding.valid() { return Err(FileError::InvalidTarget); }
        let template = Self::open(binding.path.clone())?;
        if &template.checked_local_binding()?.0 != binding {
            return Err(FileError::ExternalChange);
        }
        Ok(template)
    }

    /// Return the exact registered file snapshot for a read-only in-process view.
    pub fn registered_view_bytes(&self, expected: &LocalBusinessFormBinding) -> Result<&[u8], FileError> {
        let _source = self.hold_local_binding(expected)?;
        Ok(&self.bytes)
    }

    pub(crate) fn hold_local_binding(&self, expected: &LocalBusinessFormBinding) -> Result<(CheckedDirectory, File), FileError> {
        let (binding, directory) = self.checked_local_binding()?;
        if &binding != expected { return Err(FileError::ExternalChange); }
        Ok((directory, self.source.hold_verified_source()?))
    }

    fn checked_local_binding(&self) -> Result<(LocalBusinessFormBinding, CheckedDirectory), FileError> {
        let original = self.source.path();
        let parent = original.parent().ok_or(FileError::InvalidTarget)?;
        let name = original.file_name().ok_or(FileError::InvalidTarget)?;
        let directory = CheckedDirectory::open_for_store(parent).map_err(|_| FileError::InvalidTarget)?;
        let path = directory.canonical_path().map_err(|_| FileError::InvalidTarget)?.join(name);
        let binding = LocalBusinessFormBinding {
            path,
            content: DocumentContentFingerprint::of(&self.bytes),
            generation: ViewSourceGeneration(self.source.history_stamp().ok_or(FileError::NoFileBinding)?),
        };
        if !binding.valid() { return Err(FileError::InvalidTarget); }
        Ok((binding, directory))
    }
}
