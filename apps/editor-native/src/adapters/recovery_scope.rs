//! R05: pins one original file to a single recovery store and writer generation, and carries
//! its conversion to a password-protected original through a record that survives a restart.
//!
//! Before a plain original is saved as a password-protected file, every plain draft of it must be
//! where the conversion can see it, and every writer that could still add one must be stoppable.
//! Auto recovery picks its store per window from the workspace that was active at start-up, so two
//! windows, or a later process, can write drafts of the same file into different stores. A pin
//! records under the profile's recovery root which store may hold drafts of one file identity,
//! which writer generation may publish there and where its conversion stands:
//!
//! - pinning the same file to another store is refused, so a new process cannot move the scope;
//! - a writer publishes only inside `publish_if_current`, under a shared lock, while the pin still
//!   names its store and generation and no conversion is in progress or done;
//! - `begin_conversion` advances the generation under the exclusive lock and records the original
//!   path, so every writer is refused until the conversion is finished or abandoned;
//! - `conversion_survey` finds the plain drafts of this original from the identity that schema 6
//!   drafts record. A draft whose identity is unknown, or a draft of this original outside the
//!   pinned store, blocks the conversion;
//! - `resume_protected_conversions` settles a conversion that a crash interrupted, from the
//!   original's identity and bytes on disk. The atomic replacement gives the published original a
//!   new file identity, so the conversion records the SHA-256 of the protected bytes before it
//!   publishes them (`expect_published`), and those exact bytes at the original path also name it;
//! - `begin_conversion` also holds a per-file lock until the conversion is finished or abandoned, so
//!   neither a restart in another process nor the user can settle or discard a conversion that is
//!   still running;
//! - `discard_unresolved_conversion` lets the user give up on a conversion that cannot be settled
//!   because its original cannot be identified. The record becomes `Abandoned`: it is no longer
//!   settled or reported at start-up, the original and every draft stay as they were, and writers
//!   of that file stay refused.
//!
//! A pin never grants a write to the original.

use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::recovery_store::{RecoveryId, RecoveryStore};

const PIN_DIRECTORY: &str = ".scope-pins";
const LOCK_NAME: &str = ".lock";
const PIN_SUFFIX: &str = ".pin";
const SIGNATURE: &[u8; 8] = b"JUEONYSP";
const STORE_SCHEMA: u8 = 1;
const PHASE_SCHEMA: u8 = 2;
/// A phase record that also carries the SHA-256 of the protected bytes a conversion publishes.
const PUBLISHED_SCHEMA: u8 = 3;
const WORKSPACE_PREFIX: &str = "workspace-";
const MAX_PIN: u64 = 64 * 1024;
const MAX_ORIGINAL: usize = 32 * 1024;

/// The identity of an original file on its volume, without its content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryScopeKey(pub(crate) [u8; 32]);

/// Where the protected conversion of a pinned original stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryScopePhase {
    /// Plain drafts may be published.
    Open,
    /// The protected original is being published. No writer may publish.
    Converting,
    /// The original is protected and its plain drafts were removed. No writer may publish.
    Protected,
    /// The user discarded a conversion whose original could not be identified. Its drafts and the
    /// original were left as they were. No writer may publish; a new conversion may begin.
    Abandoned,
}

/// Why a pin was not created, kept or used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryScopeError {
    /// The store is neither the recovery root nor a workspace store directly under it.
    InvalidStore,
    /// The file is already pinned to another store.
    Moved,
    /// A newer writer generation was pinned after this one.
    Retired,
    /// A protected conversion of this original is in progress.
    Converting,
    /// This original was converted to a protected file.
    Protected,
    /// The user discarded an interrupted conversion of this original, so its plain drafts stay refused.
    Abandoned,
    /// The pin is not in the conversion step the call needs.
    NotConverting,
    /// The pin record could not be verified.
    Corrupt,
    /// The writer generation cannot advance any further.
    Exhausted,
    /// A recovery store under the root could not be listed.
    Survey,
    /// Drafts remain that a protected conversion cannot remove or attribute to another file.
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
            Self::Converting => "이 원본을 암호 원본으로 바꾸는 중이라 자동 복구본을 저장하지 않습니다.",
            Self::Protected => "이 원본은 암호 원본으로 바뀌어 평문 자동 복구본을 저장하지 않습니다.",
            Self::Abandoned => "이 원본의 중단된 암호 전환 기록을 버려 평문 자동 복구본을 저장하지 않습니다.",
            Self::NotConverting => "이 원본의 암호 전환 기록이 예상한 단계에 있지 않습니다.",
            Self::Corrupt => "자동 복구 저장소 고정 기록을 확인할 수 없습니다.",
            Self::Exhausted => "자동 복구 저장 세대를 더 늘릴 수 없습니다.",
            Self::Survey => "자동 복구 저장소를 확인할 수 없습니다.",
            Self::DraftsRemain(_) => "이 원본의 평문 자동 복구본이 남아 있을 수 있어 암호 원본으로 바꿀 수 없습니다.",
            Self::File(_) => "자동 복구 저장소 고정 기록에 접근할 수 없습니다.",
        })
    }
}

impl std::error::Error for RecoveryScopeError {}

/// One verified pin record.
#[derive(Clone, Debug, Eq, PartialEq)]
struct PinRecord {
    store: String,
    generation: u64,
    phase: RecoveryScopePhase,
    original: Option<PathBuf>,
    /// The SHA-256 of the protected bytes the conversion is publishing to `original`.
    published: Option<[u8; 32]>,
}

/// The single store and writer generation pinned for one original file.
#[derive(Debug)]
pub struct RecoveryScopePin {
    root: PathBuf,
    key: RecoveryScopeKey,
    record: PinRecord,
    /// The per-file lock held while this pin runs, settles or discards a conversion.
    live: Option<File>,
}

