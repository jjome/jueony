use sha2::{Digest, Sha256};
use std::{fs, io::{self, Read, Seek, Write}, path::{Path, PathBuf}};

#[cfg(windows)]
#[path = "windows_file_entry.rs"]
mod windows_file_entry;
#[cfg(windows)]
pub(crate) use windows_file_entry::{open_rename_source, rename_handle};
#[cfg(windows)]
#[path = "windows_save_transaction.rs"]
mod windows_save_transaction;

const MAX_BYTES: u64 = 128 * 1024 * 1024;

pub struct DocumentFile {
    pub path: PathBuf,
    fingerprint: Option<FileFingerprint>,
    unverified_commit: bool,
}

fn invalid(message: &str) -> io::Error { io::Error::other(message) }

#[derive(Debug)]
pub struct UnverifiedDocumentCommit;

impl std::fmt::Display for UnverifiedDocumentCommit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("저장 파일의 실제 내용을 확인하지 못했습니다. 편집 내용을 유지하고 파일을 다시 열어 확인해 주세요.")
    }
}

impl std::error::Error for UnverifiedDocumentCommit {}

#[cfg(windows)]
#[derive(Debug)]
pub(crate) struct AtomicSaveUnavailable;

#[cfg(windows)]
impl std::fmt::Display for AtomicSaveUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("이 저장 위치에서는 원자 저장을 사용할 수 없습니다. 새 이름으로 저장하세요.")
    }
}

#[cfg(windows)]
impl std::error::Error for AtomicSaveUnavailable {}

#[derive(Debug)]
pub enum BoundDocumentSourceConflict {
    Missing,
    Changed,
}

impl std::fmt::Display for BoundDocumentSourceConflict {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Missing => "파일을 찾을 수 없습니다.",
            Self::Changed => "원본 확인 중 파일이 바뀌었습니다. 다시 선택해 주세요.",
        })
    }
}

impl std::error::Error for BoundDocumentSourceConflict {}

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct EntryIdentity {
    volume_serial: u64,
    file_id: [u8; 16],
}

#[cfg(not(windows))]
type EntryIdentity = ();

#[cfg(windows)]
fn entry_identity(file: &fs::File) -> io::Result<EntryIdentity> {
    use std::{mem::{size_of, MaybeUninit}, os::windows::io::{AsRawHandle, RawHandle}};
    const FILE_ID_INFO_CLASS: i32 = 18;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(handle: RawHandle, class: i32, out: *mut EntryIdentity, len: u32) -> i32;
    }
    let mut info = MaybeUninit::uninit();
    // The file stays open during the call. FileIdInfo fills this FILE_ID_INFO on success.
    let ok = unsafe {
        GetFileInformationByHandleEx(file.as_raw_handle(), FILE_ID_INFO_CLASS, info.as_mut_ptr(),
            size_of::<EntryIdentity>() as u32)
    };
    if ok == 0 { return Err(io::Error::last_os_error()); }
    let identity = unsafe { info.assume_init() };
    if identity.file_id == [0; 16] { return Err(invalid("원본 파일의 정체성을 확인할 수 없습니다.")); }
    Ok(identity)
}

#[cfg(not(windows))]
fn entry_identity(_: &fs::File) -> io::Result<EntryIdentity> { Ok(()) }

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileFingerprint {
    hash: [u8; 32],
    identity: EntryIdentity,
}

struct FileContents {
    bytes: Vec<u8>,
    identity: EntryIdentity,
}

impl FileContents {
    fn fingerprint(&self) -> FileFingerprint {
        FileFingerprint { hash: hash(&self.bytes), identity: self.identity }
    }
}

fn read_optional(path: &Path) -> io::Result<Option<FileContents>> {
    read_optional_with(path, |path| fs::File::open(path))
}

#[cfg(windows)]
fn open_without_write_or_delete_sharing(path: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
}

fn read_committed(path: &Path) -> io::Result<Option<FileContents>> {
    #[cfg(windows)]
    {
        // Keep the published entry stable throughout readback. The default
        // sharing flags allow a writer or rename while this handle is reading.
        read_optional_with(path, open_without_write_or_delete_sharing)
    }
    #[cfg(not(windows))]
    read_optional(path)
}

fn read_optional_with(
    path: &Path, open: impl FnOnce(&Path) -> io::Result<fs::File>,
) -> io::Result<Option<FileContents>> {
    let Some(file) = open_optional_regular_file(path, open)? else { return Ok(None) };
    let identity = entry_identity(&file)?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES { return Err(invalid("파일 크기가 제한을 초과했습니다.")); }
    Ok(Some(FileContents { bytes, identity }))
}

fn open_optional_regular_file(
    path: &Path, open: impl FnOnce(&Path) -> io::Result<fs::File>,
) -> io::Result<Option<fs::File>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.file_type().is_file() { return Err(invalid("일반 파일만 선택할 수 있습니다.")); }
            if meta.len() > MAX_BYTES { return Err(invalid("현재 검증판은 128 MiB 이하 파일을 지원합니다.")); }
            let file = open(path)?;
            if !file.metadata()?.is_file() { return Err(invalid("일반 파일만 선택할 수 있습니다.")); }
            Ok(Some(file))
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn hash(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }

