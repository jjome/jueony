//! Document protection on the editor facade. See `host_security.rs` for the rules.
use super::Jueony;
use crate::contracts::{DocumentError, DocumentFormat, FileError, SaveReceipt};
use crate::document_security::{DistributionLimits, DocumentProtection, DocumentScript, PrivateDetail, PrivateField};
use crate::model::DocumentVersion;
use std::path::PathBuf;
use zeroize::Zeroizing;

impl Jueony {
    /// How `version` is protected.
    pub fn document_protection(&self, version: DocumentVersion) -> DocumentProtection {
        self.host.document_protection(version)
    }

    /// Opens the selected protected file for editing under `password`; its saves keep it.
    pub fn attach_protected_file(
        &mut self, selected: crate::ProtectedFileOpen, password: &[u8],
    ) -> Result<DocumentVersion, FileError> {
        self.host.attach_protected_file(selected, password)
    }

    pub fn open_protected_draft(
        &mut self, bytes: &[u8], format: DocumentFormat, password: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.open_protected_draft(bytes, format, password)
    }

    pub fn check_open_password(&self, version: DocumentVersion, password: &[u8]) -> bool {
        self.host.check_open_password(version, password)
    }

    pub fn write_password_record(&self, version: DocumentVersion) -> Option<String> {
        self.host.write_password_record(version)
    }

    pub fn unlock_writing(&mut self, version: DocumentVersion, record: &str) -> Result<(), DocumentError> {
        self.host.unlock_writing(version, record)
    }

    /// None leaves a password as it is, Some(None) removes it. The next save applies the change.
    pub fn set_document_passwords(
        &mut self, version: DocumentVersion, open: Option<Option<Zeroizing<Vec<u8>>>>, write: Option<Option<String>>,
    ) -> Result<(), DocumentError> {
        self.host.set_document_passwords(version, open, write)
    }

    /// Bytes for a recovery draft, encrypted when the document has a password.
    pub fn encode_draft(&self, version: DocumentVersion, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.host.encode_draft(version, format)
    }

    /// As [`Self::encode_draft`] with what is being typed on an editing screen or in a memo box put in.
    pub fn encode_typed_draft(&self, version: DocumentVersion, format: DocumentFormat, typed: &[crate::TypedStory]) -> Result<Vec<u8>, DocumentError> {
        self.host.encode_typed_draft(version, format, typed)
    }

    /// The 열기 암호 of `version`, to put a document made from it under too.
    pub fn password_for_copy(&self, version: DocumentVersion) -> Option<crate::CopyPassword> {
        self.host.password_for_copy(version)
    }

    pub fn protect_copy(&mut self, version: DocumentVersion, password: &crate::CopyPassword) -> Result<(), DocumentError> {
        self.host.protect_copy(version, password)
    }

    /// Bytes for another file of the same document, under the same password.
    pub fn encode_companion(&self, version: DocumentVersion, format: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
        self.host.encode_companion(version, format)
    }

    pub fn export_distribution_copy(
        &self, version: DocumentVersion, path: PathBuf, password: &str, limits: DistributionLimits,
    ) -> Result<SaveReceipt, FileError> {
        self.host.export_distribution_copy(version, path, password, limits)
    }

    pub fn change_distribution_password(
        &mut self, version: DocumentVersion, current: &str, new: &str, limits: DistributionLimits,
    ) -> Result<SaveReceipt, FileError> {
        self.host.change_distribution_password(version, current, new, limits)
    }

    /// The editable document a 배포용 문서 becomes with its password; `version` is closed.
    pub fn release_distribution(&mut self, version: DocumentVersion, password: &str) -> Result<DocumentVersion, FileError> {
        self.host.release_distribution(version, password)
    }

    pub fn copy_allowed(&self, version: DocumentVersion) -> bool {
        self.host.copy_allowed(version)
    }

    pub fn print_allowed(&self, version: DocumentVersion) -> bool {
        self.host.print_allowed(version)
    }

    /// The parts of the characters `bytes` at `place` that [`Self::protect_private`] takes: what
    /// stands between objects, field edges and tabs, without what is protected already.
    pub fn protectable_text(
        &self, version: DocumentVersion, place: &crate::story_edits::StoryAddress, bytes: &std::ops::Range<usize>,
    ) -> Result<Vec<std::ops::Range<usize>>, DocumentError> {
        self.host.protectable_text(version, place, bytes)
    }

    /// The protected personal details of the document, in order.
    pub fn private_fields(&self, version: DocumentVersion) -> Result<Vec<PrivateField>, DocumentError> {
        self.host.private_fields(version)
    }

    /// Puts the details behind their masks as one undoable edit.
    pub fn protect_private(&mut self, version: DocumentVersion, details: &[PrivateDetail]) -> Result<DocumentVersion, DocumentError> {
        self.host.protect_private(version, details)
    }

    /// Puts the originals back as one undoable edit: one entry per detail, None keeps it protected.
    pub fn release_private(&mut self, version: DocumentVersion, originals: &[Option<String>]) -> Result<DocumentVersion, DocumentError> {
        self.host.release_private(version, originals)
    }

    /// Replaces the encrypted originals as one undoable edit, as after a password change.
    pub fn reseal_private(&mut self, version: DocumentVersion, sealed: &[Option<String>]) -> Result<DocumentVersion, DocumentError> {
        self.host.reseal_private(version, sealed)
    }

    /// The scripts the document carries, as text. Nothing runs them by itself.
    pub fn document_scripts(&self, version: DocumentVersion) -> Result<Vec<DocumentScript>, DocumentError> {
        self.host.document_scripts(version)
    }
}
