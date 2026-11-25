//! Workspace mutation locks stored separately from workspace state.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::workspaces::LinkedFileIdentity;

const MAX_BYTES: u64 = 1024 * 1024;

pub struct MutationLockStore {
    directory: PathBuf,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MutationLocks {
    version: u8,
    protected: Vec<LinkedFileIdentity>,
}

impl MutationLocks {
    /// The endpoint and its ancestors must be validated by the caller's file boundary.
    pub fn protecting(&self, scopes: impl IntoIterator<Item = LinkedFileIdentity>) -> Option<LinkedFileIdentity> {
        scopes.into_iter().find(|scope| self.protected.contains(scope))
    }
}

impl MutationLockStore {
    /// Use the existing private store directory for one workspace.
    pub fn new(directory: PathBuf) -> io::Result<Self> {
        if !directory.is_absolute() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "workspace store directory must be absolute"));
        }
        Ok(Self { directory })
    }

    /// Keep this read guard through the mutation, alongside the existing
    /// file guards. The callback must not reenter this store.
    pub fn with_policy<T>(&self, inspect: impl FnOnce(&MutationLocks) -> io::Result<T>) -> io::Result<T> {
        let (_guard, locks) = self.hold_policy()?;
        inspect(&locks)
    }

    pub(crate) fn hold_policy(&self) -> io::Result<(File, MutationLocks)> {
        let guard = self.guard()?;
        guard.lock_shared()?;
        Ok((guard, self.load()?))
    }

    /// Store the identity from an already validated file or directory handle.
    pub fn set_protected(&self, target: &File, protect: bool) -> io::Result<()> {
        let identity = LinkedFileIdentity::read(target)?;
        let guard = self.guard()?;
        guard.lock()?;
        let mut locks = self.load()?;
        let existing = locks.protected.iter().position(|entry| *entry == identity);
        match (protect, existing) {
            (true, None) => locks.protected.push(identity),
            (false, Some(index)) => { locks.protected.swap_remove(index); }
            _ => return Ok(()),
        }
        self.publish(&locks)
    }

    fn path(&self) -> PathBuf {
        self.directory.join("mutation-locks.json")
    }

    fn guard(&self) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(self.directory.join("mutation-locks.guard"))
    }

    pub(crate) fn load(&self) -> io::Result<MutationLocks> {
        let file = match File::open(self.path()) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound =>
                return Ok(MutationLocks { version: 1, protected: Vec::new() }),
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        check_size(bytes.len())?;
        let locks: MutationLocks = serde_json::from_slice(&bytes)?;
        if locks.version != 1 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported mutation lock version"));
        }
        Ok(locks)
    }

    fn publish(&self, locks: &MutationLocks) -> io::Result<()> {
        let bytes = serde_json::to_vec(locks)?;
        check_size(bytes.len())?;
        publish(&self.directory, &self.path(), &bytes)
    }
}

fn check_size(size: usize) -> io::Result<()> {
    if size as u64 > MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "mutation lock file exceeds size limit"));
    }
    Ok(())
}

fn publish(directory: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    staged.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn reopens_file_and_ancestor_locks_using_windows_identities() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = tempfile::tempdir()?;
        let parent = OpenOptions::new().read(true).custom_flags(0x0200_0000).open(folder.path())?;
        let name = folder.path().join("file.hwpx");
        let document = File::create(&name)?;
        let leaf = LinkedFileIdentity::read(&document)?;
        let ancestor = LinkedFileIdentity::read(&parent)?;
        let store = || MutationLockStore::new(root.path().to_owned());
        store()?.set_protected(&document, true)?;
        store()?.set_protected(&parent, true)?;
        assert_eq!(store()?.with_policy(|locks| Ok(locks.protecting([leaf, ancestor])))?, Some(leaf));
        store()?.set_protected(&document, false)?;
        assert_eq!(store()?.with_policy(|locks| Ok(locks.protecting([leaf, ancestor])))?, Some(ancestor));
        Ok(())
    }

    #[test]
    fn failed_publication_preserves_previous_policy_and_invalid_data_denies() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let first = tempfile::tempfile()?;
        let second = tempfile::tempfile()?;
        let store = MutationLockStore::new(root.path().to_owned())?;
        store.set_protected(&first, true)?;
        let before = std::fs::read(store.path())?;
        let deny_replacement = OpenOptions::new().read(true).share_mode(1).open(store.path())?;
        assert!(store.set_protected(&second, true).is_err());
        drop(deny_replacement);
        assert_eq!(std::fs::read(store.path())?, before);
        std::fs::write(store.path(), b"{")?;
        assert!(store.with_policy(|_| panic!("invalid state must never allow a write")).map(|_: ()| ()).is_err());
        Ok(())
    }
}
