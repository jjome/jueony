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
//! Separate copies that keep every binding as it was (style copies, the password-protected copy,
//! the bound HWP SUM copy and the blank story review copy) use `save_copy`, which adds a stage that
//! holds the original between encoding and publication. A workspace history restore publishes the
//! selected snapshot through `save_to_binding` before the document is rebound to it.
//!
//! A failure names the stage it stopped at. An encoding or disk refusal leaves the current file
//! and its binding exactly as they were. An unverified publication may have replaced the file,
//! so the file port refuses later writes to that binding until the file is opened again.

use super::Host;
use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat, FileError, SaveReceipt};
use crate::file_storage::FileBinding;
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

/// Publishes a separate new file and leaves the binding of every open document as it was.
///
/// The stages run in this order: prepare a target that must not exist (Disk), check that it has
/// the format the copy requires (Encode), encode (Encode), take the hold on the original the copy
/// derives from (Disk), publish with readback (Disk or Readback). The hold stays until the
/// publication finished, so a copy of an original that changed in the meantime is never written.
/// A hold the caller already took before its own checks is passed in and kept the same way.
pub(crate) fn save_copy<R>(
    path: PathBuf, version: DocumentVersion, required: Option<DocumentFormat>,
    encode: impl FnOnce(DocumentFormat) -> Result<(Vec<u8>, R), DocumentError>,
    hold_source: impl FnOnce() -> Result<Option<std::fs::File>, FileError>,
) -> Result<(SaveReceipt, R), FileError> {
    let mut target = FileBinding::new_target(path)?;
    if required.is_some_and(|format| format != target.format()) {
        return Err(FileError::FormatMismatch);
    }
    let (bytes, result) = encode(target.format()).map_err(FileError::Document)?;
    let _source = hold_source()?;
    let receipt = target.save(version, &bytes)?;
    Ok((receipt, result))
}

impl Host {
    /// Saves the exact revision to its bound file in the save order of this module.
    pub(crate) fn save_bound_in_order<R>(
        &mut self, version: DocumentVersion,
        follow_up: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>, Option<[u8; 32]>) -> R,
    ) -> Result<(SaveReceipt, R), FileError> {
        self.sync_write_record(version);
        let document = self.documents.get(&version.document)
            .ok_or(FileError::Document(DocumentError::DocumentNotFound))?;
        if document.version() != version {
            return Err(FileError::Document(DocumentError::StaleVersion));
        }
        let file = self.files.get_mut(&version.document).ok_or(FileError::NoFileBinding)?;
        let editing = &self.editing;
        let security = self.security.get(&version.document);
        save_to_binding(file, version, |format| super::security::encode_secured(editing, document, format, security), follow_up)
    }

    /// What encodes the exact revision for its bound file on another thread (백그라운드 저장); None
    /// for a document whose password or limits only this thread applies.
    pub(crate) fn bound_encode_job(&mut self, version: DocumentVersion) -> Option<crate::PagesJob> {
        self.sync_write_record(version);
        let protection = self.document_protection(version);
        if protection.open_password || protection.write_password || protection.write_locked || protection.distribution.is_some() {
            return None;
        }
        let format = self.files.get(&version.document)?.format();
        let document = self.current_document(version).ok()?;
        if document.content_read_only() {
            return None;
        }
        self.engine().encode_job(document.engine_document(), format)
    }

    /// Publishes what `bound_encode_job` made of `version`, which may be older than the document is
    /// now, through the same verified stages as any save.
    pub(crate) fn save_encoded(&mut self, version: DocumentVersion, bytes: Vec<u8>) -> Result<SaveReceipt, FileError> {
        if !self.documents.contains_key(&version.document) {
            return Err(FileError::Document(DocumentError::DocumentNotFound));
        }
        let file = self.files.get_mut(&version.document).ok_or(FileError::NoFileBinding)?;
        save_to_binding(file, version, |_| Ok(bytes), |_, _, _, _| ()).map(|(receipt, ())| receipt)
    }

    /// Saves the exact revision to a new file and binds the document to it only after the
    /// publication was verified. A sealed read-only document is refused before any file work.
    pub(crate) fn save_new_in_order<R>(
        &mut self, version: DocumentVersion, path: PathBuf,
        follow_up: impl FnOnce(&SaveReceipt, &[u8], Option<[u8; 32]>) -> R,
    ) -> Result<(SaveReceipt, R), FileError> {
        self.sync_write_record(version);
        let document = self.current_document(version).map_err(FileError::Document)?;
        #[cfg(windows)]
        if document.content_read_only() {
            return Err(FileError::Document(DocumentError::ProtectedDocument));
        }
        let editing = &self.editing;
        let (binding, receipt, result) =
            save_to_new_file(path, version, |format| {
                super::security::encode_secured(editing, document, format, self.security.get(&version.document))
            }, follow_up)?;
        self.files.insert(version.document, binding);
        Ok((receipt, result))
    }
}

/// A workspace history restore whose target and selected bytes were checked and opened before
/// anything was written. Dropping it changes nothing.
#[cfg(windows)]
pub(crate) struct PreparedHistoryRestore {
    version: DocumentVersion,
    id: crate::model::DocumentId,
    restored: super::EngineDocument,
    bytes: Vec<u8>,
}

