use std::{
    fmt, fs,
    fs::{File, OpenOptions},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use tempfile::{Builder, NamedTempFile};

use crate::contracts::DocumentFormat;
use crate::model::{DocumentId, DocumentVersion};
use crate::recovery::{DraftRecoveryMetadata, DraftSourceOrigin, DraftTextBoxSelection};
use crate::recovery_scope::RecoveryScopeKey;

const ENTRY_PREFIX: &str = "draft-";
const ENTRY_SUFFIX: &str = ".snapshot";
const STAGE_PREFIX: &str = ".stage-";
const KEY_LENGTH: usize = 24;
const MAX_PAYLOAD: u64 = 256 * 1024 * 1024;
const SIGNATURE: &[u8; 8] = b"JUEONYRC";
const LEGACY_SCHEMA: u16 = 1;
const TEXT_BOX_SCHEMA: u16 = 2;
const INTEGRITY_SCHEMA: u16 = 3;
const CAPTURED_PAGE_SCHEMA: u16 = 4;
const ORIGIN_SCHEMA: u16 = 5;
const ORIGIN_LENGTH: usize = 32;
// Schema 6 adds the identity of the original file, so a protected conversion can find its plain drafts.
pub(crate) const SCOPE_SCHEMA: u16 = 6;
const SCOPE_LENGTH: usize = 32;
const CAPTURED_PAGE_LENGTH: usize = 4;
const HAS_TEXT_BOX: u8 = 1;
const HAS_METADATA: u8 = 2;
const KNOWN_FLAGS: u8 = HAS_TEXT_BOX | HAS_METADATA;
const METADATA_HEADER_LENGTH: usize = 19;
const MAX_DISPLAY_NAME: usize = 4096;
const DIGEST_LENGTH: usize = 32;
const KEY_OFFSET: usize = 12;
const DOCUMENT_OFFSET: usize = KEY_OFFSET + KEY_LENGTH;
const REVISION_OFFSET: usize = DOCUMENT_OFFSET + 8;
const LENGTH_OFFSET: usize = REVISION_OFFSET + 8;
const HEADER_LENGTH: usize = LENGTH_OFFSET + 8;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct RecoveryId(String);

/// Approval for the exact snapshot bytes shown by the discard flow.
#[derive(Clone)]
pub(crate) struct RecoveryDiscardApproval {
    id: RecoveryId,
    stamp: RecoveryDiscardStamp,
}

#[derive(Clone, PartialEq, Eq)]
struct RecoveryDiscardStamp {
    revision: Option<u64>,
    digest: [u8; DIGEST_LENGTH],
}

impl RecoveryId {
    fn parse(value: &str) -> Option<Self> {
        (value.len() == KEY_LENGTH && value.bytes().all(|byte| byte.is_ascii_alphanumeric()))
            .then(|| Self(value.to_owned()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RecoverySnapshot {
    pub(crate) version: DocumentVersion,
    pub(crate) format: DocumentFormat,
    pub(crate) bytes: Vec<u8>,
    pub(crate) text_box: Option<DraftTextBoxSelection>,
    pub(crate) metadata: Option<DraftRecoveryMetadata>,
    pub(crate) origin: Option<DraftSourceOrigin>,
    /// Identity of the original file, recorded only together with `origin`.
    pub(crate) scope: Option<RecoveryScopeKey>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RecoveryReadEvidence {
    pub(crate) integrity_envelope: bool,
    pub(crate) captured_text_box: Option<(u32, DraftTextBoxSelection)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RecoveryErrorKind {
    InvalidDirectory,
    InvalidSnapshot,
    MissingEntry,
    StaleRevision,
    VersionConflict,
    DiscardChanged,
    DifferentDocument,
    Corrupt,
    UnsupportedSchema,
    File,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RecoveryPhase {
    Directory,
    Stage,
    Publish,
    Store,
}

pub(crate) struct RecoveryError {
    phase: RecoveryPhase,
    kind: RecoveryErrorKind,
    path: PathBuf,
    source: Option<io::Error>,
}

impl fmt::Debug for RecoveryError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.debug_struct("RecoveryError")
            .field("kind", &self.kind).field("path", &self.path).field("source", &self.source)
            .finish()
    }
}

impl RecoveryError {
    fn at(mut self, phase: RecoveryPhase) -> Self {
        self.phase = phase;
        self
    }

    pub(crate) fn diagnostic(&self) -> String {
        format!("phase={:?} recovery_kind={:?} io_kind={:?} os_code={:?}", self.phase, self.kind,
            self.source.as_ref().map(io::Error::kind), self.source.as_ref().and_then(io::Error::raw_os_error))
    }

    pub(crate) fn kind(&self) -> RecoveryErrorKind {
        self.kind
    }
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use RecoveryErrorKind::*;
        output.write_str(match self.kind {
            InvalidDirectory => "자동 복구 저장 폴더를 사용할 수 없습니다.",
            InvalidSnapshot => "자동 복구에 저장할 한글 문서 데이터가 올바르지 않습니다.",
            MissingEntry => "선택한 자동 복구본을 찾을 수 없습니다.",
            StaleRevision => "선택한 자동 복구본에 더 새 문서 상태가 저장되어 있습니다.",
            VersionConflict => "같은 문서 버전으로 서로 다른 자동 복구 데이터가 만들어졌습니다.",
            DiscardChanged => "복구 초안이 갱신되어 폐기 확인이 만료됐습니다. 목록에서 다시 확인하세요.",
            DifferentDocument => "이 자동 복구본은 다른 초안에 해당합니다.",
            Corrupt => "자동 복구본의 무결성을 확인할 수 없습니다.",
            UnsupportedSchema => "이 버전의 자동 복구본을 읽을 수 없습니다.",
            File => "자동 복구본에 접근할 수 없습니다.",
        })
    }
}

impl std::error::Error for RecoveryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_ref().map(|error| error as &(dyn std::error::Error + 'static))
    }
}

pub(crate) struct RecoveryStore {
    directory: PathBuf,
}

#[cfg(windows)]
pub(crate) struct RecoveryRestoreClaim {
    _entry_lock: File,
    _directory: File,
}

impl RecoveryStore {
    /// The caller supplies an existing directory dedicated to Jueony recovery entries.
    pub(crate) fn open(directory: &Path) -> Result<Self, RecoveryError> {
        if !directory.is_absolute() {
            return Err(failure(RecoveryErrorKind::InvalidDirectory, directory).at(RecoveryPhase::Directory));
        }
        let directory = directory.canonicalize().map_err(|error| RecoveryError {
            phase: RecoveryPhase::Directory,
            kind: RecoveryErrorKind::InvalidDirectory,
            path: directory.to_owned(),
            source: Some(error),
        })?;
        let metadata = fs::metadata(&directory).map_err(|error| RecoveryError {
            phase: RecoveryPhase::Directory,
            kind: RecoveryErrorKind::InvalidDirectory,
            path: directory.clone(),
            source: Some(error),
        })?;
        if !metadata.is_dir() {
            return Err(failure(RecoveryErrorKind::InvalidDirectory, &directory).at(RecoveryPhase::Directory));
        }
        Ok(Self { directory })
    }

    #[cfg(windows)]
    pub(crate) fn try_claim_restore(&self, id: &RecoveryId) -> Result<Option<RecoveryRestoreClaim>, RecoveryError> {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const DELETE_ON_CLOSE: u32 = 0x0400_0000;
        const DELETE: u32 = 0x0001_0000;
        const READ_ATTRIBUTES: u32 = 0x0000_0080;
        const REPARSE_POINT: u32 = 0x400;
        const FILE_EXISTS: i32 = 80;
        const ALREADY_EXISTS: i32 = 183;
        const SHARING_VIOLATION: i32 = 32;

        // The sidecar name survives snapshot replacement while the claim is held.
        // Only a newly created file may carry delete-on-close. Windows removes
        // that file when the handle closes, including on process termination.
        let directory = OpenOptions::new().read(true).share_mode(3)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(&self.directory)
            .map_err(|error| file_failure(&self.directory, error))?;
        let metadata = directory.metadata().map_err(|error| file_failure(&self.directory, error))?;
        if !metadata.is_dir() || metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(failure(RecoveryErrorKind::InvalidDirectory, &self.directory));
        }
        let path = self.directory.join(format!(".restore-{}.lock", id.0));
        let entry_lock = match OpenOptions::new().write(true).create_new(true)
            .access_mode(DELETE | READ_ATTRIBUTES).share_mode(0)
            .custom_flags(OPEN_REPARSE_POINT | DELETE_ON_CLOSE).open(&path)
        {
            Ok(lock) => lock,
            Err(error) if matches!(error.raw_os_error(), Some(FILE_EXISTS | ALREADY_EXISTS | SHARING_VIOLATION)) => {
                return Ok(None);
            }
            Err(error) => return Err(file_failure(&path, error)),
        };
        let metadata = entry_lock.metadata().map_err(|error| file_failure(&path, error))?;
        if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 || metadata.len() != 0 {
            return Err(failure(RecoveryErrorKind::File, &path));
        }
        Ok(Some(RecoveryRestoreClaim { _entry_lock: entry_lock, _directory: directory }))
    }

    /// Publishes a new recovery entry under a durable key unique to this draft.
    pub(crate) fn create(&self, snapshot: &RecoverySnapshot) -> Result<RecoveryId, RecoveryError> {
        let mut stage = self.new_stage()?;
        let id = stage.path().file_name().and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(STAGE_PREFIX)).and_then(RecoveryId::parse)
            .ok_or_else(|| failure(RecoveryErrorKind::InvalidSnapshot, stage.path()))?;
        verify_stage(&mut stage, &id, snapshot).map_err(|error| error.at(RecoveryPhase::Stage))?;
        let destination = self.entry_path(&id);
        stage.persist_noclobber(&destination)
            .map_err(|error| file_failure(&destination, error.error).at(RecoveryPhase::Publish))?;
        Ok(id)
    }

    /// Only existing entries for this draft can advance. Identical retries are idempotent.
    pub(crate) fn publish(
        &self,
        id: &RecoveryId,
        snapshot: &RecoverySnapshot,
    ) -> Result<(), RecoveryError> {
        let mut stage = self.new_stage()?;
        let written = verify_stage(&mut stage, id, snapshot).map_err(|error| error.at(RecoveryPhase::Stage))?;
        let _gate = self.lock_writers()?;
        let destination = self.entry_path(id);
        let previous = {
            let mut file = open_entry(&destination)?
                .ok_or_else(|| failure(RecoveryErrorKind::MissingEntry, &destination))?;
            read_verified(&mut file, &destination, id, &mut io::sink())?
        };
        if written.version.document != previous.version.document {
            return Err(failure(RecoveryErrorKind::DifferentDocument, &destination));
        }
        match written.version.revision.cmp(&previous.version.revision) {
            std::cmp::Ordering::Less => {
                Err(failure(RecoveryErrorKind::StaleRevision, &destination))
            }
            std::cmp::Ordering::Equal if written.digest == previous.digest
                || matches_legacy_record(id, snapshot, &previous) => Ok(()),
            std::cmp::Ordering::Equal => {
                Err(failure(RecoveryErrorKind::VersionConflict, &destination))
            }
            std::cmp::Ordering::Greater => {
                #[cfg(test)]
                tests::pause_checkpoint_writer(&self.directory);
                stage.persist(&destination)
                    .map(|_| ())
                    .map_err(|error| file_failure(&destination, error.error).at(RecoveryPhase::Publish))
            }
        }
    }

    pub(crate) fn entries(&self) -> Result<Vec<RecoveryId>, RecoveryError> {
        let mut drafts = Vec::new();
        let entries = fs::read_dir(&self.directory).map_err(|error| file_failure(&self.directory, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| file_failure(&self.directory, error))?;
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|name| name.strip_prefix(ENTRY_PREFIX))
                .and_then(|name| name.strip_suffix(ENTRY_SUFFIX)).and_then(RecoveryId::parse)
            else { continue };
            if entry.file_type().map_err(|error| file_failure(&entry.path(), error))?.is_file() {
                // A draft ID is random, and revisions are only comparable within one document.
                // Keep unreadable metadata entries visible after the timestamped entries.
                let modified = entry.metadata().and_then(|metadata| metadata.modified()).ok();
                drafts.push((std::cmp::Reverse(modified), id));
            }
        }
        drafts.sort_unstable();
        Ok(drafts.into_iter().map(|(_, id)| id).collect())
    }

    #[cfg(test)]
    pub(crate) fn read(&self, id: &RecoveryId) -> Result<Option<RecoverySnapshot>, RecoveryError> {
        Ok(self.read_with_integrity(id)?.map(|(snapshot, _)| snapshot))
    }

    /// Returns verified bytes as an unbound draft and identifies the integrity envelope.
    pub(crate) fn read_with_integrity(
        &self, id: &RecoveryId,
    ) -> Result<Option<(RecoverySnapshot, RecoveryReadEvidence)>, RecoveryError> {
        let path = self.entry_path(id);
        let Some(mut file) = open_entry(&path)? else { return Ok(None) };
        let mut bytes = Vec::new();
        let record = read_verified(&mut file, &path, id, &mut bytes)?;
        let captured_text_box = if matches!(record.schema, INTEGRITY_SCHEMA | ORIGIN_SCHEMA | SCOPE_SCHEMA) && record.text_box.is_none() {
            self.read_companion(id, &record, &bytes)
        } else {
            record.captured_page.zip(record.text_box)
        };
        let evidence = RecoveryReadEvidence {
            integrity_envelope: matches!(record.schema, INTEGRITY_SCHEMA | CAPTURED_PAGE_SCHEMA | ORIGIN_SCHEMA | SCOPE_SCHEMA),
            captured_text_box,
        };
        let text_box = record.text_box.filter(|_| record.captured_page.is_none());
        Ok(Some((RecoverySnapshot { version: record.version, format: record.format,
            bytes, text_box, metadata: record.metadata, origin: record.origin, scope: record.scope }, evidence)))
    }

    fn read_companion(
        &self, id: &RecoveryId, primary: &VerifiedRecord, bytes: &[u8],
    ) -> Option<(u32, DraftTextBoxSelection)> {
        let workspace = primary.metadata.as_ref()?.workspace_id?;
        if self.directory.file_name()?.to_str()? != format!("workspace-{workspace}") {
            return None;
        }
        let path = self.entry_path(id).with_extension("selection-v4");
        let mut file = open_entry(&path).ok()??;
        let mut payload_hash = Sha256::new();
        let companion = read_verified(&mut file, &path, id, &mut payload_hash).ok()?;
        if companion.version != primary.version || companion.format != primary.format
            || companion.metadata != primary.metadata || payload_hash.finalize() != Sha256::digest(bytes)
        {
            return None;
        }
        companion.captured_page.zip(companion.text_box)
    }

    /// Explicit candidate only. The caller supplies a guard that pins the captured activation.
    pub(crate) fn publish_companion_candidate<G>(
        &self, id: &RecoveryId, candidate: &RecoverySnapshot, page: u32, encoded: &[u8],
        activation_guard: impl FnOnce() -> Option<G>,
        commit: impl FnOnce(NamedTempFile, &Path) -> io::Result<()>,
    ) -> Result<(), RecoveryError> {
        let primary_path = self.entry_path(id);
        let destination = primary_path.with_extension("selection-v4");
        let invalid = || failure(RecoveryErrorKind::InvalidSnapshot, &destination);
        let metadata = candidate.metadata.as_ref().ok_or_else(invalid)?;
        let workspace = metadata.workspace_id.ok_or_else(invalid)?;
        let workspace_directory = format!("workspace-{workspace}");
        if self.directory.file_name().and_then(|name| name.to_str()) != Some(workspace_directory.as_str()) {
            return Err(invalid());
        }
        let metadata_bytes = encode_metadata(metadata).ok_or_else(invalid)?;
        let mut expected = Sha256::new();
        expected.update(record_header(id, candidate, primary_schema(candidate), HAS_METADATA));
        expected.update(&candidate.bytes);
        expected.update(origin_bytes(candidate));
        expected.update(metadata_bytes);
        let expected = expected.finalize();

        let mut stage = self.new_stage()?;
        stage.write_all(encoded).and_then(|()| stage.as_file().sync_all())
            .and_then(|()| stage.as_file_mut().rewind())
            .map_err(|error| file_failure(stage.path(), error))?;
        let mut payload = Sha256::new();
        let stage_path = stage.path().to_owned();
        let verified = read_verified(stage.as_file_mut(), &stage_path, id, &mut payload)?;
        if verified.schema != CAPTURED_PAGE_SCHEMA || verified.captured_page != Some(page)
            || verified.text_box != candidate.text_box
            || verified.version != candidate.version || verified.format != candidate.format
            || verified.metadata.as_ref() != Some(metadata)
            || payload.finalize() != Sha256::digest(&candidate.bytes)
        {
            return Err(invalid());
        }

        let _writes = self.lock_writers()?;
        let _activation = activation_guard().ok_or_else(invalid)?;
        let mut primary = open_entry(&primary_path)?
            .ok_or_else(|| failure(RecoveryErrorKind::MissingEntry, &primary_path))?;
        let head = read_verified(&mut primary, &primary_path, id, &mut io::sink())?;
        if head.digest.as_slice() != expected.as_slice() {
            return Err(failure(RecoveryErrorKind::VersionConflict, &primary_path));
        }
        if let Ok(Some(mut existing)) = open_entry(&destination)
            && read_verified(&mut existing, &destination, id, &mut io::sink())
                .is_ok_and(|record| record.digest == verified.digest)
        {
            return Ok(());
        }
        match fs::remove_file(&destination) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(file_failure(&destination, error)),
        }
        commit(stage, &destination).map_err(|error| file_failure(&destination, error))
    }

    /// Each draft and the original-file identity it records. A draft that cannot be verified is
    /// listed with the reason, so a caller can treat its origin as unknown.
    pub(crate) fn draft_scopes(
        &self,
    ) -> Result<Vec<(RecoveryId, Result<Option<RecoveryScopeKey>, RecoveryErrorKind>)>, RecoveryError> {
        let mut drafts = Vec::new();
        for id in self.entries()? {
            let path = self.entry_path(&id);
            let scope = match open_entry(&path) {
                Ok(Some(mut file)) => read_verified(&mut file, &path, &id, &mut io::sink())
                    .map(|record| record.scope).map_err(|error| error.kind),
                Ok(None) => continue,
                Err(error) => Err(error.kind),
            };
            drafts.push((id, scope));
        }
        Ok(drafts)
    }

    /// The drafts that verifiably record `key` as their original. A draft that cannot be verified
    /// or records no original is not one of them.
    pub(crate) fn drafts_with_scope(&self, key: RecoveryScopeKey) -> Result<Vec<RecoveryId>, RecoveryError> {
        Ok(self.draft_scopes()?.into_iter().filter(|(_, scope)| *scope == Ok(Some(key))).map(|(id, _)| id).collect())
    }

    /// Discards exactly this entry, including a damaged entry the caller selected explicitly.
    pub(crate) fn discard(&self, id: &RecoveryId) -> Result<bool, RecoveryError> {
        let _gate = self.lock_writers()?;
        self.remove_entry(id)
    }

    pub(crate) fn inspect_for_discard(
        &self, id: &RecoveryId,
    ) -> Result<Option<(Option<DocumentFormat>, RecoveryDiscardApproval)>, RecoveryError> {
        let path = self.entry_path(id);
        let Some(mut file) = open_entry(&path)? else { return Ok(None) };
        let format = read_verified(&mut file, &path, id, &mut io::sink()).ok().map(|record| record.format);
        file.rewind().map_err(|error| file_failure(&path, error))?;
        let stamp = discard_stamp(&mut file, &path, id)?;
        Ok(Some((format, RecoveryDiscardApproval { id: id.clone(), stamp })))
    }

    pub(crate) fn check_discard(&self, approval: &RecoveryDiscardApproval) -> Result<bool, RecoveryError> {
        let _gate = self.lock_writers()?;
        self.matches_discard(approval)
    }

    pub(crate) fn discard_approved(&self, approval: RecoveryDiscardApproval) -> Result<bool, RecoveryError> {
        let _gate = self.lock_writers()?;
        if !self.matches_discard(&approval)? {
            return Ok(false);
        }
        self.remove_entry(&approval.id)
    }

    fn matches_discard(&self, approval: &RecoveryDiscardApproval) -> Result<bool, RecoveryError> {
        let path = self.entry_path(&approval.id);
        let Some(mut file) = open_entry(&path)? else { return Ok(false) };
        if discard_stamp(&mut file, &path, &approval.id)? != approval.stamp {
            return Err(failure(RecoveryErrorKind::DiscardChanged, &path));
        }
        Ok(true)
    }

    fn remove_entry(&self, id: &RecoveryId) -> Result<bool, RecoveryError> {
        let path = self.entry_path(id);
        match fs::remove_file(&path) {
            Ok(()) => {
                let companion = path.with_extension("selection-v4");
                if fs::symlink_metadata(&companion).is_ok_and(|metadata| {
                    #[cfg(windows)]
                    {
                        use std::os::windows::fs::MetadataExt;
                        if metadata.file_attributes() & 0x400 != 0 {
                            return false;
                        }
                    }
                    metadata.is_file()
                }) {
                    let _ = fs::remove_file(companion);
                }
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(file_failure(&path, error)),
        }
    }

    fn entry_path(&self, id: &RecoveryId) -> PathBuf {
        self.directory.join(format!("{ENTRY_PREFIX}{}{ENTRY_SUFFIX}", id.0))
    }

    fn new_stage(&self) -> Result<NamedTempFile, RecoveryError> {
        Builder::new().prefix(STAGE_PREFIX).rand_bytes(KEY_LENGTH).tempfile_in(&self.directory)
            .map_err(|error| file_failure(&self.directory, error).at(RecoveryPhase::Stage))
    }

    fn lock_writers(&self) -> Result<File, RecoveryError> {
        let path = self.directory.join(".jueony-recovery.lock");
        let gate = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(&path).map_err(|error| file_failure(&path, error))?;
        gate.lock().map_err(|error| file_failure(&path, error))?;
        Ok(gate)
    }
}

fn discard_stamp(file: &mut File, path: &Path, id: &RecoveryId) -> Result<RecoveryDiscardStamp, RecoveryError> {
    // Hash the raw record so a corrupt or unsupported entry can still be
    // discarded explicitly. Its header is not trusted on its own.
    let mut header = Vec::with_capacity(HEADER_LENGTH);
    Read::by_ref(file).take(HEADER_LENGTH as u64)
        .read_to_end(&mut header).map_err(|error| file_failure(path, error))?;
    let revision = (header.len() == HEADER_LENGTH && header[..8] == *SIGNATURE
        && &header[KEY_OFFSET..DOCUMENT_OFFSET] == id.0.as_bytes())
        .then(|| u64::from_le_bytes(header[REVISION_OFFSET..LENGTH_OFFSET].try_into().unwrap()));
    let mut hash = Sha256::new();
    hash.update(&header);
    io::copy(file, &mut hash).map_err(|error| file_failure(path, error))?;
    Ok(RecoveryDiscardStamp { revision, digest: hash.finalize().into() })
}

fn open_entry(path: &Path) -> Result<Option<File>, RecoveryError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(file_failure(path, error)),
    };
    if !metadata.is_file() {
        return Err(failure(RecoveryErrorKind::Corrupt, path));
    }
    match File::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(file_failure(path, error)),
    }
}

