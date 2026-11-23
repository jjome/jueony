#![cfg(windows)]

use jueony_editor_native::{
    DocumentFormat, DraftRecovery, DraftSnapshot, FileError, Paragraph, ReplaceText, TextRange, open,
};
use std::{
    fs,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::{DACL_SECURITY_INFORMATION, GetFileSecurityW, PSECURITY_DESCRIPTOR, SetFileSecurityW},
    },
    core::{BOOL, Error, PCWSTR, w},
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];

struct ReadOnly(PathBuf);

impl ReadOnly {
    fn set(path: &Path) -> Self {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions).unwrap();
        Self(path.to_owned())
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        if let Ok(metadata) = fs::metadata(&self.0) {
            let mut permissions = metadata.permissions();
            permissions.set_readonly(false);
            let _ = fs::set_permissions(&self.0, permissions);
        }
    }
}

windows::core::link!("advapi32.dll" "system" fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
    sddl: PCWSTR, revision: u32, descriptor: *mut PSECURITY_DESCRIPTOR, len: *mut u32
) -> BOOL);

struct DeniedRead {
    path: Vec<u16>,
    original: Vec<u32>,
}

impl DeniedRead {
    fn set(path: &Path) -> Self {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut length = 0;
        unsafe {
            GetFileSecurityW(PCWSTR(path.as_ptr()), DACL_SECURITY_INFORMATION.0, None, 0, &mut length)
        }.ok().unwrap_err();
        assert!(length > 0);
        let mut original = vec![0_u32; (length as usize).div_ceil(4)];
        unsafe {
            GetFileSecurityW(
                PCWSTR(path.as_ptr()), DACL_SECURITY_INFORMATION.0,
                Some(PSECURITY_DESCRIPTOR(original.as_mut_ptr().cast())), length, &mut length,
            )
        }.ok().unwrap();
        let guard = Self { path, original };
        let mut denied = PSECURITY_DESCRIPTOR::default();
        // Deny FILE_READ_DATA, leaving the temporary file owner able to restore the DACL.
        assert!(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("D:P(D;;0x1;;;WD)(A;;FA;;;OW)"), 1, &mut denied, std::ptr::null_mut(),
            )
        }.as_bool(), "SDDL conversion failed: {}", Error::from_thread());
        let applied = unsafe {
            SetFileSecurityW(
                PCWSTR(guard.path.as_ptr()),
                DACL_SECURITY_INFORMATION | windows::Win32::Security::PROTECTED_DACL_SECURITY_INFORMATION,
                denied,
            )
        }.ok();
        unsafe { LocalFree(Some(HLOCAL(denied.0))) };
        applied.unwrap();
        guard
    }
}

impl Drop for DeniedRead {
    fn drop(&mut self) {
        let _ = unsafe {
            SetFileSecurityW(
                PCWSTR(self.path.as_ptr()), DACL_SECURITY_INFORMATION,
                PSECURITY_DESCRIPTOR(self.original.as_mut_ptr().cast()),
            )
        };
    }
}

#[test]
fn read_only_and_exclusive_sharing_return_distinct_file_errors() {
    for (_, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("원본.{extension}"));
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        editor.save_new_file(blank, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "재시도 뒤 저장",
        }).unwrap();

        let readonly = ReadOnly::set(&source);
        let mut verify = open();
        assert!(verify.open_file(source.clone()).is_ok());
        assert_eq!(editor.save_document(edited), Err(FileError::PermissionDenied));
        assert_eq!(fs::read(&source).unwrap(), original);
        assert!(fs::metadata(&source).unwrap().permissions().readonly());
        drop(readonly);

        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&source).unwrap();
        assert_eq!(verify.open_file(source.clone()), Err(FileError::ReadFailed));
        assert_eq!(editor.save_document(edited), Err(FileError::WriteFailed));
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
        drop(lock);
        assert_eq!(fs::read(&source).unwrap(), original);

        assert_eq!(editor.save_document(edited).unwrap().path, source);
        let saved = verify.open_file(source).unwrap();
        assert_eq!(verify.paragraph(saved, BODY).unwrap(), "재시도 뒤 저장");
    }
}

#[test]
fn ntfs_read_denial_preserves_source_and_published_draft_until_acl_restoration() {
    for (format, extension) in FORMATS {
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join(format!("원본.{extension}"));
        let folder = scratch.path().join("recovery");
        fs::create_dir(&folder).unwrap();
        let recovery = DraftRecovery::open(&folder).unwrap();
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        editor.save_new_file(blank, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "권한 복원 후 복구",
        }).unwrap();
        let snapshot = DraftSnapshot::capture(&editor, edited, format).unwrap();
        let id = recovery.publish(None, &snapshot).unwrap();
        let published = fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
        let draft_bytes = fs::read(&published).unwrap();

        let denied_source = DeniedRead::set(&source);
        let denied_draft = DeniedRead::set(&published);
        assert_eq!(fs::read(&source).err().and_then(|error| error.raw_os_error()), Some(5));
        assert_eq!(fs::read(&published).err().and_then(|error| error.raw_os_error()), Some(5));
        assert_eq!(open().open_file(source.clone()), Err(FileError::PermissionDenied));
        assert_eq!(editor.save_document(edited), Err(FileError::PermissionDenied));
        assert!(matches!(recovery.read(&id), Err(error) if !error.is_missing_entry()));
        assert!(matches!(recovery.publish(Some(&id), &snapshot), Err(error) if !error.is_missing_entry()));
        assert!(!fs::read_dir(&folder).unwrap().any(|entry| {
            entry.unwrap().file_name().to_string_lossy().starts_with(".stage-")
        }));
        drop(denied_source);
        drop(denied_draft);

        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(recovery.publish(Some(&id), &snapshot).unwrap(), id);
        assert_eq!(fs::read(&published).unwrap(), draft_bytes);
        let mut verify = open();
        let restored = recovery.read(&id).unwrap().unwrap().restore(&mut verify).unwrap();
        assert_eq!(verify.save_document(restored), Err(FileError::NoFileBinding));
        let copy = scratch.path().join(format!("복구 사본.{extension}"));
        verify.save_new_file(restored, copy.clone()).unwrap();
        let reopened = verify.open_file(copy).unwrap();
        assert_eq!(verify.paragraph(reopened, BODY).unwrap(), "권한 복원 후 복구");
        assert_eq!(fs::read(source).unwrap(), original);
    }
}