impl RecoveryScopePin {
    /// Pins `store` for the file, or returns the existing pin when it already names `store`.
    /// `store` is the recovery root itself or a `workspace-{id}` directory directly under it.
    /// A pin in a conversion step is returned as it is; its writers are refused.
    pub fn pin(root: &Path, store: &Path, key: RecoveryScopeKey) -> Result<Self, RecoveryScopeError> {
        let root = root.canonicalize().map_err(file_error)?;
        let store = store_name(&root, store)?;
        let directory = root.join(PIN_DIRECTORY);
        fs::create_dir_all(&directory).map_err(file_error)?;
        let gate = open_gate(&directory)?;
        gate.lock().map_err(file_error)?;
        let path = pin_path(&directory, key);
        let record = match read_pin(&path, key)? {
            Some(record) if record.store == store => record,
            Some(_) => return Err(RecoveryScopeError::Moved),
            None => {
                let record = PinRecord {
                    store, generation: 1, phase: RecoveryScopePhase::Open, original: None, published: None,
                };
                write_pin(&directory, &path, key, &record)?;
                record
            }
        };
        Ok(Self { root, key, record, live: None })
    }

    pub fn key(&self) -> RecoveryScopeKey {
        self.key
    }

    /// The directory of the pinned recovery store.
    pub fn store(&self) -> PathBuf {
        if self.record.store.is_empty() { self.root.clone() } else { self.root.join(&self.record.store) }
    }

    pub fn generation(&self) -> u64 {
        self.record.generation
    }

    pub fn phase(&self) -> RecoveryScopePhase {
        self.record.phase
    }

    /// The original path recorded when the conversion began.
    pub fn original(&self) -> Option<&Path> {
        self.record.original.as_deref()
    }

    /// Runs one draft publication while the pin still names this store and generation and no
    /// conversion has begun. Otherwise refuses without running `publish`.
    pub fn publish_if_current<R>(&self, publish: impl FnOnce() -> R) -> Result<R, RecoveryScopeError> {
        let directory = self.root.join(PIN_DIRECTORY);
        let gate = open_gate(&directory)?;
        gate.lock_shared().map_err(file_error)?;
        let current = self.current(&directory)?;
        match current.phase {
            RecoveryScopePhase::Open => Ok(publish()),
            RecoveryScopePhase::Converting => Err(RecoveryScopeError::Converting),
            RecoveryScopePhase::Protected => Err(RecoveryScopeError::Protected),
            RecoveryScopePhase::Abandoned => Err(RecoveryScopeError::Abandoned),
        }
    }

    /// Advances the writer generation, so every writer holding an older generation is refused.
    /// Only the holder of the current generation can advance it.
    pub fn retire_writers(&mut self) -> Result<u64, RecoveryScopeError> {
        self.transition(|record| {
            record.generation = record.generation.checked_add(1).ok_or(RecoveryScopeError::Exhausted)?;
            Ok(())
        })?;
        Ok(self.record.generation)
    }

    /// Starts a protected conversion of `original`: advances the generation and refuses every
    /// writer until `finish_conversion` or `abort_conversion`. This pin holds the file's
    /// conversion lock until then, or until it is dropped, so the conversion is not settled or
    /// discarded while it runs. A conversion may also begin after an abandoned one.
    pub fn begin_conversion(&mut self, original: &Path) -> Result<u64, RecoveryScopeError> {
        let original = original.to_str().filter(|path| path.len() <= MAX_ORIGINAL && original.is_absolute())
            .ok_or(RecoveryScopeError::InvalidStore)?.to_owned();
        let acquired = self.live.is_none();
        if !self.hold_conversion()? {
            return Err(RecoveryScopeError::Converting);
        }
        let begun = self.transition(|record| match record.phase {
            RecoveryScopePhase::Open | RecoveryScopePhase::Abandoned => {
                record.generation = record.generation.checked_add(1).ok_or(RecoveryScopeError::Exhausted)?;
                record.phase = RecoveryScopePhase::Converting;
                record.original = Some(PathBuf::from(original));
                record.published = None;
                Ok(())
            }
            RecoveryScopePhase::Converting => Err(RecoveryScopeError::Converting),
            RecoveryScopePhase::Protected => Err(RecoveryScopeError::Protected),
        });
        if let Err(error) = begun {
            if acquired {
                self.live = None;
            }
            return Err(error);
        }
        Ok(self.record.generation)
    }

    /// Ends a conversion that did not publish the protected original. Writers may publish again
    /// under the advanced generation; existing drafts were never touched.
    pub fn abort_conversion(&mut self) -> Result<(), RecoveryScopeError> {
        self.transition(|record| match record.phase {
            RecoveryScopePhase::Converting => {
                record.phase = RecoveryScopePhase::Open;
                record.original = None;
                record.published = None;
                Ok(())
            }
            _ => Err(RecoveryScopeError::NotConverting),
        })?;
        self.live = None;
        Ok(())
    }

    /// Records the SHA-256 of the protected bytes this conversion is about to publish to its
    /// original. The atomic replacement gives the published file a new identity, so a restart
    /// recognises it by these exact bytes. Only the pin that runs the conversion may record them.
    pub(crate) fn expect_published(&mut self, digest: [u8; 32]) -> Result<(), RecoveryScopeError> {
        if self.live.is_none() {
            return Err(RecoveryScopeError::NotConverting);
        }
        self.transition(|record| match record.phase {
            RecoveryScopePhase::Converting => {
                record.published = Some(digest);
                Ok(())
            }
            _ => Err(RecoveryScopeError::NotConverting),
        })
    }

    /// Ends a conversion whose protected original was verified and whose plain drafts are gone.
    pub fn finish_conversion(&mut self) -> Result<(), RecoveryScopeError> {
        self.transition(|record| match record.phase {
            RecoveryScopePhase::Converting => {
                record.phase = RecoveryScopePhase::Protected;
                Ok(())
            }
            _ => Err(RecoveryScopeError::NotConverting),
        })?;
        self.live = None;
        Ok(())
    }

    /// Gives up on a conversion that cannot be settled: the record becomes `Abandoned`, so it is
    /// no longer settled or reported at start-up. The original and every draft stay as they were,
    /// and writers of this file stay refused. Refused while another pin runs or settles the
    /// conversion.
    pub fn abandon_conversion(&mut self) -> Result<(), RecoveryScopeError> {
        if !self.hold_conversion()? {
            return Err(RecoveryScopeError::Converting);
        }
        let abandoned = self.transition(|record| match record.phase {
            RecoveryScopePhase::Converting => {
                record.phase = RecoveryScopePhase::Abandoned;
                Ok(())
            }
            _ => Err(RecoveryScopeError::NotConverting),
        });
        self.live = None;
        abandoned
    }

