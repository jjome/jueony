use crate::contracts::{DocumentError, DocumentFormat};
use crate::model::DocumentVersion;
use crate::native_storage::{BoundDocumentSourceConflict, DocumentFile, UnverifiedDocumentCommit};
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

#[path = "pdf_file.rs"]
pub(crate) mod pdf_file;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileError {
    Document(DocumentError),
    NoFileBinding,
    InvalidTarget,
    FormatMismatch,
    NotFound,
    TargetExists,
    ExternalChange,
    PermissionDenied,
    ReadFailed,
    WriteFailed,
    OutcomeUnknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaveReceipt {
    pub version: DocumentVersion,
    pub format: DocumentFormat,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PdfReceipt {
    pub version: DocumentVersion,
    pub path: PathBuf,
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

    pub(crate) fn verify_source(&self) -> Result<(), FileError> {
        self.file.read_bound().map(|_| ()).map_err(|error| map_file_error(&error, FileError::ReadFailed))
    }

    #[cfg(windows)]
    pub(crate) fn view_source(&self) -> Result<(PathBuf, crate::view_preferences::DocumentContentFingerprint), FileError> {
        use crate::view_preferences::DocumentContentFingerprint;

        let path = self.file.path.canonicalize().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        let bytes = self.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        Ok((path, DocumentContentFingerprint::of(&bytes)))
    }

    pub(crate) fn save(&mut self, version: DocumentVersion, bytes: &[u8]) -> Result<SaveReceipt, FileError> {
        if bytes_format(bytes) != Some(self.format) {
            return Err(FileError::FormatMismatch);
        }
        self.file.write(bytes).map_err(|error| map_file_error(&error, FileError::WriteFailed))?;
        Ok(SaveReceipt { version, format: self.format, path: self.file.path.clone() })
    }
}

fn path_format(path: &Path) -> Option<DocumentFormat> {
    let extension = path.extension()?.to_str()?;
    if extension.eq_ignore_ascii_case("hwp") {
        Some(DocumentFormat::Hwp)
    } else if extension.eq_ignore_ascii_case("hwpx") {
        Some(DocumentFormat::Hwpx)
    } else {
        None
    }
}

fn bytes_format(bytes: &[u8]) -> Option<DocumentFormat> {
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
