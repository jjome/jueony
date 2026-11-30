use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::os::windows::{ffi::{OsStrExt, OsStringExt}, fs::{MetadataExt, OpenOptionsExt}};
use std::path::{Component, Path, PathBuf, Prefix};
use std::fmt;

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use windows::core::PCWSTR;

use crate::launch_arguments::{LaunchArgumentError, LaunchArguments, parse_launch_arguments};

const SNAPSHOT_FILE: &str = "recent-documents.json";
const LOCK_FILE: &str = "recent-documents.lock";
const SCHEMA: u32 = 1;
const MAX_PATHS: usize = jueony_editor_native::environment_defaults::RECENT_DOCUMENTS;
const MAX_UTF16_UNITS: usize = 32_767;
const MAX_SNAPSHOT_BYTES: usize = 2 * 1024 * 1024;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_READ_ATTRIBUTES: u32 = 0x0080;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const FILE_SHARE_DELETE: u32 = 4;

#[derive(Debug)]
pub(crate) enum RecentDocumentsError {
    InvalidDirectory,
    InvalidEntry,
    InvalidDocument(LaunchArgumentError),
    UnsupportedSchema(u32),
    CorruptSnapshot,
    TooLarge,
    Busy,
    ChangedSnapshot,
    Io(io::Error),
}

impl From<io::Error> for RecentDocumentsError {
    fn from(error: io::Error) -> Self { Self::Io(error) }
}

impl fmt::Display for RecentDocumentsError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use RecentDocumentsError::*;
        output.write_str(match self {
            InvalidDirectory | InvalidEntry => "최근 문서의 로컬 저장 폴더나 파일을 확인하세요.",
            InvalidDocument(error) => return write!(output, "{error}"),
            UnsupportedSchema(_) => "이 버전의 최근 문서 목록을 열 수 없습니다.",
            CorruptSnapshot => "최근 문서 목록을 읽을 수 없습니다.",
            TooLarge => "최근 문서 데이터의 크기 제한을 초과했습니다.",
            Busy => "다른 창에서 최근 문서 목록을 저장하고 있습니다.",
            ChangedSnapshot => "저장하는 동안 최근 문서 목록이 변경되었습니다.",
            Io(_) => "최근 문서 목록을 읽거나 저장하지 못했습니다.",
        })
    }
}

impl std::error::Error for RecentDocumentsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidDocument(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct SnapshotHeader { schema: u32 }

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    paths: Vec<Vec<u16>>,
}

pub(crate) struct RecentDocuments {
    directory: PathBuf,
}

impl RecentDocuments {
    /// Use a caller-owned, existing local profile folder without creating state.
    pub(crate) fn open(directory: &Path) -> Result<Self, RecentDocumentsError> {
        let checked = CheckedDirectory::open(directory)?;
        if checked.path.parent().is_none() {
            return Err(RecentDocumentsError::InvalidDirectory);
        }
        Ok(Self { directory: checked.path.clone() })
    }

    /// Read existing eligible documents, newest first, without modifying history.
    pub(crate) fn paths(&self) -> Result<Vec<PathBuf>, RecentDocumentsError> {
        let checked = CheckedDirectory::open(&self.directory)?;
        let bytes = snapshot_bytes(&checked.path.join(SNAPSHOT_FILE))?;
        let mut seen = HashSet::new();
        Ok(decode_paths(bytes.as_deref())?.into_iter()
            .filter_map(|entry| entry.current).filter(|path| seen.insert(path.clone())).collect())
    }

    /// Record an explicit, already successful document open or save.
    pub(crate) fn record(&self, path: &Path) -> Result<(), RecentDocumentsError> {
        let newest = canonical_document(path)?;
        let checked = CheckedDirectory::open(&self.directory)?;
        let _gate = lock_writers(&checked.path)?;
        let target = checked.path.join(SNAPSHOT_FILE);
        let bytes = snapshot_bytes(&target)?;
        let prior = decode_paths(bytes.as_deref())?;
        if prior.first().is_some_and(|first| first.stored == newest) {
            return Ok(());
        }
        let mut seen = HashSet::new();
        let paths = std::iter::once(newest)
            .chain(prior.into_iter().map(|entry| entry.current.unwrap_or(entry.stored)))
            .filter(|path| seen.insert(path.clone()))
            .take(MAX_PATHS).map(|path| path.as_os_str().encode_wide().collect()).collect();
        let updated = serde_json::to_vec(&Snapshot { schema: SCHEMA, paths })
            .map_err(|_| RecentDocumentsError::CorruptSnapshot)?;
        if updated.len() > MAX_SNAPSHOT_BYTES {
            return Err(RecentDocumentsError::TooLarge);
        }
        let mut stage = NamedTempFile::new_in(&checked.path)?;
        stage.write_all(&updated)?;
        stage.as_file().sync_all()?;
        if snapshot_bytes(&target)? != bytes {
            return Err(RecentDocumentsError::ChangedSnapshot);
        }
        match bytes {
            Some(_) => stage.persist(&target),
            None => stage.persist_noclobber(&target),
        }.map_err(|error| error.error)?;
        Ok(())
    }
}

