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

#[cfg(windows)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordCopyError {
    InvalidConfirmation,
    File(FileError),
}

#[cfg(windows)]
impl From<FileError> for PasswordCopyError {
    fn from(error: FileError) -> Self { Self::File(error) }
}

/// Identifies the revision, format, and destination of a successful file publication.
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

/// A selected password-protected input, bound to its original file identity and bytes.
#[cfg(windows)]
pub struct ProtectedFileOpen(FileBinding);

#[cfg(windows)]
impl ProtectedFileOpen {
    pub(crate) fn from_bound(source: FileBinding) -> Self { Self(source) }

    /// Authenticates and projects the selected first page in one operation.
    pub fn authenticate_first_page(self, password: &[u8]) -> Result<crate::ProtectedFirstPage, FileError> {
        self.authenticate_page(password, std::num::NonZeroU32::MIN)
    }

    /// Authenticates and projects one selected page using its one-based number.
    pub fn authenticate_page(
        self, password: &[u8], number: std::num::NonZeroU32,
    ) -> Result<crate::ProtectedFirstPage, FileError> {
        project_protected_page(std::sync::Arc::new(self.0), password, number)
    }

    /// Authenticates the same file selected before the password prompt.
    pub fn authenticate(self, password: &[u8]) -> Result<ProtectedFileReadSession, FileError> {
        let source = self.0;
        let bytes = source.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        ProtectedFileReadSession::from_bound(source, &bytes, password)
    }

    /// Opens a separate edit session without registering a normal editor document.
    pub fn authenticate_for_copy(self, password: &[u8]) -> Result<ProtectedCopyEditSession, FileError> {
        let source = self.0;
        let bytes = source.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        let format = protected_copy_format(source.format);
        let document = rhwp_wrap::ProtectedBodyDocument::authenticate(&bytes, format, password)
            .map_err(|_| FileError::Document(DocumentError::ProtectedDocument))?;
        let _verified = source.hold_verified_source()?;
        Ok(ProtectedCopyEditSession { source, document, revision: 0 })
    }
}

/// Body edits held outside Jueony's normal document, export and recovery ports.
#[cfg(windows)]
pub struct ProtectedCopyEditSession {
    source: FileBinding,
    document: rhwp_wrap::ProtectedBodyDocument,
    revision: u64,
}

#[cfg(windows)]
impl ProtectedCopyEditSession {
    pub fn revision(&self) -> u64 { self.revision }

    pub fn format(&self) -> DocumentFormat { self.source.format }

    /// Matches exactly one occurrence in the first body paragraph of the first section.
    pub fn replace_unique_first_paragraph_text(
        &mut self, revision: u64, expected: &str, replacement: &str,
    ) -> Result<u64, FileError> {
        self.check_revision(revision)?;
        let range = self.document.unique_body_range(rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 }, expected)
            .ok_or(FileError::Document(DocumentError::InvalidRange))?;
        self.replace_confirmed_body_range(
            revision, crate::TextRange { paragraph: crate::Paragraph { section: 0, index: 0 }, bytes: range.bytes },
            expected, replacement,
        )
    }

    pub fn replace_confirmed_body_range(
        &mut self, revision: u64, range: crate::TextRange, expected: &str, replacement: &str,
    ) -> Result<u64, FileError> {
        self.check_revision(revision)?;
        self.source.verify_source()?;
        let next = revision.checked_add(1).ok_or(FileError::Document(DocumentError::Unsupported))?;
        let range = rhwp_wrap::TextRange {
            paragraph: rhwp_wrap::BodyParagraph { section: range.paragraph.section, paragraph: range.paragraph.index },
            bytes: range.bytes,
        };
        self.document.replace_confirmed(range, expected, replacement)
            .map_err(|error| FileError::Document(match error {
                rhwp_wrap::EditDocumentError::InvalidRange | rhwp_wrap::EditDocumentError::ParagraphNotFound => DocumentError::InvalidRange,
                _ => DocumentError::EngineFailure,
            }))?;
        self.revision = next;
        Ok(next)
    }

    /// Reauthenticates the source and publishes encrypted bytes to a new, same-format path.
    pub fn save_new_copy(
        &self, revision: u64, path: PathBuf, password: &[u8],
    ) -> Result<PathBuf, FileError> {
        self.check_revision(revision)?;
        let mut target = FileBinding::new_target(path)?;
        if target.format != self.source.format {
            return Err(FileError::FormatMismatch);
        }
        let source_bytes = self.source.file.read_bound()
            .map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        rhwp_wrap::verify_password_protected_copy(&source_bytes, protected_copy_format(self.source.format), password)
            .map_err(|_| FileError::Document(DocumentError::ProtectedDocument))?;
        let bytes = self.document.encode_encrypted(password)
            .map_err(|error| FileError::Document(match error {
                rhwp_wrap::EncodeDocumentError::ContentLoss => DocumentError::ContentLoss,
                rhwp_wrap::EncodeDocumentError::SerializationFailed => DocumentError::EngineFailure,
            }))?;
        let _verified = self.source.hold_verified_source()?;
        target.validate_format(&bytes)?;
        target.file.write(&bytes).map_err(|error| map_file_error(&error, FileError::WriteFailed))?;
        Ok(target.file.path)
    }

    fn check_revision(&self, revision: u64) -> Result<(), FileError> {
        if revision == self.revision { Ok(()) } else { Err(FileError::Document(DocumentError::StaleVersion)) }
    }
}

