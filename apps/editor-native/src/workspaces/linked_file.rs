use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{CheckedDirectory, FolderId, FolderRelativePath, LinkedDocumentHold, LinkedFileIdentity, LinkedFolder, LinkedFolderError};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct LinkedFileId(pub(super) u64);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkedReferenceFile {
    pub(super) id: LinkedFileId,
    pub(super) display_name: String,
    path: PathBuf,
    identity: LinkedFileIdentity,
}

impl LinkedReferenceFile {
    pub fn id(&self) -> LinkedFileId { self.id }

    pub fn display_name(&self) -> &str { &self.display_name }

    pub fn path(&self) -> &Path { &self.path }

    pub(super) fn capture(path: &Path) -> Result<(PathBuf, LinkedFileIdentity, LinkedDocumentHold), LinkedFolderError> {
        let (parent, name) = parts(path)?;
        let directory = CheckedDirectory::open(parent)?.canonical_path()?;
        let path = directory.join(name.as_path());
        let (_, identity, hold) = read(&path)?;
        Ok((path, identity, hold))
    }

    pub(super) fn from_path(id: LinkedFileId, display_name: String, path: PathBuf, identity: LinkedFileIdentity) -> Self {
        Self { id, display_name, path, identity }
    }

    pub(super) fn is_valid(&self) -> bool {
        parts(&self.path).is_ok_and(|(parent, _)| root(parent.to_owned()).is_valid())
    }

    pub(super) fn read(&self) -> Result<(Vec<u8>, LinkedFileIdentity, LinkedDocumentHold), LinkedFolderError> {
        let (bytes, identity, hold) = read(&self.path)?;
        if identity != self.identity {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "linked reference file was replaced").into());
        }
        Ok((bytes, identity, hold))
    }
}

fn root(directory: PathBuf) -> LinkedFolder {
    LinkedFolder { id: FolderId(0), directory, display_name: None }
}

fn read(path: &Path) -> Result<(Vec<u8>, LinkedFileIdentity, LinkedDocumentHold), LinkedFolderError> {
    let (parent, name) = parts(path)?;
    let (bytes, identity, hold) = root(parent.to_owned()).read_document_held(&name, true)?;
    Ok((bytes, identity.ok_or_else(|| std::io::Error::other("linked file identity unavailable"))?, hold))
}

fn parts(path: &Path) -> Result<(&Path, FolderRelativePath), LinkedFolderError> {
    if !path.is_absolute() {
        return Err(LinkedFolderError::InvalidRoot);
    }
    let parent = path.parent().ok_or(LinkedFolderError::InvalidRelativePath)?;
    let name = path.file_name().ok_or(LinkedFolderError::InvalidRelativePath)?;
    Ok((parent, FolderRelativePath::parse(Path::new(name))?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore, WorkspaceStoreError};

    #[test]
    fn reference_selection_cannot_publish_after_workspace_round_trip() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&profile).unwrap();
        let path = scratch.path().join("selected.hwpx");
        let bytes = include_bytes!("../../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&path, bytes).unwrap();
        let mut picker = WorkspaceStore::open(&profile).unwrap();
        picker.apply(WorkspaceCommand::CreateWorkspace { name: "선택 업무" }).unwrap();
        let owner = picker.state().active_workspace().unwrap();
        let revision = picker.state().revision();

        let mut writer = WorkspaceStore::open(&profile).unwrap();
        writer.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap();
        writer.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
        let snapshot = profile.join("workspaces.json");
        let published = std::fs::read(&snapshot).unwrap();
        picker.refresh().unwrap();
        assert_eq!(picker.state().active_workspace(), Some(owner));
        assert!(matches!(
            picker.attach_reference_file_at_revision(owner, revision, &path, "이전 선택"),
            Err(WorkspaceStoreError::StaleState)
        ));
        assert_eq!(std::fs::read(&snapshot).unwrap(), published);
        assert!(picker.state().workspace(owner).unwrap().linked_reference_files().is_empty());
        let id = picker.attach_reference_file_at_revision(owner, picker.state().revision(), &path, "새 선택").unwrap();
        assert_eq!(picker.read_reference_file(owner, id).unwrap().0, bytes);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn single_file_link_reopens_with_its_name_and_never_grants_neighbor_access() {
        let scratch = tempfile::tempdir().unwrap();
        let external = scratch.path().join("external");
        let profile = scratch.path().join("profile");
        std::fs::create_dir(&external).unwrap();
        std::fs::create_dir(&profile).unwrap();
        let path = external.join("selected.hwpx");
        let neighbor = external.join("neighbor.hwpx");
        let bytes = include_bytes!("../../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&path, bytes).unwrap();
        std::fs::write(&neighbor, bytes).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(owner) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "선택 업무" }).unwrap()
        else { panic!("created workspace") };
        let id = store.attach_reference_file(owner, &path, " 검토용 표 ").unwrap();
        assert!(store.attach_reference_file(owner, &path, "중복").is_err());
        let mut reopened = WorkspaceStore::open(&profile).unwrap();
        let workspace = reopened.state().workspace(owner).unwrap();
        let [file] = workspace.linked_reference_files() else { panic!("one file only") };
        assert_eq!(file.display_name(), "검토용 표");
        assert_eq!(file.path(), std::fs::canonicalize(&path).unwrap());
        assert!(workspace.linked_folders().is_empty());
        assert!(workspace.work_root().is_none());
        assert_eq!(reopened.read_reference_file(owner, id).unwrap().0, bytes);
        let WorkspaceChange::WorkspaceCreated(other) =
            reopened.apply(WorkspaceCommand::CreateWorkspace { name: "별도 업무" }).unwrap()
        else { panic!("created workspace") };
        assert!(reopened.read_reference_file(owner, id).is_err());
        assert!(reopened.read_reference_file(other, id).is_err());
        assert!(reopened.attach_reference_file(owner, &neighbor, "다른 파일").is_err());
        reopened.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();

        let original = external.join("parked.hwpx");
        std::fs::rename(&path, &original).unwrap();
        std::fs::copy(&neighbor, &path).unwrap();
        assert!(reopened.read_reference_file(owner, id).is_err());
        std::fs::remove_file(&path).unwrap();
        std::fs::rename(original, &path).unwrap();
        assert_eq!(reopened.read_reference_file(owner, id).unwrap().0, bytes);
        reopened.detach_reference_file(owner, id).unwrap();
        assert!(store.read_reference_file(owner, id).is_err());
        assert!(WorkspaceStore::open(&profile).unwrap().state().workspace(owner).unwrap().linked_reference_files().is_empty());
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        assert_eq!(std::fs::read(neighbor).unwrap(), bytes);
    }
}
