use std::io;
use std::path::{Path, PathBuf};

use crate::mutation_lock_store::{MutationLockStore, MutationLocks};
use crate::mutation_policy::{Endpoint, Operation, Prepared};

use super::{FolderRelativePath, LinkedFileIdentity, OpenedWorkspaceFile, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceRoot};
use super::linked_folders::CheckedDirectory;

type Decision = Prepared<(), Binding>;

/// Find the connected owner of a canonical target independently of the active workspace.
pub fn save_owner<'a>(
    target: &Path, roots: impl IntoIterator<Item = (WorkspaceId, &'a WorkspaceRoot)>,
) -> io::Result<Option<(WorkspaceId, &'a WorkspaceRoot, FolderRelativePath)>> {
    use std::os::windows::ffi::OsStrExt;
    windows::core::link!("kernel32.dll" "system" fn CompareStringOrdinal(
        left: *const u16, left_len: i32, right: *const u16, right_len: i32, ignore_case: i32,
    ) -> i32);
    let equal = |left: &std::ffi::OsStr, right: &std::ffi::OsStr| {
        let left: Vec<_> = left.encode_wide().collect();
        let right: Vec<_> = right.encode_wide().collect();
        unsafe { CompareStringOrdinal(left.as_ptr(), left.len() as i32, right.as_ptr(), right.len() as i32, 1) == 2 }
    };
    let mut owner = None;
    for (id, root) in roots {
        let mut parts = target.components();
        if !root.directory().components().all(|part| {
            parts.next().is_some_and(|next| equal(part.as_os_str(), next.as_os_str()))
        }) {
            continue;
        }
        if owner.is_some() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "overlapping work roots"));
        }
        let relative = FolderRelativePath::parse(parts.as_path()).map_err(io::Error::other)?;
        owner = Some((id, root, relative));
    }
    Ok(owner)
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Binding {
    Target(PathBuf, Vec<LinkedFileIdentity>),
    Lock(LinkedFileIdentity),
}

pub struct WorkspaceMutations<'a> {
    root: &'a WorkspaceRoot,
    policy_directory: PathBuf,
    locks: MutationLockStore,
    _profile_guard: Option<CheckedDirectory>,
}

pub struct PreparedWorkspaceEdit {
    relative: FolderRelativePath,
    policy_directory: PathBuf,
    decision: Decision,
}

pub struct PreparedWorkspaceCopy {
    relative: FolderRelativePath,
    policy_directory: PathBuf,
    decision: Decision,
}

pub(crate) struct WorkspaceEditHold {
    pub(crate) file: OpenedWorkspaceFile,
    _policy: std::fs::File,
    _policy_directory: CheckedDirectory,
}

impl<'a> WorkspaceMutations<'a> {
    /// The policy directory must be the private directory of the active workspace.
    pub fn new(root: &'a WorkspaceRoot, policy_directory: PathBuf) -> io::Result<Self> {
        let locks = MutationLockStore::new(policy_directory.clone())?;
        Ok(Self { root, policy_directory, locks, _profile_guard: None })
    }

    pub fn for_workspace(root: &'a WorkspaceRoot, profile: &Path, workspace: WorkspaceId) -> io::Result<Self> {
        let profile_guard = CheckedDirectory::open_for_store(profile).map_err(io::Error::other)?;
        let directory = profile_guard.canonical_path().map_err(io::Error::other)?
            .join(format!("mutation-locks-{}", workspace.get()));
        match std::fs::create_dir(&directory) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        let guard = CheckedDirectory::open_for_store(&directory).map_err(io::Error::other)?;
        let mut service = Self::new(root, guard.canonical_path().map_err(io::Error::other)?)?;
        service._profile_guard = Some(guard);
        Ok(service)
    }

    pub fn protect_file(&self, relative: &FolderRelativePath, protect: bool) -> io::Result<()> {
        let file = self.root.open_file(relative).map_err(io::Error::other)?;
        self.locks.set_protected(file.file(), protect)
    }

    pub fn protect_directory(&self, relative: &FolderRelativePath, protect: bool) -> io::Result<()> {
        let directory = self.root.resolve(relative).map_err(io::Error::other)?;
        self.locks.set_protected(directory.target_handle().map_err(io::Error::other)?, protect)
    }

    pub fn directory_is_protected(&self, relative: &FolderRelativePath) -> io::Result<bool> {
        let directory = self.root.resolve(relative).map_err(io::Error::other)?;
        let scopes = directory.mutation_scopes().map_err(io::Error::other)?;
        self.locks.with_policy(|locks| Ok(locks.protecting(scopes).is_some()))
    }

