use std::{
    cell::UnsafeCell,
    fs::File,
    io,
    os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle}},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use super::{FolderId, FolderRelativePath, LinkedFileIdentity, LinkedFolder, LinkedFolderError, WorkspaceId, WorkspaceStore};

const WAIT_TIMEOUT: u32 = 258;
const NOTIFY_FILTER: u32 = 0x0001 | 0x0008 | 0x0010; // file name, size, last write
const BUFFER_WORDS: usize = 1024;
const IDLE_SCOPE_INTERVAL: Duration = Duration::from_secs(1);

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    event: RawHandle,
}

windows::core::link!("kernel32.dll" "system" fn CreateEventW(
    attributes: *const std::ffi::c_void, manual_reset: i32, initial_state: i32, name: *const u16,
) -> RawHandle);
windows::core::link!("kernel32.dll" "system" fn ResetEvent(event: RawHandle) -> i32);
windows::core::link!("kernel32.dll" "system" fn WaitForSingleObject(handle: RawHandle, milliseconds: u32) -> u32);
windows::core::link!("kernel32.dll" "system" fn ReadDirectoryChangesW(
    directory: RawHandle, buffer: *mut u32, bytes: u32, subtree: i32, filter: u32,
    returned: *mut u32, overlapped: *mut Overlapped, completion: *const std::ffi::c_void,
) -> i32);
windows::core::link!("kernel32.dll" "system" fn CancelIoEx(file: RawHandle, overlapped: *mut Overlapped) -> i32);
windows::core::link!("kernel32.dll" "system" fn GetOverlappedResult(
    file: RawHandle, overlapped: *mut Overlapped, returned: *mut u32, wait: i32,
) -> i32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LinkedFolderChangeHint {
    pub generation: u64,
}

/// Worker-owned, advisory source of change hints. Polling and the verified
/// source read still authorize publication. Retire this on scope changes.
pub struct LinkedFolderObserver {
    directory: File,
    event: OwnedHandle,
    operation: Box<UnsafeCell<Overlapped>>,
    buffer: Box<UnsafeCell<[u32; BUFFER_WORDS]>>,
    pending: bool,
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
    folder: FolderId,
    parent: PathBuf,
    names: Vec<Vec<u16>>,
    identity: LinkedFileIdentity,
    generation: u64,
    last_scope_check: Instant,
}

impl LinkedFolderObserver {
    /// Open on a worker. Only selections sharing one direct parent are eligible.
    pub fn open(
        store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
        selected: &[FolderRelativePath], generation: u64,
    ) -> Result<Self, LinkedFolderError> {
        if !(1..=3).contains(&selected.len()) {
            return Err(LinkedFolderError::InvalidRelativePath);
        }
        let parent = selected[0].as_path().parent().ok_or(LinkedFolderError::InvalidRelativePath)?;
        let names = selected.iter().map(|path| {
            let path = path.as_path();
            if path.parent() != Some(parent) {
                return Err(LinkedFolderError::InvalidRelativePath);
            }
            path.file_name().map(|name| name.encode_wide().collect())
                .ok_or(LinkedFolderError::InvalidRelativePath)
        }).collect::<Result<_, _>>()?;
        let profile = store.directory().to_owned();
        let (directory, identity) = {
            let approved = linked(store, workspace, revision, folder)?;
            let checked = approved.checked_watch_parent(parent)?;
            checked.open_notification_handle()?
        };
        linked(store, workspace, revision, folder)?;
        // SAFETY: CreateEventW returns a separately owned handle on success.
        let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let mut observer = Self {
            directory, event: unsafe { OwnedHandle::from_raw_handle(event) },
            operation: Box::new(UnsafeCell::new(Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event })),
            buffer: Box::new(UnsafeCell::new([0; BUFFER_WORDS])), pending: false, profile, workspace, revision, folder,
            parent: parent.to_owned(), names, identity, generation,
            last_scope_check: Instant::now(),
        };
        observer.arm()?;
        Ok(observer)
    }

    /// Use on a worker. The kernel wait is capped at 100 ms. On error, retire
    /// the observer and keep polling.
    /// The caller must also recheck the generation before scheduling a probe from a hint.
    pub fn wait_hint(
        &mut self, store: &mut WorkspaceStore, generation: u64, timeout: Duration,
    ) -> Result<Option<LinkedFolderChangeHint>, LinkedFolderError> {
        let result = self.wait_current(store, generation, timeout);
        if result.is_err() {
            self.cancel_and_drain();
        }
        result
    }

    fn wait_current(
        &mut self, store: &mut WorkspaceStore, generation: u64, timeout: Duration,
    ) -> Result<Option<LinkedFolderChangeHint>, LinkedFolderError> {
        if !self.pending || generation != self.generation || store.directory() != self.profile {
            return Err(LinkedFolderError::NotAttached);
        }
        // Bound idle revocation detection without reopening the profile on each kernel wait.
        if timeout.is_zero() || self.last_scope_check.elapsed() >= IDLE_SCOPE_INTERVAL {
            linked(store, self.workspace, self.revision, self.folder)?;
            self.last_scope_check = Instant::now();
        }
        let event = self.event.as_raw_handle();
        match unsafe { WaitForSingleObject(event, timeout.as_millis().min(100) as u32) } {
            WAIT_TIMEOUT => return Ok(None),
            0 => {}
            _ => return Err(io::Error::last_os_error().into()),
        }
        let mut count = 0;
        // SAFETY: the event signalled completion of the one outstanding operation.
        let completed = unsafe {
            GetOverlappedResult(self.directory.as_raw_handle(), self.operation.get(), &mut count, 0)
        };
        if completed == 0 {
            // The caller cancels and drains on unexpected completion errors.
            return Err(io::Error::last_os_error().into());
        }
        self.pending = false;
        if count == 0 || count as usize > size_of::<[u32; BUFFER_WORDS]>() {
            return Err(io::Error::other("directory notification was lost").into());
        }
        // SAFETY: successful completion ended the OS write and count was checked.
        let bytes = unsafe { std::slice::from_raw_parts(self.buffer.get().cast::<u8>(), count as usize) };
        let matched = matches_selected(bytes, &self.names)?;
        if matched {
            let current = linked(store, self.workspace, self.revision, self.folder)?;
            if current.checked_watch_parent(&self.parent)?.identity()? != self.identity {
                return Err(LinkedFolderError::NotAttached);
            }
            self.last_scope_check = Instant::now();
        }
        self.arm()?;
        Ok(matched.then_some(LinkedFolderChangeHint { generation }))
    }

    fn arm(&mut self) -> io::Result<()> {
        let event = self.event.as_raw_handle();
        if unsafe { ResetEvent(event) } == 0 {
            return Err(io::Error::last_os_error());
        }
        *self.operation.get_mut() = Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event };
        // SAFETY: buffer and operation are separately allocated and kept alive until completion.
        let ok = unsafe {
            ReadDirectoryChangesW(
                self.directory.as_raw_handle(), self.buffer.get().cast(), size_of::<[u32; BUFFER_WORDS]>() as u32,
                0, NOTIFY_FILTER, std::ptr::null_mut(), self.operation.get(), std::ptr::null(),
            )
        };
        if ok == 0 { return Err(io::Error::last_os_error()); }
        self.pending = true;
        Ok(())
    }

    fn cancel_and_drain(&mut self) -> Option<u32> {
        if !self.pending { return None; }
        let directory = self.directory.as_raw_handle();
        let operation = self.operation.get();
        let mut ignored = 0;
        // A racing completion can make cancellation return ERROR_NOT_FOUND.
        // Always drain on the owning worker before releasing OVERLAPPED storage.
        let completed = unsafe {
            CancelIoEx(directory, operation);
            GetOverlappedResult(directory, operation, &mut ignored, 1)
        };
        self.pending = false;
        (completed == 0).then(|| io::Error::last_os_error().raw_os_error().unwrap_or_default() as u32)
    }
}