struct VerifiedRecord {
    schema: u16,
    version: DocumentVersion,
    format: DocumentFormat,
    digest: [u8; DIGEST_LENGTH],
    text_box: Option<DraftTextBoxSelection>,
    captured_page: Option<u32>,
    metadata: Option<DraftRecoveryMetadata>,
    origin: Option<DraftSourceOrigin>,
    scope: Option<RecoveryScopeKey>,
}

fn primary_schema(snapshot: &RecoverySnapshot) -> u16 {
    match (snapshot.origin.is_some(), snapshot.scope.is_some()) {
        (true, true) => SCOPE_SCHEMA,
        (true, false) => ORIGIN_SCHEMA,
        (false, _) => INTEGRITY_SCHEMA,
    }
}

fn origin_bytes(snapshot: &RecoverySnapshot) -> Vec<u8> {
    match (&snapshot.origin, &snapshot.scope) {
        (Some(origin), Some(scope)) => [origin.0.as_slice(), scope.0.as_slice()].concat(),
        (Some(origin), None) => origin.0.to_vec(),
        (None, _) => Vec::new(),
    }
}

fn record_header(id: &RecoveryId, snapshot: &RecoverySnapshot, schema: u16, flags: u8) -> [u8; HEADER_LENGTH] {
    let mut header = [0; HEADER_LENGTH];
    header[..8].copy_from_slice(SIGNATURE);
    header[8..10].copy_from_slice(&schema.to_le_bytes());
    header[10] = match snapshot.format { DocumentFormat::Hwp => 1, DocumentFormat::Hwpx => 2 };
    header[11] = flags;
    header[KEY_OFFSET..DOCUMENT_OFFSET].copy_from_slice(id.0.as_bytes());
    header[DOCUMENT_OFFSET..REVISION_OFFSET].copy_from_slice(&snapshot.version.document.0.to_le_bytes());
    header[REVISION_OFFSET..LENGTH_OFFSET].copy_from_slice(&snapshot.version.revision.to_le_bytes());
    header[LENGTH_OFFSET..].copy_from_slice(&(snapshot.bytes.len() as u64).to_le_bytes());
    header
}

