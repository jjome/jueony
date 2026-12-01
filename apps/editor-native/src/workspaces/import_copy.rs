use std::{io::{self, Error, ErrorKind}, path::Path};

use super::{FolderId, FolderRelativePath, LinkedFileIdentity, LinkedFolder, WorkspaceId, WorkspaceMutations, WorkspaceStore};
use crate::file_storage::{bytes_format, path_format};

impl WorkspaceStore {
    /// Copy the selected saved file to a new sibling in the same work folder.
    pub fn duplicate_work_document(
        &mut self, workspace: WorkspaceId, revision: u64, source: &FolderRelativePath,
        held: &super::OpenedWorkspaceFile, new_name: &str,
    ) -> io::Result<FolderRelativePath> {
        self.duplicate_work_document_to(workspace, revision, source, held, new_name, None)
    }

    /// A selected destination stays pinned while the user names the copy.
    pub fn duplicate_work_document_to(
        &mut self, workspace: WorkspaceId, revision: u64, source: &FolderRelativePath,
        held: &super::OpenedWorkspaceFile, new_name: &str, destination: Option<&super::ResolvedWorkspaceDirectory>,
    ) -> io::Result<FolderRelativePath> {
        use std::io::Read;
        let invalid = || Error::new(ErrorKind::InvalidInput, "같은 확장자의 새 문서 이름을 입력하세요.");
        let leaf = FolderRelativePath::parse(Path::new(new_name.trim())).map_err(Error::other)?;
        if leaf.as_path().components().count() != 1 || path_format(leaf.as_path()) != path_format(source.as_path()) {
            return Err(invalid());
        }
        let format = path_format(source.as_path()).ok_or_else(invalid)?;
        let parent = source.as_path().parent().ok_or_else(invalid)?;
        let _workspace = self.guard_workspace_activation(workspace.get(), revision).map_err(Error::other)?;
        let root = self.state().workspace(workspace).and_then(|entry| entry.work_root())
            .ok_or_else(|| Error::other("업무 작업 폴더를 찾을 수 없습니다."))?;
        let parent = FolderRelativePath::parse(parent).map_err(Error::other)?;
        let directory = self.resolve_work_root_directory(workspace, &parent).map_err(Error::other)?;
        let source_name = source.as_path().file_name().ok_or_else(invalid)?;
        if directory.path().join(source_name) != held.path() {
            return Err(Error::other("선택한 작업 문서가 바뀌었습니다."));
        }
        let target_parent = match destination {
            Some(folder) => folder.path().strip_prefix(root.directory()).map_err(Error::other)?,
            None => parent.as_path(),
        };
        let target = FolderRelativePath::parse(&target_parent.join(leaf.as_path())).map_err(Error::other)?;
        let mut bytes = Vec::new();
        let maximum = 64 * 1024 * 1024;
        held.file().take(maximum + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > maximum || bytes_format(&bytes) != Some(format)
            || crate::open().open_document(&bytes).is_err()
        {
            return Err(Error::new(ErrorKind::InvalidData, "저장된 HWP·HWPX 원본을 확인할 수 없습니다."));
        }
        let mutations = WorkspaceMutations::for_workspace(root, self.directory(), workspace)?;
        let pending = mutations.prepare_copy(target.clone())?;
        mutations.publish_copy(pending, &bytes)?;
        Ok(target)
    }

    /// Publish a byte-for-byte copy of an explicitly chosen local HWP/HWPX document.
    pub fn import_work_document_copy(
        &mut self, workspace: WorkspaceId, revision: u64, parent: &FolderRelativePath,
        expected_parent: LinkedFileIdentity, source: &Path,
    ) -> io::Result<FolderRelativePath> {
        let invalid = || Error::new(ErrorKind::InvalidData, "정상 HWP 또는 HWPX 원본을 선택하세요.");
        let format = path_format(source).ok_or_else(invalid)?;
        let source_parent = source.parent().ok_or_else(invalid)?;
        let name = source.file_name().ok_or_else(invalid)?;
        let leaf = FolderRelativePath::parse(Path::new(name)).map_err(Error::other)?;
        let source_folder = LinkedFolder { id: FolderId(0), directory: source_parent.to_owned(), display_name: None };
        let (bytes, _, _source_hold) = source_folder.read_document_held(&leaf, true).map_err(Error::other)?;
        if bytes_format(&bytes) != Some(format) || crate::open().open_document(&bytes).is_err() {
            return Err(invalid());
        }
        let child = FolderRelativePath::parse(&parent.as_path().join(name)).map_err(Error::other)?;
        let _workspace = self.guard_workspace_activation(workspace.get(), revision).map_err(Error::other)?;
        let directory = self.resolve_work_root_directory(workspace, parent).map_err(Error::other)?;
        if directory.identity()? != expected_parent {
            return Err(Error::other("선택한 작업 폴더가 바뀌었습니다."));
        }
        let root = self.state().workspace(workspace).and_then(|entry| entry.work_root())
            .ok_or_else(|| Error::other("업무 작업 폴더를 찾을 수 없습니다."))?;
        let canonical_source = source.canonicalize()?;
        if super::save_owner(&canonical_source, [(workspace, root)])?.is_some() {
            return Err(Error::new(ErrorKind::InvalidInput, "작업 폴더 밖의 문서를 선택하세요."));
        }
        let mutations = WorkspaceMutations::for_workspace(root, self.directory(), workspace)?;
        let pending = mutations.prepare_copy(child.clone())?;
        mutations.publish_copy(pending, &bytes)?;
        Ok(child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use crate::{DocumentFormat, open, workspaces::WorkspaceCommand};

    #[test]
    fn nr24_import_copy_preserves_bytes_and_denies_invalid_sources_or_destinations() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("work");
        let external = scratch.path().join("external");
        for folder in [&profile, &root, &external] { fs::create_dir(folder)?; }
        fs::create_dir(root.join("target"))?;
        let mut store = WorkspaceStore::open(&profile).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        let revision = store.state().revision();
        let parent = FolderRelativePath::parse(Path::new("target")).unwrap();
        let identity = store.resolve_work_root_directory(workspace, &parent).unwrap().identity()?;
        let copy = |store: &mut WorkspaceStore, source: &Path| {
            store.import_work_document_copy(workspace, revision, &parent, identity, source)
        };
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let name = format!("외부.{ext}");
            let from = external.join(&name);
            let to = root.join("target").join(&name);
            let bytes = editor.encode_document(blank, format).unwrap();
            fs::write(&from, &bytes)?;
            let original = LinkedFileIdentity::read(&fs::File::open(&from)?)?;
            let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let guard = WorkspaceMutations::for_workspace(configured, &profile, workspace)?;
            guard.protect_directory(&FolderRelativePath::root(), true)?;
            assert!(copy(&mut store, &from).is_err());
            assert!(!to.exists());
            let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
            WorkspaceMutations::for_workspace(configured, &profile, workspace)?
                .protect_directory(&FolderRelativePath::root(), false)?;
            fs::write(&to, b"occupied")?;
            assert!(copy(&mut store, &from).is_err());
            assert_eq!(fs::read(&to)?, b"occupied");
            fs::remove_file(&to)?;
            assert_eq!(copy(&mut store, &from)?.as_path(), parent.as_path().join(&name));
            assert_eq!(fs::read(&to)?, bytes);
            assert_eq!(fs::read(&from)?, bytes);
            assert_eq!(LinkedFileIdentity::read(&fs::File::open(&from)?)?, original);
            assert_ne!(LinkedFileIdentity::read(&fs::File::open(&to)?)?, original);
            assert!(copy(&mut store, &to).is_err());
            let wrong = external.join(if ext == "hwp" { "wrong.hwpx" } else { "wrong.hwp" });
            fs::write(&wrong, &bytes)?;
            assert!(copy(&mut store, &wrong).is_err());
        }
        let malformed = external.join("invalid.hwpx");
        fs::write(&malformed, b"PK\x03\x04truncated")?;
        assert!(copy(&mut store, &malformed).is_err());
        let valid = external.join("new.hwp");
        fs::write(&valid, editor.encode_document(blank, DocumentFormat::Hwp).unwrap())?;
        fs::rename(root.join("target"), root.join("old"))?;
        fs::create_dir(root.join("target"))?;
        assert!(copy(&mut store, &valid).is_err());
        assert!(!root.join("target/new.hwp").exists());
        fs::remove_dir(root.join("target"))?;
        fs::rename(root.join("old"), root.join("target"))?;
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(copy(&mut store, &valid).is_err());
        assert!(!root.join("target/new.hwp").exists());
        Ok(())
    }
}
