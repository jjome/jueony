use crate::contracts::DocumentFormat;
use crate::model::DocumentVersion;
use crate::native_storage::{BoundDocumentSourceConflict, DocumentFile, UnverifiedDocumentCommit};
#[cfg(windows)]
use crate::native_storage::AtomicSaveUnavailable;
// Password-protected sessions live in `protected_file.rs` and use this binding's verified port.
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

#[path = "pdf_file.rs"]
pub(crate) mod pdf_file;

#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub(crate) type SaveReadbackObserver = Box<dyn FnOnce(&Path)>;

#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
thread_local! {
    static NEXT_SAVE_READBACK: std::cell::RefCell<Option<SaveReadbackObserver>> = const { std::cell::RefCell::new(None) };
    static NEXT_SAVE_FINAL_PROBE: std::cell::RefCell<Option<SaveReadbackObserver>> = const { std::cell::RefCell::new(None) };
    static NEXT_SAVE_PUBLISH: std::cell::RefCell<Option<SaveReadbackObserver>> = const { std::cell::RefCell::new(None) };
}

#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub fn observe_next_save_final_probe(observer: impl FnOnce(&Path) + 'static) {
    NEXT_SAVE_FINAL_PROBE.with_borrow_mut(|slot| assert!(slot.replace(Box::new(observer)).is_none()));
}

#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub fn observe_next_save_publish(observer: impl FnOnce(&Path) + 'static) {
    NEXT_SAVE_PUBLISH.with_borrow_mut(|slot| assert!(slot.replace(Box::new(observer)).is_none()));
}

#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub fn observe_next_save_readback(observer: impl FnOnce(&Path) + 'static) {
    NEXT_SAVE_READBACK.with_borrow_mut(|slot| assert!(slot.replace(Box::new(observer)).is_none()));
}

/// Hands a pending readback observer to a protected session's own verified write.
#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
pub(crate) fn take_next_save_readback() -> Option<SaveReadbackObserver> {
    NEXT_SAVE_READBACK.with_borrow_mut(Option::take)
}

// The file port's results belong to the contracts; this adapter produces them.
pub use crate::contracts::{FileError, PdfReceipt, SaveReceipt};

#[derive(Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum HistoryCopyError<E> {
    Load(E),
    MissingVersion,
    File(FileError),
}

/// Restores the selected snapshot as a new file without rebinding an open document.
#[allow(dead_code)]
pub(crate) fn restore_history_copy<E>(
    path: PathBuf,
    format: DocumentFormat,
    load: impl FnOnce() -> Result<Option<Vec<u8>>, E>,
) -> Result<PathBuf, HistoryCopyError<E>> {
    let mut target = FileBinding::new_target(path).map_err(HistoryCopyError::File)?;
    if target.format != format {
        return Err(HistoryCopyError::File(FileError::FormatMismatch));
    }
    let bytes = load().map_err(HistoryCopyError::Load)?.ok_or(HistoryCopyError::MissingVersion)?;
    if bytes_format(&bytes) != Some(format) {
        return Err(HistoryCopyError::File(FileError::FormatMismatch));
    }
    target.file.write(&bytes)
        .map_err(|error| HistoryCopyError::File(map_file_error(&error, FileError::WriteFailed)))?;
    Ok(target.file.path)
}


pub(crate) struct FileBinding {
    file: DocumentFile,
    format: DocumentFormat,
}

impl FileBinding {
    fn prepare(path: PathBuf, failure: FileError) -> Result<Self, FileError> {
        let format = path_format(&path).ok_or(FileError::InvalidTarget)?;
        if !path.is_absolute() {
            return Err(FileError::InvalidTarget);
        }
        let file = DocumentFile::open(path).map_err(|error| map_file_error(&error, failure))?;
        Ok(Self { file, format })
    }

    pub(crate) fn open_existing(path: PathBuf) -> Result<(Self, Vec<u8>), FileError> {
        let binding = Self::prepare(path, FileError::ReadFailed)?;
        let bytes = binding.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        if bytes_format(&bytes).is_some_and(|format| format != binding.format) {
            return Err(FileError::FormatMismatch);
        }
        Ok((binding, bytes))
    }

    pub(crate) fn new_target(path: PathBuf) -> Result<Self, FileError> {
        let binding = Self::prepare(path, FileError::WriteFailed)?;
        if binding.file.has_existing_target() {
            return Err(FileError::TargetExists);
        }
        Ok(binding)
    }

    pub(crate) fn format(&self) -> DocumentFormat {
        self.format
    }

    pub(crate) fn validate_format(&self, bytes: &[u8]) -> Result<(), FileError> {
        if bytes_format(bytes) != Some(self.format) {
            return Err(FileError::FormatMismatch);
        }
        Ok(())
    }