    /// Takes the file's conversion lock unless another pin holds it. Returns whether this pin
    /// holds it now. The lock goes with the pin, so a crash releases it.
    fn hold_conversion(&mut self) -> Result<bool, RecoveryScopeError> {
        if self.live.is_some() {
            return Ok(true);
        }
        let path = pin_path(&self.root.join(PIN_DIRECTORY), self.key).with_extension("live");
        let live = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)
            .map_err(file_error)?;
        match live.try_lock() {
            Ok(()) => {
                self.live = Some(live);
                Ok(true)
            }
            Err(fs::TryLockError::WouldBlock) => Ok(false),
            Err(fs::TryLockError::Error(error)) => Err(file_error(error)),
        }
    }

    /// Plain drafts of this original in the pinned store, which the conversion removes after the
    /// protected original is verified. Unknown drafts anywhere, and drafts of this original in
    /// another store, block the conversion. Drafts of other files are left alone.
    pub(crate) fn conversion_survey(&self) -> Result<Vec<RecoveryId>, RecoveryScopeError> {
        let mut plain = Vec::new();
        let mut blocking = 0;
        for store in stores(&self.root)? {
            let pinned = store == self.record.store;
            let directory = if store.is_empty() { self.root.clone() } else { self.root.join(&store) };
            let drafts = RecoveryStore::open(&directory).and_then(|store| store.draft_scopes())
                .map_err(|_| RecoveryScopeError::Survey)?;
            for (id, scope) in drafts {
                match scope {
                    Ok(Some(key)) if key == self.key && pinned => plain.push(id),
                    Ok(Some(key)) if key != self.key => {}
                    _ => blocking += 1,
                }
            }
        }
        if blocking == 0 { Ok(plain) } else { Err(RecoveryScopeError::DraftsRemain(blocking)) }
    }

    /// Checks, without changing anything, whether this original could be converted now, so a
    /// caller can explain a refusal before asking for a password. Returns how many plain drafts of
    /// this original a conversion would remove. The conversion surveys again after it has stopped
    /// every writer, so a draft published after this check is still found.
    pub fn conversion_check(&self) -> Result<usize, RecoveryScopeError> {
        let directory = self.root.join(PIN_DIRECTORY);
        let gate = open_gate(&directory)?;
        gate.lock_shared().map_err(file_error)?;
        match self.current(&directory)?.phase {
            RecoveryScopePhase::Open | RecoveryScopePhase::Abandoned => {}
            RecoveryScopePhase::Converting => return Err(RecoveryScopeError::Converting),
            RecoveryScopePhase::Protected => return Err(RecoveryScopeError::Protected),
        }
        drop(gate);
        self.conversion_survey().map(|plain| plain.len())
    }

    /// Removes the surveyed plain drafts from the pinned store during a conversion. Returns how
    /// many could not be removed; a draft that is already gone counts as removed.
    pub(crate) fn discard_plain_drafts(&self, drafts: &[RecoveryId]) -> Result<usize, RecoveryScopeError> {
        if self.record.phase != RecoveryScopePhase::Converting {
            return Err(RecoveryScopeError::NotConverting);
        }
        let store = RecoveryStore::open(&self.store()).map_err(|_| RecoveryScopeError::Survey)?;
        Ok(drafts.iter().filter(|id| store.discard(id).is_err()).count())
    }

    /// Counts drafts in every recovery store under the root except the pinned one.
    pub fn foreign_drafts(&self) -> Result<usize, RecoveryScopeError> {
        let mut drafts = 0;
        for store in stores(&self.root)? {
            if store == self.record.store {
                continue;
            }
            let directory = if store.is_empty() { self.root.clone() } else { self.root.join(&store) };
            let entries = RecoveryStore::open(&directory).and_then(|store| store.entries())
                .map_err(|_| RecoveryScopeError::Survey)?;
            drafts += entries.len();
        }
        Ok(drafts)
    }

    /// Every pin under the root whose conversion a crash or a failed step left in progress.
    pub fn pending_conversions(root: &Path) -> Result<Vec<Self>, RecoveryScopeError> {
        let root = root.canonicalize().map_err(file_error)?;
        let directory = root.join(PIN_DIRECTORY);
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(file_error(error)),
        };
        let gate = open_gate(&directory)?;
        gate.lock_shared().map_err(file_error)?;
        let mut pending = Vec::new();
        for entry in entries {
            let entry = entry.map_err(file_error)?;
            let Some(key) = entry.file_name().to_str().and_then(key_from_pin_name) else { continue };
            if let Some(record) = read_pin(&entry.path(), key)?
                && record.phase == RecoveryScopePhase::Converting
            {
                pending.push(Self { root: root.clone(), key, record, live: None });
            }
        }
        Ok(pending)
    }

    fn current(&self, directory: &Path) -> Result<PinRecord, RecoveryScopeError> {
        match read_pin(&pin_path(directory, self.key), self.key)? {
            Some(record) if record.store == self.record.store && record.generation == self.record.generation => Ok(record),
            Some(record) if record.store == self.record.store => Err(RecoveryScopeError::Retired),
            Some(_) => Err(RecoveryScopeError::Moved),
            None => Err(RecoveryScopeError::Corrupt),
        }
    }

    /// Applies `change` to the current record under the exclusive lock and publishes it.
    fn transition(
        &mut self, change: impl FnOnce(&mut PinRecord) -> Result<(), RecoveryScopeError>,
    ) -> Result<(), RecoveryScopeError> {
        let directory = self.root.join(PIN_DIRECTORY);
        let gate = open_gate(&directory)?;
        gate.lock().map_err(file_error)?;
        let mut record = self.current(&directory)?;
        change(&mut record)?;
        write_pin(&directory, &pin_path(&directory, self.key), self.key, &record)?;
        self.record = record;
        Ok(())
    }
}