impl Drop for LinkedFolderObserver {
    fn drop(&mut self) {
        self.cancel_and_drain();
    }
}

fn linked(
    store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64, folder: FolderId,
) -> Result<&LinkedFolder, LinkedFolderError> {
    store.refresh().map_err(io::Error::other)?;
    let state = store.state();
    if state.active_workspace() != Some(workspace) || state.revision() != revision {
        return Err(LinkedFolderError::NotAttached);
    }
    state.linked_folder(workspace, folder).ok_or(LinkedFolderError::NotAttached)
}

fn matches_selected(mut bytes: &[u8], selected: &[Vec<u16>]) -> io::Result<bool> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid directory notification");
    let mut matched = false;
    loop {
        let header = bytes.get(..12).ok_or_else(invalid)?;
        let next = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(header[8..12].try_into().unwrap()) as usize;
        let record = bytes.get(12..).and_then(|tail| tail.get(..len)).ok_or_else(invalid)?;
        if len == 0 || len % 2 != 0 { return Err(invalid()); }
        matched |= selected.iter().any(|name| {
            len / 2 == name.len()
                && record.chunks_exact(2).zip(name).all(|(pair, unit)| u16::from_le_bytes([pair[0], pair[1]]) == *unit)
        });
        if next == 0 { return Ok(matched); }
        if next < 12 + len || next % 4 != 0 { return Err(invalid()); }
        bytes = bytes.get(next..).ok_or_else(invalid)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspaces::{WorkspaceChange, WorkspaceCommand};
    use std::{fs, fs::FileTimes, time::Instant};

    fn workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
        let WorkspaceChange::WorkspaceCreated(id) = store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
        else { panic!("workspace") };
        id
    }

    fn selection() -> [FolderRelativePath; 1] {
        [FolderRelativePath::parse(Path::new("selected.hwp")).unwrap()]
    }

    fn next(observer: &mut LinkedFolderObserver, store: &mut WorkspaceStore, generation: u64)
        -> Result<LinkedFolderChangeHint, LinkedFolderError> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(hint) = observer.wait_hint(store, generation, Duration::from_millis(50))? {
                return Ok(hint);
            }
            assert!(Instant::now() < deadline, "expected a directory notification");
        }
    }

    #[test]
    fn linked_observer_filters_names_and_drains_cancelled_read() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("linked");
        fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let workspace = workspace(&mut store, "합성 관찰 업무");
        let folder = store.attach_folder(workspace, &root).unwrap();
        let revision = store.state().revision();
        let selected = root.join("selected.hwp");
        let excluded = root.join("foreign.hwp");
        fs::write(&selected, b"101").unwrap();
        fs::write(&excluded, b"202").unwrap();
        let mut observer = LinkedFolderObserver::open(&mut store, workspace, revision, folder, &selection(), 5).unwrap();
        fs::write(&excluded, b"303").unwrap();
        assert_eq!(unsafe { WaitForSingleObject(observer.event.as_raw_handle(), 5_000) }, 0);
        assert!(observer.wait_hint(&mut store, 5, Duration::ZERO).unwrap().is_none());
        let modified = fs::metadata(&selected).unwrap().modified().unwrap();
        fs::write(&selected, b"404").unwrap();
        File::options().write(true).open(&selected).unwrap()
            .set_times(FileTimes::new().set_modified(modified)).unwrap();
        let meta = fs::metadata(&selected).unwrap();
        assert_eq!((meta.len(), meta.modified().unwrap()), (3, modified));
        assert_eq!(next(&mut observer, &mut store, 5).unwrap().generation, 5);
        assert!(observer.wait_hint(&mut store, 6, Duration::ZERO).is_err());
        assert!(!observer.pending);
        assert!(observer.wait_hint(&mut store, 5, Duration::ZERO).is_err());
        drop(observer);

        let mut idle = LinkedFolderObserver::open(&mut store, workspace, revision, folder, &selection(), 7).unwrap();
        assert_eq!(idle.cancel_and_drain(), Some(995)); // ERROR_OPERATION_ABORTED
        assert!(!idle.pending);
    }

    #[test]
    fn linked_observer_allows_root_rename_and_rejects_replacement_and_retired_scope() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("linked");
        let moved = scratch.path().join("moved");
        fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let other = workspace(&mut store, "다른 합성 업무");
        let workspace = workspace(&mut store, "합성 관찰 업무");
        let folder = store.attach_folder(workspace, &root).unwrap();
        let revision = store.state().revision();
        fs::write(root.join("selected.hwp"), b"101").unwrap();
        let mut observer = LinkedFolderObserver::open(&mut store, workspace, revision, folder, &selection(), 9).unwrap();
        fs::rename(&root, &moved).unwrap();
        fs::create_dir(&root).unwrap();
        fs::write(root.join("selected.hwp"), b"303").unwrap();
        fs::write(moved.join("selected.hwp"), b"404").unwrap();
        assert!(next(&mut observer, &mut store, 9).is_err());
        drop(observer);

        let mut observer = LinkedFolderObserver::open(&mut store, workspace, revision, folder, &selection(), 10).unwrap();
        fs::remove_file(root.join("selected.hwp")).unwrap();
        assert_eq!(next(&mut observer, &mut store, 10).unwrap().generation, 10);
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert!(observer.wait_hint(&mut store, 10, Duration::ZERO).is_err());
        drop(observer);

        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let revision = store.state().revision();
        let mut observer = LinkedFolderObserver::open(&mut store, workspace, revision, folder, &selection(), 11).unwrap();
        assert!(observer.wait_hint(&mut store, 11, Duration::from_millis(25)).unwrap().is_none());
        store.detach_folder(workspace, folder).unwrap();
        assert!(observer.wait_hint(&mut store, 11, Duration::ZERO).is_err());
    }
}