fn validate_write_size(size: u64) -> io::Result<()> {
    if size == 0 || size > MAX_BYTES { return Err(invalid("저장 데이터 크기가 올바르지 않습니다.")); }
    Ok(())
}

fn stage_write(
    path: &Path, bytes: &[u8], write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
) -> io::Result<(tempfile::NamedTempFile, EntryIdentity)> {
    let parent = path.parent().ok_or_else(|| invalid("저장 폴더가 없습니다."))?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    let identity = write_verified_stage(staged.as_file_mut(), bytes, write)?;
    Ok((staged, identity))
}

fn write_verified_stage(
    file: &mut fs::File, bytes: &[u8], write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
) -> io::Result<EntryIdentity> {
    write(file, bytes)?;
    file.sync_all()?;
    if file.metadata()?.len() != bytes.len() as u64 {
        return Err(invalid("임시 저장 파일의 크기가 올바르지 않습니다."));
    }
    file.rewind()?;
    let mut buffer = [0; 8192];
    for expected in bytes.chunks(buffer.len()) {
        let observed = &mut buffer[..expected.len()];
        file.read_exact(observed)?;
        if observed != expected {
            return Err(invalid("임시 저장 파일의 내용이 올바르지 않습니다."));
        }
    }
    entry_identity(file)
}

fn verify_written_bytes(
    written_identity: EntryIdentity,
    bytes: &[u8],
    observed: io::Result<Option<FileContents>>,
) -> io::Result<()> {
    if !matches!(observed, Ok(Some(file)) if file.identity == written_identity && file.bytes.as_slice() == bytes) {
        return Err(io::Error::other(UnverifiedDocumentCommit));
    }
    Ok(())
}

#[cfg(windows)]
struct SaveBackup {
    path: PathBuf,
    fingerprint: FileFingerprint,
}

#[cfg(windows)]
impl SaveBackup {
    fn discard(self) {
        // Publication and readback are complete. Check the old file again
        // before removing it by handle, in case the backup name has changed.
        if let Ok(file) = open_rename_source(&self.path) {
            if verify_file_fingerprint(&file, self.fingerprint).is_ok()
                && windows_file_entry::remove_on_close(&file).is_ok()
            {
                drop(file);
                if let Some(directory) = self.path.parent() { let _ = fs::remove_dir(directory); }
            }
        }
    }
}

#[cfg(windows)]
fn verify_file_fingerprint(file: &fs::File, expected: FileFingerprint) -> io::Result<()> {
    if expected.identity != entry_identity(file)? || file.metadata()?.len() > MAX_BYTES {
        return Err(io::Error::other(BoundDocumentSourceConflict::Changed));
    }
    let mut hash = Sha256::new();
    let mut reader = file.take(MAX_BYTES + 1);
    let mut buffer = [0u8; 8192];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 { break; }
        hash.update(&buffer[..count]);
    }
    if reader.limit() == 0 || <[u8; 32]>::from(hash.finalize()) != expected.hash {
        return Err(io::Error::other(BoundDocumentSourceConflict::Changed));
    }
    Ok(())
}

/// Publishes generated output at a validated destination without acquiring a document binding.
pub fn write_new_output(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "출력 파일의 절대 경로를 선택해 주세요."));
    }
    validate_write_size(bytes.len() as u64)?;
    let (staged, identity) = stage_write(path, bytes, Write::write_all)?;
    staged.persist_noclobber(path).map_err(|error| error.error)?;
    verify_written_bytes(identity, bytes, read_committed(path))
}

impl DocumentFile {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        Self::open_selected(path, false)
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn history_stamp(&self) -> Option<[u8; 32]> {
        self.fingerprint.map(|fingerprint| {
            let mut digest = Sha256::new();
            digest.update(fingerprint.identity.volume_serial.to_le_bytes());
            digest.update(fingerprint.identity.file_id);
            digest.update(fingerprint.hash);
            digest.finalize().into()
        })
    }

    /// The bound file's identity on its volume without its content, for recovery scope pins.
    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn recovery_scope_key(&self) -> Option<[u8; 32]> {
        self.fingerprint.map(|fingerprint| {
            let mut digest = Sha256::new();
            digest.update(b"Jueony.RecoveryScope.v1\0");
            digest.update(fingerprint.identity.volume_serial.to_le_bytes());
            digest.update(fingerprint.identity.file_id);
            digest.finalize().into()
        })
    }