/// Encodes a synthetic v4 record without publishing or replacing a draft.
pub(crate) fn encode_captured_page_candidate(
    id: &RecoveryId, snapshot: &RecoverySnapshot, page: u32, page_count: u32,
    owner: crate::BodyObjectAddress, text: &str,
) -> Option<Vec<u8>> {
    encode_verified_page_candidate(id, snapshot, page, page_count, |selection| selection.restore(owner, text).is_some())
}

/// Same record as [`encode_captured_page_candidate`]; `verify` checks the selection against
/// the serialized draft, for example a multi-paragraph story digest.
pub(crate) fn encode_verified_page_candidate(
    id: &RecoveryId, snapshot: &RecoverySnapshot, page: u32, page_count: u32,
    verify: impl FnOnce(DraftTextBoxSelection) -> bool,
) -> Option<Vec<u8>> {
    if !(2..page_count).contains(&page)
        || snapshot.bytes.len() as u64 > MAX_PAYLOAD
        || !has_signature(snapshot.format, &snapshot.bytes)
    {
        return None;
    }
    let selection = snapshot.text_box?;
    if !verify(selection) {
        return None;
    }
    let selection = selection.encode()?;
    let metadata = match &snapshot.metadata {
        Some(metadata) => encode_metadata(metadata)?,
        None => Vec::new(),
    };
    let flags = HAS_TEXT_BOX | u8::from(!metadata.is_empty()) * HAS_METADATA;
    let header = record_header(id, snapshot, CAPTURED_PAGE_SCHEMA, flags);
    let page = page.to_le_bytes();
    let fields = [snapshot.bytes.as_slice(), &selection, &page, &metadata];
    let mut hash = Sha256::new();
    hash.update(header);
    for field in fields {
        hash.update(field);
    }
    let mut encoded = header.to_vec();
    encoded.extend_from_slice(&hash.finalize());
    for field in fields {
        encoded.extend_from_slice(field);
    }
    Some(encoded)
}

fn matches_legacy_record(id: &RecoveryId, snapshot: &RecoverySnapshot, previous: &VerifiedRecord) -> bool {
    if !matches!(previous.schema, LEGACY_SCHEMA | TEXT_BOX_SCHEMA)
        || snapshot.metadata.is_some() || snapshot.origin.is_some() || snapshot.scope.is_some()
        || snapshot.text_box != previous.text_box
    {
        return false;
    }
    let mut hash = Sha256::new();
    hash.update(record_header(id, snapshot, previous.schema, 0));
    hash.update(&snapshot.bytes);
    if let Some(selection) = snapshot.text_box.and_then(DraftTextBoxSelection::encode) {
        hash.update(selection);
    }
    let digest: [u8; DIGEST_LENGTH] = hash.finalize().into();
    digest == previous.digest
}

fn encode_metadata(metadata: &DraftRecoveryMetadata) -> Option<Vec<u8>> {
    let name = metadata.display_name.as_bytes();
    if name.is_empty() || name.len() > MAX_DISPLAY_NAME || metadata.workspace_id == Some(0) {
        return None;
    }
    let mut bytes = Vec::with_capacity(METADATA_HEADER_LENGTH + name.len());
    bytes.extend(metadata.workspace_id.unwrap_or(0).to_le_bytes());
    bytes.push(u8::from(metadata.dirty));
    bytes.extend(metadata.captured_at_ms.to_le_bytes());
    bytes.extend((name.len() as u16).to_le_bytes());
    bytes.extend(name);
    Some(bytes)
}

fn read_metadata(file: &mut File, path: &Path, length: u64, hash: &mut Sha256) -> Result<DraftRecoveryMetadata, RecoveryError> {
    let corrupt = || failure(RecoveryErrorKind::Corrupt, path);
    let mut header = [0; METADATA_HEADER_LENGTH];
    file.read_exact(&mut header).map_err(|error| read_failure(path, error))?;
    let name_length = u16::from_le_bytes(header[17..].try_into().unwrap()) as usize;
    if name_length == 0 || name_length > MAX_DISPLAY_NAME || header[8] > 1
        || length != (METADATA_HEADER_LENGTH + name_length) as u64
    {
        return Err(corrupt());
    }
    let mut name = vec![0; name_length];
    file.read_exact(&mut name).map_err(|error| read_failure(path, error))?;
    hash.update(header);
    hash.update(&name);
    let workspace_id = u64::from_le_bytes(header[..8].try_into().unwrap());
    Ok(DraftRecoveryMetadata {
        workspace_id: (workspace_id != 0).then_some(workspace_id),
        display_name: String::from_utf8(name).map_err(|_| corrupt())?,
        dirty: header[8] == 1,
        captured_at_ms: u64::from_le_bytes(header[9..17].try_into().unwrap()),
    })
}

