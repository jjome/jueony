use std::{io, path::PathBuf};

use sha2::{Digest, Sha256};

use crate::{DocumentFormat, DocumentSourceLocation};

use super::{FolderId, FolderRelativePath, WorkspaceId, WorkspaceStore, linked_folders::LinkedFileIdentity};

/// Process-local permission to reopen the exact source of one selected citation.
pub(crate) struct LinkedFileSnapshot {
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    folder: FolderId,
    path: FolderRelativePath,
    identity: LinkedFileIdentity,
    digest: [u8; 32],
}

pub struct LinkedOriginal {
    file: LinkedFileSnapshot,
    format: DocumentFormat,
    location: DocumentSourceLocation,
}

pub struct OpenedLinkedOriginal {
    pub profile: PathBuf,
    pub workspace: WorkspaceId,
    pub identity: LinkedFileIdentity,
    pub canonical_path: PathBuf,
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub format: DocumentFormat,
    pub location: DocumentSourceLocation,
}

impl LinkedOriginal {
    /// Capture while selecting the citation. Supply its source digest and validated location.
    pub fn bind(
        store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
        path: FolderRelativePath, digest: [u8; 32], location: DocumentSourceLocation,
    ) -> io::Result<Self> {
        Self::bind_source(store, workspace, revision, folder, path, digest, None, location)
    }

    pub fn bind_identified(
        store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
        path: FolderRelativePath, digest: [u8; 32], identity: LinkedFileIdentity, location: DocumentSourceLocation,
    ) -> io::Result<Self> {
        Self::bind_source(store, workspace, revision, folder, path, digest, Some(identity), location)
    }

    fn bind_source(
        store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
        path: FolderRelativePath, digest: [u8; 32], identity: Option<LinkedFileIdentity>, location: DocumentSourceLocation,
    ) -> io::Result<Self> {
        let (file, bytes) = LinkedFileSnapshot::bind(store, workspace, revision, folder, path.clone(), digest, identity)?;
        let extension = path.as_path().extension().and_then(|name| name.to_str());
        let format = match extension.map(str::to_ascii_lowercase).as_deref() {
            Some("hwp") if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") => DocumentFormat::Hwp,
            Some("hwpx") if bytes.starts_with(b"PK\x03\x04") => DocumentFormat::Hwpx,
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "지원되는 HWP/HWPX 원본이 아닙니다.")),
        };
        Ok(Self { file, format, location })
    }

    /// Check the in-memory registration scope without reopening the source.
    pub fn registration_is_current(&self, store: &WorkspaceStore) -> bool {
        let state = store.state();
        store.directory() == self.file.profile
            && state.active_workspace() == Some(self.file.workspace)
            && state.revision() == self.file.revision
            && state.linked_folder(self.file.workspace, self.file.folder).is_some()
    }

    /// Explicitly reopen as verified bytes. The caller can open these bytes in memory.
    pub fn open(&self, store: &mut WorkspaceStore) -> io::Result<OpenedLinkedOriginal> {
        let (bytes, _hold) = self.file.open_held(store)?;
        let canonical_path = store.state().linked_folder(self.file.workspace, self.file.folder)
            .ok_or_else(changed_source)?.directory().join(self.file.path.as_path()).canonicalize()?;
        let file_name = self.file.path.as_path().file_name().and_then(|name| name.to_str())
            .ok_or_else(changed_source)?.to_owned();
        Ok(OpenedLinkedOriginal { profile: self.file.profile.clone(), workspace: self.file.workspace,
            identity: self.file.identity, canonical_path, file_name, bytes, format: self.format, location: self.location })
    }
}

impl LinkedFileSnapshot {
    pub(crate) fn bind(
        store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
        path: FolderRelativePath, digest: [u8; 32], expected_identity: Option<LinkedFileIdentity>,
    ) -> io::Result<(Self, Vec<u8>)> {
        let profile = store.directory().to_owned();
        check_scope(store, &profile, workspace, revision)?;
        let (bytes, identity) = store.read_linked_original_snapshot(workspace, folder, &path).map_err(io::Error::other)?;
        check_scope(store, &profile, workspace, revision)?;
        if expected_identity.is_some_and(|expected| expected != identity) || <[u8; 32]>::from(Sha256::digest(&bytes)) != digest {
            return Err(changed_source());
        }
        Ok((Self { profile, workspace, revision, folder, path, identity, digest }, bytes))
    }