    pub fn has_existing_target(&self) -> bool {
        self.fingerprint.is_some()
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn bound_content_hash(&self) -> Option<[u8; 32]> {
        self.fingerprint.map(|fingerprint| fingerprint.hash)
    }

    /// HWT bytes are owned and validated by the separate template workspace.
    /// Grant a user-selected copy target without admitting HWT into HWP opening.
    pub fn open_hwt_copy(path: PathBuf) -> io::Result<Self> {
        Self::open_selected(path, true)
    }

    fn open_selected(path: PathBuf, hwt_copy: bool) -> io::Result<Self> {
        let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let allowed = if hwt_copy { extension == "hwt" } else { matches!(extension.as_str(), "hwp" | "hwpx") };
        if !path.is_absolute() || !allowed {
            return Err(invalid(if hwt_copy { "HWT 사본 저장 위치를 선택해 주세요." } else { "HWP 또는 HWPX 파일을 선택해 주세요." }));
        }
        let fingerprint = read_optional(&path)?.as_ref().map(FileContents::fingerprint);
        Ok(Self { path, fingerprint, unverified_commit: false })
    }

    pub fn read(&self) -> io::Result<Vec<u8>> {
        let bytes = read_optional(&self.path)?.ok_or_else(|| invalid("파일을 찾을 수 없습니다."))?;
        // Reads used by conflict detection/readback must not adopt an external
        // writer's version. Only an explicit new file binding or verified commit
        // advances the baseline; otherwise a read could bypass the next guard.
        Ok(bytes.bytes)
    }

    /// Only live aliases of the file identities granted at open time may
    /// share an existing editor tab. A replaced path keeps its old binding.
    pub fn shares_open_identity(&self, other: &Self) -> bool {
        #[cfg(windows)]
        {
            let (Some(left), Some(right)) = (self.fingerprint, other.fingerprint) else { return false; };
            if left.identity != right.identity { return false; }
            let current = |file: &Self| -> io::Result<EntryIdentity> {
                if !fs::symlink_metadata(&file.path)?.file_type().is_file() {
                    return Err(invalid("일반 파일만 선택할 수 있습니다."));
                }
                entry_identity(&fs::File::open(&file.path)?)
            };
            current(self).is_ok_and(|identity| identity == left.identity)
                && current(other).is_ok_and(|identity| identity == right.identity)
        }
        #[cfg(not(windows))]
        { let _ = other; false }
    }

    /// Only an explicitly granted new HWT copy target may expose an empty
    /// baseline. A removed existing copy must still fail, never be recreated.
    pub fn read_hwt_copy(&self) -> io::Result<Vec<u8>> {
        if !self.path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("hwt")) {
            return Err(invalid("HWT 사본 저장 연결이 아닙니다."));
        }
        match read_optional(&self.path)? {
            Some(file) => Ok(file.bytes),
            None if self.fingerprint.is_none() => Ok(Vec::new()),
            None => Err(invalid("기존 HWT 사본 파일이 삭제됐습니다. 다시 선택해 주세요.")),
        }
    }