/// How an interrupted conversion was settled, at start-up or when the user cleaned it up.
#[cfg(windows)]
#[derive(Debug, Eq, PartialEq)]
pub enum ConversionResume {
    /// The original on disk is protected, so its plain drafts were removed.
    Finished { original: PathBuf, discarded: usize },
    /// The original on disk is still plain, so the conversion was abandoned and drafts kept.
    Reverted { original: PathBuf },
    /// The original could not be identified; the record and every draft stay as they were.
    Unresolved { original: Option<PathBuf>, reason: RecoveryScopeError },
    /// The user discarded the record of an unresolved conversion. The original and every draft
    /// stay as they were, and writers of that file stay refused.
    Discarded { original: Option<PathBuf> },
}

/// A conversion left in progress whose original cannot be identified now, as the user sees it.
#[cfg(windows)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnresolvedConversion {
    pub key: RecoveryScopeKey,
    /// The original path recorded when the conversion began.
    pub original: Option<PathBuf>,
    /// Why the original cannot be identified.
    pub reason: RecoveryScopeError,
    /// Plain drafts of this original kept in the pinned store.
    pub drafts: usize,
}

/// Settles every conversion left in progress under the recovery root. A protected original with
/// the pinned identity finishes the conversion; a plain one abandons it. Anything else is left
/// for the user, because a guess could delete the last plain draft or keep a plaintext copy.
/// A conversion that is still running in this or another process is skipped.
#[cfg(windows)]
pub fn resume_protected_conversions(root: &Path) -> Result<Vec<ConversionResume>, RecoveryScopeError> {
    let mut outcomes = Vec::new();
    for mut pin in RecoveryScopePin::pending_conversions(root)? {
        match pin.hold_conversion() {
            Ok(true) => outcomes.push(pin.settle()),
            Ok(false) => {}
            Err(reason) => outcomes.push(ConversionResume::Unresolved { original: pin.record.original.clone(), reason }),
        }
    }
    Ok(outcomes)
}

/// The conversions left in progress in `store` whose original cannot be identified now. A
/// conversion that is still running is not listed. Nothing is changed.
#[cfg(windows)]
pub fn unresolved_conversions(root: &Path, store: &Path) -> Result<Vec<UnresolvedConversion>, RecoveryScopeError> {
    let root_path = root.canonicalize().map_err(file_error)?;
    let store = store_name(&root_path, store)?;
    let mut unresolved = Vec::new();
    for mut pin in RecoveryScopePin::pending_conversions(root)? {
        if pin.record.store != store {
            continue;
        }
        let identified = match pin.hold_conversion() {
            Ok(true) => pin.identify_original().map(|_| ()),
            Ok(false) => continue,
            Err(reason) => Err(reason),
        };
        if let Err(reason) = identified {
            let drafts = pin.conversion_survey_of_pinned_store().map_or(0, |drafts| drafts.len());
            unresolved.push(UnresolvedConversion { key: pin.key, original: pin.record.original.clone(), reason, drafts });
        }
    }
    Ok(unresolved)
}

/// Discards the record of an unresolved conversion of `key` in `store`, which the user chose
/// after `unresolved_conversions`. The original file and every draft are left as they were, and
/// writers of that file stay refused. When the original can be identified again by now, the
/// conversion is settled as at start-up instead, so a protected original never keeps plain drafts.
#[cfg(windows)]
pub fn discard_unresolved_conversion(
    root: &Path, store: &Path, key: RecoveryScopeKey,
) -> Result<ConversionResume, RecoveryScopeError> {
    let mut pin = RecoveryScopePin::pin(root, store, key)?;
    if pin.phase() != RecoveryScopePhase::Converting {
        return Err(RecoveryScopeError::NotConverting);
    }
    if !pin.hold_conversion()? {
        return Err(RecoveryScopeError::Converting);
    }
    if pin.identify_original().is_ok() {
        // Settling may still leave the record in progress, for example when a draft cannot be
        // removed; it is never discarded while its original can be identified.
        return Ok(pin.settle());
    }
    let original = pin.record.original.clone();
    pin.abandon_conversion()?;
    Ok(ConversionResume::Discarded { original })
}

#[cfg(windows)]
impl RecoveryScopePin {
    /// Plain drafts of this original in the pinned store only. A resumed conversion already
    /// passed the full survey before it published, so drafts of other files never block it.
    fn conversion_survey_of_pinned_store(&self) -> Result<Vec<RecoveryId>, RecoveryScopeError> {
        RecoveryStore::open(&self.store()).and_then(|store| store.drafts_with_scope(self.key))
            .map_err(|_| RecoveryScopeError::Survey)
    }

    /// The recorded original, if the file at that path still has the pinned identity, and whether
    /// its bytes are password-protected. A file with another identity is the original only when
    /// it holds exactly the protected bytes this conversion recorded before publishing them,
    /// because the atomic replacement gives the published original a new identity. Reads only.
    fn identify_original(&self) -> Result<(PathBuf, bool), RecoveryScopeError> {
        let path = self.record.original.clone().ok_or(RecoveryScopeError::Corrupt)?;
        let (binding, bytes) = crate::file_storage::FileBinding::open_existing(path.clone())
            .map_err(|_| RecoveryScopeError::File(io::ErrorKind::NotFound))?;
        let protected = crate::adapters::protected_format::is_password_protected(&bytes);
        if binding.recovery_scope_key() == Some(self.key.0) {
            return Ok((path, protected));
        }
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        if protected && self.record.published == Some(digest) {
            return Ok((path, true));
        }
        Err(RecoveryScopeError::Moved)
    }