struct RecentPath {
    stored: PathBuf,
    current: Option<PathBuf>,
}

fn decode_paths(bytes: Option<&[u8]>) -> Result<Vec<RecentPath>, RecentDocumentsError> {
    use RecentDocumentsError as Error;

    let Some(bytes) = bytes else { return Ok(Vec::new()) };
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| Error::CorruptSnapshot)?;
    if header.schema != SCHEMA {
        return Err(Error::UnsupportedSchema(header.schema));
    }
    let snapshot: Snapshot = serde_json::from_slice(bytes).map_err(|_| Error::CorruptSnapshot)?;
    if snapshot.paths.len() > MAX_PATHS {
        return Err(Error::CorruptSnapshot);
    }
    let mut seen = HashSet::with_capacity(snapshot.paths.len());
    snapshot.paths.into_iter().map(|units| {
        if units.len() > MAX_UTF16_UNITS || units.contains(&0) {
            return Err(Error::CorruptSnapshot);
        }
        let path = PathBuf::from(OsString::from_wide(&units));
        if !is_canonical_disk_path(&path) || !seen.insert(path.clone()) {
            return Err(Error::CorruptSnapshot);
        }
        let current = match parse_launch_arguments([path.as_os_str().to_owned()]) {
            Ok(LaunchArguments::Open(selected)) => canonical_selected(&selected).ok(),
            Err(LaunchArgumentError::MissingFile | LaunchArgumentError::NotAFile | LaunchArgumentError::ReparsePath
                | LaunchArgumentError::NonLocalPath | LaunchArgumentError::InspectFailed) => None,
            _ => return Err(Error::CorruptSnapshot),
        };
        Ok(RecentPath { stored: path, current })
    }).collect()
}

fn canonical_document(path: &Path) -> Result<PathBuf, RecentDocumentsError> {
    use RecentDocumentsError as Error;

    if !path.is_absolute() {
        return Err(Error::InvalidDocument(LaunchArgumentError::InvalidPath));
    }
    let LaunchArguments::Open(selected) = parse_launch_arguments([path.as_os_str().to_owned()])
        .map_err(Error::InvalidDocument)? else {
            return Err(Error::InvalidDocument(LaunchArgumentError::InvalidPath));
        };
    canonical_selected(&selected)
}

fn canonical_selected(selected: &Path) -> Result<PathBuf, RecentDocumentsError> {
    use RecentDocumentsError as Error;

    let parent = selected.parent().ok_or(Error::InvalidDirectory)?;
    let _directory = CheckedDirectory::open(parent)?;
    let _source = regular_file(selected, FILE_SHARE_READ | FILE_SHARE_WRITE)?
        .ok_or(Error::InvalidDocument(LaunchArgumentError::MissingFile))?;
    let canonical = selected.canonicalize()?;
    if !is_canonical_disk_path(&canonical) {
        return Err(Error::InvalidDocument(LaunchArgumentError::NonLocalPath));
    }
    if canonical.as_os_str().encode_wide().count() > MAX_UTF16_UNITS {
        return Err(Error::TooLarge);
    }
    Ok(canonical)
}

fn is_canonical_disk_path(path: &Path) -> bool {
    let mut components = path.components();
    matches!(components.next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::VerbatimDisk(_)))
        && matches!(components.next(), Some(Component::RootDir))
        && path.file_name().is_some()
        && components.all(|part| matches!(part, Component::Normal(_)))
}

fn lock_writers(directory: &Path) -> Result<File, RecentDocumentsError> {
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(directory.join(LOCK_FILE))?;
    verify_regular(&lock)?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(RecentDocumentsError::Busy),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn regular_file(path: &Path, share: u32) -> Result<Option<File>, RecentDocumentsError> {
    match OpenOptions::new().read(true).share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).open(path) {
        Ok(file) => { verify_regular(&file)?; Ok(Some(file)) }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn verify_regular(file: &File) -> Result<(), RecentDocumentsError> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(RecentDocumentsError::InvalidEntry);
    }
    Ok(())
}

