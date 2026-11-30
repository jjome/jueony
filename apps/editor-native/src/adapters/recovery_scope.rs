//! R05: pins one original file to a single recovery store and writer generation.
//!
//! Before a plain original is saved as a password-protected file, every plain draft of it must be
//! where the conversion can see it, and every writer that could still add one must be stoppable.
//! Auto recovery picks its store per window from the workspace that was active at start-up, so two
//! windows, or a later process, can write drafts of the same file into different stores. A pin
//! records under the profile's recovery root which store may hold drafts of one file identity and
//! which writer generation may publish there:
//!
//! - pinning the same file to another store is refused, so a new process cannot move the scope;
//! - a writer publishes only inside `publish_if_current`, under a shared lock, while the pin still
//!   names its store and generation;
//! - `retire_writers` advances the generation under the exclusive lock, so every writer that holds
//!   the old generation is refused from then on;
//! - `foreign_drafts` counts drafts in the other stores under the root. A draft records no file
//!   identity that a survey could compare, so any of them blocks a conversion.
//!
//! A pin never deletes a draft and never grants a write to the original.

use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const PIN_DIRECTORY: &str = ".scope-pins";
const LOCK_NAME: &str = ".lock";
const PIN_SUFFIX: &str = ".pin";
const SIGNATURE: &[u8; 8] = b"JUEONYSP";
const SCHEMA: u8 = 1;
const WORKSPACE_PREFIX: &str = "workspace-";
const MAX_PIN: u64 = 1024;

/// The identity of an original file on its volume, without its content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryScopeKey(pub(crate) [u8; 32]);

/// Why a pin was not created, kept or used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryScopeError {
    /// The store is neither the recovery root nor a workspace store directly under it.
    InvalidStore,
    /// The file is already pinned to another store.
    Moved,
    /// A newer writer generation was pinned after this one.
    Retired,
    /// The pin record could not be verified.
    Corrupt,
    /// The writer generation cannot advance any further.
    Exhausted,
    /// A recovery store under the root could not be listed.
    Survey,
    /// Drafts remain that a protected conversion cannot attribute to another file.
    DraftsRemain(usize),
    /// A file operation failed.
    File(io::ErrorKind),
}

impl std::fmt::Display for RecoveryScopeError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            Self::InvalidStore => "이 위치는 자동 복구 저장소가 아닙니다.",
            Self::Moved => "이 원본의 자동 복구 저장소가 다른 업무로 고정되어 있습니다.",
            Self::Retired => "이 원본의 자동 복구 저장이 새 세대로 넘어가 이전 저장을 멈췄습니다.",
            Self::Corrupt => "자동 복구 저장소 고정 기록을 확인할 수 없습니다.",
            Self::Exhausted => "자동 복구 저장 세대를 더 늘릴 수 없습니다.",
            Self::Survey => "다른 자동 복구 저장소를 확인할 수 없습니다.",
            Self::DraftsRemain(_) => "이 원본의 평문 자동 복구본이 남아 있을 수 있어 암호 원본으로 바꿀 수 없습니다.",
            Self::File(_) => "자동 복구 저장소 고정 기록에 접근할 수 없습니다.",
        })
    }
}

impl std::error::Error for RecoveryScopeError {}

/// The single store and writer generation pinned for one original file.
#[derive(Debug)]
pub struct RecoveryScopePin {
    root: PathBuf,
    key: RecoveryScopeKey,
    store: String,
    generation: u64,
}

impl RecoveryScopePin {
    /// Pins `store` for the file, or returns the existing pin when it already names `store`.
    /// `store` is the recovery root itself or a `workspace-{id}` directory directly under it.
    pub fn pin(root: &Path, store: &Path, key: RecoveryScopeKey) -> Result<Self, RecoveryScopeError> {
        let root = root.canonicalize().map_err(file_error)?;
        let store = store_name(&root, store)?;
        let directory = root.join(PIN_DIRECTORY);
        fs::create_dir_all(&directory).map_err(file_error)?;
        let gate = open_gate(&directory)?;
        gate.lock().map_err(file_error)?;
        let path = pin_path(&directory, key);
        let generation = match read_pin(&path, key)? {
            Some((pinned, generation)) if pinned == store => generation,
            Some(_) => return Err(RecoveryScopeError::Moved),
            None => {
                write_pin(&directory, &path, key, &store, 1)?;
                1
            }
        };
        Ok(Self { root, key, store, generation })
    }