    /// Settles this conversion from the original on disk. The caller holds the conversion lock.
    fn settle(&mut self) -> ConversionResume {
        let original = self.record.original.clone();
        let unresolved = |reason| ConversionResume::Unresolved { original: original.clone(), reason };
        let (path, protected) = match self.identify_original() {
            Ok(identified) => identified,
            Err(reason) => return unresolved(reason),
        };
        let outcome = if protected {
            self.conversion_survey_of_pinned_store()
                .and_then(|drafts| Ok((self.discard_plain_drafts(&drafts)?, drafts.len())))
                .and_then(|(remaining, surveyed)| match remaining {
                    0 => self.finish_conversion().map(|()| ConversionResume::Finished { original: path.clone(), discarded: surveyed }),
                    remaining => Err(RecoveryScopeError::DraftsRemain(remaining)),
                })
        } else {
            self.abort_conversion().map(|()| ConversionResume::Reverted { original: path.clone() })
        };
        outcome.unwrap_or_else(unresolved)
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

fn key_from_pin_name(name: &str) -> Option<RecoveryScopeKey> {
    let hex = name.strip_suffix(PIN_SUFFIX)?;
    if hex.len() != 64 {
        return None;
    }
    let mut key = [0; 32];
    for (index, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(RecoveryScopeKey(key))
}

fn phase_byte(phase: RecoveryScopePhase) -> u8 {
    match phase {
        RecoveryScopePhase::Open => 0,
        RecoveryScopePhase::Converting => 1,
        RecoveryScopePhase::Protected => 2,
        RecoveryScopePhase::Abandoned => 3,
    }
}

fn encode_pin(key: RecoveryScopeKey, record: &PinRecord) -> Vec<u8> {
    let original = record.original.as_deref().and_then(Path::to_str).unwrap_or_default();
    let mut bytes = Vec::with_capacity(8 + 1 + 32 + 8 + 1 + 2 + record.store.len() + 2 + original.len() + 32 + 32);
    bytes.extend_from_slice(SIGNATURE);
    // A record without a published digest keeps schema 2, which earlier builds read.
    bytes.push(if record.published.is_some() { PUBLISHED_SCHEMA } else { PHASE_SCHEMA });
    bytes.extend_from_slice(&key.0);
    bytes.extend_from_slice(&record.generation.to_le_bytes());
    bytes.push(phase_byte(record.phase));
    bytes.extend_from_slice(&(record.store.len() as u16).to_le_bytes());
    bytes.extend_from_slice(record.store.as_bytes());
    bytes.extend_from_slice(&(original.len() as u16).to_le_bytes());
    bytes.extend_from_slice(original.as_bytes());
    if let Some(published) = record.published {
        bytes.extend_from_slice(&published);
    }
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    bytes.extend_from_slice(&digest);
    bytes
}

fn read_pin(path: &Path, key: RecoveryScopeKey) -> Result<Option<PinRecord>, RecoveryScopeError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(file_error(error)),
    };
    let mut bytes = Vec::new();
    file.take(MAX_PIN + 1).read_to_end(&mut bytes).map_err(file_error)?;
    let corrupt = RecoveryScopeError::Corrupt;
    let body = bytes.len().checked_sub(32).ok_or(corrupt)?;
    if bytes.len() as u64 > MAX_PIN || body < 8 + 1 + 32 + 8
        || bytes[..8] != *SIGNATURE || !matches!(bytes[8], STORE_SCHEMA | PHASE_SCHEMA | PUBLISHED_SCHEMA)
        || bytes[9..41] != key.0
        || <[u8; 32]>::from(Sha256::digest(&bytes[..body])) != bytes[body..]
    {
        return Err(corrupt);
    }
    let generation = u64::from_le_bytes(bytes[41..49].try_into().map_err(|_| corrupt)?);
    let mut at = 49;
    let phase = if bytes[8] != STORE_SCHEMA {
        let phase = match bytes.get(at) {
            Some(0) => RecoveryScopePhase::Open,
            Some(1) => RecoveryScopePhase::Converting,
            Some(2) => RecoveryScopePhase::Protected,
            Some(3) => RecoveryScopePhase::Abandoned,
            _ => return Err(corrupt),
        };
        at += 1;
        phase
    } else {
        RecoveryScopePhase::Open
    };
    let field = |at: &mut usize| -> Result<String, RecoveryScopeError> {
        let length = u16::from_le_bytes(bytes.get(*at..*at + 2).ok_or(corrupt)?.try_into().map_err(|_| corrupt)?) as usize;
        let value = bytes.get(*at + 2..*at + 2 + length).filter(|_| *at + 2 + length <= body).ok_or(corrupt)?;
        *at += 2 + length;
        String::from_utf8(value.to_vec()).map_err(|_| corrupt)
    };
    let store = field(&mut at)?;
    let original = if bytes[8] != STORE_SCHEMA { field(&mut at)? } else { String::new() };
    let published = if bytes[8] == PUBLISHED_SCHEMA {
        let digest: [u8; 32] = bytes.get(at..at + 32).filter(|_| at + 32 <= body).ok_or(corrupt)?
            .try_into().map_err(|_| corrupt)?;
        at += 32;
        Some(digest)
    } else {
        None
    };
    if at != body || generation == 0 || (!store.is_empty() && !is_workspace_store(&store))
        || (phase == RecoveryScopePhase::Open) != original.is_empty()
        || (phase == RecoveryScopePhase::Open && published.is_some())
    {
        return Err(corrupt);
    }
    let original = (!original.is_empty()).then(|| PathBuf::from(original));
    Ok(Some(PinRecord { store, generation, phase, original, published }))
}

fn write_pin(directory: &Path, path: &Path, key: RecoveryScopeKey, record: &PinRecord) -> Result<(), RecoveryScopeError> {
    let mut stage = tempfile::Builder::new().prefix(".stage-").tempfile_in(directory).map_err(file_error)?;
    stage.write_all(&encode_pin(key, record)).map_err(file_error)?;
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

    fn draft(directory: &Path, scope: Option<RecoveryScopeKey>) -> RecoveryId {
        use crate::{contracts::DocumentFormat, model::{DocumentId, DocumentVersion}, recovery::DraftSourceOrigin,
            recovery_store::RecoverySnapshot};
        let snapshot = RecoverySnapshot {
            version: DocumentVersion { document: DocumentId(1), revision: 1 },
            format: DocumentFormat::Hwpx, bytes: b"PK\x03\x04 plain draft".to_vec(),
            text_box: None, metadata: None,
            origin: scope.map(|_| DraftSourceOrigin([9; 32])), scope,
        };
        RecoveryStore::open(directory).unwrap().create(&snapshot).unwrap()
    }

    fn drafts_in(directory: &Path) -> Vec<RecoveryId> {
        let mut drafts = RecoveryStore::open(directory).unwrap().entries().unwrap();
        drafts.sort();
        drafts
    }

    #[test]
    fn conversion_phases_refuse_writers_and_outlive_the_pin_that_set_them() {
        let (scratch, root, workspace) = root_with_workspace();
        let original = scratch.path().join("원본.hwpx");
        let writer = RecoveryScopePin::pin(&root, &workspace, key(8)).unwrap();
        let mut conversion = RecoveryScopePin::pin(&root, &workspace, key(8)).unwrap();
        assert_eq!(conversion.begin_conversion(&original), Ok(2));
        assert_eq!(conversion.phase(), RecoveryScopePhase::Converting);
        assert_eq!(writer.publish_if_current(|| ()), Err(RecoveryScopeError::Retired));
        let restarted = RecoveryScopePin::pin(&root, &workspace, key(8)).unwrap();
        assert_eq!((restarted.phase(), restarted.original()), (RecoveryScopePhase::Converting, Some(original.as_path())));
        assert_eq!(restarted.publish_if_current(|| ()), Err(RecoveryScopeError::Converting));
        assert_eq!(conversion.begin_conversion(&original), Err(RecoveryScopeError::Converting));
        assert_eq!(RecoveryScopePin::pending_conversions(&root).unwrap().len(), 1);
        assert_eq!(conversion.begin_conversion(Path::new("relative.hwpx")), Err(RecoveryScopeError::InvalidStore));

        conversion.abort_conversion().unwrap();
        assert_eq!(conversion.abort_conversion(), Err(RecoveryScopeError::NotConverting));
        let reopened = RecoveryScopePin::pin(&root, &workspace, key(8)).unwrap();
        assert_eq!((reopened.generation(), reopened.phase(), reopened.original()), (2, RecoveryScopePhase::Open, None));
        assert_eq!(reopened.publish_if_current(|| 1), Ok(1));
        assert!(RecoveryScopePin::pending_conversions(&root).unwrap().is_empty());

        assert_eq!(conversion.begin_conversion(&original), Ok(3));
        conversion.finish_conversion().unwrap();
        assert_eq!(conversion.finish_conversion(), Err(RecoveryScopeError::NotConverting));
        let protected = RecoveryScopePin::pin(&root, &workspace, key(8)).unwrap();
        assert_eq!(protected.phase(), RecoveryScopePhase::Protected);
        assert_eq!(protected.publish_if_current(|| ()), Err(RecoveryScopeError::Protected));
        assert!(RecoveryScopePin::pending_conversions(&root).unwrap().is_empty());
    }

    #[test]
    fn the_conversion_survey_attributes_drafts_by_original_identity() {
        let (scratch, root, workspace) = root_with_workspace();
        let plain = draft(&workspace, Some(key(9)));
        let other_file = draft(&workspace, Some(key(10)));
        let other_root = draft(&root, Some(key(10)));
        let mut pin = RecoveryScopePin::pin(&root, &workspace, key(9)).unwrap();
        assert_eq!(pin.conversion_survey(), Ok(vec![plain.clone()]));
        assert_eq!(pin.conversion_check(), Ok(1));

        // A draft of this original outside the pinned store blocks the conversion.
        let outside = draft(&root, Some(key(9)));
        assert_eq!(pin.conversion_survey(), Err(RecoveryScopeError::DraftsRemain(1)));
        assert_eq!(pin.conversion_check(), Err(RecoveryScopeError::DraftsRemain(1)));
        assert!(RecoveryStore::open(&root).unwrap().discard(&outside).unwrap());
        // So does a draft whose original is unknown, even in the pinned store.
        let unknown = draft(&workspace, None);
        assert_eq!(pin.conversion_survey(), Err(RecoveryScopeError::DraftsRemain(1)));
        assert!(RecoveryStore::open(&workspace).unwrap().discard(&unknown).unwrap());

        let surveyed = pin.conversion_survey().unwrap();
        assert_eq!(pin.discard_plain_drafts(&surveyed), Err(RecoveryScopeError::NotConverting));
        pin.begin_conversion(&scratch.path().join("원본.hwp")).unwrap();
        // The check reads the record, so another holder of the same pin sees the conversion too.
        let observer = RecoveryScopePin::pin(&root, &workspace, key(9)).unwrap();
        assert_eq!(observer.conversion_check(), Err(RecoveryScopeError::Converting));
        assert_eq!(pin.conversion_check(), Err(RecoveryScopeError::Converting));
        assert_eq!(pin.discard_plain_drafts(&surveyed), Ok(0));
        assert_eq!(pin.discard_plain_drafts(&surveyed), Ok(0), "an already removed draft counts as removed");
        assert_eq!(drafts_in(&workspace), vec![other_file]);
        assert_eq!(drafts_in(&root), vec![other_root]);
    }

    #[cfg(windows)]
    #[test]
    fn a_restart_settles_interrupted_conversions_from_the_original_on_disk_in_both_formats() {
        let password = [b'a'; 16];
        for (wire, extension) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let (scratch, root, workspace) = root_with_workspace();
            let path = |stem: &str| scratch.path().join(format!("{stem}.{extension}"));
            let mut editor = crate::open();
            let mut pinned = |stem: &str| {
                let version = editor.create_document().unwrap();
                editor.save_new_file(version, path(stem)).unwrap();
                let key = editor.recovery_scope_key(version).unwrap();
                let mut pin = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
                let plain_draft = draft(&workspace, Some(key));
                pin.begin_conversion(&path(stem)).unwrap();
                (key, plain_draft)
            };
            let (protected_key, _) = pinned("protected");
            let (plain_key, plain_draft) = pinned("plain");
            let (missing_key, missing_draft) = pinned("missing");
            let unrelated = draft(&workspace, None);

            // The protected original keeps its file identity: its bytes are replaced in place.
            let cipher = rhwp_wrap::new_document(rhwp_wrap::NewDocument::A4Portrait).unwrap()
                .encode_password_protected_copy(wire, &password).unwrap();
            OpenOptions::new().write(true).truncate(true).open(path("protected")).unwrap().write_all(&cipher).unwrap();
            fs::remove_file(path("missing")).unwrap();

            let outcomes = resume_protected_conversions(&root).unwrap();
            assert_eq!(outcomes.len(), 3, "{extension}");
            assert!(outcomes.contains(&ConversionResume::Finished { original: path("protected"), discarded: 1 }));
            assert!(outcomes.contains(&ConversionResume::Reverted { original: path("plain") }));
            assert!(outcomes.contains(&ConversionResume::Unresolved {
                original: Some(path("missing")), reason: RecoveryScopeError::File(io::ErrorKind::NotFound),
            }));

            let phase = |key| RecoveryScopePin::pin(&root, &workspace, key).unwrap().phase();
            assert_eq!(phase(protected_key), RecoveryScopePhase::Protected);
            assert_eq!(phase(plain_key), RecoveryScopePhase::Open);
            assert_eq!(phase(missing_key), RecoveryScopePhase::Converting);
            let mut expected = vec![plain_draft, missing_draft, unrelated];
            expected.sort();
            assert_eq!(drafts_in(&workspace), expected);
        }
    }