#[cfg(windows)]
impl Host {
    /// Checks that `bytes` may replace the bound original of `version` and opens them, without
    /// touching the file or the history. The caller records its checkpoint only after this, so a
    /// restore refused here (another profile's edit policy, the wrong format, bytes that do not
    /// open) leaves the history as it was.
    pub(crate) fn prepare_bound_history_restore(
        &self, version: DocumentVersion, profile: &std::path::Path, bytes: &[u8],
    ) -> Result<PreparedHistoryRestore, FileError> {
        let current = self.current_document(version).map_err(FileError::Document)?;
        if current.content_read_only() {
            return Err(FileError::Document(DocumentError::ProtectedDocument));
        }
        let policy = current.edit_policy.clone();
        if let Some((bound_profile, path)) = &policy {
            let matches_profile = bound_profile.as_ref().and_then(|directory| directory.canonicalize().ok())
                .is_some_and(|directory| directory == profile);
            if !matches_profile || path.as_path() != self.bound_save_path(version)? {
                return Err(FileError::Document(DocumentError::ProtectedDocument));
            }
        }
        self.files.get(&version.document).ok_or(FileError::NoFileBinding)?.validate_format(bytes)?;
        let id = super::allocate_document_id().map_err(FileError::Document)?;
        // The selected snapshot's bytes stand in for encoding: they must open as a document first.
        let mut restored = self.open_restored(version, id, bytes).map_err(FileError::Document)?;
        restored.edit_policy = policy;
        Ok(PreparedHistoryRestore { version, id, restored, bytes: bytes.to_vec() })
    }

    /// Publishes a prepared restore through `save_to_binding`, then rebinds the file to the
    /// restored session. A refused publication leaves the current session and its file as they were.
    pub(crate) fn commit_bound_history_restore(
        &mut self, prepared: PreparedHistoryRestore,
    ) -> Result<(SaveReceipt, Option<[u8; 32]>), FileError> {
        let PreparedHistoryRestore { version, id, restored, bytes } = prepared;
        self.current_document(version).map_err(FileError::Document)?;
        let file = self.files.get_mut(&version.document).ok_or(FileError::NoFileBinding)?;
        let (receipt, stamp) = save_to_binding(file, restored.version(), |_| Ok(bytes), |_, _, _, after| after)?;
        let file = self.files.remove(&version.document).expect("verified binding");
        self.documents.remove(&version.document);
        self.documents.insert(id, restored);
        self.files.insert(id, file);
        self.restore_security(version, id, &receipt);
        Ok((receipt, stamp))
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

    #[test]
    fn copy_saves_check_the_target_before_encoding_and_hold_the_source_until_publication() {
        use std::cell::RefCell;
        let scratch = tempfile::tempdir().unwrap();
        let version = DocumentVersion { document: crate::model::DocumentId(9), revision: 0 };
        for (format, extension, bytes) in [
            (DocumentFormat::Hwp, "hwp", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1 copy".as_slice()),
            (DocumentFormat::Hwpx, "hwpx", b"PK\x03\x04 copy".as_slice()),
        ] {
            let path = |stem: &str| scratch.path().join(format!("{stem}.{extension}"));
            let other = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            let never = |_: DocumentFormat| -> Result<(Vec<u8>, ()), DocumentError> { panic!("encoded for a refused target") };

            // A target of the wrong format is refused at the encode stage before encoding.
            let wrong = save_copy(path("wrong"), version, Some(other), never, || Ok(None)).map(drop);
            assert_eq!(wrong, Err(FileError::FormatMismatch));
            assert_eq!(FileError::FormatMismatch.save_stage(), SaveStage::Encode);
            assert!(!path("wrong").exists());

            // An existing target is refused at the disk stage and keeps its bytes.
            fs::write(path("taken"), b"existing").unwrap();
            assert_eq!(save_copy(path("taken"), version, None, never, || Ok(None)).map(drop), Err(FileError::TargetExists));
            assert_eq!(fs::read(path("taken")).unwrap(), b"existing");

            // A refused encoding writes nothing.
            let refused = save_copy(path("loss"), version, Some(format),
                |_| -> Result<(Vec<u8>, ()), DocumentError> { Err(DocumentError::ContentLoss) }, || Ok(None));
            assert_eq!(refused.map(drop), Err(FileError::Document(DocumentError::ContentLoss)));
            assert!(!path("loss").exists());

            // A changed original refuses the publication after encoding and before any write.
            let order = RefCell::new(Vec::new());
            let changed = save_copy(path("changed"), version, Some(format), |_| {
                order.borrow_mut().push("encode");
                Ok((bytes.to_vec(), ()))
            }, || { order.borrow_mut().push("hold"); Err(FileError::ExternalChange) });
            assert_eq!(changed.map(drop), Err(FileError::ExternalChange));
            assert_eq!(*order.borrow(), ["encode", "hold"]);
            assert!(!path("changed").exists());

            // A verified copy returns the encoder's result and publishes exactly its bytes.
            let held = fs::File::create(path("original")).unwrap();
            let (receipt, value) = save_copy(path("copy"), version, Some(format), |encoded| {
                assert_eq!(encoded, format);
                Ok((bytes.to_vec(), 7_u8))
            }, || Ok(Some(held))).unwrap();
            assert_eq!((receipt.path, receipt.format, value), (path("copy"), format, 7));
            assert_eq!(fs::read(path("copy")).unwrap(), bytes);
        }
    }
}