#[cfg(windows)]
fn protected_copy_format(format: DocumentFormat) -> rhwp_wrap::DocumentFormat {
    match format {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    }
}

/// Authenticated metadata for an exact protected source file.
///
/// This session owns no editing document or plaintext body data.
#[cfg(windows)]
pub struct ProtectedFileReadSession {
    source: std::sync::Arc<FileBinding>,
    page_count: u32,
}

#[cfg(windows)]
impl ProtectedFileReadSession {
    pub(crate) fn open(path: PathBuf, password: &[u8]) -> Result<Self, FileError> {
        let (source, bytes) = FileBinding::open_existing(path)?;
        Self::from_bound(source, &bytes, password)
    }

    fn from_bound(source: FileBinding, bytes: &[u8], password: &[u8]) -> Result<Self, FileError> {
        use rhwp_wrap::OpenDocumentError;
        let format = match source.format() {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        };
        let page_count = rhwp_wrap::password_protected_page_count(bytes, format, password)
            .map_err(|error| match error {
                OpenDocumentError::ProtectedDocument | OpenDocumentError::OpenFailed =>
                    FileError::Document(DocumentError::ProtectedDocument),
                _ => FileError::Document(DocumentError::InvalidDocument),
            })?;
        let _verified = source.hold_verified_source()?;
        Ok(Self { source: std::sync::Arc::new(source), page_count })
    }

    pub fn path(&self) -> &Path { self.source.path() }

    pub fn format(&self) -> DocumentFormat { self.source.format() }

    /// Reauthenticates the exact source for a first-page screen preview.
    pub fn preview_first_page(&self, password: &[u8]) -> Result<crate::ProtectedFirstPage, FileError> {
        project_protected_page(self.source.clone(), password, std::num::NonZeroU32::MIN)
    }

    /// Returns the authenticated metadata only while the original binding still matches.
    pub fn page_count(&self) -> Result<u32, FileError> {
        let _verified = self.source.hold_verified_source()?;
        Ok(self.page_count)
    }
}

#[cfg(windows)]
fn project_protected_page(
    source: std::sync::Arc<FileBinding>, password: &[u8], number: std::num::NonZeroU32,
) -> Result<crate::ProtectedFirstPage, FileError> {
    let bytes = source.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
    let format = match source.format() {
        DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
        DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
    };
    let page = rhwp_wrap::password_protected_page(&bytes, format, password, number.get() - 1)
        .map_err(|_| FileError::Document(DocumentError::ProtectedDocument))?;
    let _verified = source.hold_verified_source()?;
    let page = page.ok_or(FileError::Document(DocumentError::InvalidPageRange))?;
    crate::ProtectedFirstPage::new(source, page)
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

    pub(crate) fn save(&mut self, version: DocumentVersion, bytes: &[u8]) -> Result<SaveReceipt, FileError> {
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
        self.validate_format(bytes)?;
        write(&mut self.file, bytes).map_err(|error| map_file_error(&error, FileError::WriteFailed))?;
        let receipt = SaveReceipt { version, format: self.format, path: self.file.path.clone() };
        let recorded = after(&receipt, bytes);
        Ok((receipt, recorded))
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
