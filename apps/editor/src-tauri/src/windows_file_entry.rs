use std::{
    ffi::c_void,
    fs::{File, OpenOptions},
    io,
    mem::offset_of,
    os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle},
    path::Path,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetFileInformationByHandle(file: *mut c_void, class: i32, buffer: *const c_void, length: u32) -> i32;
}

pub(crate) fn open_rename_source(path: &Path) -> io::Result<File> {
    const DELETE_AND_READ: u32 = 0x10000 | 0x8000_0000;
    const SHARE_READ: u32 = 1;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const REPARSE_POINT: u32 = 0x400;
    let file = OpenOptions::new().access_mode(DELETE_AND_READ).share_mode(SHARE_READ)
        .custom_flags(OPEN_REPARSE_POINT).open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 || metadata.permissions().readonly() {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "source is not a writable regular document"));
    }
    Ok(file)
}

pub(crate) fn rename_handle(file: &File, destination: &Path) -> io::Result<()> {
    // FileRenameInfo uses an aligned header followed by a variable UTF-16 file name.
    #[repr(C)]
    struct RenameInfo {
        flags: u32,
        root: *mut c_void,
        name_bytes: u32,
        name: [u16; 1],
    }
    const FILE_RENAME_INFO: i32 = 3;
    let name: Vec<_> = destination.as_os_str().encode_wide().collect();
    let name_bytes = u32::try_from(name.len() * 2).map_err(io::Error::other)?;
    let length = (offset_of!(RenameInfo, name) + name_bytes as usize + size_of::<u16>()).max(size_of::<RenameInfo>());
    let mut buffer = vec![0usize; length.div_ceil(size_of::<usize>())];
    let info = buffer.as_mut_ptr().cast::<RenameInfo>();
    // A zero ReplaceIfExists field makes the operation refuse an occupied destination.
    unsafe {
        std::ptr::addr_of_mut!((*info).name_bytes).write(name_bytes);
        std::ptr::copy_nonoverlapping(name.as_ptr(), std::ptr::addr_of_mut!((*info).name).cast(), name.len());
        if SetFileInformationByHandle(file.as_raw_handle(), FILE_RENAME_INFO, info.cast(), length as u32) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub(super) fn remove_on_close(file: &File) -> io::Result<()> {
    const FILE_DISPOSITION_INFO: i32 = 4;
    let delete_file = 1u8;
    let ok = unsafe {
        SetFileInformationByHandle(file.as_raw_handle(), FILE_DISPOSITION_INFO,
            (&delete_file as *const u8).cast(), size_of::<u8>() as u32)
    };
    if ok == 0 { return Err(io::Error::last_os_error()); }
    Ok(())
}