    /// The directory of the pinned recovery store.
    pub fn store(&self) -> PathBuf {
        if self.store.is_empty() { self.root.clone() } else { self.root.join(&self.store) }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Runs one draft publication while the pin still names this store and generation.
    /// A retired or moved pin refuses without running `publish`.
    pub fn publish_if_current<R>(&self, publish: impl FnOnce() -> R) -> Result<R, RecoveryScopeError> {
        let directory = self.root.join(PIN_DIRECTORY);
        let gate = open_gate(&directory)?;
        gate.lock_shared().map_err(file_error)?;
        self.check_current(&directory)?;
        Ok(publish())
    }

    /// Advances the writer generation, so every writer holding an older generation is refused.
    /// Only the holder of the current generation can advance it.
    pub fn retire_writers(&mut self) -> Result<u64, RecoveryScopeError> {
        let directory = self.root.join(PIN_DIRECTORY);
        let gate = open_gate(&directory)?;
        gate.lock().map_err(file_error)?;
        self.check_current(&directory)?;
        let next = self.generation.checked_add(1).ok_or(RecoveryScopeError::Exhausted)?;
        write_pin(&directory, &pin_path(&directory, self.key), self.key, &self.store, next)?;
        self.generation = next;
        Ok(next)
    }

    /// Counts drafts in every recovery store under the root except the pinned one.
    pub fn foreign_drafts(&self) -> Result<usize, RecoveryScopeError> {
        let mut drafts = 0;
        for store in stores(&self.root)? {
            if store == self.store {
                continue;
            }
            let directory = if store.is_empty() { self.root.clone() } else { self.root.join(&store) };
            let entries = crate::recovery_store::RecoveryStore::open(&directory)
                .and_then(|store| store.entries())
                .map_err(|_| RecoveryScopeError::Survey)?;
            drafts += entries.len();
        }
        Ok(drafts)
    }

    /// Whether a protected conversion of the pinned original may start: this pin is current and
    /// no store under the root holds a draft. Drafts record no file identity, so a draft of any
    /// file, in the pinned store or elsewhere, could be a plain copy of this original and blocks it.
    /// Call it after `retire_writers`, so no writer holding the old generation can add one later.
    pub fn check_protected_conversion(&self) -> Result<(), RecoveryScopeError> {
        let directory = self.root.join(PIN_DIRECTORY);
        let gate = open_gate(&directory)?;
        gate.lock().map_err(file_error)?;
        self.check_current(&directory)?;
        let pinned = crate::recovery_store::RecoveryStore::open(&self.store())
            .and_then(|store| store.entries())
            .map_err(|_| RecoveryScopeError::Survey)?
            .len();
        match pinned + self.foreign_drafts()? {
            0 => Ok(()),
            drafts => Err(RecoveryScopeError::DraftsRemain(drafts)),
        }
    }

    fn check_current(&self, directory: &Path) -> Result<(), RecoveryScopeError> {
        match read_pin(&pin_path(directory, self.key), self.key)? {
            Some((store, generation)) if store == self.store && generation == self.generation => Ok(()),
            Some((store, _)) if store == self.store => Err(RecoveryScopeError::Retired),
            Some(_) => Err(RecoveryScopeError::Moved),
            None => Err(RecoveryScopeError::Corrupt),
        }
    }
}

fn file_error(error: io::Error) -> RecoveryScopeError {
    RecoveryScopeError::File(error.kind())
}

fn open_gate(directory: &Path) -> Result<File, RecoveryScopeError> {
    OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .open(directory.join(LOCK_NAME)).map_err(file_error)
}

fn store_name(root: &Path, store: &Path) -> Result<String, RecoveryScopeError> {
    let store = store.canonicalize().map_err(|_| RecoveryScopeError::InvalidStore)?;
    if store == root {
        return Ok(String::new());
    }
    let name = store.file_name().and_then(|name| name.to_str()).ok_or(RecoveryScopeError::InvalidStore)?;
    if store.parent() != Some(root) || !is_workspace_store(name) {
        return Err(RecoveryScopeError::InvalidStore);
    }
    Ok(name.to_owned())
}

fn is_workspace_store(name: &str) -> bool {
    name.strip_prefix(WORKSPACE_PREFIX)
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) && id.parse::<u64>().is_ok())
}

fn stores(root: &Path) -> Result<Vec<String>, RecoveryScopeError> {
    let mut stores = vec![String::new()];
    for entry in fs::read_dir(root).map_err(|_| RecoveryScopeError::Survey)? {
        let entry = entry.map_err(|_| RecoveryScopeError::Survey)?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        if is_workspace_store(&name) && entry.file_type().map_err(|_| RecoveryScopeError::Survey)?.is_dir() {
            stores.push(name);
        }
    }
    Ok(stores)
}

fn pin_path(directory: &Path, key: RecoveryScopeKey) -> PathBuf {
    let mut name = String::with_capacity(64 + PIN_SUFFIX.len());
    for byte in key.0 {
        name.push_str(&format!("{byte:02x}"));
    }
    name.push_str(PIN_SUFFIX);
    directory.join(name)
}