    /// Read the atomically published policy for display without creating a policy directory or guard.
    pub fn file_is_protected(
        root: &'a WorkspaceRoot, profile: &Path, workspace: WorkspaceId, relative: &FolderRelativePath,
    ) -> io::Result<bool> {
        let profile = CheckedDirectory::open_for_store(profile).map_err(io::Error::other)?;
        let directory = profile.canonical_path().map_err(io::Error::other)?
            .join(format!("mutation-locks-{}", workspace.get()));
        match std::fs::symlink_metadata(&directory) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            result => { result?; }
        }
        let guard = CheckedDirectory::open_for_store(&directory).map_err(io::Error::other)?;
        let service = Self::new(root, guard.canonical_path().map_err(io::Error::other)?)?;
        let locks = service.locks.load()?;
        let (_, endpoint) = service.inspect_edit(relative, &locks)?;
        Ok(endpoint.protected_by.is_some())
    }

    pub fn prepare_edit(&self, relative: FolderRelativePath) -> io::Result<PreparedWorkspaceEdit> {
        let decision = self.locks.with_policy(|locks| {
            let (_, endpoint) = self.inspect_edit(&relative, locks)?;
            Prepared::prepare(Operation::Change(()), |_| Ok::<_, io::Error>(endpoint_once(&endpoint)))
                .map_err(denied)
        })?;
        Ok(PreparedWorkspaceEdit { relative, policy_directory: self.policy_directory.clone(), decision })
    }

    /// Revalidates both the active workspace binding and policy before an in-memory edit.
    /// The callback may inspect the checked file but must not replace it on disk.
    pub fn apply_edit<T>(
        &self, prepared: PreparedWorkspaceEdit, apply: impl FnOnce(&OpenedWorkspaceFile) -> io::Result<T>,
    ) -> io::Result<T> {
        let held = self.hold_edit(prepared)?;
        apply(&held.file)
    }

    pub(crate) fn hold_edit(&self, prepared: PreparedWorkspaceEdit) -> io::Result<WorkspaceEditHold> {
        self.check_policy_directory(&prepared.policy_directory)?;
        let directory = CheckedDirectory::open_for_store(&self.policy_directory).map_err(io::Error::other)?;
        let (policy, locks) = self.locks.hold_policy()?;
        let (file, endpoint) = self.inspect_edit(&prepared.relative, &locks)?;
        prepared.decision.recheck(|_| Ok::<_, io::Error>(endpoint_once(&endpoint))).map_err(denied)?;
        Ok(WorkspaceEditHold { file, _policy: policy, _policy_directory: directory })
    }

    pub fn prepare_copy(&self, relative: FolderRelativePath) -> io::Result<PreparedWorkspaceCopy> {
        let decision = self.locks.with_policy(|locks| {
            let (_, _, endpoint) = self.inspect_copy(&relative, locks)?;
            Prepared::prepare(Operation::CreateCopy(()), |_| Ok::<_, io::Error>(endpoint_once(&endpoint)))
                .map_err(denied)
        })?;
        Ok(PreparedWorkspaceCopy { relative, policy_directory: self.policy_directory.clone(), decision })
    }

    pub fn publish_copy(&self, prepared: PreparedWorkspaceCopy, bytes: &[u8]) -> io::Result<()> {
        self.commit_copy(prepared, |path| crate::native_storage::write_new_output(path, bytes))
    }

    /// The callback must use a no-clobber publisher.
    pub fn commit_copy<T>(
        &self, prepared: PreparedWorkspaceCopy, commit: impl FnOnce(&Path) -> io::Result<T>,
    ) -> io::Result<T> {
        self.check_policy_directory(&prepared.policy_directory)?;
        self.locks.with_policy(|locks| {
            let (_held, path, endpoint) = self.inspect_copy(&prepared.relative, locks)?;
            prepared.decision.recheck(|_| Ok::<_, io::Error>(endpoint_once(&endpoint))).map_err(denied)?;
            commit(&path)
        })
    }

    /// The callback must revalidate its previously bound file (identity and bytes)
    /// before atomically replacing it. The checked read handle would prevent that
    /// replacement, so only the validated ancestors and policy guard remain held.
    pub fn commit_existing<T>(
        &self, prepared: PreparedWorkspaceEdit, commit: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        self.check_policy_directory(&prepared.policy_directory)?;
        self.locks.with_policy(|locks| {
            let (file, endpoint) = self.inspect_edit(&prepared.relative, locks)?;
            prepared.decision.recheck(|_| Ok::<_, io::Error>(endpoint_once(&endpoint))).map_err(denied)?;
            let _held = file.release_file();
            commit()
        })
    }

    fn check_policy_directory(&self, expected: &Path) -> io::Result<()> {
        if self.policy_directory != expected {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "active workspace changed"));
        }
        Ok(())
    }

    fn inspect_edit(&self, relative: &FolderRelativePath, locks: &MutationLocks)
        -> io::Result<(OpenedWorkspaceFile, Endpoint<Binding>)> {
        let file = self.root.open_file(relative).map_err(io::Error::other)?;
        let mut scopes = file.directory().mutation_scopes().map_err(io::Error::other)?;
        scopes.insert(0, LinkedFileIdentity::read(file.file())?);
        let endpoint = endpoint(file.path(), true, scopes, locks);
        Ok((file, endpoint))
    }

    fn inspect_copy(&self, relative: &FolderRelativePath, locks: &MutationLocks)
        -> io::Result<(ResolvedWorkspaceDirectory, PathBuf, Endpoint<Binding>)> {
        let relative = relative.as_path();
        let (Some(parent), Some(name)) = (relative.parent(), relative.file_name()) else {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "copy destination requires a file name"));
        };
        let parent = FolderRelativePath::parse(parent).map_err(io::Error::other)?;
        let directory = self.root.resolve(&parent).map_err(io::Error::other)?;
        let path = directory.path().join(name);
        let exists = match std::fs::symlink_metadata(&path) {
            Ok(_) => true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(error),
        };
        let endpoint = endpoint(&path, exists, directory.mutation_scopes().map_err(io::Error::other)?, locks);
        Ok((directory, path, endpoint))
    }
}

