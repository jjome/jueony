//! R05: the save use case of an open document.
//!
//! Every save of an open document runs the same three stages in this order:
//!
//! 1. Encode: the engine adapter turns the exact revision into bytes of the target file's format.
//! 2. Publish: the Windows file adapter writes a temporary file, flushes it, checks the bound
//!    original, creates or replaces the target and reads the published bytes back.
//! 3. Follow-up: the caller receives the receipt and the verified bytes, for example to record
//!    workspace history. It never runs for a save that was not verified.
//!
//! A failure names the stage it stopped at. An encoding or disk refusal leaves the current file
//! and its binding exactly as they were. An unverified publication may have replaced the file,
//! so the file port refuses later writes to that binding until the file is opened again.

use super::Host;
use crate::contracts::{DocumentError, DocumentFormat};
use crate::file_storage::{FileBinding, FileError, SaveReceipt};
use crate::model::DocumentVersion;
use std::path::PathBuf;

/// The stage at which a save of an open document stopped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveStage {
    /// The revision was stale or missing, the format cannot hold the content, or the encoded
    /// bytes were not of the target format. Nothing was written.
    Encode,
    /// The file port refused before publishing: no binding, an invalid or existing target, a
    /// changed or missing original, a lock, a permission or a disk failure. Nothing was replaced.
    Disk,
    /// The bytes may have been published but reading them back did not verify them.
    Readback,
}

impl SaveStage {
    /// Whether the current file and its binding are exactly as they were before the save.
    pub fn current_file_unchanged(self) -> bool {
        self != Self::Readback
    }
}

impl FileError {
    /// The stage a failed save of an open document stopped at.
    pub fn save_stage(self) -> SaveStage {
        match self {
            FileError::Document(_) | FileError::FormatMismatch => SaveStage::Encode,
            FileError::OutcomeUnknown => SaveStage::Readback,
            FileError::NoFileBinding | FileError::InvalidTarget | FileError::NotFound | FileError::TargetExists
            | FileError::ExternalChange | FileError::AtomicSaveUnavailable | FileError::PermissionDenied
            | FileError::ReadFailed | FileError::WriteFailed => SaveStage::Disk,
        }
    }
}

/// The identity stamp of the bound file, used by workspace history.
fn stamp(file: &FileBinding) -> Option<[u8; 32]> {
    #[cfg(windows)]
    {
        file.history_stamp()
    }
    #[cfg(not(windows))]
    {
        let _ = file;
        None
    }
}

/// Encodes in the bound file's format, publishes through the verified file port, then runs the
/// follow-up with the stamps of the file before and after. The binding is kept on every failure.
pub(crate) fn save_to_binding<R>(
    file: &mut FileBinding, version: DocumentVersion,
    encode: impl FnOnce(DocumentFormat) -> Result<Vec<u8>, DocumentError>,
    follow_up: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>, Option<[u8; 32]>) -> R,
) -> Result<(SaveReceipt, R), FileError> {
    let bytes = encode(file.format()).map_err(FileError::Document)?;
    let before = stamp(file);
    let receipt = file.save(version, &bytes)?;
    let result = follow_up(&receipt, &bytes, before, stamp(file));
    Ok((receipt, result))
}

/// Prepares a target that must not exist yet, encodes in its format, publishes through the
/// verified file port and runs the follow-up. The new binding is returned only after that.
pub(crate) fn save_to_new_file<R>(
    path: PathBuf, version: DocumentVersion,
    encode: impl FnOnce(DocumentFormat) -> Result<Vec<u8>, DocumentError>,
    follow_up: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>) -> R,
) -> Result<(FileBinding, SaveReceipt, R), FileError> {
    let mut target = FileBinding::new_target(path)?;
    let bytes = encode(target.format()).map_err(FileError::Document)?;
    let receipt = target.save(version, &bytes)?;
    let result = follow_up(&receipt, &bytes, stamp(&target));
    Ok((target, receipt, result))
}