fn encode_pin(key: RecoveryScopeKey, store: &str, generation: u64) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + 1 + 32 + 8 + 2 + store.len() + 32);
    bytes.extend_from_slice(SIGNATURE);
    bytes.push(SCHEMA);
    bytes.extend_from_slice(&key.0);
    bytes.extend_from_slice(&generation.to_le_bytes());
    bytes.extend_from_slice(&(store.len() as u16).to_le_bytes());
    bytes.extend_from_slice(store.as_bytes());
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    bytes.extend_from_slice(&digest);
    bytes
}

fn read_pin(path: &Path, key: RecoveryScopeKey) -> Result<Option<(String, u64)>, RecoveryScopeError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(file_error(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_PIN + 1).read_to_end(&mut bytes).map_err(file_error)?;
    let corrupt = RecoveryScopeError::Corrupt;
    let body = bytes.len().checked_sub(32).ok_or(corrupt)?;
    if bytes.len() as u64 > MAX_PIN || body < 8 + 1 + 32 + 8 + 2
        || bytes[..8] != *SIGNATURE || bytes[8] != SCHEMA || bytes[9..41] != key.0
        || <[u8; 32]>::from(Sha256::digest(&bytes[..body])) != bytes[body..]
    {
        return Err(corrupt);
    }
    let generation = u64::from_le_bytes(bytes[41..49].try_into().map_err(|_| corrupt)?);
    let length = u16::from_le_bytes(bytes[49..51].try_into().map_err(|_| corrupt)?) as usize;
    if 51 + length != body || generation == 0 {
        return Err(corrupt);
    }
    let store = std::str::from_utf8(&bytes[51..body]).map_err(|_| corrupt)?;
    if !store.is_empty() && !is_workspace_store(store) {
        return Err(corrupt);
    }
    Ok(Some((store.to_owned(), generation)))
}

