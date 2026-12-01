//! Results of the verified file port, shared by the editor's services and the Windows file adapter.
//!
//! These values hold no engine document and no file handle. The independent storage test crate
//! includes this file in its stand-in contracts, so it may only use `DocumentError`,
//! `DocumentFormat` and `DocumentVersion`.

use super::{DocumentError, DocumentFormat};
use crate::model::DocumentVersion;
use std::path::PathBuf;

/// Why a file port request did not complete. `OutcomeUnknown` alone means the target may
/// already hold the new bytes; every other value leaves the target as it was.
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

/// Identifies the revision, format, and destination of a successful file publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaveReceipt {
    pub version: DocumentVersion,
    pub format: DocumentFormat,
    pub path: PathBuf,
}

/// Identifies the revision and destination of a written PDF.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PdfReceipt {
    pub version: DocumentVersion,
    pub path: PathBuf,
}