    #[cfg(windows)]
    pub(crate) fn path(&self) -> &Path {
        &self.file.path
    }

    #[cfg(windows)]
    pub(crate) fn history_stamp(&self) -> Option<[u8; 32]> {
        self.file.history_stamp()
    }

    #[cfg(windows)]
    pub(crate) fn rename_work_document(
        &mut self, store: &mut crate::workspaces::WorkspaceStore, prepared: crate::workspaces::PreparedDocumentRename,
    ) -> std::io::Result<PathBuf> {
        let path = store.commit_document_rename_checked(prepared, |file, source, destination| {
            if (self.file.path != source && self.file.path.canonicalize()? != source)
                || path_format(destination) != Some(self.format)
            {
                return Err(Error::other(BoundDocumentSourceConflict::Changed));
            }
            self.file.verify_rename_handle(file)
        })?;
        self.file.path = path.clone();
        Ok(path)
    }

    /// The bound bytes, read again and checked against the bound file identity and content.
    #[cfg(windows)]
    pub(crate) fn read_bound_bytes(&self) -> Result<Vec<u8>, FileError> {
        self.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))
    }

    /// Refuses later writes after a publication whose readback did not verify.
    #[cfg(windows)]
    pub(crate) fn check_write_outcome(&self) -> Result<(), FileError> {
        self.file.check_write_outcome().map_err(|error| map_file_error(&error, FileError::WriteFailed))
    }

    /// The bound file's identity without its content, for pinning its recovery scope.
    #[cfg(windows)]
    pub(crate) fn recovery_scope_key(&self) -> Option<[u8; 32]> {
        self.file.recovery_scope_key()
    }

    pub(crate) fn verify_source(&self) -> Result<(), FileError> {
        self.file.read_bound().map(|_| ()).map_err(|error| map_file_error(&error, FileError::ReadFailed))
    }

    #[cfg(windows)]
    pub(crate) fn hold_verified_source(&self) -> Result<std::fs::File, FileError> {
        self.file.hold_verified_bound_source().map_err(|error| map_file_error(&error, FileError::ReadFailed))
    }

    #[cfg(windows)]
    pub(crate) fn verified_history_source(
        &self, version: DocumentVersion,
    ) -> std::io::Result<(SaveReceipt, Vec<u8>)> {
        let bytes = self.file.read_bound()?;
        let receipt = SaveReceipt { version, format: self.format, path: self.file.path.clone() };
        Ok((receipt, bytes))
    }

    #[cfg(windows)]
    pub(crate) fn bound_content_hash(&self) -> Option<[u8; 32]> {
        self.file.bound_content_hash()
    }

    #[cfg(windows)]
    pub(crate) fn view_source(&self) -> Result<(PathBuf, crate::view_preferences::DocumentContentFingerprint), FileError> {
        use crate::view_preferences::DocumentContentFingerprint;

        let path = self.file.path.canonicalize().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        let bytes = self.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        Ok((path, DocumentContentFingerprint::of(&bytes)))
    }

    #[cfg(windows)]
    pub(crate) fn verified_view_source(&self) -> Result<crate::view_preferences::VerifiedViewSource, FileError> {
        use crate::view_preferences::{VerifiedViewSource, ViewSourceGeneration};

        // view_source checks a fresh read against both the bound file ID and the bound hash.
        // The immutable binding supplies the same verified baseline for the generation.
        let (path, content) = self.view_source()?;
        let generation = ViewSourceGeneration(self.history_stamp().ok_or(FileError::NoFileBinding)?);
        Ok(VerifiedViewSource { path, content, generation })
    }

    #[cfg(windows)]
    pub(crate) fn verified_streaming_view_source(&self) -> Result<crate::view_preferences::VerifiedViewSource, FileError> {
        use crate::view_preferences::{DocumentContentFingerprint, VerifiedViewSource, ViewSourceGeneration};

        let path = self.file.path.canonicalize().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        self.file.verify_bound_source_streaming().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        let hash = self.bound_content_hash().ok_or(FileError::NoFileBinding)?;
        let generation = ViewSourceGeneration(self.history_stamp().ok_or(FileError::NoFileBinding)?);
        Ok(VerifiedViewSource { path, content: DocumentContentFingerprint::from_sha256(hash), generation })
    }

    pub(crate) fn save(&mut self, version: DocumentVersion, bytes: &[u8]) -> Result<SaveReceipt, FileError> {
        #[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
        if let Some(observer) = NEXT_SAVE_PUBLISH.with_borrow_mut(Option::take) {
            let path = self.file.path.clone();
            return self.save_then(version, bytes, |file, bytes| {
                file.write_with_before_publish(bytes, || observer(&path))
            }, |_, _| ()).map(|(receipt, ())| receipt);
        }
        #[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
        if let Some(observer) = NEXT_SAVE_FINAL_PROBE.with_borrow_mut(Option::take) {
            let path = self.file.path.clone();
            return self.save_then(version, bytes, |file, bytes| {
                file.write_with_before_final_probe(bytes, || observer(&path))
            }, |_, _| ()).map(|(receipt, ())| receipt);
        }
        #[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
        if let Some(observer) = NEXT_SAVE_READBACK.with_borrow_mut(Option::take) {
            let path = self.file.path.clone();
            return self.save_then(version, bytes, |file, bytes| {
                file.write_with_before_readback(bytes, || observer(&path))
            }, |_, _| ()).map(|(receipt, ())| receipt);
        }
        self.save_then(version, bytes, DocumentFile::write, |_, _| ())
            .map(|(receipt, ())| receipt)
    }

    /// Opt-in history receives exactly the bytes the file port verified. An
    /// history error is separate from the successful file receipt.
    #[allow(dead_code)]
    pub(crate) fn save_with_history<E>(
        &mut self, version: DocumentVersion, bytes: &[u8],
        record: impl FnOnce(&SaveReceipt, &[u8]) -> Result<(), E>,
    ) -> Result<(SaveReceipt, Result<(), E>), FileError> {
        self.save_then(version, bytes, DocumentFile::write, record)
    }

    fn save_then<R>(
        &mut self, version: DocumentVersion, bytes: &[u8],
        write: impl FnOnce(&mut DocumentFile, &[u8]) -> std::io::Result<()>,
        after: impl FnOnce(&SaveReceipt, &[u8]) -> R,
    ) -> Result<(SaveReceipt, R), FileError> {
        self.write_verified(bytes, write)?;
        let receipt = SaveReceipt { version, format: self.format, path: self.file.path.clone() };
        let recorded = after(&receipt, bytes);
        Ok((receipt, recorded))
    }

    pub(crate) fn write_verified(
        &mut self, bytes: &[u8],
        write: impl FnOnce(&mut DocumentFile, &[u8]) -> std::io::Result<()>,
    ) -> Result<(), FileError> {
        self.validate_format(bytes)?;
        write(&mut self.file, bytes).map_err(|error| map_file_error(&error, FileError::WriteFailed))
    }
}