fn write_pin(
    directory: &Path, path: &Path, key: RecoveryScopeKey, store: &str, generation: u64,
) -> Result<(), RecoveryScopeError> {
    let mut stage = tempfile::Builder::new().prefix(".stage-").tempfile_in(directory).map_err(file_error)?;
    stage.write_all(&encode_pin(key, store, generation)).map_err(file_error)?;
    stage.as_file().sync_all().map_err(file_error)?;
    stage.persist(path).map_err(|error| file_error(error.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(tag: u8) -> RecoveryScopeKey {
        RecoveryScopeKey([tag; 32])
    }

    fn root_with_workspace() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("NativeRecovery");
        let workspace = root.join("workspace-7");
        fs::create_dir_all(&workspace).unwrap();
        (scratch, root, workspace)
    }

    #[test]
    fn a_file_stays_pinned_to_one_store_across_pins() {
        let (scratch, root, workspace) = root_with_workspace();
        let first = RecoveryScopePin::pin(&root, &workspace, key(1)).unwrap();
        assert_eq!(first.generation(), 1);
        assert_eq!(first.store(), workspace.canonicalize().unwrap());
        let again = RecoveryScopePin::pin(&root, &workspace, key(1)).unwrap();
        assert_eq!(again.generation(), 1);
        assert_eq!(RecoveryScopePin::pin(&root, &root, key(1)).unwrap_err(), RecoveryScopeError::Moved);
        // Another file is free to use the root store.
        assert_eq!(RecoveryScopePin::pin(&root, &root, key(2)).unwrap().store(), root.canonicalize().unwrap());
        let outside = scratch.path().join("elsewhere");
        fs::create_dir(&outside).unwrap();
        assert_eq!(RecoveryScopePin::pin(&root, &outside, key(3)).unwrap_err(), RecoveryScopeError::InvalidStore);
        let nested = workspace.join("workspace-8");
        fs::create_dir(&nested).unwrap();
        assert_eq!(RecoveryScopePin::pin(&root, &nested, key(3)).unwrap_err(), RecoveryScopeError::InvalidStore);
    }

    #[test]
    fn retiring_writers_refuses_every_holder_of_the_old_generation() {
        let (_scratch, root, workspace) = root_with_workspace();
        let writer = RecoveryScopePin::pin(&root, &workspace, key(1)).unwrap();
        assert_eq!(writer.publish_if_current(|| 5), Ok(5));
        let mut conversion = RecoveryScopePin::pin(&root, &workspace, key(1)).unwrap();
        assert_eq!(conversion.retire_writers(), Ok(2));
        let ran = std::cell::Cell::new(false);
        assert_eq!(writer.publish_if_current(|| ran.set(true)), Err(RecoveryScopeError::Retired));
        assert!(!ran.get());
        let mut stale = writer;
        assert_eq!(stale.retire_writers(), Err(RecoveryScopeError::Retired));
        assert_eq!(conversion.publish_if_current(|| 6), Ok(6));
        assert_eq!(RecoveryScopePin::pin(&root, &workspace, key(1)).unwrap().generation(), 2);
    }

    #[test]
    fn a_changed_pin_record_is_refused_as_corrupt() {
        let (_scratch, root, workspace) = root_with_workspace();
        let pin = RecoveryScopePin::pin(&root, &workspace, key(4)).unwrap();
        let path = pin_path(&root.canonicalize().unwrap().join(PIN_DIRECTORY), key(4));
        let mut bytes = fs::read(&path).unwrap();
        bytes[41] ^= 1;
        fs::write(&path, &bytes).unwrap();
        assert_eq!(pin.publish_if_current(|| ()), Err(RecoveryScopeError::Corrupt));
        assert_eq!(RecoveryScopePin::pin(&root, &workspace, key(4)).unwrap_err(), RecoveryScopeError::Corrupt);
    }

    #[test]
    fn drafts_in_other_stores_are_counted_and_the_pinned_store_is_not() {
        use crate::{DocumentFormat, DraftRecovery, DraftSnapshot};
        let (_scratch, root, workspace) = root_with_workspace();
        let mut editor = crate::open();
        let version = editor.create_document().unwrap();
        let snapshot = DraftSnapshot::capture(&editor, version, DocumentFormat::Hwpx).unwrap();
        DraftRecovery::open(&workspace).unwrap().publish(None, &snapshot).unwrap();
        DraftRecovery::open(&workspace).unwrap().publish(None, &snapshot).unwrap();
        let in_workspace = RecoveryScopePin::pin(&root, &workspace, key(5)).unwrap();
        assert_eq!(in_workspace.foreign_drafts(), Ok(0));
        let in_root = RecoveryScopePin::pin(&root, &root, key(6)).unwrap();
        assert_eq!(in_root.foreign_drafts(), Ok(2));
        DraftRecovery::open(&root).unwrap().publish(None, &snapshot).unwrap();
        assert_eq!(in_workspace.foreign_drafts(), Ok(1));
    }

    #[test]
    fn a_protected_conversion_needs_the_current_pin_and_no_draft_anywhere() {
        use crate::{DocumentFormat, DraftRecovery, DraftSnapshot};
        let (_scratch, root, workspace) = root_with_workspace();
        let writer = RecoveryScopePin::pin(&root, &workspace, key(7)).unwrap();
        let mut conversion = RecoveryScopePin::pin(&root, &workspace, key(7)).unwrap();
        conversion.retire_writers().unwrap();
        assert_eq!(conversion.check_protected_conversion(), Ok(()));
        assert_eq!(writer.check_protected_conversion(), Err(RecoveryScopeError::Retired));

        let mut editor = crate::open();
        let version = editor.create_document().unwrap();
        let snapshot = DraftSnapshot::capture(&editor, version, DocumentFormat::Hwp).unwrap();
        let id = DraftRecovery::open(&workspace).unwrap().publish(None, &snapshot).unwrap();
        assert_eq!(conversion.check_protected_conversion(), Err(RecoveryScopeError::DraftsRemain(1)));
        DraftRecovery::open(&root).unwrap().publish(None, &snapshot).unwrap();
        assert_eq!(conversion.check_protected_conversion(), Err(RecoveryScopeError::DraftsRemain(2)));
        assert!(DraftRecovery::open(&workspace).unwrap().discard(&id).unwrap());
        assert_eq!(conversion.check_protected_conversion(), Err(RecoveryScopeError::DraftsRemain(1)));
    }

    #[cfg(windows)]
    #[test]
    fn the_scope_key_follows_the_bound_file_identity_in_both_formats() {
        use crate::{DocumentFormat, FileError};
        let scratch = tempfile::tempdir().unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let first_path = scratch.path().join(format!("first.{extension}"));
            let second_path = scratch.path().join(format!("second.{extension}"));
            let mut editor = crate::open();
            let first = editor.create_document().unwrap();
            assert_eq!(editor.recovery_scope_key(first), Err(FileError::NoFileBinding));
            editor.save_new_file(first, first_path.clone()).unwrap();
            let second = editor.create_document().unwrap();
            editor.save_new_file(second, second_path.clone()).unwrap();
            let key = editor.recovery_scope_key(first).unwrap();
            assert_eq!(editor.recovery_scope_key(first), Ok(key), "{format:?}");
            assert_ne!(editor.recovery_scope_key(second).unwrap(), key);

            // The same bytes under a new file identity are not the bound original.
            let bytes = fs::read(&first_path).unwrap();
            fs::rename(&first_path, scratch.path().join(format!("moved.{extension}"))).unwrap();
            fs::write(&first_path, &bytes).unwrap();
            assert_eq!(editor.recovery_scope_key(first), Err(FileError::ExternalChange));
        }
    }
}