fn verify_stage(
    stage: &mut NamedTempFile,
    id: &RecoveryId,
    snapshot: &RecoverySnapshot,
) -> Result<VerifiedRecord, RecoveryError> {
    let path = stage.path().to_owned();
    let length = snapshot.bytes.len() as u64;
    if length > MAX_PAYLOAD || !has_signature(snapshot.format, &snapshot.bytes) {
        return Err(failure(RecoveryErrorKind::InvalidSnapshot, &path));
    }
    let text_box = snapshot.text_box.map(|selection| selection.encode()
        .ok_or_else(|| failure(RecoveryErrorKind::InvalidSnapshot, &path))).transpose()?;
    let metadata = snapshot.metadata.as_ref().map(|value| encode_metadata(value)
        .ok_or_else(|| failure(RecoveryErrorKind::InvalidSnapshot, &path))).transpose()?;
    let flags = u8::from(text_box.is_some()) * HAS_TEXT_BOX | u8::from(metadata.is_some()) * HAS_METADATA;
    let header = record_header(id, snapshot, primary_schema(snapshot), flags);
    let text_box = text_box.as_ref().map_or(&[][..], |bytes| bytes.as_slice());
    let metadata = metadata.as_deref().unwrap_or_default();
    let mut hash = Sha256::new();
    hash.update(header);
    hash.update(&snapshot.bytes);
    hash.update(text_box);
    let origin = origin_bytes(snapshot);
    hash.update(&origin);
    hash.update(metadata);
    let digest: [u8; DIGEST_LENGTH] = hash.finalize().into();

    let file = stage.as_file_mut();
    file.write_all(&header).and_then(|()| file.write_all(&digest))
        .and_then(|()| file.write_all(&snapshot.bytes)).and_then(|()| file.write_all(text_box))
        .and_then(|()| file.write_all(&origin))
        .and_then(|()| file.write_all(metadata))
        .and_then(|()| file.sync_all())
        .and_then(|()| file.rewind()).map_err(|error| file_failure(&path, error))?;
    let verified = read_verified(file, &path, id, &mut io::sink())?;
    if verified.digest != digest {
        return Err(failure(RecoveryErrorKind::Corrupt, &path));
    }
    Ok(verified)
}

fn read_verified(
    file: &mut File,
    path: &Path,
    id: &RecoveryId,
    output: &mut impl Write,
) -> Result<VerifiedRecord, RecoveryError> {
    let corrupt = || failure(RecoveryErrorKind::Corrupt, path);
    let mut header = [0; HEADER_LENGTH];
    let mut stored_digest = [0; DIGEST_LENGTH];
    file.read_exact(&mut header).and_then(|()| file.read_exact(&mut stored_digest))
        .map_err(|error| read_failure(path, error))?;
    if &header[..8] != SIGNATURE {
        return Err(corrupt());
    }
    let schema = u16::from_le_bytes([header[8], header[9]]);
    if !matches!(schema, LEGACY_SCHEMA | TEXT_BOX_SCHEMA | INTEGRITY_SCHEMA | CAPTURED_PAGE_SCHEMA | ORIGIN_SCHEMA | SCOPE_SCHEMA) {
        return Err(failure(RecoveryErrorKind::UnsupportedSchema, path));
    }
    let flags = header[11];
    let has_captured_page = schema == CAPTURED_PAGE_SCHEMA;
    if flags & !KNOWN_FLAGS != 0 || (matches!(schema, LEGACY_SCHEMA | TEXT_BOX_SCHEMA) && flags != 0)
        || (has_captured_page && flags & HAS_TEXT_BOX == 0)
        || &header[KEY_OFFSET..DOCUMENT_OFFSET] != id.0.as_bytes()
    {
        return Err(corrupt());
    }
    let format = match header[10] {
        1 => DocumentFormat::Hwp,
        2 => DocumentFormat::Hwpx,
        _ => return Err(corrupt()),
    };
    let version = DocumentVersion {
        document: DocumentId(read_number(&header, DOCUMENT_OFFSET)),
        revision: read_number(&header, REVISION_OFFSET),
    };
    let length = read_number(&header, LENGTH_OFFSET);
    let file_size = file.metadata().map_err(|error| file_failure(path, error))?.len();
    let has_text_box = schema == TEXT_BOX_SCHEMA || flags & HAS_TEXT_BOX != 0;
    let has_metadata = flags & HAS_METADATA != 0;
    let text_box_length = if has_text_box { DraftTextBoxSelection::LENGTH as u64 } else { 0 };
    if length == 0 || length > MAX_PAYLOAD {
        return Err(corrupt());
    }
    let page_length = if has_captured_page { CAPTURED_PAGE_LENGTH } else { 0 };
    let origin_length = match schema {
        ORIGIN_SCHEMA => ORIGIN_LENGTH,
        SCOPE_SCHEMA => ORIGIN_LENGTH + SCOPE_LENGTH,
        _ => 0,
    };
    let metadata_length = file_size.checked_sub((HEADER_LENGTH + DIGEST_LENGTH + page_length + origin_length) as u64 + length + text_box_length)
        .ok_or_else(corrupt)?;
    if (has_metadata && !(METADATA_HEADER_LENGTH as u64 + 1..=(METADATA_HEADER_LENGTH + MAX_DISPLAY_NAME) as u64).contains(&metadata_length))
        || (!has_metadata && metadata_length != 0)
    {
        return Err(corrupt());
    }

    let mut hash = Sha256::new();
    hash.update(header);
    let mut remaining = length;
    let mut buffer = [0; 64 * 1024];
    while remaining != 0 {
        let count = remaining.min(buffer.len() as u64) as usize;
        let chunk = &mut buffer[..count];
        file.read_exact(chunk).map_err(|error| read_failure(path, error))?;
        if remaining == length && !has_signature(format, chunk) {
            return Err(corrupt());
        }
        hash.update(&*chunk);
        output.write_all(chunk).map_err(|error| file_failure(path, error))?;
        remaining -= count as u64;
    }
    let text_box = if has_text_box {
        let mut bytes = [0; DraftTextBoxSelection::LENGTH];
        file.read_exact(&mut bytes).map_err(|error| read_failure(path, error))?;
        hash.update(bytes);
        Some(DraftTextBoxSelection::decode(bytes))
    } else {
        None
    };
    let captured_page = if has_captured_page {
        let mut bytes = [0; CAPTURED_PAGE_LENGTH];
        file.read_exact(&mut bytes).map_err(|error| read_failure(path, error))?;
        hash.update(bytes);
        let page = u32::from_le_bytes(bytes);
        if !(2..u32::MAX).contains(&page) {
            return Err(corrupt());
        }
        Some(page)
    } else {
        None
    };
    let origin = if matches!(schema, ORIGIN_SCHEMA | SCOPE_SCHEMA) {
        let mut bytes = [0; ORIGIN_LENGTH];
        file.read_exact(&mut bytes).map_err(|error| read_failure(path, error))?;
        hash.update(bytes);
        Some(DraftSourceOrigin(bytes))
    } else {
        None
    };
    let scope = if schema == SCOPE_SCHEMA {
        let mut bytes = [0; SCOPE_LENGTH];
        file.read_exact(&mut bytes).map_err(|error| read_failure(path, error))?;
        hash.update(bytes);
        Some(RecoveryScopeKey(bytes))
    } else {
        None
    };
    let metadata = has_metadata.then(|| read_metadata(file, path, metadata_length, &mut hash)).transpose()?;
    let digest: [u8; DIGEST_LENGTH] = hash.finalize().into();
    if stored_digest != digest || file.read(&mut buffer[..1]).map_err(|error| file_failure(path, error))? != 0 {
        return Err(corrupt());
    }
    Ok(VerifiedRecord { schema, version, format, digest, text_box, captured_page, metadata, origin, scope })
}

fn has_signature(format: DocumentFormat, bytes: &[u8]) -> bool {
    bytes.starts_with(match format {
        DocumentFormat::Hwp => b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1",
        DocumentFormat::Hwpx => b"PK\x03\x04",
    })
}

fn read_number(header: &[u8; HEADER_LENGTH], offset: usize) -> u64 {
    u64::from_le_bytes(header[offset..offset + 8].try_into().expect("fixed recovery header field"))
}

fn failure(kind: RecoveryErrorKind, path: &Path) -> RecoveryError {
    RecoveryError { phase: RecoveryPhase::Store, kind, path: path.to_owned(), source: None }
}

fn file_failure(path: &Path, error: io::Error) -> RecoveryError {
    RecoveryError { phase: RecoveryPhase::Store, kind: RecoveryErrorKind::File, path: path.to_owned(), source: Some(error) }
}

