use std::{fs, io, path::Path};

use super::{FolderRelativePath, LinkedFileIdentity, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceMutations, WorkspaceStore};

impl ResolvedWorkspaceDirectory {
    pub fn identity(&self) -> io::Result<LinkedFileIdentity> {
        LinkedFileIdentity::read(self.target_handle().map_err(io::Error::other)?)
    }
}

impl WorkspaceStore {
    /// Create exactly one child of the folder selected before the naming dialog.
    pub fn create_work_subfolder(
        &mut self, workspace: WorkspaceId, revision: u64, parent: &FolderRelativePath,
        expected_parent: LinkedFileIdentity, name: &str,
    ) -> io::Result<FolderRelativePath> {
        let leaf = FolderRelativePath::parse(Path::new(name)).map_err(io::Error::other)?;
        let name = leaf.as_path();
        if name.file_name() != Some(name.as_os_str()) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "하위 폴더 이름만 입력하세요."));
        }
        let child = FolderRelativePath::parse(&parent.as_path().join(name)).map_err(io::Error::other)?;
        let _workspace = self.guard_workspace_activation(workspace.get(), revision).map_err(io::Error::other)?;
        let directory = self.resolve_work_root_directory(workspace, parent).map_err(io::Error::other)?;
        if directory.identity()? != expected_parent {
            return Err(io::Error::other("선택한 작업 폴더가 바뀌었습니다."));
        }
        let root = self.state().workspace(workspace).and_then(|entry| entry.work_root())
            .ok_or_else(|| io::Error::other("업무 작업 폴더를 찾을 수 없습니다."))?;
        let mutations = WorkspaceMutations::for_workspace(root, self.directory(), workspace)?;
        let pending = mutations.prepare_copy(child.clone())?;
        mutations.commit_copy(pending, |path| fs::create_dir(path))?;
        Ok(child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::WorkspaceCommand;

    #[test]
    fn nr24_create_folder_rechecks_folder_and_workspace() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("work");
        let parent = FolderRelativePath::parse(Path::new("parent")).unwrap();
        fs::create_dir(&profile)?;
        fs::create_dir_all(root.join(parent.as_path()))?;
        let mut store = WorkspaceStore::open(&profile).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "타 업무" }).unwrap();
        let other = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        let revision = store.state().revision();
        let identity = store.resolve_work_root_directory(workspace, &parent).unwrap().identity()?;
        let create = |store: &mut WorkspaceStore, name| store.create_work_subfolder(workspace, revision, &parent, identity, name);
        fs::write(root.join("parent/occupied"), b"keep")?;
        assert!(create(&mut store, "occupied").is_err());
        assert!(create(&mut store, "../outside").is_err());
        let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
        let policy = WorkspaceMutations::for_workspace(configured, &profile, workspace)?;
        policy.protect_directory(&FolderRelativePath::root(), true)?;
        drop(policy);
        assert!(create(&mut store, "late").is_err());
        let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
        WorkspaceMutations::for_workspace(configured, &profile, workspace)?
            .protect_directory(&FolderRelativePath::root(), false)?;

        let outside = scratch.path().join("outside");
        fs::create_dir(&outside)?;
        fs::rename(root.join("parent"), root.join("saved"))?;
        let junction = root.join("parent");
        let created = std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/j"])
            .arg(&junction).arg(&outside).output()?;
        assert!(created.status.success(), "{}", String::from_utf8_lossy(&created.stderr));
        assert!(create(&mut store, "redirect").is_err());
        assert!(!outside.join("redirect").exists());
        fs::remove_dir(&junction)?;
        fs::create_dir(&junction)?;
        assert!(create(&mut store, "replacement").is_err());
        fs::remove_dir(&junction)?;
        fs::rename(root.join("saved"), junction)?;

        let child = create(&mut store, "새 폴더")?;
        assert!(root.join(child.as_path()).is_dir());
        assert!(create(&mut store, "새 폴더").is_err());
        assert_eq!(fs::read(root.join("parent/occupied"))?, b"keep");
        assert!(!root.join("parent/late").exists());
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(create(&mut store, "stale").is_err());
        assert!(!root.join("parent/stale").exists());
        Ok(())
    }
}