    #[cfg(windows)]
    #[test]
    fn r05_a_restart_finishes_a_conversion_whose_original_was_published_under_a_new_identity() {
        let password = [b'a'; 16];
        for (wire, extension) in [(rhwp_wrap::DocumentFormat::Hwp, "hwp"), (rhwp_wrap::DocumentFormat::Hwpx, "hwpx")] {
            let (scratch, root, workspace) = root_with_workspace();
            let path = |stem: &str| scratch.path().join(format!("{stem}.{extension}"));
            let mut editor = crate::open();
            let mut converting = |stem: &str| {
                let version = editor.create_document().unwrap();
                editor.save_new_file(version, path(stem)).unwrap();
                let key = editor.recovery_scope_key(version).unwrap();
                let mut pin = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
                let plain_draft = draft(&workspace, Some(key));
                pin.begin_conversion(&path(stem)).unwrap();
                (key, pin, plain_draft)
            };
            let (published_key, mut published, _) = converting("published");
            let (other_key, mut other, other_draft) = converting("other");
            let cipher = |password: &[u8]| rhwp_wrap::new_document(rhwp_wrap::NewDocument::A4Portrait).unwrap()
                .encode_password_protected_copy(wire, password).unwrap();

            // Only the pin that runs the conversion records the bytes it is about to publish.
            let expected = cipher(&password);
            assert_eq!(RecoveryScopePin::pin(&root, &workspace, published_key).unwrap().expect_published([0; 32]),
                Err(RecoveryScopeError::NotConverting));
            published.expect_published(Sha256::digest(&expected).into()).unwrap();
            other.expect_published(Sha256::digest(cipher(&password)).into()).unwrap();

            // The file port publishes a staged file, so the original gets a new file identity.
            let publish = |stem: &str, bytes: &[u8]| {
                let staged = scratch.path().join(format!("{stem}-staged.{extension}"));
                fs::write(&staged, bytes).unwrap();
                fs::rename(path(stem), scratch.path().join(format!("{stem}-backup.{extension}"))).unwrap();
                fs::rename(&staged, path(stem)).unwrap();
            };
            publish("published", &expected);
            // Protected bytes that this conversion did not record are not its original.
            publish("other", &cipher(&[b'b'; 16]));
            // A crash releases both conversion locks with the records still in progress.
            drop((published, other));

            let outcomes = resume_protected_conversions(&root).unwrap();
            assert_eq!(outcomes.len(), 2, "{extension}: {outcomes:?}");
            assert!(outcomes.contains(&ConversionResume::Finished { original: path("published"), discarded: 1 }), "{outcomes:?}");
            assert!(outcomes.contains(&ConversionResume::Unresolved {
                original: Some(path("other")), reason: RecoveryScopeError::Moved,
            }), "{outcomes:?}");
            let phase = |key| RecoveryScopePin::pin(&root, &workspace, key).unwrap().phase();
            assert_eq!(phase(published_key), RecoveryScopePhase::Protected);
            assert_eq!(phase(other_key), RecoveryScopePhase::Converting);
            assert_eq!(drafts_in(&workspace), vec![other_draft]);
            let writer = RecoveryScopePin::pin(&root, &workspace, published_key).unwrap();
            assert_eq!(writer.publish_if_current(|| ()), Err(RecoveryScopeError::Protected));
            let listed = unresolved_conversions(&root, &workspace).unwrap();
            assert_eq!(listed.len(), 1);
            assert_eq!((listed[0].key, listed[0].reason, listed[0].drafts), (other_key, RecoveryScopeError::Moved, 1));
        }
    }