    pub(crate) fn open(&self, store: &mut WorkspaceStore) -> io::Result<Vec<u8>> {
        self.open_held(store).map(|(bytes, _hold)| bytes)
    }

    fn open_held(&self, store: &mut WorkspaceStore) -> io::Result<(Vec<u8>, super::LinkedDocumentHold)> {
        check_scope(store, &self.profile, self.workspace, self.revision)?;
        let (bytes, identity, hold) = store.read_linked_original_held(self.workspace, self.folder, &self.path)
            .map_err(io::Error::other)?;
        check_scope(store, &self.profile, self.workspace, self.revision)?;
        if identity != self.identity || <[u8; 32]>::from(Sha256::digest(&bytes)) != self.digest {
            return Err(changed_source());
        }
        Ok((bytes, hold))
    }
}

fn check_scope(store: &mut WorkspaceStore, profile: &std::path::Path, workspace: WorkspaceId, revision: u64) -> io::Result<()> {
    if store.directory() == profile {
        store.refresh().map_err(io::Error::other)?;
        if store.state().active_workspace() == Some(workspace) && store.state().revision() == revision {
            return Ok(());
        }
    }
    Err(io::Error::new(io::ErrorKind::PermissionDenied, "원본을 선택한 업무 또는 채팅이 바뀌었습니다."))
}

fn changed_source() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "선택한 원본 파일이 바뀌었습니다.")
}

#[cfg(test)]
mod tests {
    use std::{fs, os::windows::fs::OpenOptionsExt, path::Path};

    use super::*;
    use crate::{Paragraph, TextPosition, open, workspaces::{WorkspaceChange, WorkspaceCommand}};

    #[test]
    fn original_open_rechecks_identity_digest_and_scope_in_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let owner = scratch.path().join("owner");
        let other = scratch.path().join("other");
        fs::create_dir(&owner).unwrap();
        fs::create_dir(&other).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(foreign) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap()
        else { panic!("workspace") };
        store.attach_folder(foreign, &other).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "선택 업무" }).unwrap()
        else { panic!("workspace") };
        let folder = store.attach_folder(workspace, &owner).unwrap();

        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let version = editor.paste_body(blank, at, at, "본문 47000\n선택 47000").unwrap().version;
        let location = DocumentSourceLocation::Body(Paragraph { section: 0, index: 1 });

        for (name, format) in [("sample.hwp", DocumentFormat::Hwp), ("sample.hwpx", DocumentFormat::Hwpx)] {
            let bytes = editor.encode_document(version, format).unwrap();
            let source = owner.join(name);
            fs::write(&source, &bytes).unwrap();
            fs::write(other.join(name), &bytes).unwrap();
            let path = FolderRelativePath::parse(Path::new(name)).unwrap();
            let revision = store.state().revision();
            let digest = Sha256::digest(&bytes).into();
            assert!(LinkedOriginal::bind(&mut store, workspace, revision, folder, path.clone(), [0; 32], location).is_err());
            let token = LinkedOriginal::bind(&mut store, workspace, revision, folder, path, digest, location).unwrap();
            let opened = token.open(&mut store).unwrap();
            assert_eq!((opened.format, opened.location, opened.bytes), (format, location, bytes.clone()));
            let reopened = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.source_text(reopened, location).unwrap(), "선택 47000");

            let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&source).unwrap();
            assert!(token.open(&mut store).is_err());
            drop(lock);
            fs::write(&source, b"changed").unwrap();
            assert!(token.open(&mut store).is_err());
            fs::write(&source, &bytes).unwrap();
            assert!(token.open(&mut store).is_ok());
            let saved = source.with_extension("parked");
            fs::rename(&source, &saved).unwrap();
            assert!(token.open(&mut store).is_err());
            fs::copy(other.join(name), &source).unwrap();
            assert_eq!(fs::read(&source).unwrap(), bytes);
            assert!(token.open(&mut store).is_err());
            fs::remove_file(&source).unwrap();
            fs::rename(saved, source).unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).unwrap();
            assert_eq!(token.open(&mut store).err().unwrap().kind(), io::ErrorKind::PermissionDenied);
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            assert_eq!(token.open(&mut store).err().unwrap().kind(), io::ErrorKind::PermissionDenied);
        }
    }
}