#[cfg(test)]
mod history_boundary_tests {
    use super::*;
    use crate::model::DocumentId;

    #[test]
    fn unverified_disk_commit_never_notifies_history() {
        let scratch = tempfile::tempdir().unwrap();
        let version = DocumentVersion { document: DocumentId(1), revision: 1 };
        for (extension, bytes) in [("hwp", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1".as_slice()), ("hwpx", b"PK\x03\x04")] {
            let path = scratch.path().join(format!("unverified.{extension}"));
            let mut file = FileBinding::new_target(path.clone()).unwrap();
            let result: Result<(SaveReceipt, ()), FileError> = file.save_then(version, bytes, |_, bytes| {
                // Publication can survive the failure of the final readback.
                std::fs::write(&path, bytes)?;
                Err(Error::other(UnverifiedDocumentCommit))
            }, |_, _| panic!("unverified publication must not reach history"));
            assert_eq!(result, Err(FileError::OutcomeUnknown));
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    }
}


pub(crate) fn path_format(path: &Path) -> Option<DocumentFormat> {
    let extension = path.extension()?.to_str()?;
    if extension.eq_ignore_ascii_case("hwp") {
        Some(DocumentFormat::Hwp)
    } else if extension.eq_ignore_ascii_case("hwpx") {
        Some(DocumentFormat::Hwpx)
    } else {
        None
    }
}

pub(crate) fn bytes_format(bytes: &[u8]) -> Option<DocumentFormat> {
    if bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
        Some(DocumentFormat::Hwp)
    } else if bytes.starts_with(b"PK\x03\x04") {
        Some(DocumentFormat::Hwpx)
    } else {
        None
    }
}

fn map_file_error(error: &Error, fallback: FileError) -> FileError {
    if let Some(cause) = error.get_ref() {
        #[cfg(windows)]
        if cause.is::<AtomicSaveUnavailable>() {
            return FileError::AtomicSaveUnavailable;
        }
        if cause.is::<UnverifiedDocumentCommit>() {
            return FileError::OutcomeUnknown;
        }
        if let Some(conflict) = cause.downcast_ref::<BoundDocumentSourceConflict>() {
            return match conflict {
                BoundDocumentSourceConflict::Missing => FileError::NotFound,
                BoundDocumentSourceConflict::Changed => FileError::ExternalChange,
            };
        }
    }
    match error.kind() {
        ErrorKind::AlreadyExists => FileError::TargetExists,
        ErrorKind::NotFound => FileError::NotFound,
        ErrorKind::PermissionDenied => FileError::PermissionDenied,
        _ => fallback,
    }
}
