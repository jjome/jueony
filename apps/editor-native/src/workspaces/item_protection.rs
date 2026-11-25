//! Controller for the work-tree item's protection context menu.

use super::*;

#[derive(Clone, Copy)]
pub enum WorkTreeItemKind {
    Document,
    Folder,
}

pub struct WorkTreeProtection {
    pub directly_locked: bool,
    pub protected_ancestor: Option<PathBuf>,
}

pub struct SelectedWorkTreeItem {
    root: WorkspaceRoot,
    policy: PathBuf,
    relative: FolderRelativePath,
    kind: WorkTreeItemKind,
    scopes: Vec<LinkedFileIdentity>,
}

enum HeldItem {
    File(OpenedWorkspaceFile),
    Folder(ResolvedWorkspaceDirectory),
}

impl HeldItem {
    fn handle(&self) -> io::Result<&std::fs::File> {
        match self {
            Self::File(file) => Ok(file.file()),
            Self::Folder(folder) => folder.target_handle().map_err(io::Error::other),
        }
    }

    fn scopes(&self) -> io::Result<Vec<LinkedFileIdentity>> {
        match self {
            Self::Folder(folder) => folder.mutation_scopes().map_err(io::Error::other),
            Self::File(file) => {
                let mut scopes = file.directory().mutation_scopes().map_err(io::Error::other)?;
                scopes.insert(0, LinkedFileIdentity::read(file.file())?);
                Ok(scopes)
            }
        }
    }
}

impl WorkspaceMutations<'_> {
    /// Capture only a selected row in the writable work tree. Reference rows
    /// and selection changes must be filtered by the view before calling this port.
    pub fn select_protection_item(
        &self, relative: FolderRelativePath, kind: WorkTreeItemKind,
    ) -> io::Result<SelectedWorkTreeItem> {
        if relative.as_path().as_os_str().is_empty()
            || matches!(kind, WorkTreeItemKind::Document) && !relative.as_path().extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("hwp") || ext.eq_ignore_ascii_case("hwpx"))
        {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "select a work document or subfolder"));
        }
        let scopes = self.open_protection_item(&relative, kind)?.scopes()?;
        Ok(SelectedWorkTreeItem { root: self.root.clone(), policy: self.policy_directory.clone(), relative, kind, scopes })
    }

    pub fn item_protection(&self, selected: &SelectedWorkTreeItem) -> io::Result<WorkTreeProtection> {
        let _held = self.reopen_protection_item(selected)?;
        self.read_item_protection(selected)
    }

    /// Only the selected object's direct flag changes. An inherited lock is
    /// still in force after clearing the selected object's flag.
    pub fn set_item_protection(
        &self, selected: &SelectedWorkTreeItem, protect: bool,
    ) -> io::Result<WorkTreeProtection> {
        let held = self.reopen_protection_item(selected)?;
        self.locks.set_protected(held.handle()?, protect)?;
        self.read_item_protection(selected)
    }

    fn open_protection_item(&self, relative: &FolderRelativePath, kind: WorkTreeItemKind) -> io::Result<HeldItem> {
        match kind {
            WorkTreeItemKind::Document => self.root.open_file(relative).map(HeldItem::File).map_err(io::Error::other),
            WorkTreeItemKind::Folder => self.root.resolve(relative).map(HeldItem::Folder).map_err(io::Error::other),
        }
    }

    fn reopen_protection_item(&self, selected: &SelectedWorkTreeItem) -> io::Result<HeldItem> {
        self.check_policy_directory(&selected.policy)?;
        if self.root == &selected.root {
            let held = self.open_protection_item(&selected.relative, selected.kind)?;
            if held.scopes()? == selected.scopes {
                return Ok(held);
            }
        }
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "selected work item changed"))
    }

    fn read_item_protection(&self, selected: &SelectedWorkTreeItem) -> io::Result<WorkTreeProtection> {
        self.locks.with_policy(|locks| {
            let directly_locked = locks.protecting(selected.scopes.first().copied()).is_some();
            let protected_ancestor = selected.relative.as_path().ancestors().skip(1)
                .zip(selected.scopes.iter().copied().skip(1))
                .find(|(_, id)| locks.protecting([*id]).is_some())
                .map(|(path, _)| self.root.directory().join(path));
            Ok(WorkTreeProtection { directly_locked, protected_ancestor })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_menu_keeps_inherited_protection_and_rejects_replaced_documents() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let work = scratch.path().join("work");
        let policy = scratch.path().join("policy");
        std::fs::create_dir_all(work.join("parent/child"))?;
        std::fs::create_dir(&policy)?;
        let (root, _) = WorkspaceRoot::capture(&work).map_err(io::Error::other)?;
        let service = || WorkspaceMutations::new(&root, policy.clone());
        let relative = |path: &str| FolderRelativePath::parse(Path::new(path)).map_err(io::Error::other);
        let folder = service()?.select_protection_item(relative("parent")?, WorkTreeItemKind::Folder)?;
        assert!(service()?.set_item_protection(&folder, true)?.directly_locked);
        for (name, original) in [
            ("source.hwp", include_bytes!("../../tests/fixtures/g098-vertical-row.hwp").as_slice()),
            ("source.hwpx", include_bytes!("../../tests/fixtures/g098-vertical-row.hwpx").as_slice()),
        ] {
            let path = work.join("parent/child").join(name);
            std::fs::write(&path, original)?;
            let target = relative(&format!("parent/child/{name}"))?;
            let item = service()?.select_protection_item(target.clone(), WorkTreeItemKind::Document)?;
            let status = service()?.set_item_protection(&item, true)?;
            assert!(status.directly_locked);
            let status = service()?.set_item_protection(&item, false)?;
            assert!(!status.directly_locked);
            assert_eq!(status.protected_ancestor, Some(root.directory().join("parent")));
            assert!(service()?.prepare_edit(target).is_err());
            assert_eq!(std::fs::read(&path)?, original);
            std::fs::rename(&path, path.with_extension("old"))?;
            std::fs::write(&path, original)?;
            assert!(service()?.set_item_protection(&item, true).is_err());
        }
        assert!(!service()?.set_item_protection(&folder, false)?.directly_locked);
        Ok(())
    }
}
