use crate::contracts::{DocumentError, DocumentFormat};
use crate::model::DocumentVersion;
use crate::native_storage::{BoundDocumentSourceConflict, DocumentFile, UnverifiedDocumentCommit};
#[cfg(windows)]
use crate::native_storage::AtomicSaveUnavailable;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

#[path = "pdf_file.rs"]
pub(crate) mod pdf_file;

#[cfg(all(windows, feature = "native-isolated-desktop-tests"))]
type SaveReadbackObserver = Box<dyn FnOnce(&Path)>;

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileError {
    Document(DocumentError),
    NoFileBinding,
    InvalidTarget,
    FormatMismatch,
    NotFound,
    TargetExists,
    ExternalChange,
    AtomicSaveUnavailable,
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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordChangeError {
    InvalidConfirmation,
    InvalidNewPassword,
    File(FileError),
}

#[cfg(windows)]
impl From<FileError> for PasswordChangeError {
    fn from(error: FileError) -> Self { Self::File(error) }
}

#[cfg(windows)]
impl ProtectedFileOpen {
    pub(crate) fn from_bound(source: FileBinding) -> Self { Self(source) }

    pub fn original_path(&self) -> &Path { self.0.path() }

    pub fn format(&self) -> DocumentFormat { self.0.format() }

    /// Pins the source and an unused same-format destination before plain-copy approval.
    pub fn prepare_unprotected_copy(self, destination: PathBuf) -> Result<PreparedUnprotectedCopy, FileError> {
        if path_format(&destination) != Some(self.0.format) {
            return Err(FileError::FormatMismatch);
        }
        Ok(PreparedUnprotectedCopy { source: self.0, target: FileBinding::new_target(destination)? })
    }

    /// Authenticates the selected file without consuming the selection or registering a document.
    pub fn verify_current_password(&self, password: &[u8]) -> Result<(), FileError> {
        let bytes = self.0.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        rhwp_wrap::verify_password_protected_copy(&bytes, protected_copy_format(self.0.format), password)
            .map_err(|_| FileError::Document(DocumentError::ProtectedDocument))?;
        let _verified = self.0.hold_verified_source()?;
        Ok(())
    }

    /// Changes the password of this exact protected file without creating an editor document.
    pub fn change_password(
        &mut self, old_password: &[u8], new_password: &[u8], confirmation: &[u8],
    ) -> Result<(), PasswordChangeError> {
        #[cfg(feature = "native-isolated-desktop-tests")]
        if let Some(observer) = NEXT_SAVE_READBACK.with_borrow_mut(Option::take) {
            let path = self.0.file.path.clone();
            return self.change_password_with(old_password, new_password, confirmation, |file, bytes| {
                file.write_with_before_readback(bytes, || observer(&path))
            });
        }
        self.change_password_with(old_password, new_password, confirmation, DocumentFile::write)
    }

    fn change_password_with(
        &mut self, old_password: &[u8], new_password: &[u8], confirmation: &[u8],
        write: impl FnOnce(&mut DocumentFile, &[u8]) -> std::io::Result<()>,
    ) -> Result<(), PasswordChangeError> {
        use rhwp_wrap::ChangeDocumentPasswordError;
        let source = &mut self.0;
        source.file.check_write_outcome().map_err(|error| map_file_error(&error, FileError::WriteFailed))?;
        if new_password != confirmation {
            return Err(PasswordChangeError::InvalidConfirmation);
        }
        let bytes = source.file.read_bound().map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        let encrypted = rhwp_wrap::change_document_password(
            &bytes, protected_copy_format(source.format), old_password, new_password,
        ).map_err(|error| match error {
            ChangeDocumentPasswordError::InvalidNewPassword => PasswordChangeError::InvalidNewPassword,
            ChangeDocumentPasswordError::AuthenticationFailed => FileError::Document(DocumentError::ProtectedDocument).into(),
            ChangeDocumentPasswordError::ContentLoss => FileError::Document(DocumentError::ContentLoss).into(),
            ChangeDocumentPasswordError::VerificationFailed => FileError::Document(DocumentError::EngineFailure).into(),
        })?;
        source.write_verified(&encrypted, write).map_err(Into::into)
    }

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

/// Exactly one new plain-copy destination. Callers must approve both displayed paths before publishing.
#[cfg(windows)]
pub struct PreparedUnprotectedCopy {
    source: FileBinding,
    target: FileBinding,
}

#[cfg(windows)]
impl PreparedUnprotectedCopy {
    pub fn source_path(&self) -> &Path { self.source.path() }

    pub fn destination_path(&self) -> &Path { self.target.path() }

    /// Authenticates the bound source and publishes a new plain file without replacing any target.
    pub fn publish_approved(mut self, password: &[u8]) -> Result<PathBuf, FileError> {
        use rhwp_wrap::UnprotectedCopyEncodingError;
        let encrypted = self.source.file.read_bound()
            .map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        let plaintext = zeroize::Zeroizing::new(rhwp_wrap::encode_unprotected_document_copy(
            &encrypted, protected_copy_format(self.source.format), password,
        ).map_err(|error| FileError::Document(match error {
            UnprotectedCopyEncodingError::AuthenticationFailed => DocumentError::ProtectedDocument,
            UnprotectedCopyEncodingError::ContentLoss => DocumentError::ContentLoss,
            UnprotectedCopyEncodingError::VerificationFailed => DocumentError::EngineFailure,
        }))?);
        let _source = self.source.hold_verified_source()?;
        self.target.write_verified(plaintext.as_slice(), DocumentFile::write).map_err(|error| match error {
            // A no-clobber target was absent when the approval was prepared.
            FileError::ExternalChange => FileError::TargetExists,
            error => error,
        })?;
        Ok(self.target.file.path)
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

    pub fn original_path(&self) -> &Path { self.source.path() }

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
        let bytes = self.reauthenticated_encrypted_bytes(password)?;
        let _verified = self.source.hold_verified_source()?;
        target.write_verified(&bytes, DocumentFile::write)?;
        Ok(target.file.path)
    }

    /// Explicitly saves the current revision to its already protected source.
    /// A failed post-publication readback requires reopening to establish a new binding.
    pub fn save_original(&mut self, revision: u64, password: &[u8]) -> Result<(), FileError> {
        self.save_original_with(revision, password, DocumentFile::write)
    }

    fn save_original_with(
        &mut self, revision: u64, password: &[u8],
        write: impl FnOnce(&mut DocumentFile, &[u8]) -> std::io::Result<()>,
    ) -> Result<(), FileError> {
        self.check_revision(revision)?;
        self.source.file.check_write_outcome()
            .map_err(|error| map_file_error(&error, FileError::WriteFailed))?;
        let bytes = self.reauthenticated_encrypted_bytes(password)?;
        // The writer checks the original baseline again before replacing it.
        // Holding a no-delete source handle here would block the replacement itself.
        self.source.write_verified(&bytes, write)
    }

    fn reauthenticated_encrypted_bytes(&self, password: &[u8]) -> Result<Vec<u8>, FileError> {
        let source_bytes = self.source.file.read_bound()
            .map_err(|error| map_file_error(&error, FileError::ReadFailed))?;
        rhwp_wrap::verify_password_protected_copy(&source_bytes, protected_copy_format(self.source.format), password)
            .map_err(|_| FileError::Document(DocumentError::ProtectedDocument))?;
        self.document.encode_encrypted(password)
            .map_err(|error| FileError::Document(match error {
                rhwp_wrap::EncodeDocumentError::ContentLoss => DocumentError::ContentLoss,
                rhwp_wrap::EncodeDocumentError::SerializationFailed => DocumentError::EngineFailure,
            }))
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

    fn write_verified(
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

#[cfg(all(test, windows))]
mod password_change_tests {
    use super::*;
    use crate::{DraftRecovery, DraftSnapshot, Paragraph, PreparedFileOpen, ReplaceText, TextRange};
    use std::{collections::BTreeMap, fs, os::windows::fs::OpenOptionsExt};
    use zeroize::Zeroizing;

    fn both_formats(test: impl Fn(DocumentFormat, &str)) {
        test(DocumentFormat::Hwp, "hwp");
        test(DocumentFormat::Hwpx, "hwpx");
    }

    fn selected(editor: &crate::Jueony, path: &Path) -> ProtectedFileOpen {
        let PreparedFileOpen::Protected(file) = editor.prepare_file_open(path.to_owned()).unwrap()
            else { panic!("expected protected source") };
        file
    }

    #[test]
    fn unprotected_copy_leaves_source_target_conflicts_and_recovery_unchanged() {
        both_formats(|format, extension| {
            let directory = tempfile::tempdir().unwrap();
            let path = |stem: &str| directory.path().join(format!("{stem}.{extension}"));
            let plain = path("ordinary");
            let source = path("protected");
            let target = path("unprotected-copy");
            let rejected = path("rejected");
            let taken = path("taken");
            let moved = path("moved");
            let recovery_path = directory.path().join("recovery");
            fs::create_dir(&recovery_path).unwrap();
            let password = Zeroizing::new([b'a'; 16]);
            let wrong = Zeroizing::new([b'b'; 16]);
            let mut editor = crate::open();
            let blank = editor.create_document().unwrap();
            editor.save_new_file(blank, plain.clone()).unwrap();
            let ordinary = fs::read(&plain).unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let edited = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "합성 별도 사본",
            }).unwrap();
            let recovery = DraftRecovery::open(&recovery_path).unwrap();
            let id = recovery.publish(None, &DraftSnapshot::capture(&editor, edited, format).unwrap()).unwrap();
            let snapshot_bytes = || fs::read_dir(&recovery_path).unwrap().map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            }).collect::<BTreeMap<_, _>>();
            let before_drafts = snapshot_bytes();
            editor.export_password_protected_copy(edited, source.clone(), format, &*password, &*password).unwrap();
            let original = fs::read(&source).unwrap();

            let prepare = |path| selected(&editor, &source).prepare_unprotected_copy(path);
            assert!(matches!(prepare(source.clone()), Err(FileError::TargetExists)));
            assert!(matches!(prepare(plain.clone()), Err(FileError::TargetExists)));
            drop(prepare(rejected.clone()).unwrap());
            assert_eq!(prepare(rejected.clone()).unwrap().publish_approved(&*wrong),
                Err(FileError::Document(DocumentError::ProtectedDocument)));
            assert!(!rejected.exists());
            let pending = prepare(taken.clone()).unwrap();
            fs::write(&taken, b"late target").unwrap();
            assert_eq!(pending.publish_approved(&*password), Err(FileError::TargetExists));
            assert_eq!(fs::read(&taken).unwrap(), b"late target");

            let pending = prepare(rejected.clone()).unwrap();
            fs::rename(&source, &moved).unwrap();
            fs::write(&source, &original).unwrap();
            assert_eq!(pending.publish_approved(&*password), Err(FileError::ExternalChange));
            assert!(!rejected.exists());

            let approved = prepare(target.clone()).unwrap();
            assert_eq!(approved.source_path(), source);
            assert_eq!(approved.destination_path(), target);
            assert_eq!(approved.publish_approved(&*password).unwrap(), target);
            let mut reopened = crate::open();
            let version = reopened.open_file(target).unwrap();
            assert_eq!(reopened.paragraph(version, paragraph).unwrap(), "합성 별도 사본");
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(fs::read(&moved).unwrap(), original);
            assert_eq!(fs::read(&plain).unwrap(), ordinary);
            assert_eq!(recovery.drafts().unwrap(), vec![id]);
            assert_eq!(snapshot_bytes(), before_drafts);
            assert_eq!(editor.paragraph(edited, paragraph).unwrap(), "합성 별도 사본");
        });
    }

    #[test]
    fn password_change_preserves_other_file_and_recovery_in_both_formats() {
        both_formats(|format, extension| {
            let directory = tempfile::tempdir().unwrap();
            let plain = directory.path().join(format!("other.{extension}"));
            let source = directory.path().join(format!("source.{extension}"));
            let recovery = directory.path().join("recovery");
            fs::create_dir(&recovery).unwrap();
            let mut editor = crate::open();
            let version = editor.create_document().unwrap();
            editor.save_new_file(version, plain.clone()).unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let edited = editor.replace_text(ReplaceText {
                version, range: TextRange { paragraph, bytes: 0..0 }, replacement: "보존할 본문 𐐷",
            }).unwrap();
            let drafts = DraftRecovery::open(&recovery).unwrap();
            let id = drafts.publish(None, &DraftSnapshot::capture(&editor, edited, format).unwrap()).unwrap();
            let recovery_bytes = || fs::read_dir(&recovery).unwrap().map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            }).collect::<BTreeMap<_, _>>();
            let saved_recovery = recovery_bytes();
            let original_plain = fs::read(&plain).unwrap();
            let old = Zeroizing::new([b'a'; 16]);
            let new = Zeroizing::new([b'b'; 16]);
            editor.export_password_protected_copy(edited, source.clone(), format, &*old, &*old).unwrap();
            let original_cipher = fs::read(&source).unwrap();
            let mut file = selected(&editor, &source);
            assert_eq!(file.change_password(&*old, &*new, &*old), Err(PasswordChangeError::InvalidConfirmation));
            assert_eq!(file.change_password(&*old, &*old, &*old), Err(PasswordChangeError::InvalidNewPassword));
            assert_eq!(file.change_password(&*new, &*old, &*old), Err(PasswordChangeError::File(FileError::Document(DocumentError::ProtectedDocument))));
            assert_eq!(fs::read(&source).unwrap(), original_cipher);
            file.change_password(&*old, &*new, &*new).unwrap();
            let bytes = fs::read(&source).unwrap();
            let wire = protected_copy_format(format);
            assert!(matches!(rhwp_wrap::open_document(&bytes), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
            assert!(rhwp_wrap::verify_password_protected_copy(&bytes, wire, &*old).is_err());
            let page = rhwp_wrap::password_protected_first_page(&bytes, wire, &*new).unwrap();
            assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), "보존할 본문 𐐷");
            assert_eq!(fs::read(&plain).unwrap(), original_plain);
            assert_eq!(drafts.drafts().unwrap(), vec![id]);
            assert_eq!(recovery_bytes(), saved_recovery);
            assert_eq!(editor.paragraph(edited, paragraph).unwrap(), "보존할 본문 𐐷");
        });
    }

    #[test]
    fn password_change_preserves_replaced_or_locked_source_and_latches_uncertain_result() {
        both_formats(|format, extension| {
            let directory = tempfile::tempdir().unwrap();
            let source = directory.path().join(format!("source.{extension}"));
            let moved = directory.path().join(format!("moved.{extension}"));
            let old = Zeroizing::new([b'a'; 16]);
            let new = Zeroizing::new([b'b'; 16]);
            let wire = protected_copy_format(format);
            let cipher = rhwp_wrap::new_document(rhwp_wrap::NewDocument::A4Portrait).unwrap()
                .encode_password_protected_copy(wire, &*old).unwrap();
            fs::write(&source, &cipher).unwrap();
            let editor = crate::open();
            let mut file = selected(&editor, &source);
            let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
            assert!(matches!(file.change_password(&*old, &*new, &*new),
                Err(PasswordChangeError::File(FileError::PermissionDenied | FileError::WriteFailed))));
            assert_eq!(fs::read(&source).unwrap(), cipher);
            assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
            drop(lock);
            fs::rename(&source, &moved).unwrap();
            fs::write(&source, &cipher).unwrap();
            assert_eq!(file.change_password(&*old, &*new, &*new), Err(PasswordChangeError::File(FileError::ExternalChange)));
            assert_eq!(fs::read(&source).unwrap(), cipher);
            assert_eq!(fs::read(&moved).unwrap(), cipher);

            let mut file = selected(&editor, &source);
            let mut readback_lock = None;
            assert_eq!(file.change_password_with(&*old, &*new, &*new, |binding, bytes| {
                binding.write_with_before_readback(bytes, || {
                    readback_lock = Some(fs::OpenOptions::new().write(true).share_mode(7).open(&source).unwrap());
                })
            }), Err(PasswordChangeError::File(FileError::OutcomeUnknown)));
            drop(readback_lock);
            let committed = fs::read(&source).unwrap();
            assert_eq!(file.change_password(&*old, &*new, &*old), Err(PasswordChangeError::File(FileError::OutcomeUnknown)));
            assert_eq!(fs::read(&source).unwrap(), committed);
            assert_eq!(fs::read(&moved).unwrap(), cipher);
            assert!(selected(&editor, &source).authenticate(&*old).is_err());
            assert_eq!(selected(&editor, &source).authenticate(&*new).unwrap().format(), format);
        });
    }
}