fn endpoint(path: &Path, exists: bool, scopes: Vec<LinkedFileIdentity>, locks: &MutationLocks) -> Endpoint<Binding> {
    let protected_by = locks.protecting(scopes.iter().copied()).map(Binding::Lock);
    Endpoint { binding: Binding::Target(path.to_owned(), scopes), exists, protected_by }
}

fn endpoint_once(endpoint: &Endpoint<Binding>) -> Endpoint<Binding> {
    Endpoint { binding: endpoint.binding.clone(), exists: endpoint.exists, protected_by: endpoint.protected_by.clone() }
}

fn denied(error: crate::mutation_policy::Denial<Binding, io::Error>) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_owner_enforces_a_while_b_is_active_and_releases_detached_roots() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let a = scratch.path().join("A");
        let b = scratch.path().join("B");
        let profile = scratch.path().join("profile");
        for path in [&a, &b, &profile] { std::fs::create_dir(path)?; }
        let source = a.join("source.hwpx");
        std::fs::write(&source, b"original")?;
        let (root_a, _) = WorkspaceRoot::capture(&a).map_err(io::Error::other)?;
        let (root_b, _) = WorkspaceRoot::capture(&b).map_err(io::Error::other)?;
        let id_a: WorkspaceId = serde_json::from_str("1")?;
        let id_b: WorkspaceId = serde_json::from_str("2")?;
        let connected = [(id_b, &root_b), (id_a, &root_a)];
        WorkspaceMutations::for_workspace(&root_a, &profile, id_a)?
            .protect_directory(&FolderRelativePath::root(), true)?;
        for (name, copy) in [("source.hwpx", false), ("copy.hwpx", true)] {
            let candidate = root_a.directory().join(name);
            let (owner, root, relative) = save_owner(&candidate, connected)?.unwrap();
            assert_eq!(owner.get(), id_a.get());
            let policy = WorkspaceMutations::for_workspace(root, &profile, owner)?;
            if copy {
                assert!(policy.prepare_copy(relative).is_err());
            } else {
                assert!(policy.prepare_edit(relative).is_err());
            }
        }
        let allowed = root_b.directory().join("copy.hwpx");
        let (owner, root, relative) = save_owner(&allowed, connected)?.unwrap();
        let policy = WorkspaceMutations::for_workspace(root, &profile, owner)?;
        policy.publish_copy(policy.prepare_copy(relative)?, b"allowed")?;
        assert_eq!(std::fs::read(allowed)?, b"allowed");
        assert_eq!(std::fs::read(&source)?, b"original");
        assert!(!a.join("copy.hwpx").exists());
        // Detaching A removes its route. The stored ID lock survives reattachment.
        let canonical_source = source.canonicalize()?;
        assert!(save_owner(&canonical_source, [(id_b, &root_b)])?.is_none());
        let (owner, root, relative) = save_owner(&canonical_source, connected)?.unwrap();
        assert!(WorkspaceMutations::for_workspace(root, &profile, owner)?.prepare_edit(relative).is_err());
        Ok(())
    }

    #[test]
    fn existing_save_replaces_file_only_when_policy_still_allows_it() -> io::Result<()> {
        let root_dir = tempfile::tempdir()?;
        let profile = tempfile::tempdir()?;
        let source = root_dir.path().join("existing.hwpx");
        std::fs::write(&source, b"synthetic original")?;
        let (root, _) = WorkspaceRoot::capture(root_dir.path()).map_err(io::Error::other)?;
        let save = WorkspaceMutations::new(&root, profile.path().to_owned())?;
        let relative = FolderRelativePath::parse(Path::new("existing.hwpx")).map_err(io::Error::other)?;
        let mut document = crate::native_storage::DocumentFile::open(source.clone())?;
        let pending = save.prepare_edit(relative.clone())?;
        save.protect_directory(&FolderRelativePath::root(), true)?;
        assert!(save.commit_existing(pending, || document.write(b"blocked")).is_err());
        assert_eq!(std::fs::read(&source)?, b"synthetic original");
        save.protect_directory(&FolderRelativePath::root(), false)?;
        let pending = save.prepare_edit(relative.clone())?;
        save.apply_edit(save.prepare_edit(relative)?, |_| {
            assert!(document.write(b"cannot replace held file").is_err());
            Ok(())
        })?;
        save.commit_existing(pending, || document.write(b"allowed atomic replacement"))?;
        assert_eq!(std::fs::read(&source)?, b"allowed atomic replacement");
        Ok(())
    }

    #[test]
    fn profile_root_lock_reopens_and_is_isolated_by_workspace() -> io::Result<()> {
        let profile = tempfile::tempdir()?;
        let folder = tempfile::tempdir()?;
        let (root, _) = WorkspaceRoot::capture(folder.path()).map_err(io::Error::other)?;
        let one: WorkspaceId = serde_json::from_str("1")?;
        let two: WorkspaceId = serde_json::from_str("2")?;
        let root_path = FolderRelativePath::root();
        let first = || WorkspaceMutations::for_workspace(&root, profile.path(), one);
        first()?.protect_directory(&root_path, true)?;
        assert!(first()?.directory_is_protected(&root_path)?);
        assert!(!WorkspaceMutations::for_workspace(&root, profile.path(), two)?
            .directory_is_protected(&root_path)?);
        first()?.protect_directory(&root_path, false)?;
        assert!(!first()?.directory_is_protected(&root_path)?);
        let state = profile.path().join("mutation-locks-1/mutation-locks.json");
        std::fs::write(state, b"{")?;
        assert!(first()?.directory_is_protected(&root_path).is_err());
        Ok(())
    }

    #[test]
    fn late_ancestor_lock_blocks_edit_and_copy_after_reopen() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let root_path = scratch.path().join("root");
        let policy = scratch.path().join("policy");
        std::fs::create_dir(&policy)?;
        std::fs::create_dir_all(root_path.join("protected/nested"))?;
        let source = root_path.join("protected/nested/source.hwpx");
        std::fs::write(&source, b"synthetic")?;
        let (root, _) = WorkspaceRoot::capture(&root_path).map_err(io::Error::other)?;
        let relative = |name: &str| FolderRelativePath::parse(Path::new(name)).map_err(io::Error::other);
        let service = WorkspaceMutations::new(&root, policy.clone())?;
        let edit = service.prepare_edit(relative("protected/nested/source.hwpx")?)?;
        let blocked = service.prepare_copy(relative("protected/nested/copy.hwpx")?)?;
        service.protect_directory(&relative("protected")?, true)?;
        let reopened = WorkspaceMutations::new(&root, policy)?;
        assert!(reopened.apply_edit(edit, |_| -> io::Result<()> { panic!("stale edit applied") }).is_err());
        assert!(reopened.publish_copy(blocked, b"copy").is_err());
        assert!(!root_path.join("protected/nested/copy.hwpx").exists());
        let copy = reopened.prepare_copy(relative("allowed.hwpx")?)?;
        reopened.publish_copy(copy, b"copy")?;
        assert_eq!(std::fs::read(root_path.join("allowed.hwpx"))?, b"copy");
        assert_eq!(std::fs::read(&source)?, b"synthetic");
        reopened.protect_directory(&relative("protected")?, false)?;
        let edit = reopened.prepare_edit(relative("protected/nested/source.hwpx")?)?;
        reopened.protect_file(&relative("protected/nested/source.hwpx")?, true)?;
        assert!(reopened.apply_edit(edit, |_| -> io::Result<()> { panic!("file lock bypassed") }).is_err());
        reopened.protect_file(&relative("protected/nested/source.hwpx")?, false)?;
        let edit = reopened.prepare_edit(relative("protected/nested/source.hwpx")?)?;
        reopened.apply_edit(edit, |file| {
            assert_eq!(file.file().metadata()?.len(), 9);
            Ok(())
        })
    }
}

#[path = "item_protection.rs"]
mod item_protection;
pub use item_protection::{SelectedWorkTreeItem, WorkTreeItemKind, WorkTreeProtection};

#[path = "document_rename.rs"]
mod document_rename;
pub use document_rename::{PreparedDocumentMove, PreparedDocumentRename};
