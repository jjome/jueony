use std::{
    ffi::c_void,
    fs::File,
    io,
    os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle}},
    path::Path,
    ptr::{null, null_mut},
    sync::OnceLock,
};

use super::AtomicSaveUnavailable;

type CreateTransaction = unsafe extern "system" fn(*const c_void, *const c_void, u32, u32, u32, u32, *const u16) -> RawHandle;
type CommitTransaction = unsafe extern "system" fn(RawHandle) -> i32;
type CreateDirectory = unsafe extern "system" fn(*const u16, *const u16, *const c_void, RawHandle) -> i32;
type CreateFile = unsafe extern "system" fn(
    *const u16, u32, u32, *const c_void, u32, u32, RawHandle, RawHandle, *mut u16, *mut c_void,
) -> RawHandle;
type MoveFile = unsafe extern "system" fn(*const u16, *const u16, *const c_void, *const c_void, u32, RawHandle) -> i32;

struct Api {
    create_transaction: CreateTransaction,
    commit_transaction: CommitTransaction,
    create_directory: CreateDirectory,
    create_file: CreateFile,
    move_file: MoveFile,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: RawHandle, flags: u32) -> RawHandle;
    fn GetModuleHandleW(name: *const u16) -> RawHandle;
    fn GetProcAddress(module: RawHandle, symbol: *const u8) -> *const c_void;
}

fn load_api() -> Option<Api> {
    // Resolve optional TxF exports at runtime so ordinary application startup
    // and new-file saves also work on systems where TxF is unavailable.
    let ktm_name: Vec<_> = "KtmW32.dll\0".encode_utf16().collect();
    let kernel_name: Vec<_> = "kernel32.dll\0".encode_utf16().collect();
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;
    let ktm = unsafe { LoadLibraryExW(ktm_name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let kernel = unsafe { GetModuleHandleW(kernel_name.as_ptr()) };
    if ktm.is_null() || kernel.is_null() { return None; }
    macro_rules! resolve {
        ($module:ident, $name:literal, $signature:ty) => {{
            let address = unsafe { GetProcAddress($module, concat!($name, "\0").as_ptr()) };
            if address.is_null() { return None; }
            // Each signature matches the corresponding Win32 export.
            unsafe { std::mem::transmute::<*const c_void, $signature>(address) }
        }};
    }
    Some(Api {
        create_transaction: resolve!(ktm, "CreateTransaction", CreateTransaction),
        commit_transaction: resolve!(ktm, "CommitTransaction", CommitTransaction),
        create_directory: resolve!(kernel, "CreateDirectoryTransactedW", CreateDirectory),
        create_file: resolve!(kernel, "CreateFileTransactedW", CreateFile),
        move_file: resolve!(kernel, "MoveFileTransactedW", MoveFile),
    })
}

fn checked_handle(handle: RawHandle) -> io::Result<OwnedHandle> {
    if handle.is_null() || handle as isize == -1 { return Err(transaction_error()); }
    // Win32 transfers ownership of the returned handle to us.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn transaction_error() -> io::Error {
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        // Unsupported function/volume, remote transactions, or EFS.
        Some(1 | 50 | 6801 | 6805 | 6831) => io::Error::new(io::ErrorKind::Unsupported, AtomicSaveUnavailable),
        _ => error,
    }
}

fn checked(result: i32) -> io::Result<()> {
    if result == 0 { return Err(transaction_error()); }
    Ok(())
}

fn wide(path: &Path) -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() }

pub(super) struct SaveTransaction {
    api: &'static Api,
    handle: OwnedHandle,
}

impl SaveTransaction {
    pub(super) fn new() -> io::Result<Self> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        let api = API.get_or_init(load_api).as_ref()
            .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, AtomicSaveUnavailable))?;
        let handle = checked_handle(unsafe { (api.create_transaction)(null(), null(), 0, 0, 0, 0, null()) })?;
        Ok(Self { api, handle })
    }

    pub(super) fn create_directory(&self, path: &Path) -> io::Result<()> {
        let path = wide(path);
        checked(unsafe { (self.api.create_directory)(null(), path.as_ptr(), null(), self.handle.as_raw_handle()) })
    }

    pub(super) fn create_file(&self, path: &Path) -> io::Result<File> {
        const GENERIC_READ_WRITE: u32 = 0xc000_0000;
        const CREATE_NEW: u32 = 1;
        self.open(path, GENERIC_READ_WRITE, CREATE_NEW)
    }

    pub(super) fn read_file(&self, path: &Path) -> io::Result<File> {
        const GENERIC_READ: u32 = 0x8000_0000;
        const OPEN_EXISTING: u32 = 3;
        self.open(path, GENERIC_READ, OPEN_EXISTING)
    }

    fn open(&self, path: &Path, access: u32, disposition: u32) -> io::Result<File> {
        const SHARE_ALL: u32 = 7;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        const REPARSE_POINT: u32 = 0x400;
        use std::os::windows::fs::MetadataExt;
        let path = wide(path);
        let handle = checked_handle(unsafe {
            (self.api.create_file)(path.as_ptr(), access, SHARE_ALL, null(), disposition,
                OPEN_REPARSE_POINT, null_mut(), self.handle.as_raw_handle(), null_mut(), null_mut())
        })?;
        let file = File::from(handle);
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 || metadata.permissions().readonly() {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "save requires a writable regular file"));
        }
        Ok(file)
    }

    pub(super) fn move_without_replacement(&self, source: &Path, destination: &Path) -> io::Result<()> {
        let source = wide(source);
        let destination = wide(destination);
        checked(unsafe { (self.api.move_file)(source.as_ptr(), destination.as_ptr(), null(), null(), 0, self.handle.as_raw_handle()) })
    }

    pub(super) fn commit(self) -> io::Result<()> {
        // Closing the last handle before a successful commit rolls back both moves.
        checked(unsafe { (self.api.commit_transaction)(self.handle.as_raw_handle()) })
    }
}