    /// Bind a recent-file inspection to the exact baseline already granted to
    /// this handle. This read never adopts a concurrent external writer.
    pub fn read_bound(&self) -> io::Result<Vec<u8>> {
        self.check_bound_contents(read_optional(&self.path)).map(|file| file.bytes)
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn verify_bound_source_streaming(&self) -> io::Result<()> {
        let file = open_optional_regular_file(&self.path, |path| fs::File::open(path))?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, BoundDocumentSourceConflict::Missing))?;
        self.verify_rename_handle(&file)
    }

    #[cfg(windows)]
    pub fn hold_verified_bound_source(&self) -> io::Result<fs::File> {
        let mut held = None;
        let read = read_optional_with(&self.path, |path| {
            let file = open_without_write_or_delete_sharing(path)?;
            held = Some(file.try_clone()?);
            Ok(file)
        });
        self.check_bound_contents(read)?;
        held.ok_or_else(|| io::Error::other("verified source handle missing"))
    }

    fn check_bound_contents(&self, read: io::Result<Option<FileContents>>) -> io::Result<FileContents> {
        let file = match read {
            Ok(Some(file)) => file,
            Ok(None) => return Err(io::Error::new(io::ErrorKind::NotFound, BoundDocumentSourceConflict::Missing)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(io::Error::new(io::ErrorKind::NotFound, BoundDocumentSourceConflict::Missing));
            }
            Err(error) => return Err(error),
        };
        if self.fingerprint != Some(file.fingerprint()) {
            return Err(io::Error::other(BoundDocumentSourceConflict::Changed));
        }
        Ok(file)
    }

    /// Check the saved baseline on an open handle without collecting its bytes.
    #[cfg(windows)]
    pub(crate) fn verify_rename_handle(&self, file: &fs::File) -> io::Result<()> {
        let Some(expected) = self.fingerprint else {
            return Err(io::Error::other(BoundDocumentSourceConflict::Missing));
        };
        verify_file_fingerprint(file, expected)
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.write_with(bytes, Write::write_all)
    }

    pub(crate) fn check_write_outcome(&self) -> io::Result<()> {
        if self.unverified_commit {
            return Err(io::Error::other(UnverifiedDocumentCommit));
        }
        Ok(())
    }

    fn write_with(
        &mut self, bytes: &[u8], write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        self.write_with_observer(bytes, write, || {}, || {}, || {})
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn write_with_before_readback(&mut self, bytes: &[u8], observe: impl FnOnce()) -> io::Result<()> {
        self.write_with_observer(bytes, Write::write_all, || {}, || {}, observe)
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn write_with_before_final_probe(&mut self, bytes: &[u8], observe: impl FnOnce()) -> io::Result<()> {
        self.write_with_observer(bytes, Write::write_all, observe, || {}, || {})
    }

    #[cfg(windows)]
    #[allow(dead_code)]
    pub(crate) fn write_with_before_publish(&mut self, bytes: &[u8], observe: impl FnOnce()) -> io::Result<()> {
        self.write_with_observer(bytes, Write::write_all, || {}, observe, || {})
    }

    fn write_with_observer(
        &mut self, bytes: &[u8], write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
        before_final_probe: impl FnOnce(),
        before_publish: impl FnOnce(),
        before_readback: impl FnOnce(),
    ) -> io::Result<()> {
        self.check_write_outcome()?;
        validate_write_size(bytes.len() as u64)?;
        let actual = read_optional(&self.path)?.as_ref().map(FileContents::fingerprint);
        if actual != self.fingerprint { return Err(io::Error::other(BoundDocumentSourceConflict::Changed)); }
        #[cfg(windows)]
        if let Some(original) = self.fingerprint {
            let (identity, backup) = self.publish_existing_windows(original, bytes, write, before_final_probe, before_publish)?;
            before_readback();
            self.verify_committed_write(identity, bytes, read_committed(&self.path))?;
            backup.discard();
            return Ok(());
        }
        let (staged, written_identity) = stage_write(&self.path, bytes, write)?;
        // 새 파일은 다른 프로세스가 먼저 만들었을 때 덮어쓰지 않는다.
        if self.fingerprint.is_none() {
            staged.persist_noclobber(&self.path).map_err(|e| e.error)?;
        } else {
            before_final_probe();
            if read_optional(&self.path)?.as_ref().map(FileContents::fingerprint) != self.fingerprint {
                return Err(io::Error::other(BoundDocumentSourceConflict::Changed));
            }
            before_publish();
            staged.persist(&self.path).map_err(|e| e.error)?;
        }
        // Replacement has already committed. If verification fails, report a
        // failure without advancing the baseline or claiming the old disk bytes
        // survived. The frontend retains its dirty document in this case too.
        before_readback();
        let committed = read_committed(&self.path);
        self.verify_committed_write(written_identity, bytes, committed)
    }

    #[cfg(windows)]
    fn publish_existing_windows(
        &self, original: FileFingerprint, bytes: &[u8], write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
        before_final_probe: impl FnOnce(), before_commit: impl FnOnce(),
    ) -> io::Result<(EntryIdentity, SaveBackup)> {
        use windows_save_transaction::SaveTransaction;
        let parent = self.path.parent().ok_or_else(|| invalid("저장 폴더가 없습니다."))?.canonicalize()?;
        let name = self.path.file_name().ok_or_else(|| invalid("저장 파일 이름이 없습니다."))?;
        let target = parent.join(name);
        let transaction = SaveTransaction::new()?;
        let directory = tempfile::Builder::new().prefix(".jueony-save-").disable_cleanup(true)
            .make_in(&parent, |path| transaction.create_directory(path))?;
        let staging_path = directory.path().join("staged");
        let backup = SaveBackup { path: directory.path().join(name), fingerprint: original };
        let identity = write_verified_stage(&mut transaction.create_file(&staging_path)?, bytes, write)?;

        before_final_probe();
        // Compare the entry actually reserved by the first move. If a writer
        // arrived before the reservation, closing the transaction reverts it.
        // Outside the transaction both moves become visible together at commit.
        transaction.move_without_replacement(&target, &backup.path)?;
        verify_file_fingerprint(&transaction.read_file(&backup.path)?, original)?;
        transaction.move_without_replacement(&staging_path, &target)?;
        if entry_identity(&transaction.read_file(&target)?)? != identity {
            return Err(invalid("스테이징한 파일의 ID와 저장 대상의 ID가 일치하지 않습니다."));
        }
        before_commit();
        transaction.commit()?;
        Ok((identity, backup))
    }

    fn verify_committed_write(
        &mut self,
        written_identity: EntryIdentity,
        bytes: &[u8],
        committed: io::Result<Option<FileContents>>,
    ) -> io::Result<()> {
        if let Err(error) = verify_written_bytes(written_identity, bytes, committed) {
            self.unverified_commit = true;
            return Err(error);
        }
        self.fingerprint = Some(FileFingerprint { hash: hash(bytes), identity: written_identity });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_output_uses_the_existing_byte_limit_before_staging() {
        assert!(validate_write_size(0).is_err());
        assert!(validate_write_size(MAX_BYTES).is_ok());
        assert!(validate_write_size(MAX_BYTES + 1).is_err());
        let directory = tempfile::tempdir().unwrap();
        assert!(write_new_output(&directory.path().join("출력.pdf"), &[]).is_err());
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0);
    }

    #[test]
    fn bound_source_removal_and_change_are_typed_without_advancing_the_baseline() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.hwpx");
        let parked = dir.path().join("parked.hwpx");
        fs::write(&path, b"original").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        fs::rename(&path, &parked).unwrap();
        let missing = file.read_bound().unwrap_err();
        assert_eq!(missing.to_string(), "파일을 찾을 수 없습니다.");
        assert!(matches!(missing.get_ref().and_then(|cause| cause.downcast_ref::<BoundDocumentSourceConflict>()),
            Some(BoundDocumentSourceConflict::Missing)));
        assert!(file.write(b"pending edit").is_err());
        assert!(!path.exists());
        fs::rename(&parked, &path).unwrap();
        fs::write(&path, b"external").unwrap();
        let changed = file.read_bound().unwrap_err();
        assert_eq!(changed.to_string(), "원본 확인 중 파일이 바뀌었습니다. 다시 선택해 주세요.");
        assert!(matches!(changed.get_ref().and_then(|cause| cause.downcast_ref::<BoundDocumentSourceConflict>()),
            Some(BoundDocumentSourceConflict::Changed)));
        assert!(file.write(b"pending edit").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external");
        fs::write(&path, b"original").unwrap();
        assert_eq!(file.read_bound().unwrap(), b"original");
        file.write(b"pending edit").unwrap();
        assert_eq!(file.read_bound().unwrap(), b"pending edit");
    }

    #[cfg(windows)]
    #[test]
    fn bound_sharing_violation_remains_an_io_error() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.hwp");
        fs::write(&path, b"original").unwrap();
        let file = DocumentFile::open(path.clone()).unwrap();
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let error = file.read_bound().unwrap_err();
        assert_eq!(error.raw_os_error(), Some(32));
        assert!(!error.get_ref().is_some_and(|cause| cause.is::<BoundDocumentSourceConflict>()));
        drop(lock);
        assert_eq!(file.read_bound().unwrap(), b"original");
    }

    #[test]
    fn partial_or_corrupt_staging_leaves_the_bound_file_and_baseline_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bound.hwp");
        fs::write(&path, b"original").unwrap();
        let mut bound = DocumentFile::open(path.clone()).unwrap();
        let expected = b"replacement";
        let before = bound.fingerprint;
        for fault in 0..3 {
            let result = bound.write_with(expected, |staged, bytes| {
                match fault {
                    0 => {
                        staged.write_all(&bytes[..3])?;
                        Err(io::Error::from(io::ErrorKind::PermissionDenied))
                    }
                    1 => staged.write_all(&bytes[..3]),
                    _ => staged.write_all(b"corruptxxxx"),
                }
            });
            assert!(result.is_err());
            assert!(bound.fingerprint == before);
            assert_eq!(fs::read(&path).unwrap(), b"original");
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
        bound.write(expected).unwrap();
        assert_eq!(bound.read_bound().unwrap(), expected);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn forced_exit_resolves_bound_save_without_a_name_gap() {
        use std::{process::{Child, Command}, thread, time::{Duration, Instant}};

        const TEST: &str = "native_storage::tests::forced_exit_resolves_bound_save_without_a_name_gap";
        const SOURCE_ENV: &str = "JUEONY_SAVE_CRASH_TEST_PATH";
        const PHASE_ENV: &str = "JUEONY_SAVE_CRASH_TEST_PHASE";
        const CASES: [(&str, &[u8], &[u8]); 2] = [
            ("hwp", include_bytes!("../../../editor-native/tests/fixtures/g071-following-two.hwp"),
                include_bytes!("../../../editor-native/tests/fixtures/g071-following-long.hwp")),
            ("hwpx", include_bytes!("../../../editor-native/tests/fixtures/basic-rectangle.hwpx"),
                include_bytes!("../../../editor-native/tests/fixtures/basic-rectangle-overlap.hwpx")),
        ];
        if let Some(path) = std::env::var_os(SOURCE_ENV) {
            let path = PathBuf::from(path);
            let parent = path.parent().unwrap().canonicalize().unwrap();
            assert_eq!(parent.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(parent.file_name().unwrap().to_string_lossy().starts_with("jueony-save-crash-"));
            let (_, _, bytes) = CASES.into_iter().find(|(ext, _, _)| path.extension().unwrap() == *ext).unwrap();
            let mut file = DocumentFile::open(path).unwrap();
            let pause = || {
                fs::write(parent.join("ready"), b"ready").unwrap();
                loop { thread::park(); }
            };
            match std::env::var(PHASE_ENV).as_deref() {
                Ok("before-commit") => file.write_with_before_publish(bytes, pause),
                Ok("after-commit") => file.write_with_before_readback(bytes, pause),
                _ => panic!("unknown crash test phase"),
            }.unwrap();
            panic!("crash test child finished early");
        }

        struct Worker(Child);
        impl Drop for Worker {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        for (ext, original, edited) in CASES {
            for phase in ["before-commit", "after-commit"] {
                let scratch = tempfile::Builder::new().prefix("jueony-save-crash-").tempdir().unwrap();
                let path = scratch.path().join(format!("문서.{ext}"));
                let alias = scratch.path().join(format!("alias.{ext}"));
                fs::write(&path, original).unwrap();
                fs::hard_link(&path, &alias).unwrap();
                let identity = entry_identity(&fs::File::open(&path).unwrap()).unwrap();
                let mut worker = Worker(Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", TEST, "--nocapture"]).env(SOURCE_ENV, &path).env(PHASE_ENV, phase).spawn().unwrap());
                let deadline = Instant::now() + Duration::from_secs(15);
                let ready = scratch.path().join("ready");
                while !ready.is_file() {
                    assert!(worker.0.try_wait().unwrap().is_none(), "{ext}/{phase}: worker exited before the seam");
                    assert!(Instant::now() < deadline, "{ext}/{phase}: worker did not reach the seam");
                    thread::sleep(Duration::from_millis(10));
                }
                let before_commit = phase == "before-commit";
                let expected = if before_commit { original } else { edited };
                assert_eq!(fs::read(&path).unwrap(), expected, "{ext}/{phase}: visible file during Save");
                worker.0.kill().unwrap();
                worker.0.wait().unwrap();
                let mut reopened = DocumentFile::open(path.clone()).unwrap();
                assert_eq!(reopened.read_bound().unwrap(), expected);
                let backups: Vec<_> = fs::read_dir(scratch.path()).unwrap().map(|entry| entry.unwrap().path())
                    .filter(|entry| entry.file_name().unwrap().to_string_lossy().starts_with(".jueony-save-")).collect();
                if before_commit {
                    assert!(reopened.fingerprint.unwrap().identity == identity);
                    assert!(backups.is_empty(), "rollback must remove private staging");
                    reopened.write(edited).unwrap();
                    assert_eq!(reopened.read_bound().unwrap(), edited);
                } else {
                    let [backup] = backups.as_slice() else { panic!("pre-readback backup must remain") };
                    assert_eq!(fs::read(backup.join(path.file_name().unwrap())).unwrap(), original);
                }
                assert_eq!(fs::read(alias).unwrap(), original);
                println!("{ext}/{phase}: crash recovered the correct file at its original name");
            }
        }
    }

    #[test]
    fn missing_unreadable_or_changed_readback_does_not_advance_a_committed_baseline() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("verification.hwp");
        fs::write(&path, b"before").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        let before = file.fingerprint;
        let mut staged = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        staged.write_all(b"committed").unwrap();
        staged.as_file().sync_all().unwrap();
        let identity = entry_identity(staged.as_file()).unwrap();
        staged.persist(&path).unwrap();
        for observed in [Err(io::Error::from(io::ErrorKind::PermissionDenied)), Ok(None),
            Ok(Some(FileContents { bytes: b"external".to_vec(), identity }))] {
            let error = file.verify_committed_write(identity, b"committed", observed).unwrap_err();
            assert!(error.get_ref().is_some_and(|cause| cause.is::<UnverifiedDocumentCommit>()));
            assert!(file.fingerprint == before);
            assert_eq!(fs::read(&path).unwrap(), b"committed");
        }
        assert!(file.write(b"unexpected retry").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"committed");
    }

    #[cfg(windows)]
    #[test]
    fn post_publish_sharing_failure_requires_reopening_both_native_formats() {
        use std::os::windows::fs::OpenOptionsExt;

        let fixtures: [(&str, &[u8], &[u8]); 2] = [
            ("hwp",
                include_bytes!("../../../editor-native/tests/fixtures/g071-following-two.hwp"),
                include_bytes!("../../../editor-native/tests/fixtures/g071-following-long.hwp")),
            ("hwpx",
                include_bytes!("../../../editor-native/tests/fixtures/basic-rectangle.hwpx"),
                include_bytes!("../../../editor-native/tests/fixtures/basic-rectangle-overlap.hwpx")),
        ];
        for (extension, before, published) in fixtures {
            assert_ne!(before, published);
            let scratch = tempfile::tempdir().unwrap();
            let path = scratch.path().join(format!("합성.{extension}"));
            fs::write(&path, before).unwrap();
            let mut original = DocumentFile::open(path.clone()).unwrap();
            let previous = original.fingerprint;
            let (staged, identity) = stage_write(&path, published, Write::write_all).unwrap();
            staged.persist(&path).unwrap();

            let writer = fs::OpenOptions::new().write(true).share_mode(7).open(&path).unwrap();
            let observed = read_committed(&path);
            assert_eq!(observed.as_ref().err().and_then(io::Error::raw_os_error), Some(32));
            let unknown = original.verify_committed_write(identity, published, observed).unwrap_err();
            assert!(unknown.get_ref().is_some_and(|cause| cause.is::<UnverifiedDocumentCommit>()));
            assert!(original.fingerprint == previous);
            drop(writer);

            assert_eq!(fs::read(&path).unwrap(), published);
            let stale = original.read_bound().unwrap_err();
            assert!(matches!(
                stale.get_ref().and_then(|cause| cause.downcast_ref::<BoundDocumentSourceConflict>()),
                Some(BoundDocumentSourceConflict::Changed)
            ));
            for _ in 0..2 {
                let retry = original.write_with(before, |_, _| panic!("unverified retry must not stage a write"))
                    .unwrap_err();
                assert!(retry.get_ref().is_some_and(|cause| cause.is::<UnverifiedDocumentCommit>()));
                assert!(original.fingerprint == previous);
            }
            assert_eq!(fs::read(&path).unwrap(), published);
            let mut reopened = DocumentFile::open(path.clone()).unwrap();
            assert_eq!(reopened.read_bound().unwrap(), published);
            reopened.write(before).unwrap();
            assert_eq!(reopened.read_bound().unwrap(), before);
            assert_eq!(fs::read(path).unwrap(), before);
            println!("{extension}: Win32 32 after publication; stale binding rejected; explicit reopen and save verified");
        }
    }

    #[cfg(windows)]
    #[test]
    fn committed_readback_refuses_a_live_writer_and_a_same_byte_replacement() {
        use std::os::windows::fs::OpenOptionsExt;

        for (extension, names) in [
            ("hwp", ["bound", "parked"]),
            ("hwpx", ["bound", "parked"]),
            ("hwp", ["원본📄", "이전📄"]),
            ("hwpx", ["원본📄", "이전📄"]),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let [path, parked] = names.map(|name| dir.path().join(format!("{name}.{extension}")));
            fs::write(&path, b"before").unwrap();
            let mut binding = DocumentFile::open(path.clone()).unwrap();
            let baseline = binding.fingerprint;
            let bytes = b"committed";
            let (staged, identity) = stage_write(&path, bytes, Write::write_all).unwrap();
            staged.persist(&path).unwrap();

            let writer = fs::OpenOptions::new().write(true).share_mode(7).open(&path).unwrap();
            assert_eq!(read_optional(&path).unwrap().unwrap().bytes, bytes);
            let observed = read_committed(&path);
            assert_eq!(observed.as_ref().err().and_then(io::Error::raw_os_error), Some(32));
            let error = binding.verify_committed_write(identity, bytes, observed).unwrap_err();
            assert!(error.get_ref().is_some_and(|cause| cause.is::<UnverifiedDocumentCommit>()));
            assert!(binding.fingerprint == baseline);
            drop(writer);

            fs::rename(&path, &parked).unwrap();
            fs::copy(&parked, &path).unwrap();
            let observed = read_committed(&path);
            assert_eq!(observed.as_ref().unwrap().as_ref().unwrap().bytes, bytes);
            let error = binding.verify_committed_write(identity, bytes, observed).unwrap_err();
            assert!(error.get_ref().is_some_and(|cause| cause.is::<UnverifiedDocumentCommit>()));
            assert!(binding.fingerprint == baseline);

            let mut reopened = DocumentFile::open(path.clone()).unwrap();
            reopened.write(b"explicitly rebound").unwrap();
            assert_eq!(reopened.read_bound().unwrap(), b"explicitly rebound");
            assert_eq!(fs::read(parked).unwrap(), bytes);
        }
    }

    #[test]
    fn save_and_external_change_guard() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.hwpx");
        let mut file = DocumentFile::open(path.clone()).unwrap();
        file.write(b"first").unwrap();
        file.write(b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        fs::write(&path, b"external").unwrap();
        assert!(file.write(b"lost update").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external");
    }
    #[test]
    fn competing_creation_and_invalid_input_do_not_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.hwp");
        let mut file = DocumentFile::open(path.clone()).unwrap();
        fs::write(&path, b"another writer").unwrap();
        assert!(file.write(b"replace").is_err());
        assert!(file.write(b"").is_err());
        assert!(DocumentFile::open(dir.path().join("test.exe")).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"another writer");
    }

    #[test]
    fn reading_an_external_edit_does_not_adopt_it_as_the_write_baseline() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("read-guard.hwpx");
        fs::write(&path, b"original").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        fs::write(&path, b"external").unwrap();
        assert_eq!(file.read().unwrap(), b"external");
        assert!(file.write(b"must not overwrite").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external");
        let mut reopened = DocumentFile::open(path.clone()).unwrap();
        reopened.write(b"explicitly rebound").unwrap();
        assert_eq!(reopened.read().unwrap(), b"explicitly rebound");
    }

    #[test]
    fn read_cannot_adopt_a_competing_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new-conflict.hwp");
        let mut file = DocumentFile::open(path.clone()).unwrap();
        fs::write(&path, b"competitor").unwrap();
        assert_eq!(file.read().unwrap(), b"competitor");
        assert!(file.write(b"overwrite").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"competitor");
    }

    #[test]
    fn removed_existing_file_is_not_silently_recreated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("removed.hwpx");
        fs::write(&path, b"original").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        fs::remove_file(&path).unwrap();
        assert!(file.read().is_err());
        assert!(file.write(b"recreate").is_err());
        assert!(!path.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[cfg(windows)]
    #[test]
    fn a_replacement_with_identical_bytes_is_not_the_bound_file() {
        for extension in ["hwp", "hwpx"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(format!("document.{extension}"));
            let moved = dir.path().join(format!("moved.{extension}"));
            fs::write(&path, b"original bytes").unwrap();
            let mut bound = DocumentFile::open(path.clone()).unwrap();
            fs::rename(&path, &moved).unwrap();
            fs::copy(&moved, &path).unwrap();
            let replacement = read_optional(&path).unwrap().unwrap().fingerprint();

            assert_ne!(bound.fingerprint.unwrap().identity.file_id, replacement.identity.file_id);
            let error = bound.read_bound().unwrap_err();
            assert!(matches!(error.get_ref().and_then(|cause| cause.downcast_ref::<BoundDocumentSourceConflict>()),
                Some(BoundDocumentSourceConflict::Changed)));
            assert_eq!(bound.verify_bound_source_streaming().unwrap_err().to_string(), error.to_string());
            assert!(bound.write(b"unsaved edit").is_err());
            assert!(read_optional(&path).unwrap().unwrap().fingerprint() == replacement);
            assert_eq!(fs::read(&moved).unwrap(), b"original bytes");
        }
    }

    #[cfg(windows)]
    #[test]
    fn streaming_bound_source_matches_full_read_for_non_unicode_path_and_size_changes() {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};

        for extension in ["hwp", "hwpx"] {
            let dir = tempfile::tempdir().unwrap();
            let name: Vec<u16> = std::iter::once(0xd800).chain(format!(".{extension}").encode_utf16()).collect();
            let path = dir.path().join(OsString::from_wide(&name));
            assert!(path.to_str().is_none());
            let baseline = vec![0xA5; 8193];
            fs::write(&path, &baseline).unwrap();
            let bound = DocumentFile::open(path.clone()).unwrap();
            assert_eq!(bound.read_bound().unwrap(), baseline);
            bound.verify_bound_source_streaming().unwrap();

            for size in [8192, 8194] {
                fs::write(&path, vec![0xA5; size]).unwrap();
                let full = bound.read_bound().unwrap_err();
                let streamed = bound.verify_bound_source_streaming().unwrap_err();
                assert_eq!(streamed.kind(), full.kind());
                assert_eq!(streamed.to_string(), full.to_string());
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn verified_copy_source_guard_blocks_writers_and_renames_until_released() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.hwpx");
        let moved = dir.path().join("moved.hwpx");
        fs::write(&path, b"source baseline").unwrap();
        let bound = DocumentFile::open(path.clone()).unwrap();

        let held = bound.hold_verified_bound_source().unwrap();
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        assert!(fs::rename(&path, &moved).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"source baseline");
        drop(held);
        fs::rename(&path, &moved).unwrap();
        fs::copy(&moved, &path).unwrap();
        assert!(bound.hold_verified_bound_source().is_err());
        assert_eq!(fs::read(&moved).unwrap(), b"source baseline");
    }

    #[test]
    fn oversized_and_non_file_sources_are_rejected_before_reading() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("oversized.hwp");
        fs::File::create(&path).unwrap().set_len(MAX_BYTES + 1).unwrap();
        assert!(DocumentFile::open(path).is_err());
        let folder = dir.path().join("directory.hwpx");
        fs::create_dir(&folder).unwrap();
        assert!(DocumentFile::open(folder).is_err());
        assert!(DocumentFile::open(PathBuf::from("relative.hwp")).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_read_only_target_stays_unchanged_and_retry_after_unlock_succeeds() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("읽기 전용.hwpx");
        fs::write(&path, b"readonly original").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        struct ResetReadonly(PathBuf);
        impl Drop for ResetReadonly {
            fn drop(&mut self) {
                if let Ok(metadata) = fs::metadata(&self.0) {
                    let mut p = metadata.permissions(); p.set_readonly(false);
                    let _ = fs::set_permissions(&self.0, p);
                }
            }
        }
        let reset = ResetReadonly(path.clone());
        assert!(file.write(b"must fail").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"readonly original");
        assert!(fs::metadata(&path).unwrap().permissions().readonly());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        drop(reset);
        file.write(b"after permission restored").unwrap();
        assert_eq!(file.read().unwrap(), b"after permission restored");
    }

    #[cfg(windows)]
    #[test]
    fn windows_exclusive_share_lock_refuses_read_and_write_without_temp_leaks() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("exclusive.hwp");
        fs::write(&path, b"locked original").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        let lock = fs::OpenOptions::new().read(true).write(true).share_mode(0).open(&path).unwrap();
        assert!(file.read().is_err());
        assert!(file.write(b"must fail").is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        drop(lock);
        assert_eq!(file.read().unwrap(), b"locked original");
        file.write(b"after unlock").unwrap();
        assert_eq!(file.read().unwrap(), b"after unlock");
    }

    #[cfg(windows)]
    #[test]
    fn windows_replace_denial_preserves_original_and_removes_staging_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("replace-locked.hwpx");
        fs::write(&path, b"replace locked original").unwrap();
        let mut file = DocumentFile::open(path.clone()).unwrap();
        // Allow data reads/writes, but deny deletion/replacement while held.
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&path).unwrap();
        assert_eq!(file.read().unwrap(), b"replace locked original");
        assert!(file.write(b"must not commit").is_err());
        assert_eq!(file.read().unwrap(), b"replace locked original");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        drop(lock);
        file.write(b"retry after replace lock").unwrap();
        assert_eq!(file.read().unwrap(), b"retry after replace lock");
    }
}