#[cfg(all(test, windows))]
#[test]
fn protected_original_save_preserves_or_reports_uncertain_commit_in_both_formats() {
    use std::{fs, os::windows::fs::OpenOptionsExt};

    let scratch = tempfile::tempdir().unwrap();
    let password = zeroize::Zeroizing::new([b'a'; 16]);
    let wrong = zeroize::Zeroizing::new([b'b'; 16]);
    let paragraph = crate::Paragraph { section: 0, index: 0 };
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let directory = scratch.path().join(extension);
        fs::create_dir(&directory).unwrap();
        let path = directory.join(format!("source.{extension}"));
        let moved = directory.join(format!("moved.{extension}"));
        let format = protected_copy_format(format);
        let original = rhwp_wrap::new_document(rhwp_wrap::NewDocument::A4Portrait).unwrap()
            .encode_password_protected_copy(format, &*password).unwrap();
        fs::write(&path, &original).unwrap();
        let reopen = || {
            let (binding, _) = FileBinding::open_existing(path.clone()).unwrap();
            ProtectedFileOpen::from_bound(binding).authenticate_for_copy(&*password).unwrap()
        };
        let assert_body = |expected: &str| {
            let bytes = fs::read(&path).unwrap();
            assert!(matches!(rhwp_wrap::open_document(&bytes), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
            assert!(rhwp_wrap::verify_password_protected_copy(&bytes, format, &*wrong).is_err());
            let page = rhwp_wrap::password_protected_first_page(&bytes, format, &*password).unwrap();
            assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), expected);
        };
        let mut session = reopen();
        let first = "첫 저장";
        let revision = session.replace_confirmed_body_range(
            0, crate::TextRange { paragraph, bytes: 0..0 }, "", first,
        ).unwrap();
        assert_eq!(session.save_original(0, &*password), Err(FileError::Document(DocumentError::StaleVersion)));
        assert_eq!(session.save_original(revision, &*wrong), Err(FileError::Document(DocumentError::ProtectedDocument)));
        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&path).unwrap();
        assert!(matches!(session.save_original(revision, &*password), Err(FileError::PermissionDenied | FileError::WriteFailed)));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        drop(lock);
        session.save_original(revision, &*password).unwrap();
        assert_body(first);

        let second = "둘째 저장";
        let revision = session.replace_confirmed_body_range(
            revision, crate::TextRange { paragraph, bytes: 0..first.len() }, first, second,
        ).unwrap();
        let mut writer_lock = None;
        assert_eq!(session.save_original_with(revision, &*password, |file, cipher| {
            file.write_with_before_readback(cipher, || {
                writer_lock = Some(fs::OpenOptions::new().write(true).share_mode(7).open(&path).unwrap());
            })
        }), Err(FileError::OutcomeUnknown));
        assert_eq!(session.revision(), revision);
        drop(writer_lock);
        assert_body(second);
        let published = fs::read(&path).unwrap();
        assert_eq!(session.save_original(revision - 1, &*password), Err(FileError::Document(DocumentError::StaleVersion)));
        for _ in 0..2 {
            assert_eq!(session.save_original_with(revision, &*password, |_, _| panic!("retry must not publish")),
                Err(FileError::OutcomeUnknown));
        }
        let copy = directory.join(format!("copy.{extension}"));
        assert_eq!(session.save_new_copy(revision, copy.clone(), &*password), Err(FileError::ExternalChange));
        assert!(!copy.exists());
        assert_eq!(fs::read(&path).unwrap(), published);

        let mut session = reopen();
        assert_eq!(session.save_new_copy(0, copy.clone(), &*password), Ok(copy.clone()));
        let copied = fs::read(&copy).unwrap();
        let page = rhwp_wrap::password_protected_first_page(&copied, format, &*password).unwrap();
        assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), second);
        assert_eq!(fs::read(&path).unwrap(), published);
        let third = "재열기 후 저장";
        let revision = session.replace_confirmed_body_range(
            0, crate::TextRange { paragraph, bytes: 0..second.len() }, second, third,
        ).unwrap();
        let old = fs::read(&path).unwrap();
        fs::rename(&path, &moved).unwrap();
        fs::write(&path, &old).unwrap();
        assert_eq!(session.save_original(revision, &*password), Err(FileError::ExternalChange));
        assert_eq!(fs::read(&path).unwrap(), old);
        assert_eq!(fs::read(&moved).unwrap(), old);
        let mut session = reopen();
        let revision = session.replace_confirmed_body_range(
            0, crate::TextRange { paragraph, bytes: 0..second.len() }, second, third,
        ).unwrap();
        session.save_original(revision, &*password).unwrap();
        assert_body(third);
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