fn snapshot_bytes(path: &Path) -> Result<Option<Vec<u8>>, RecentDocumentsError> {
    let Some(file) = regular_file(path, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)? else {
        return Ok(None);
    };
    if file.metadata()?.len() > MAX_SNAPSHOT_BYTES as u64 {
        return Err(RecentDocumentsError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_SNAPSHOT_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(RecentDocumentsError::TooLarge);
    }
    Ok(Some(bytes))
}

struct CheckedDirectory {
    path: PathBuf,
    _ancestors: Vec<File>,
}

impl CheckedDirectory {
    fn open(directory: &Path) -> Result<Self, RecentDocumentsError> {
        let mut parts = directory.components();
        let (Some(Component::Prefix(prefix)), Some(Component::RootDir)) = (parts.next(), parts.next()) else {
            return Err(RecentDocumentsError::InvalidDirectory);
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return Err(RecentDocumentsError::InvalidDirectory);
        };
        windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: PCWSTR) -> u32);
        let volume = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
        // Removable, fixed, optical and RAM are local Windows drives.
        if !matches!(unsafe { GetDriveTypeW(PCWSTR(volume.as_ptr())) }, 2 | 3 | 5 | 6) {
            return Err(RecentDocumentsError::InvalidDirectory);
        }
        let mut path = PathBuf::from(prefix.as_os_str());
        path.push(r"\");
        // Hold component handles without delete sharing until the operation completes.
        let mut ancestors = Vec::new();
        for part in parts {
            let Component::Normal(name) = part else { return Err(RecentDocumentsError::InvalidDirectory) };
            path.push(name);
            let handle = OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).open(&path)?;
            let metadata = handle.metadata()?;
            if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(RecentDocumentsError::InvalidDirectory);
            }
            ancestors.push(handle);
        }
        Ok(Self { path, _ancestors: ancestors })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, process::{Child, Command}, thread, time::{Duration, Instant}};

    fn fixture(directory: &Path, name: &str) -> PathBuf {
        let path = directory.join(name);
        fs::write(&path, b"synthetic recent file marker").unwrap();
        path
    }

    #[test]
    fn newest_ten_preserve_actual_spelling_and_hide_missing_paths_without_rewriting() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        fs::create_dir(&profile).unwrap();
        let store = RecentDocuments::open(&profile).unwrap();
        assert!(store.paths().unwrap().is_empty());
        assert_eq!(fs::read_dir(&profile).unwrap().count(), 0);

        let mut expected = Vec::new();
        for index in 0..12 {
            let path = fixture(scratch.path(), &format!("한글 📝 Report {index}.HwPx"));
            store.record(&path).unwrap();
            expected.insert(0, path.canonicalize().unwrap());
            expected.truncate(MAX_PATHS);
        }
        assert_eq!(store.paths().unwrap(), expected);
        let alias = scratch.path().join("한글 📝 REPORT 7.hwpx");
        store.record(&alias).unwrap();
        let correct_spelling = expected.remove(4);
        assert!(correct_spelling.ends_with("한글 📝 Report 7.HwPx"));
        expected.insert(0, correct_spelling.clone());
        assert_eq!(store.paths().unwrap(), expected);

        let state = profile.join(SNAPSHOT_FILE);
        let durable = fs::read(&state).unwrap();
        store.record(&alias).unwrap();
        assert_eq!(fs::read(&state).unwrap(), durable);
        assert_eq!(fs::read(&correct_spelling).unwrap(), b"synthetic recent file marker");

        let intermediate = scratch.path().join("renaming.hwpx");
        fs::rename(&correct_spelling, &intermediate).unwrap();
        fs::rename(&intermediate, &alias).unwrap();
        let actual = alias.canonicalize().unwrap();
        assert!(actual.ends_with("한글 📝 REPORT 7.hwpx"));
        expected[0] = actual.clone();
        assert_eq!(store.paths().unwrap(), expected);
        assert_eq!(fs::read(&state).unwrap(), durable);
        store.record(&alias).unwrap();
        assert_eq!(store.paths().unwrap(), expected);
        let recorded = fs::read(&state).unwrap();
        assert_ne!(recorded, durable);

        fs::remove_file(&actual).unwrap();
        expected.remove(0);
        let reopened = RecentDocuments::open(&profile).unwrap();
        assert_eq!(reopened.paths().unwrap(), expected);
        assert_eq!(fs::read(&state).unwrap(), recorded);
    }

    #[test]
    fn invalid_sources_and_damaged_snapshots_preserve_existing_bytes() {
        let scratch = tempfile::tempdir().unwrap();
        let store = RecentDocuments::open(scratch.path()).unwrap();
        let candidate = fixture(scratch.path(), "목표.Hwp");
        let state = scratch.path().join(SNAPSHOT_FILE);
        for path in [PathBuf::from("relative.hwp"), PathBuf::from(r"\\server\share\invalid.hwp"),
            scratch.path().join("missing.hwpx"), fixture(scratch.path(), "지원하지 않음.txt")] {
            assert!(matches!(store.record(&path), Err(RecentDocumentsError::InvalidDocument(_))));
        }
        assert!(!state.exists());
        assert!(!scratch.path().join(LOCK_FILE).exists());

        let canonical = candidate.canonicalize().unwrap();
        let stored = canonical.as_os_str().encode_wide().collect::<Vec<_>>();
        let duplicates = serde_json::to_vec(&Snapshot { schema: SCHEMA, paths: vec![stored.clone(), stored] }).unwrap();
        let unsafe_path = OsString::from(r"\\server\share\invalid.hwp").encode_wide().collect();
        let nonlocal = serde_json::to_vec(&Snapshot { schema: SCHEMA, paths: vec![unsafe_path] }).unwrap();
        for bytes in [b"{incomplete".to_vec(), duplicates, nonlocal] {
            fs::write(&state, &bytes).unwrap();
            assert!(matches!(store.paths(), Err(RecentDocumentsError::CorruptSnapshot)));
            assert!(matches!(store.record(&candidate), Err(RecentDocumentsError::CorruptSnapshot)));
            assert_eq!(fs::read(&state).unwrap(), bytes);
        }
        let future = br#"{"schema":2,"next":true}"#;
        fs::write(&state, future).unwrap();
        assert!(matches!(store.paths(), Err(RecentDocumentsError::UnsupportedSchema(2))));
        assert!(matches!(store.record(&candidate), Err(RecentDocumentsError::UnsupportedSchema(2))));
        assert_eq!(fs::read(&state).unwrap(), future);

        let oversized = vec![b' '; MAX_SNAPSHOT_BYTES + 1];
        fs::write(&state, &oversized).unwrap();
        assert!(matches!(store.paths(), Err(RecentDocumentsError::TooLarge)));
        assert!(matches!(store.record(&candidate), Err(RecentDocumentsError::TooLarge)));
        assert_eq!(fs::read(&state).unwrap(), oversized);
        fs::remove_file(&state).unwrap();
        fs::create_dir(&state).unwrap();
        let marker = fixture(&state, "leave-me.txt");
        assert!(matches!(store.paths(), Err(RecentDocumentsError::InvalidEntry)));
        assert!(matches!(store.record(&candidate), Err(RecentDocumentsError::InvalidEntry)));
        assert_eq!(fs::read(marker).unwrap(), b"synthetic recent file marker");
    }

    #[test]
    fn blocked_atomic_replace_preserves_original_bytes_until_retry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = RecentDocuments::open(scratch.path()).unwrap();
        let first = fixture(scratch.path(), "처음.hwp");
        let next = fixture(scratch.path(), "두 번째.hwpx");
        store.record(&first).unwrap();
        let state = scratch.path().join(SNAPSHOT_FILE);
        let original = fs::read(&state).unwrap();
        let blocker = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).open(&state).unwrap();
        assert!(matches!(store.record(&next), Err(RecentDocumentsError::Io(error)) if matches!(error.raw_os_error(), Some(5 | 32))));
        assert_eq!(fs::read(&state).unwrap(), original);
        assert_eq!(store.paths().unwrap(), vec![first.canonicalize().unwrap()]);
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 4);
        drop(blocker);
        store.record(&next).unwrap();
        assert_eq!(store.paths().unwrap(), vec![next.canonicalize().unwrap(), first.canonicalize().unwrap()]);
    }

    #[test]
    #[ignore = "requires Windows permission to create file symbolic links"]
    fn reparse_state_and_writer_gate_leave_their_targets_intact() {
        use std::os::windows::fs::symlink_file;

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        fs::create_dir(&profile).unwrap();
        let store = RecentDocuments::open(&profile).unwrap();
        let source = fixture(scratch.path(), "입력.Hwp");
        let outside = fixture(scratch.path(), "leave-intact.txt");
        let state = profile.join(SNAPSHOT_FILE);
        match symlink_file(&outside, &state) {
            Ok(()) => {}
            Err(error) if matches!(error.raw_os_error(), Some(5 | 1314)) => {
                eprintln!("Windows symbolic link creation unavailable; reparse fixture skipped");
                return;
            }
            Err(error) => panic!("could not create reparse fixture: {error}"),
        }
        assert!(matches!(store.paths(), Err(RecentDocumentsError::InvalidEntry)));
        assert!(matches!(store.record(&source), Err(RecentDocumentsError::InvalidEntry)));
        assert_eq!(fs::read_link(&state).unwrap().canonicalize().unwrap(), outside.canonicalize().unwrap());
        fs::remove_file(&state).unwrap();
        let gate = profile.join(LOCK_FILE);
        fs::remove_file(&gate).unwrap();
        symlink_file(&outside, &gate).unwrap();
        assert!(store.paths().unwrap().is_empty());
        assert!(matches!(store.record(&source), Err(RecentDocumentsError::InvalidEntry)));
        assert_eq!(fs::read_link(&gate).unwrap().canonicalize().unwrap(), outside.canonicalize().unwrap());
        assert_eq!(fs::read(outside).unwrap(), b"synthetic recent file marker");
        assert!(!state.exists());
    }

    const CHILD_ROOT: &str = "JUEONY_RECENT_TEST_ROOT";
    const CHILD_MODE: &str = "JUEONY_RECENT_TEST_MODE";
    const TEST_PREFIX: &str = "jueony-recent-test-";
    const LOCK_TEST: &str = "recent_documents::tests::child_process_lock_conflict_keeps_profiles_isolated";

    #[test]
    fn child_process_lock_conflict_keeps_profiles_isolated() {
        if let Some(root) = env::var_os(CHILD_ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_str().unwrap().starts_with(TEST_PREFIX));
            let first = root.join("처음.hwp");
            let next = root.join("다음.hwpx");
            let primary = RecentDocuments::open(&root.join("primary")).unwrap();
            let isolated = RecentDocuments::open(&root.join("isolated")).unwrap();
            assert_eq!(primary.paths().unwrap(), vec![first.canonicalize().unwrap()]);
            match env::var(CHILD_MODE).as_deref() {
                Ok("busy") => {
                    assert!(matches!(primary.record(&next), Err(RecentDocumentsError::Busy)));
                    assert!(isolated.paths().unwrap().is_empty());
                    isolated.record(&next).unwrap();
                    assert_eq!(isolated.paths().unwrap(), vec![next.canonicalize().unwrap()]);
                }
                Ok("available") => {
                    assert_eq!(isolated.paths().unwrap(), vec![next.canonicalize().unwrap()]);
                    primary.record(&next).unwrap();
                }
                _ => panic!("unexpected child test mode"),
            }
            return;
        }
        let scratch = tempfile::Builder::new().prefix(TEST_PREFIX).tempdir().unwrap();
        let root = scratch.path().canonicalize().unwrap();
        fs::create_dir(root.join("primary")).unwrap();
        fs::create_dir(root.join("isolated")).unwrap();
        let first = fixture(&root, "처음.hwp");
        let next = fixture(&root, "다음.hwpx");
        let primary_path = root.join("primary");
        let primary = RecentDocuments::open(&primary_path).unwrap();
        primary.record(&first).unwrap();
        let state = primary_path.join(SNAPSHOT_FILE);
        let original = fs::read(&state).unwrap();
        let gate = lock_writers(&primary_path).unwrap();
        run_child(&root, "busy");
        assert_eq!(fs::read(&state).unwrap(), original);
        let isolated = root.join("isolated").join(SNAPSHOT_FILE);
        let other = fs::read(&isolated).unwrap();
        drop(gate);
        run_child(&root, "available");
        assert_eq!(primary.paths().unwrap(), vec![next.canonicalize().unwrap(), first.canonicalize().unwrap()]);
        assert_eq!(fs::read(&isolated).unwrap(), other);
    }

    fn run_child(root: &Path, mode: &str) {
        let mut child = TestChild(Command::new(env::current_exe().unwrap())
            .args(["--exact", LOCK_TEST, "--nocapture"])
            .env(CHILD_ROOT, root).env(CHILD_MODE, mode).spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "recent history child failed: {status}");
                return;
            }
            assert!(Instant::now() < deadline, "recent history child timed out");
            thread::sleep(Duration::from_millis(20));
        }
    }

    struct TestChild(Child);

    impl Drop for TestChild {
        fn drop(&mut self) {
            if !matches!(self.0.try_wait(), Ok(Some(_))) {
                let _ = self.0.kill();
                let deadline = Instant::now() + Duration::from_secs(5);
                while Instant::now() < deadline && !matches!(self.0.try_wait(), Ok(Some(_))) {
                    thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }
}