    #[test]
    fn r05_a_published_digest_round_trips_and_an_aborted_conversion_drops_it() {
        let (scratch, root, workspace) = root_with_workspace();
        let original = scratch.path().join("원본.hwp");
        let mut conversion = RecoveryScopePin::pin(&root, &workspace, key(12)).unwrap();
        assert_eq!(conversion.expect_published([4; 32]), Err(RecoveryScopeError::NotConverting));
        conversion.begin_conversion(&original).unwrap();
        conversion.expect_published([4; 32]).unwrap();
        let directory = root.canonicalize().unwrap().join(PIN_DIRECTORY);
        let path = pin_path(&directory, key(12));
        let recorded = read_pin(&path, key(12)).unwrap().unwrap();
        assert_eq!((recorded.phase, recorded.published), (RecoveryScopePhase::Converting, Some([4; 32])));
        assert_eq!(fs::read(&path).unwrap()[8], PUBLISHED_SCHEMA);

        // A flipped digest byte fails the record's own checksum.
        let clean = fs::read(&path).unwrap();
        let mut damaged = clean.clone();
        let at = damaged.len() - 33;
        damaged[at] ^= 1;
        fs::write(&path, &damaged).unwrap();
        assert_eq!(read_pin(&path, key(12)), Err(RecoveryScopeError::Corrupt));
        fs::write(&path, &clean).unwrap();

        // Aborting returns to an open record without a digest, written in the earlier schema.
        conversion.abort_conversion().unwrap();
        let reopened = read_pin(&path, key(12)).unwrap().unwrap();
        assert_eq!((reopened.phase, reopened.published), (RecoveryScopePhase::Open, None));
        assert_eq!(fs::read(&path).unwrap()[8], PHASE_SCHEMA);
        conversion.begin_conversion(&original).unwrap();
        assert_eq!(read_pin(&path, key(12)).unwrap().unwrap().published, None);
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

    #[test]
    fn an_abandoned_conversion_keeps_writers_refused_and_may_begin_again() {
        let (scratch, root, workspace) = root_with_workspace();
        let original = scratch.path().join("사라진 원본.hwpx");
        let mut conversion = RecoveryScopePin::pin(&root, &workspace, key(11)).unwrap();
        conversion.begin_conversion(&original).unwrap();
        // A running conversion holds the file's lock, so nobody else can abandon or settle it.
        let mut other = RecoveryScopePin::pin(&root, &workspace, key(11)).unwrap();
        assert_eq!(other.abandon_conversion(), Err(RecoveryScopeError::Converting));
        assert_eq!(other.hold_conversion(), Ok(false));
        drop(conversion);

        let plain = draft(&workspace, Some(key(11)));
        let mut cleanup = RecoveryScopePin::pin(&root, &workspace, key(11)).unwrap();
        cleanup.abandon_conversion().unwrap();
        assert_eq!(cleanup.abandon_conversion(), Err(RecoveryScopeError::NotConverting));
        let reopened = RecoveryScopePin::pin(&root, &workspace, key(11)).unwrap();
        assert_eq!((reopened.phase(), reopened.original()), (RecoveryScopePhase::Abandoned, Some(original.as_path())));
        assert_eq!(reopened.publish_if_current(|| ()), Err(RecoveryScopeError::Abandoned));
        assert!(RecoveryScopePin::pending_conversions(&root).unwrap().is_empty());
        assert_eq!(drafts_in(&workspace), vec![plain]);
        assert!(!original.exists());

        // A new conversion may begin from an abandoned record; abandoning it again is refused.
        let mut again = RecoveryScopePin::pin(&root, &workspace, key(11)).unwrap();
        assert_eq!(again.conversion_check(), Ok(1));
        again.begin_conversion(&original).unwrap();
        again.abort_conversion().unwrap();
        assert_eq!(again.abandon_conversion(), Err(RecoveryScopeError::NotConverting));
        assert_eq!(RecoveryScopePin::pin(&root, &workspace, key(11)).unwrap().publish_if_current(|| 7), Ok(7));
    }

    #[cfg(windows)]
    #[test]
    fn the_user_lists_and_discards_only_unresolved_conversions_of_its_store() {
        let (scratch, root, workspace) = root_with_workspace();
        let path = |stem: &str| scratch.path().join(format!("{stem}.hwpx"));
        let mut editor = crate::open();
        let mut interrupted = |stem: &str, store: &Path| {
            let version = editor.create_document().unwrap();
            editor.save_new_file(version, path(stem)).unwrap();
            let key = editor.recovery_scope_key(version).unwrap();
            let plain = draft(store, Some(key));
            RecoveryScopePin::pin(&root, store, key).unwrap().begin_conversion(&path(stem)).unwrap();
            (key, plain)
        };
        let (missing, missing_draft) = interrupted("missing", &workspace);
        let (back, back_draft) = interrupted("back", &workspace);
        let (elsewhere, _) = interrupted("elsewhere", &root);
        fs::remove_file(path("missing")).unwrap();
        fs::remove_file(path("elsewhere")).unwrap();
        let parked = scratch.path().join("parked.hwpx");
        fs::rename(path("back"), &parked).unwrap();

        // Only this store's records are listed, with the drafts they keep.
        let listed = unresolved_conversions(&root, &workspace).unwrap();
        assert_eq!(listed.len(), 2);
        for (key, stem) in [(missing, "missing"), (back, "back")] {
            let item = listed.iter().find(|item| item.key == key).unwrap();
            assert_eq!(item.original.as_deref(), Some(path(stem).as_path()));
            assert_eq!((item.reason, item.drafts), (RecoveryScopeError::File(io::ErrorKind::NotFound), 1));
        }
        assert_eq!(unresolved_conversions(&root, &root).unwrap().iter().map(|item| item.key).collect::<Vec<_>>(), vec![elsewhere]);
        assert_eq!(discard_unresolved_conversion(&root, &workspace, elsewhere), Err(RecoveryScopeError::Moved));

        // A conversion that another pin is running is neither listed nor discarded.
        let mut running = RecoveryScopePin::pin(&root, &workspace, back).unwrap();
        assert_eq!(running.hold_conversion(), Ok(true));
        assert_eq!(unresolved_conversions(&root, &workspace).unwrap().iter().map(|item| item.key).collect::<Vec<_>>(), vec![missing]);
        assert_eq!(discard_unresolved_conversion(&root, &workspace, back), Err(RecoveryScopeError::Converting));
        drop(running);

        // Discarding leaves the original and the drafts, and keeps writers of that file refused.
        assert_eq!(discard_unresolved_conversion(&root, &workspace, missing),
            Ok(ConversionResume::Discarded { original: Some(path("missing")) }));
        assert!(!path("missing").exists());
        assert!(drafts_in(&workspace).contains(&missing_draft));
        assert_eq!(RecoveryScopePin::pin(&root, &workspace, missing).unwrap().publish_if_current(|| ()),
            Err(RecoveryScopeError::Abandoned));
        assert_eq!(discard_unresolved_conversion(&root, &workspace, missing), Err(RecoveryScopeError::NotConverting));
        let outcomes = resume_protected_conversions(&root).unwrap();
        assert_eq!(outcomes.len(), 2, "a discarded record is no longer settled or reported");
        assert!(outcomes.iter().all(|outcome| matches!(outcome, ConversionResume::Unresolved { .. })));

        // When the original is back, discarding settles it as a restart would instead.
        fs::rename(&parked, path("back")).unwrap();
        assert_eq!(discard_unresolved_conversion(&root, &workspace, back), Ok(ConversionResume::Reverted { original: path("back") }));
        assert!(drafts_in(&workspace).contains(&back_draft));
        assert_eq!(RecoveryScopePin::pin(&root, &workspace, back).unwrap().publish_if_current(|| 1), Ok(1));
        assert!(unresolved_conversions(&root, &workspace).unwrap().is_empty());
    }
}