impl Host {
    /// Saves the exact revision to its bound file in the save order of this module.
    pub(crate) fn save_bound_in_order<R>(
        &mut self, version: DocumentVersion,
        follow_up: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>, Option<[u8; 32]>) -> R,
    ) -> Result<(SaveReceipt, R), FileError> {
        let document = self.documents.get(&version.document)
            .ok_or(FileError::Document(DocumentError::DocumentNotFound))?;
        if document.version() != version {
            return Err(FileError::Document(DocumentError::StaleVersion));
        }
        let file = self.files.get_mut(&version.document).ok_or(FileError::NoFileBinding)?;
        let editing = &self.editing;
        save_to_binding(file, version, |format| editing.encode(document, format), follow_up)
    }

    /// Saves the exact revision to a new file and binds the document to it only after the
    /// publication was verified. A sealed read-only document is refused before any file work.
    pub(crate) fn save_new_in_order<R>(
        &mut self, version: DocumentVersion, path: PathBuf,
        follow_up: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>) -> R,
    ) -> Result<(SaveReceipt, R), FileError> {
        let document = self.current_document(version).map_err(FileError::Document)?;
        #[cfg(windows)]
        if document.content_read_only() {
            return Err(FileError::Document(DocumentError::ProtectedDocument));
        }
        let editing = &self.editing;
        let (binding, receipt, result) =
            save_to_new_file(path, version, |format| editing.encode(document, format), follow_up)?;
        self.files.insert(version.document, binding);
        Ok((receipt, result))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Paragraph, TextPosition};
    use std::fs;

    #[test]
    fn every_file_error_names_one_save_stage() {
        let encode = [FileError::Document(DocumentError::StaleVersion), FileError::Document(DocumentError::ContentLoss),
            FileError::FormatMismatch];
        let disk = [FileError::NoFileBinding, FileError::InvalidTarget, FileError::NotFound, FileError::TargetExists,
            FileError::ExternalChange, FileError::AtomicSaveUnavailable, FileError::PermissionDenied,
            FileError::ReadFailed, FileError::WriteFailed];
        assert!(encode.iter().all(|error| error.save_stage() == SaveStage::Encode));
        assert!(disk.iter().all(|error| error.save_stage() == SaveStage::Disk));
        assert_eq!(FileError::OutcomeUnknown.save_stage(), SaveStage::Readback);
        assert!(SaveStage::Encode.current_file_unchanged() && SaveStage::Disk.current_file_unchanged());
        assert!(!SaveStage::Readback.current_file_unchanged());
    }

    #[test]
    fn refused_saves_keep_the_current_file_and_skip_the_follow_up_in_both_formats() {
        let scratch = tempfile::tempdir().unwrap();
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        for extension in ["hwp", "hwpx"] {
            let path = scratch.path().join(format!("save-order.{extension}"));
            let mut host = Host::open();
            let blank = host.create_document().unwrap();
            let (receipt, stamp) = host.save_new_in_order(blank, path.clone(), |_, _, after| after).unwrap();
            assert_eq!(receipt.path, path);
            #[cfg(windows)]
            assert!(stamp.is_some());
            #[cfg(not(windows))]
            let _ = stamp;
            let saved = fs::read(&path).unwrap();

            // Encode stage: a stale revision writes nothing and keeps the binding.
            let edited = host.paste_body(blank, start, start, "저장 순서").unwrap().version;
            let stale = host.save_bound_in_order(blank, |_, _, _, _| -> () { panic!("stale save reached the follow-up") });
            assert_eq!(stale.map(drop).unwrap_err().save_stage(), SaveStage::Encode);
            assert_eq!(fs::read(&path).unwrap(), saved);

            // Disk stage: an existing target is refused before encoding and the old binding stays.
            let taken = host.save_new_in_order(edited, path.clone(), |_, _, _| -> () { panic!("existing target published") });
            assert_eq!(taken.map(drop), Err(FileError::TargetExists));
            assert_eq!(FileError::TargetExists.save_stage(), SaveStage::Disk);
            assert_eq!(fs::read(&path).unwrap(), saved);

            // Disk stage: a replaced original with the same bytes is not the bound file.
            let moved = scratch.path().join(format!("moved.{extension}"));
            fs::rename(&path, &moved).unwrap();
            fs::write(&path, &saved).unwrap();
            let replaced = host.save_bound_in_order(edited, |_, _, _, _| -> () { panic!("changed original reached the follow-up") });
            assert_eq!(replaced.map(drop), Err(FileError::ExternalChange));
            assert_eq!(fs::read(&path).unwrap(), saved);
            assert_eq!(fs::read(&moved).unwrap(), saved);

            // A verified save hands the follow-up exactly the published bytes and both stamps.
            let fresh = scratch.path().join(format!("fresh.{extension}"));
            host.save_new_in_order(edited, fresh.clone(), |_, _, _| ()).unwrap();
            let again = host.paste_body(edited, start, start, "다시 ").unwrap().version;
            let (receipt, (bytes, before, after)) = host.save_bound_in_order(again, |_, bytes, before, after| {
                (bytes.to_vec(), before, after)
            }).unwrap();
            assert_eq!(receipt.version, again);
            assert_eq!(fs::read(&fresh).unwrap(), bytes);
            #[cfg(windows)]
            assert!(before.is_some() && after.is_some());
            #[cfg(not(windows))]
            let _ = (before, after);
            assert_eq!(host.paragraph(again, start.paragraph).unwrap(), "다시 저장 순서");
        }
    }
}