fn read_failure(path: &Path, error: io::Error) -> RecoveryError {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        failure(RecoveryErrorKind::Corrupt, path)
    } else {
        file_failure(path, error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, process::{Child, Command}, thread, time::{Duration, Instant}};

    const PROCESS_TEST: &str = "recovery_survives_new_processes_and_abandoned_stage";
    const TEST_PHASE: &str = "JUEONY_RECOVERY_STORE_TEST_PHASE";
    const TEST_DIRECTORY: &str = "JUEONY_RECOVERY_STORE_TEST_DIRECTORY";
    const TEST_PREFIX: &str = "jueony-recovery-store-test-";

    fn snapshot(document: u64, revision: u64, format: DocumentFormat, value: &str) -> RecoverySnapshot {
        let mut bytes = match format {
            DocumentFormat::Hwp => b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".to_vec(),
            DocumentFormat::Hwpx => b"PK\x03\x04".to_vec(),
        };
        bytes.extend_from_slice(value.as_bytes());
        RecoverySnapshot { version: DocumentVersion { document: DocumentId(document), revision }, format,
            bytes, text_box: None, metadata: None, origin: None, scope: None }
    }

    #[test]
    fn legacy_schemas_open_and_retry_beside_integrity_schema_in_both_formats() {
        use crate::{Paragraph, TextPosition};

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = crate::open();
        let version = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let version = editor.paste_body(version, at, at, "이전 복구 😀").unwrap().version;
        let version = editor.add_body_bookmark(version, at, "오래된 책갈피").unwrap().version;

        for (format, tag) in [(DocumentFormat::Hwp, 1), (DocumentFormat::Hwpx, 2)] {
            let directory = scratch.path().join(tag.to_string());
            fs::create_dir(&directory).unwrap();
            let store = RecoveryStore::open(&directory).unwrap();
            let payload = editor.encode_document(version, format).unwrap();
            let legacy_id = "LegacyDraftA000000000001";
            let mut header = b"JUEONYRC\x01\x00".to_vec();
            header.extend([tag, 0]);
            header.extend(legacy_id.as_bytes());
            header.extend(17_u64.to_le_bytes());
            header.extend(3_u64.to_le_bytes());
            header.extend((payload.len() as u64).to_le_bytes());
            assert_eq!(header.len(), 60);
            let mut digest = Sha256::new();
            digest.update(&header);
            digest.update(&payload);
            let legacy_bytes = [header, digest.finalize().to_vec(), payload.clone()].concat();
            let path = directory.join(format!("draft-{legacy_id}.snapshot"));
            fs::write(&path, &legacy_bytes).unwrap();
            let legacy_id = RecoveryId::parse(legacy_id).unwrap();

            let source = store.read(&legacy_id).unwrap().unwrap();
            assert_eq!(source.bytes, payload);
            assert_eq!(source.version, DocumentVersion { document: DocumentId(17), revision: 3 });
            assert_eq!(source.format, format);
            assert!(source.text_box.is_none());
            assert!(source.origin.is_none());
            let origin = DraftSourceOrigin([tag; ORIGIN_LENGTH]);
            let proposed = RecoverySnapshot { origin: Some(origin), ..source.clone() };
            assert_eq!(store.publish(&legacy_id, &proposed).unwrap_err().kind(), RecoveryErrorKind::VersionConflict);
            assert_eq!(store.read(&legacy_id).unwrap(), Some(source.clone()));
            let newer = RecoverySnapshot {
                version: DocumentVersion { document: DocumentId(17), revision: 4 },
                format, bytes: payload,
                text_box: Some(DraftTextBoxSelection::capture(
                    crate::BodyObjectAddress { anchor: at.paragraph, control: 0 }, "별도 선택", (0, 3),
                ).unwrap()),
                metadata: None,
                origin: None,
                scope: None,
            };
            store.publish(&legacy_id, &source).unwrap();
            let schema_two_id = RecoveryId::parse("LegacyDraftA000000000002").unwrap();
            let metadata = newer.text_box.unwrap().encode().unwrap();
            let header = record_header(&schema_two_id, &newer, 2, 0);
            let mut digest = Sha256::new();
            digest.update(header);
            digest.update(&newer.bytes);
            digest.update(metadata);
            let schema_two = [&header[..], &digest.finalize()[..], &newer.bytes, &metadata].concat();
            let schema_two_path = store.entry_path(&schema_two_id);
            fs::write(&schema_two_path, &schema_two).unwrap();
            assert_eq!(store.read(&schema_two_id).unwrap(), Some(newer.clone()));
            store.publish(&schema_two_id, &newer).unwrap();
            assert_eq!(fs::read(&schema_two_path).unwrap(), schema_two);
            let mut advanced = newer.clone();
            advanced.version.revision += 1;
            store.publish(&schema_two_id, &advanced).unwrap();
            assert_eq!(&fs::read(&schema_two_path).unwrap()[8..10], &3_u16.to_le_bytes());
            assert_eq!(store.read(&schema_two_id).unwrap(), Some(advanced.clone()));
            let known = RecoverySnapshot { origin: Some(origin), ..advanced };
            let known_id = store.create(&known).unwrap();
            let cold_store = RecoveryStore::open(&directory).unwrap();
            let (decoded, evidence) = cold_store.read_with_integrity(&known_id).unwrap().unwrap();
            assert_eq!(decoded, known);
            assert!(evidence.integrity_envelope);
            let known_path = store.entry_path(&known_id);
            let original = fs::read(&known_path).unwrap();
            assert_eq!(&original[8..10], &ORIGIN_SCHEMA.to_le_bytes());
            let mut tampered = original.clone();
            let origin_offset = tampered.len() - ORIGIN_LENGTH;
            tampered[origin_offset] ^= 1;
            fs::write(&known_path, tampered).unwrap();
            assert_eq!(cold_store.read(&known_id).unwrap_err().kind(), RecoveryErrorKind::Corrupt);
            fs::write(&known_path, original).unwrap();
            assert_eq!(cold_store.read(&known_id).unwrap().unwrap().origin, Some(origin));
            assert!(store.discard(&schema_two_id).unwrap());
            let newer_id = store.create(&newer).unwrap();
            assert_ne!(newer_id, legacy_id);
            assert_eq!(store.read(&newer_id).unwrap(), Some(newer));
            assert_eq!(store.read(&legacy_id).unwrap(), Some(source.clone()));
            assert_eq!(fs::read(path).unwrap(), legacy_bytes);
            let mut reopened = crate::open();
            let restored = reopened.open_document(&source.bytes).unwrap();
            assert_eq!(reopened.paragraph(restored, at.paragraph), Ok("이전 복구 😀"));
            assert_eq!(reopened.body_bookmarks(restored).unwrap().len(), 1);
        }
    }

    #[test]
    fn integrity_schema_covers_every_field_and_isolates_damage_in_both_formats() {
        use RecoveryErrorKind::*;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let store = RecoveryStore::open(scratch.path()).unwrap();
            let mut original = snapshot(17, 43, format, "body 😀");
            original.metadata = Some(DraftRecoveryMetadata {
                workspace_id: Some(73), display_name: "표시 이름 😀".into(),
                dirty: true, captured_at_ms: 1_700_000_000_123,
            });
            original.text_box = DraftTextBoxSelection::capture(
                crate::BodyObjectAddress { anchor: crate::Paragraph { section: 0, index: 0 }, control: 2 },
                "글상자", (0, 3),
            );
            let valid = store.create(&original).unwrap();
            let id = store.create(&original).unwrap();
            let path = store.entry_path(&id);
            let clean = fs::read(&path).unwrap();
            let payload = HEADER_LENGTH + DIGEST_LENGTH;
            let selection = payload + original.bytes.len();
            let metadata = selection + DraftTextBoxSelection::LENGTH;
            assert_eq!(&clean[8..12], &[3, 0, if format == DocumentFormat::Hwp { 1 } else { 2 }, 3]);
            assert_eq!(&clean[metadata..metadata + 8], &73_u64.to_le_bytes());
            assert_eq!(&clean[metadata + 9..metadata + 17], &1_700_000_000_123_u64.to_le_bytes());
            assert_eq!(&clean[metadata + 19..], "표시 이름 😀".as_bytes());
            let digest = Sha256::digest([&clean[..HEADER_LENGTH], &clean[payload..]].concat());
            assert_eq!(&clean[HEADER_LENGTH..payload], &digest[..]);
            assert_eq!(store.read(&id).unwrap(), Some(original.clone()));
            store.publish(&id, &original).unwrap();
            let mut conflicting = original.clone();
            conflicting.metadata.as_mut().unwrap().dirty = false;
            assert_eq!(store.publish(&id, &conflicting).unwrap_err().kind(), VersionConflict);

            let mut updated = original.clone();
            updated.version.revision += 1;
            for (offset, kind) in [
                (8, UnsupportedSchema), (10, Corrupt), (11, Corrupt), (KEY_OFFSET, Corrupt),
                (DOCUMENT_OFFSET, Corrupt), (REVISION_OFFSET, Corrupt), (LENGTH_OFFSET, Corrupt),
                (HEADER_LENGTH, Corrupt), (selection - 1, Corrupt), (selection, Corrupt),
                (metadata, Corrupt), (metadata + 8, Corrupt), (metadata + 9, Corrupt),
                (metadata + 17, Corrupt), (metadata + 19, Corrupt),
            ] {
                let mut damaged = clean.clone();
                damaged[offset] ^= if offset == 8 { 0x80 } else { 1 };
                fs::write(&path, &damaged).unwrap();
                assert_eq!(store.read(&id).unwrap_err().kind(), kind, "offset {offset}");
                assert_eq!(store.publish(&id, &updated).unwrap_err().kind(), kind);
                assert_eq!(fs::read(&path).unwrap(), damaged);
                assert_eq!(store.read(&valid).unwrap(), Some(original.clone()));
            }
            assert!(store.entries().unwrap().contains(&id));
            assert!(store.discard(&id).unwrap());
            assert_eq!(store.publish(&id, &updated).unwrap_err().kind(), MissingEntry);
            assert_eq!(store.entries().unwrap(), [valid]);
        }
    }

    #[test]
    fn captured_page_schema_reads_only_intact_bounded_evidence_in_both_formats() {
        use RecoveryErrorKind::*;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let store = RecoveryStore::open(scratch.path()).unwrap();
            let mut original = snapshot(17, 43, format, "body 😀");
            let selection = DraftTextBoxSelection::capture(
                crate::BodyObjectAddress { anchor: crate::Paragraph { section: 0, index: 2 }, control: 1 },
                "글상자", (0, 3),
            ).unwrap();
            original.text_box = Some(selection);
            original.metadata = Some(DraftRecoveryMetadata {
                workspace_id: Some(73), display_name: "제목".into(),
                dirty: true, captured_at_ms: 1_700_000_000_123,
            });
            let id = store.create(&original).unwrap();
            let path = store.entry_path(&id);
            let v3 = fs::read(&path).unwrap();
            assert_eq!(&v3[8..10], &3_u16.to_le_bytes());
            let payload = HEADER_LENGTH + DIGEST_LENGTH;
            let page_offset = payload + original.bytes.len() + DraftTextBoxSelection::LENGTH;
            let encode = |snapshot: &RecoverySnapshot, page, page_count, owner, text| {
                encode_captured_page_candidate(&id, snapshot, page, page_count, owner, text)
            };
            let v4 = encode(&original, 2, 3, selection.owner(), "글상자").unwrap();
            assert_eq!(encode(&original, 2, 3, selection.owner(), "글상자"), Some(v4.clone()));
            assert_eq!(fs::read(&path).unwrap(), v3);
            assert!(encode(&original, 1, 3, selection.owner(), "글상자").is_none());
            assert!(encode(&original, 3, 3, selection.owner(), "글상자").is_none());
            assert!(encode(&original, 2, 3, selection.owner(), "다른 값").is_none());
            let wrong_owner = crate::BodyObjectAddress { control: 0, ..selection.owner() };
            assert!(encode(&original, 2, 3, wrong_owner, "글상자").is_none());
            let mut invalid = original.clone();
            let mut invalid_range = selection.encode().unwrap();
            invalid_range[16..20].copy_from_slice(&1_u32.to_le_bytes());
            invalid.text_box = Some(DraftTextBoxSelection::decode(invalid_range));
            assert!(encode(&invalid, 2, 3, selection.owner(), "글상자").is_none());
            let rehash = |bytes: &mut [u8]| {
                let digest = Sha256::digest([&bytes[..HEADER_LENGTH], &bytes[payload..]].concat());
                bytes[HEADER_LENGTH..payload].copy_from_slice(&digest);
            };
            fs::write(&path, &v4).unwrap();
            let (read, evidence) = store.read_with_integrity(&id).unwrap().unwrap();
            assert_eq!((read.bytes, read.metadata), (original.bytes.clone(), original.metadata.clone()));
            assert!(read.text_box.is_none());
            assert_eq!(evidence.captured_text_box, Some((2, selection)));
            let public = crate::DraftRecovery::open(scratch.path()).unwrap();
            let [draft] = public.drafts().unwrap().try_into().ok().unwrap();
            let read = public.read(&draft).unwrap().unwrap();
            assert!(read.has_verified_integrity_envelope());
            assert_eq!(read.captured_text_box_selection(), Some((2, selection)));
            assert!(read.text_box_selection().is_none());
            let read = read.with_metadata(original.metadata.clone().unwrap());
            assert!(read.captured_text_box_selection().is_none());
            assert!(!read.has_verified_integrity_envelope());

            // A renamed entry with byte-identical contents still has the wrong record key.
            let other = store.create(&original).unwrap();
            let other_path = store.entry_path(&other);
            fs::write(&other_path, &v4).unwrap();
            assert_eq!(store.read_with_integrity(&other).unwrap_err().kind(), Corrupt);
            assert_eq!(store.publish(&id, &original).unwrap_err().kind(), VersionConflict);
            assert_eq!(fs::read(&path).unwrap(), v4);

            for offset in [HEADER_LENGTH, payload + original.bytes.len() - 1, page_offset - 1, page_offset] {
                let mut damaged = v4.clone();
                damaged[offset] ^= 1;
                fs::write(&path, damaged).unwrap();
                assert_eq!(store.read_with_integrity(&id).unwrap_err().kind(), Corrupt, "offset {offset}");
            }
            for page in [0_u32, 1, u32::MAX] {
                let mut damaged = v4.clone();
                damaged[page_offset..page_offset + CAPTURED_PAGE_LENGTH].copy_from_slice(&page.to_le_bytes());
                rehash(&mut damaged);
                fs::write(&path, damaged).unwrap();
                assert_eq!(store.read_with_integrity(&id).unwrap_err().kind(), Corrupt, "page {page}");
            }
            for end in [payload + original.bytes.len() - 1, page_offset, page_offset + 3] {
                fs::write(&path, &v4[..end]).unwrap();
                assert_eq!(store.read_with_integrity(&id).unwrap_err().kind(), Corrupt, "length {end}");
            }
            let mut missing_selection = v4.clone();
            missing_selection[11] &= !HAS_TEXT_BOX;
            rehash(&mut missing_selection);
            fs::write(&path, missing_selection).unwrap();
            assert_eq!(store.read_with_integrity(&id).unwrap_err().kind(), Corrupt);
            let mut wrong_offset = v4.clone();
            wrong_offset[LENGTH_OFFSET..HEADER_LENGTH]
                .copy_from_slice(&(original.bytes.len() as u64 + 1).to_le_bytes());
            rehash(&mut wrong_offset);
            fs::write(&path, wrong_offset).unwrap();
            assert_eq!(store.read_with_integrity(&id).unwrap_err().kind(), Corrupt);

            fs::write(&path, &v3).unwrap();
            let (read, evidence) = store.read_with_integrity(&id).unwrap().unwrap();
            assert_eq!(read, original);
            assert!(evidence.integrity_envelope);
            assert!(evidence.captured_text_box.is_none());
        }
    }

    #[test]
    fn optional_v4_companion_never_replaces_v3_document_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let workspace = scratch.path().join("workspace-73");
            fs::create_dir(&workspace).unwrap();
            let store = RecoveryStore::open(&workspace).unwrap();
            let mut editor = crate::open();
            let version = editor.create_document().unwrap();
            let mut document = snapshot(17, 43, format, "");
            document.bytes = editor.encode_document(version, format).unwrap();
            document.metadata = Some(DraftRecoveryMetadata {
                workspace_id: Some(73), display_name: "합성".into(), dirty: true, captured_at_ms: 1,
            });
            let id = store.create(&document).unwrap();
            let body_path = store.entry_path(&id);
            let body = fs::read(&body_path).unwrap();
            assert_eq!(&body[8..10], &3_u16.to_le_bytes());
            let companion = body_path.with_extension("selection-v4");
            let owner = crate::BodyObjectAddress { anchor: crate::Paragraph { section: 0, index: 2 }, control: 1 };
            let selection = DraftTextBoxSelection::capture(owner, "글상자", (0, 3)).unwrap();
            let mut candidate = document.clone();
            candidate.text_box = Some(selection);
            let encode = |candidate: &RecoverySnapshot| {
                encode_captured_page_candidate(&id, candidate, 2, 3, owner, "글상자").unwrap()
            };
            let valid = encode(&candidate);
            let attach = |store: &RecoveryStore| {
                store.read_with_integrity(&id).ok().flatten()
                    .and_then(|(_, evidence)| evidence.captured_text_box)
            };

            fs::create_dir(&companion).unwrap();
            let mut stage = store.new_stage().unwrap();
            stage.write_all(&valid).unwrap();
            assert!(stage.persist(&companion).is_err());
            assert_eq!(attach(&store), None);
            assert_eq!(store.read(&id).unwrap(), Some(document.clone()));
            fs::remove_dir(&companion).unwrap();
            let mut stage = store.new_stage().unwrap();
            stage.write_all(&valid).unwrap();
            stage.as_file().sync_all().unwrap();
            stage.persist(&companion).unwrap();
            drop(store);

            let store = RecoveryStore::open(&workspace).unwrap();
            assert_eq!(store.entries().unwrap(), [id.clone()]);
            assert_eq!(store.read(&id).unwrap(), Some(document.clone()));
            assert_eq!(attach(&store), Some((2, selection)));

            let mut damaged = valid.clone();
            damaged[HEADER_LENGTH] ^= 1;
            fs::write(&companion, damaged).unwrap();
            assert_eq!(attach(&store), None);
            for unrelated in [
                RecoverySnapshot { metadata: Some(DraftRecoveryMetadata {
                    workspace_id: Some(74), ..candidate.metadata.clone().unwrap()
                }), ..candidate.clone() },
                RecoverySnapshot { version: DocumentVersion { document: DocumentId(18), revision: 43 }, ..candidate.clone() },
                RecoverySnapshot { version: DocumentVersion { document: DocumentId(17), revision: 44 }, ..candidate.clone() },
                RecoverySnapshot { bytes: [candidate.bytes.as_slice(), &[0]].concat(), ..candidate.clone() },
            ] {
                fs::write(&companion, encode(&unrelated)).unwrap();
                assert_eq!(attach(&store), None);
                assert_eq!(store.read(&id).unwrap(), Some(document.clone()));
            }
            assert_eq!(fs::read(body_path).unwrap(), body);
            fs::write(&companion, &valid).unwrap();
            assert!(store.discard(&id).unwrap());
            assert!(!companion.exists());
            fs::write(&companion, valid).unwrap();
            assert!(!store.discard(&id).unwrap());
            assert!(companion.is_file());
            assert!(store.entries().unwrap().is_empty());
            assert_eq!(attach(&store), None);
        }
    }

    #[test]
    fn companion_candidate_checks_exact_head_and_activation_under_lock() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::tempdir().unwrap();
            let workspace = scratch.path().join("workspace-73");
            fs::create_dir(&workspace).unwrap();
            let store = RecoveryStore::open(&workspace).unwrap();
            let mut primary = snapshot(17, 43, format, "synthetic body");
            primary.metadata = Some(DraftRecoveryMetadata {
                workspace_id: Some(73), display_name: "합성".into(), dirty: true, captured_at_ms: 1,
            });
            let id = store.create(&primary).unwrap();
            let path = store.entry_path(&id);
            let companion = path.with_extension("selection-v4");
            let original = fs::read(&path).unwrap();
            let owner = crate::BodyObjectAddress { anchor: crate::Paragraph { section: 0, index: 2 }, control: 1 };
            let mut candidate = primary.clone();
            candidate.text_box = DraftTextBoxSelection::capture(owner, "글상자", (0, 3));
            let encode = |page| encode_captured_page_candidate(&id, &candidate, page, 4, owner, "글상자").unwrap();
            let persist = |file: NamedTempFile, path: &Path| file.persist(path)
                .map(|_| ()).map_err(|error| error.error);
            let generation = std::sync::Mutex::new(4);
            let guard = || {
                let guard = generation.lock().unwrap();
                (*guard == 4).then_some(guard)
            };
            let valid = encode(2);
            store.publish_companion_candidate(&id, &candidate, 2, &valid, guard, |stage, path| {
                assert!(generation.try_lock().is_err());
                persist(stage, path)
            }).unwrap();
            store.publish_companion_candidate(&id, &candidate, 2, &valid, guard, |_, _| panic!("identical retry")).unwrap();
            let corrupt = &valid[..valid.len() - 1];
            assert!(store.publish_companion_candidate(&id, &candidate, 2, corrupt, guard, persist).is_err());
            assert!(store.publish_companion_candidate(&id, &candidate, 3, &valid, guard, persist).is_err());
            assert_eq!(fs::read(&companion).unwrap(), valid);
            *generation.lock().unwrap() = 6;
            assert!(store.publish_companion_candidate(&id, &candidate, 3, &encode(3), guard, persist).is_err());
            assert_eq!(fs::read(&companion).unwrap(), valid);
            *generation.lock().unwrap() = 4;
            assert!(store.publish_companion_candidate(&id, &candidate, 3, &encode(3), guard, |_, _| {
                assert!(generation.try_lock().is_err());
                Err(io::Error::other("injected atomic move failure"))
            }).is_err());
            assert!(!companion.exists());
            assert_eq!(fs::read(&path).unwrap(), original);
            let mut newer = primary.clone();
            newer.version.revision += 1;
            store.publish(&id, &newer).unwrap();
            assert_eq!(store.publish_companion_candidate(&id, &candidate, 2, &valid, guard, persist).unwrap_err().kind(),
                RecoveryErrorKind::VersionConflict);
            assert_eq!(store.read(&id).unwrap(), Some(newer));
            assert!(!companion.exists());
        }
    }

    #[test]
    fn draft_text_box_metadata_is_bound_to_the_verified_draft_envelope() {
        let scratch = tempfile::tempdir().unwrap();
        let store = RecoveryStore::open(scratch.path()).unwrap();
        let legacy = snapshot(1, 5, DocumentFormat::Hwp, "legacy");
        let old_id = store.create(&legacy).unwrap();
        assert_eq!(store.read(&old_id).unwrap(), Some(legacy.clone()));
        let owner = crate::BodyObjectAddress { anchor: crate::Paragraph { section: 0, index: 0 }, control: 2 };
        let selected = DraftTextBoxSelection::capture(owner, "새😀글", (7, 0)).unwrap();
        let mut updated = snapshot(1, 6, DocumentFormat::Hwpx, "updated");
        updated.text_box = Some(selected);
        store.publish(&old_id, &updated).unwrap();
        assert_eq!(store.read(&old_id).unwrap(), Some(updated.clone()));
        let foreign = store.create(&legacy).unwrap();
        let bytes = fs::read(store.entry_path(&old_id)).unwrap();
        fs::write(store.entry_path(&foreign), &bytes).unwrap();
        assert_eq!(store.read(&foreign).unwrap_err().kind(), RecoveryErrorKind::Corrupt);
        let mut damaged = bytes;
        *damaged.last_mut().unwrap() ^= 1;
        fs::write(store.entry_path(&old_id), &damaged).unwrap();
        assert_eq!(store.read(&old_id).unwrap_err().kind(), RecoveryErrorKind::Corrupt);
    }

    #[test]
    fn lists_newest_snapshot_before_lexically_earlier_id() {
        let scratch = tempfile::tempdir().unwrap();
        let store = RecoveryStore::open(scratch.path()).unwrap();
        let old = snapshot(1, 5, DocumentFormat::Hwp, "old");
        let mut ids = [store.create(&old).unwrap(), store.create(&old).unwrap()];
        ids.sort();
        let epoch = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for (id, modified) in ids.iter().zip([epoch, epoch + Duration::from_secs(1)]) {
            fs::OpenOptions::new().write(true).open(store.entry_path(id)).unwrap()
                .set_modified(modified).unwrap();
        }
        ids.reverse();
        assert_eq!(store.entries().unwrap(), ids);
    }

    #[test]
    fn publishes_exact_versions_and_discards_only_the_requested_entry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = RecoveryStore::open(scratch.path()).unwrap();
        let original = snapshot(1, 3, DocumentFormat::Hwp, "문서 초안");
        let id = store.create(&original).unwrap();
        // A new process can issue the same in-memory DocumentId.
        let other = store.create(&original).unwrap();
        assert_ne!(id, other);
        assert_eq!(store.read(&id).unwrap(), Some(original.clone()));
        store.publish(&id, &original).unwrap();

        let conflict = snapshot(1, 3, DocumentFormat::Hwp, "다른 내용");
        assert_eq!(store.publish(&id, &conflict).unwrap_err().kind(), RecoveryErrorKind::VersionConflict);
        let foreign = snapshot(2, 99, DocumentFormat::Hwp, "다른 문서");
        assert_eq!(store.publish(&id, &foreign).unwrap_err().kind(), RecoveryErrorKind::DifferentDocument);
        assert_eq!(store.read(&id).unwrap(), Some(original.clone()));

        let updated = snapshot(1, 4, DocumentFormat::Hwpx, "그 다음 초안");
        store.publish(&id, &updated).unwrap();
        assert_eq!(store.publish(&id, &original).unwrap_err().kind(), RecoveryErrorKind::StaleRevision);
        assert_eq!(store.read(&id).unwrap(), Some(updated.clone()));
        assert!(store.discard(&id).unwrap());
        assert!(!store.discard(&id).unwrap());
        assert_eq!(store.publish(&id, &updated).unwrap_err().kind(), RecoveryErrorKind::MissingEntry);
        assert_eq!(store.entries().unwrap(), vec![other.clone()]);
        assert_eq!(store.read(&other).unwrap(), Some(original));
    }

    #[test]
    fn rejected_input_and_corruption_preserve_recoverable_evidence() {
        use RecoveryErrorKind::*;
        let scratch = tempfile::tempdir().unwrap();
        let store = RecoveryStore::open(scratch.path()).unwrap();
        let original = snapshot(1, 2, DocumentFormat::Hwpx, "복구될 내용");
        let id = store.create(&original).unwrap();
        let mut invalid = original.clone();
        invalid.version.revision += 1;
        invalid.format = DocumentFormat::Hwp;
        assert_eq!(store.publish(&id, &invalid).unwrap_err().kind(), InvalidSnapshot);
        assert_eq!(store.read(&id).unwrap(), Some(original));

        let location = store.entry_path(&id);
        let clean = fs::read(&location).unwrap();
        let mut tampered = clean.clone();
        tampered[REVISION_OFFSET] ^= 1;
        fs::write(&location, &tampered).unwrap();
        let damage = store.read(&id).unwrap_err();
        assert_eq!(damage.kind(), Corrupt);
        assert_eq!(damage.path, location);
        assert!(!damage.to_string().contains(&location.to_string_lossy().to_string()));

        let mut tampered_payload = clean.clone();
        *tampered_payload.last_mut().unwrap() ^= 1;
        fs::write(&location, &tampered_payload).unwrap();
        assert_eq!(store.read(&id).unwrap_err().kind(), Corrupt);
        fs::write(&location, &clean[..clean.len() - 1]).unwrap();
        assert_eq!(store.read(&id).unwrap_err().kind(), Corrupt);
        let update = snapshot(1, 5, DocumentFormat::Hwpx, "후속 작성");
        assert_eq!(store.publish(&id, &update).unwrap_err().kind(), Corrupt);
        assert_eq!(fs::read(&location).unwrap(), clean[..clean.len() - 1]);
        assert!(store.discard(&id).unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn blocked_windows_rename_retains_previous_snapshot_until_retry() {
        use std::os::windows::fs::OpenOptionsExt;

        const SHARE_READ: u32 = 1;
        const SHARE_WRITE: u32 = 2;
        let scratch = tempfile::tempdir().unwrap();
        let store = RecoveryStore::open(scratch.path()).unwrap();
        let original = snapshot(3, 4, DocumentFormat::Hwp, "지금 복구 상태");
        let id = store.create(&original).unwrap();
        let newer = snapshot(3, 5, DocumentFormat::Hwp, "새로 쓴 복구 상태");

        let blocker = OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_WRITE)
            .open(store.entry_path(&id)).unwrap();
        assert_eq!(store.publish(&id, &newer).unwrap_err().kind(), RecoveryErrorKind::File);
        assert_eq!(store.read(&id).unwrap(), Some(original));
        drop(blocker);

        store.publish(&id, &newer).unwrap();
        assert_eq!(store.read(&id).unwrap(), Some(newer));
    }

    #[test]
    fn recovery_survives_new_processes_and_abandoned_stage() {
        if let Ok(phase) = env::var(TEST_PHASE) {
            let directory = env::var_os(TEST_DIRECTORY).unwrap();
            let directory = Path::new(&directory);
            assert!(directory.is_absolute());
            assert!(directory.file_name().unwrap().to_str().unwrap().starts_with(TEST_PREFIX));
            let store = RecoveryStore::open(directory).unwrap();
            let hwp = snapshot(7, 2, DocumentFormat::Hwp, "저장하지 않은 초안");
            let hwpx = snapshot(7, 5, DocumentFormat::Hwpx, "두 번째 한글 초안");
            match phase.as_str() {
                "publish" => {
                    store.create(&hwp).unwrap();
                    store.create(&hwpx).unwrap();
                }
                "torn" => {
                    let mut stage = store.new_stage().unwrap();
                    stage.write_all(b"JUEONYRC\x01").unwrap();
                    stage.as_file().sync_all().unwrap();
                    fs::write(directory.join("torn.ready"), std::process::id().to_le_bytes()).unwrap();
                    loop { thread::park(); }
                }
                "read" => {
                    let ids = store.entries().unwrap();
                    let recovered: Vec<_> = ids.iter().map(|id| store.read(id).unwrap().unwrap()).collect();
                    assert_eq!(recovered.len(), 2);
                    assert!(recovered.contains(&hwp));
                    assert!(recovered.contains(&hwpx));
                }
                _ => panic!("unexpected recovery test phase {phase}"),
            }
            fs::write(directory.join(format!("{phase}.done")), std::process::id().to_le_bytes()).unwrap();
            return;
        }

        let scratch = Builder::new().prefix(TEST_PREFIX).tempdir().unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        complete_child(scratch.path(), "publish", deadline);

        let mut torn = start_child(scratch.path(), "torn");
        let marker = scratch.path().join("torn.ready");
        while fs::read(&marker).ok().as_deref() != Some(&torn.id().to_le_bytes()) {
            assert!(torn.try_wait().unwrap().is_none(), "torn write child exited before interruption");
            if Instant::now() >= deadline {
                terminate(&mut torn);
                panic!("torn write child timed out");
            }
            thread::sleep(Duration::from_millis(25));
        }
        terminate(&mut torn);
        assert!(fs::read_dir(scratch.path()).unwrap().any(|entry| {
            entry.unwrap().file_name().to_string_lossy().starts_with(STAGE_PREFIX)
        }));
        complete_child(scratch.path(), "read", deadline);
    }

    const RETRY_TEST: &str = "interrupted_checkpoint_writer_retries_same_id_in_both_formats";
    const STOP_WRITER: &str = "checkpoint-stop-before-persist";
    const RETRY_WRITER: &str = "checkpoint-retry";
    const WRITER_READY: &str = "checkpoint-writer.ready";

    pub(super) fn pause_checkpoint_writer(directory: &Path) {
        if env::var(TEST_PHASE).ok().as_deref() == Some(STOP_WRITER)
            && env::var_os(TEST_DIRECTORY)
                .and_then(|path| PathBuf::from(path).canonicalize().ok())
                .as_deref() == Some(directory)
        {
            fs::write(directory.join(WRITER_READY), std::process::id().to_le_bytes()).unwrap();
            loop {
                thread::park();
            }
        }
    }

    #[test]
    fn interrupted_checkpoint_writer_retries_same_id_in_both_formats() {
        if let Ok(phase) = env::var(TEST_PHASE) {
            let directory = PathBuf::from(env::var_os(TEST_DIRECTORY).unwrap());
            assert!(directory.is_absolute());
            assert!(directory.file_name().unwrap().to_str().unwrap().starts_with(TEST_PREFIX));
            let store = RecoveryStore::open(&directory).unwrap();
            let (id, original) = store.entries().unwrap().into_iter().find_map(|id| {
                let record = store.read(&id).unwrap().unwrap();
                (record.version.document == DocumentId(7)).then_some((id, record))
            }).expect("expected original checkpoint");
            assert_eq!(original, snapshot(7, 1, original.format, "이전 초안"));
            let updated = snapshot(7, 2, original.format, "재시도 초안");
            store.publish(&id, &updated).unwrap();
            assert_eq!(phase, RETRY_WRITER, "writer returned before interruption");

            let published = fs::read(store.entry_path(&id)).unwrap();
            store.publish(&id, &updated).unwrap();
            assert_eq!(fs::read(store.entry_path(&id)).unwrap(), published);
            assert_eq!(RecoveryStore::open(&directory).unwrap().read(&id).unwrap(), Some(updated));
            fs::write(directory.join(format!("{phase}.done")), std::process::id().to_le_bytes()).unwrap();
            return;
        }

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = Builder::new().prefix(TEST_PREFIX).tempdir().unwrap();
            let directory = scratch.path();
            let store = RecoveryStore::open(directory).unwrap();
            let original = snapshot(7, 1, format, "이전 초안");
            let neighbor = snapshot(8, 1, format, "이웃 초안");
            let id = store.create(&original).unwrap();
            let neighbor_id = store.create(&neighbor).unwrap();
            let original_bytes = fs::read(store.entry_path(&id)).unwrap();
            let neighbor_bytes = fs::read(store.entry_path(&neighbor_id)).unwrap();
            let (_, approval) = store.inspect_for_discard(&id).unwrap().unwrap();

            let mut writer = OwnedCheckpointChild(start_test_child(RETRY_TEST, directory, STOP_WRITER));
            let pid = writer.0.id().to_le_bytes();
            let deadline = Instant::now() + Duration::from_secs(30);
            loop {
                if fs::read(directory.join(WRITER_READY)).ok().as_deref() == Some(&pid[..]) {
                    break;
                }
                assert!(writer.0.try_wait().unwrap().is_none(), "writer exited before the pre-persist pause");
                assert!(Instant::now() < deadline, "writer never reached the pre-persist pause");
                thread::sleep(Duration::from_millis(25));
            }
            let status = writer.stop_and_reap().expect("terminate and reap the synchronized writer");
            assert!(!status.success());

            let reopened = RecoveryStore::open(directory).unwrap();
            let mut expected_ids = vec![id.clone(), neighbor_id.clone()];
            expected_ids.sort();
            let assert_catalog = |store: &RecoveryStore| {
                let mut listed = store.entries().unwrap();
                listed.sort();
                assert_eq!(listed, expected_ids);
            };
            assert_catalog(&reopened);
            assert!(fs::read_dir(directory).unwrap().any(|entry| {
                entry.unwrap().file_name().to_string_lossy().starts_with(STAGE_PREFIX)
            }));
            assert_eq!(fs::read(reopened.entry_path(&id)).unwrap(), original_bytes);
            assert_eq!(reopened.read(&id).unwrap(), Some(original));
            assert_eq!(fs::read(reopened.entry_path(&neighbor_id)).unwrap(), neighbor_bytes);

            let retry = start_test_child(RETRY_TEST, directory, RETRY_WRITER);
            let mut retry = OwnedCheckpointChild(retry);
            let deadline = Instant::now() + Duration::from_secs(30);
            let status = loop {
                if let Some(status) = retry.0.try_wait().unwrap() {
                    break status;
                }
                assert!(Instant::now() < deadline, "checkpoint retry child timed out");
                thread::sleep(Duration::from_millis(25));
            };
            assert!(status.success(), "checkpoint retry child failed: {status}");
            assert_eq!(
                fs::read(directory.join(format!("{RETRY_WRITER}.done"))).unwrap(),
                retry.0.id().to_le_bytes(),
            );

            let reopened = RecoveryStore::open(directory).unwrap();
            let published = fs::read(reopened.entry_path(&id)).unwrap();
            assert_ne!(published, original_bytes);
            assert_eq!(reopened.discard_approved(approval).unwrap_err().kind(), RecoveryErrorKind::DiscardChanged);
            assert_eq!(fs::read(reopened.entry_path(&id)).unwrap(), published);
            assert_eq!(reopened.read(&id).unwrap(), Some(snapshot(7, 2, format, "재시도 초안")));
            assert_eq!(fs::read(reopened.entry_path(&neighbor_id)).unwrap(), neighbor_bytes);
            assert_eq!(reopened.read(&neighbor_id).unwrap(), Some(neighbor));
            assert_catalog(&reopened);
            scratch.close().unwrap();
        }
    }

    struct OwnedCheckpointChild(Child);

    impl OwnedCheckpointChild {
        fn stop_and_reap(&mut self) -> io::Result<std::process::ExitStatus> {
            if let Some(status) = self.0.try_wait()? {
                return Ok(status);
            }
            if let Err(error) = self.0.kill() {
                return self.0.try_wait()?.ok_or(error);
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(status) = self.0.try_wait()? {
                    return Ok(status);
                }
                if Instant::now() >= deadline {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "checkpoint child did not exit"));
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }

    impl Drop for OwnedCheckpointChild {
        fn drop(&mut self) {
            if let Err(error) = self.stop_and_reap() {
                eprintln!("checkpoint child {} cleanup failed: {error}", self.0.id());
            }
        }
    }


    fn start_child(directory: &Path, phase: &str) -> Child {
        start_test_child(PROCESS_TEST, directory, phase)
    }

    fn start_test_child(test_name: &str, directory: &Path, phase: &str) -> Child {
        let (_, module) = module_path!().split_once("::").unwrap();
        let test = format!("{module}::{test_name}");
        Command::new(env::current_exe().unwrap()).args(["--exact", &test])
            .env(TEST_DIRECTORY, directory).env(TEST_PHASE, phase).spawn().unwrap()
    }

    fn complete_child(directory: &Path, phase: &str, deadline: Instant) {
        let mut child = start_child(directory, phase);
        let pid = child.id();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "recovery {phase} child failed {status}");
                assert_eq!(fs::read(directory.join(format!("{phase}.done"))).unwrap(), pid.to_le_bytes());
                return;
            }
            if Instant::now() >= deadline {
                terminate(&mut child);
                panic!("recovery {phase} child timed out");
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn terminate(child: &mut Child) {
        child.kill().expect("terminate only the owned recovery probe process");
        child.wait().expect("wait for the owned recovery probe process");
    }

    #[test]
    fn scope_schema_records_the_original_identity_only_with_an_origin_in_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        for (format, tag) in [(DocumentFormat::Hwp, 31), (DocumentFormat::Hwpx, 32)] {
            let directory = scratch.path().join(format!("{format:?}"));
            fs::create_dir(&directory).unwrap();
            let store = RecoveryStore::open(&directory).unwrap();
            let scope = RecoveryScopeKey([tag; SCOPE_LENGTH]);
            let bound = RecoverySnapshot {
                origin: Some(DraftSourceOrigin([tag; ORIGIN_LENGTH])), scope: Some(scope),
                ..snapshot(21, 1, format, "범위 초안")
            };
            let bound_id = store.create(&bound).unwrap();
            let raw = fs::read(store.entry_path(&bound_id)).unwrap();
            assert_eq!(&raw[8..10], &SCOPE_SCHEMA.to_le_bytes());
            assert_eq!(store.read(&bound_id).unwrap(), Some(bound.clone()));

            // Without an origin the identity is not recorded, so the draft stays unattributed.
            let unbound = RecoverySnapshot { scope: Some(scope), ..snapshot(22, 1, format, "제목 없음") };
            let unbound_id = store.create(&unbound).unwrap();
            assert_eq!(store.read(&unbound_id).unwrap().unwrap().scope, None);

            let mut scopes = store.draft_scopes().unwrap();
            scopes.sort_by(|left, right| left.0.cmp(&right.0));
            let mut expected = vec![(bound_id.clone(), Ok(Some(scope))), (unbound_id.clone(), Ok(None))];
            expected.sort_by(|left, right| left.0.cmp(&right.0));
            assert_eq!(scopes, expected);

            // A changed identity byte fails the record digest and is listed as unknown.
            let path = store.entry_path(&bound_id);
            let mut tampered = raw.clone();
            let scope_offset = tampered.len() - SCOPE_LENGTH;
            tampered[scope_offset] ^= 1;
            fs::write(&path, &tampered).unwrap();
            assert!(store.draft_scopes().unwrap().contains(&(bound_id.clone(), Err(RecoveryErrorKind::Corrupt))));
            assert!(store.drafts_with_scope(scope).unwrap().is_empty(), "an unverified draft is never attributed");
            fs::write(&path, &raw).unwrap();
            assert_eq!(store.read(&bound_id).unwrap().unwrap().scope, Some(scope));
        }
    }

    #[test]
    fn drafts_are_attributed_to_an_original_only_by_their_verified_identity() {
        let scratch = tempfile::tempdir().unwrap();
        let store = RecoveryStore::open(scratch.path()).unwrap();
        let mine = RecoveryScopeKey([41; SCOPE_LENGTH]);
        let other = RecoveryScopeKey([42; SCOPE_LENGTH]);
        let bound = |revision, scope| RecoverySnapshot {
            origin: Some(DraftSourceOrigin([43; ORIGIN_LENGTH])), scope: Some(scope),
            ..snapshot(23, revision, DocumentFormat::Hwpx, "범위 초안")
        };
        let first = store.create(&bound(1, mine)).unwrap();
        let second = store.create(&bound(2, mine)).unwrap();
        store.create(&bound(3, other)).unwrap();
        store.create(&snapshot(24, 1, DocumentFormat::Hwpx, "제목 없음")).unwrap();
        let mut attributed = store.drafts_with_scope(mine).unwrap();
        attributed.sort();
        let mut expected = vec![first.clone(), second];
        expected.sort();
        assert_eq!(attributed, expected);
        assert_eq!(store.drafts_with_scope(other).unwrap().len(), 1);
        assert!(store.drafts_with_scope(RecoveryScopeKey([44; SCOPE_LENGTH])).unwrap().is_empty());
        assert!(store.discard(&first).unwrap());
        assert_eq!(store.drafts_with_scope(mine).unwrap().len(), 1);
    }
}
