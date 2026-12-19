//! R05: saves a plain original as a password-protected original at the same path and removes its
//! plain drafts, inside a pinned recovery scope.
//!
//! The order decides what a failure or a crash leaves behind:
//!
//! 1. `begin_conversion` stops every writer of this original and records the conversion with the
//!    original's path, before anything is written.
//! 2. The survey requires every plain draft of this original to be in the pinned store and no draft
//!    of unknown origin anywhere. Otherwise the conversion is abandoned with nothing written.
//! 3. The protected bytes are encoded and their SHA-256 is recorded in the pin, then they go to the
//!    bound original through the save use case: verified publication, readback. The atomic
//!    replacement gives the published original a new file identity, so a restart recognises it
//!    by that digest. A refusal before publication abandons the conversion. An unverified
//!    publication keeps the record, so a restart decides from the bytes on disk.
//! 4. The plain document is closed, so it can be neither saved nor recovered again.
//! 5. The plain drafts are removed, and only then is the original recorded as protected. A draft
//!    that cannot be removed keeps the record in progress, so a restart removes it.
//!
//! Deleting drafts first would lose the last draft when publication fails; publishing first and
//! recording nothing would leave a protected original beside plain drafts after a crash.

use super::Host;
use super::save::{self, SaveStage};
use crate::contracts::{DocumentApprovals, DocumentError, FileError, SaveReceipt};
use crate::model::DocumentVersion;
use crate::recovery_scope::{RecoveryScopeError, RecoveryScopePin};
use sha2::{Digest, Sha256};

/// Why the original was not converted, or how far a conversion got.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProtectedConversionError {
    /// The password was empty or its confirmation differs. Nothing changed.
    InvalidConfirmation,
    /// The pin belongs to another original, or the recovery scope refused: another store, a newer
    /// generation, a conversion already running or done, or drafts that block it. Nothing was
    /// written and every draft is unchanged.
    Scope(RecoveryScopeError),
    /// Encoding or the disk refused before publication. The original, the open document, its
    /// binding and every draft are unchanged, and writers may publish again.
    File(FileError),
    /// The protected original may have replaced the plain one, but reading it back failed. The
    /// drafts and the conversion record stay, and writers stay refused, until a restart settles it.
    OutcomeUnknown,
    /// The protected original is verified and the plain document is closed, but the conversion
    /// record could not be completed. `remaining` plain drafts are still there; a restart removes
    /// them and completes the record.
    Unsettled { receipt: SaveReceipt, remaining: usize },
}

impl std::fmt::Display for ProtectedConversionError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfirmation => output.write_str("암호와 확인 암호가 같지 않거나 비어 있습니다."),
            Self::Scope(error) => std::fmt::Display::fmt(error, output),
            Self::File(_) => output.write_str("원본을 암호 원본으로 저장하지 못했습니다. 원본과 자동 복구본은 그대로입니다."),
            Self::OutcomeUnknown => output.write_str(
                "암호 원본 저장 결과를 확인하지 못했습니다. 다시 시작하면 원본을 확인해 자동 복구본을 정리합니다.",
            ),
            Self::Unsettled { .. } => output.write_str(
                "암호 원본으로 저장했지만 평문 자동 복구본 정리를 마치지 못했습니다. 다시 시작하면 마저 정리합니다.",
            ),
        }
    }
}

impl std::error::Error for ProtectedConversionError {}

impl Host {
    /// Converts the bound plain original of `version` to a password-protected original at the same
    /// path. Returns the receipt and how many plain drafts were removed.
    pub(crate) fn convert_to_protected_original(
        &mut self, version: DocumentVersion, password: &[u8], confirmation: &[u8], scope: &mut RecoveryScopePin,
    ) -> Result<(SaveReceipt, usize), ProtectedConversionError> {
        use ProtectedConversionError as Refused;
        if password.is_empty() || password != confirmation {
            return Err(Refused::InvalidConfirmation);
        }
        if self.current_document(version).map_err(|error| Refused::File(FileError::Document(error)))?.content_read_only() {
            return Err(Refused::File(FileError::Document(DocumentError::ProtectedDocument)));
        }
        if self.recovery_scope_key(version).map_err(Refused::File)? != scope.key() {
            return Err(Refused::Scope(RecoveryScopeError::Moved));
        }
        let original = self.bound_save_path(version).map_err(Refused::File)?.to_path_buf();

        scope.begin_conversion(&original).map_err(Refused::Scope)?;
        let plain = match scope.conversion_survey() {
            Ok(plain) => plain,
            Err(error) => {
                // Nothing was written; writers may publish again under the advanced generation.
                let _ = scope.abort_conversion();
                return Err(Refused::Scope(error));
            }
        };

        let document = self.documents.get(&version.document).expect("checked document");
        let file = self.files.get_mut(&version.document).expect("checked binding");
        let engine = self.editing.engine();
        let bytes = match engine.encode_password_protected_copy(document.engine_document(), file.format(), password) {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = scope.abort_conversion();
                return Err(Refused::File(FileError::Document(error)));
            }
        };
        // A restart finds the published original by these exact bytes, not by its file identity.
        if let Err(error) = scope.expect_published(Sha256::digest(&bytes).into()) {
            let _ = scope.abort_conversion();
            return Err(Refused::Scope(error));
        }
        let published = save::save_to_binding(file, version, |_| Ok(bytes), |_, _, _, _| ());
        let receipt = match published {
            Ok((receipt, ())) => receipt,
            Err(error) if error.save_stage() == SaveStage::Readback => return Err(Refused::OutcomeUnknown),
            Err(error) => {
                let _ = scope.abort_conversion();
                return Err(Refused::File(error));
            }
        };

        self.documents.remove(&version.document);
        self.files.remove(&version.document);
        self.security.remove(&version.document);

        let remaining = scope.discard_plain_drafts(&plain).unwrap_or(plain.len());
        if remaining != 0 || scope.finish_conversion().is_err() {
            return Err(Refused::Unsettled { receipt, remaining });
        }
        Ok((receipt, plain.len()))
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        DocumentError, DocumentFormat, DraftRecovery, DraftSnapshot, FileError, Paragraph, PreparedFileOpen,
        ProtectedConversionError, RecoveryScopeError, RecoveryScopePhase, RecoveryScopePin, ReplaceText, TextRange,
    };
    use std::{fs, os::windows::fs::OpenOptionsExt};

    #[test]
    fn a_plain_original_becomes_protected_only_after_every_check_and_loses_its_plain_drafts_in_both_formats() {
        let password = [b'p'; 16];
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, wire, extension) in [
            (DocumentFormat::Hwp, rhwp_wrap::DocumentFormat::Hwp, "hwp"),
            (DocumentFormat::Hwpx, rhwp_wrap::DocumentFormat::Hwpx, "hwpx"),
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("NativeRecovery");
            let workspace = root.join("workspace-3");
            fs::create_dir_all(&workspace).unwrap();
            let path = scratch.path().join(format!("원본.{extension}"));
            let mut editor = crate::open();
            let blank = editor.create_document().unwrap();
            editor.save_new_file(blank, path.clone()).unwrap();
            let edited = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "암호로 바꿀 본문",
            }).unwrap();
            let saved = fs::read(&path).unwrap();
            let key = editor.recovery_scope_key(edited).unwrap();
            let mut scope = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
            let drafts = DraftRecovery::open(&workspace).unwrap();
            let plain = DraftSnapshot::capture(&editor, edited, format).unwrap();
            assert_eq!(plain.source_scope(), Some(key));
            let plain_id = drafts.publish(None, &plain).unwrap();

            // Refusals that write nothing.
            assert_eq!(editor.convert_to_protected_original(edited, &password, b"other", &mut scope),
                Err(ProtectedConversionError::InvalidConfirmation));
            let mut other = RecoveryScopePin::pin(&root, &workspace, crate::RecoveryScopeKey([7; 32])).unwrap();
            assert_eq!(editor.convert_to_protected_original(edited, &password, &password, &mut other),
                Err(ProtectedConversionError::Scope(RecoveryScopeError::Moved)));
            let untitled = editor.create_document().unwrap();
            let unknown = drafts.publish(None, &DraftSnapshot::capture(&editor, untitled, format).unwrap()).unwrap();
            assert_eq!(editor.convert_to_protected_original(edited, &password, &password, &mut scope),
                Err(ProtectedConversionError::Scope(RecoveryScopeError::DraftsRemain(1))));
            assert_eq!(scope.phase(), RecoveryScopePhase::Open);
            assert!(drafts.discard(&unknown).unwrap());

            // A locked original refuses at the disk stage and the conversion is abandoned.
            let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&path).unwrap();
            assert!(matches!(editor.convert_to_protected_original(edited, &password, &password, &mut scope),
                Err(ProtectedConversionError::File(FileError::PermissionDenied | FileError::WriteFailed))));
            drop(lock);
            assert_eq!(scope.phase(), RecoveryScopePhase::Open);
            assert_eq!(fs::read(&path).unwrap(), saved);
            assert_eq!(drafts.drafts().unwrap(), vec![plain_id.clone()]);
            assert_eq!(editor.paragraph(edited, paragraph).unwrap(), "암호로 바꿀 본문");

            let (receipt, removed) = editor.convert_to_protected_original(edited, &password, &password, &mut scope).unwrap();
            assert_eq!((receipt.path.as_path(), receipt.format, removed), (path.as_path(), format, 1));
            assert_eq!(scope.phase(), RecoveryScopePhase::Protected);
            assert!(drafts.drafts().unwrap().is_empty());
            assert_eq!(editor.paragraph(edited, paragraph), Err(DocumentError::DocumentNotFound));

            let protected = fs::read(&path).unwrap();
            assert!(matches!(rhwp_wrap::open_document(&protected), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
            let page = rhwp_wrap::password_protected_first_page(&protected, wire, &password).unwrap();
            assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), "암호로 바꿀 본문");
            let PreparedFileOpen::Protected(selected) = editor.prepare_file_open(path.clone()).unwrap()
                else { panic!("the converted original must open as a protected file") };
            assert_eq!(selected.authenticate(&password).unwrap().page_count(), Ok(1));
            // Writers of this original stay refused after the conversion.
            let writer = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
            assert_eq!(writer.publish_if_current(|| ()), Err(RecoveryScopeError::Protected));
        }
    }

    /// The readback of the published protected original fails. The conversion keeps its record,
    /// every plain draft and the writers' refusal; the next start finds the original by the bytes
    /// it recorded, although the publication gave the file a new identity.
    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn r05_an_unverified_conversion_waits_for_a_restart_that_finds_the_published_original() {
        use std::{cell::RefCell, rc::Rc};
        let password = [b'p'; 16];
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path().join("NativeRecovery");
            let workspace = root.join("workspace-3");
            fs::create_dir_all(&workspace).unwrap();
            let path = scratch.path().join(format!("원본.{extension}"));
            let mut editor = crate::open();
            let blank = editor.create_document().unwrap();
            editor.save_new_file(blank, path.clone()).unwrap();
            let edited = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "확인하지 못한 전환",
            }).unwrap();
            let saved = fs::read(&path).unwrap();
            let key = editor.recovery_scope_key(edited).unwrap();
            let mut scope = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
            let drafts = DraftRecovery::open(&workspace).unwrap();
            let plain_id = drafts.publish(None, &DraftSnapshot::capture(&editor, edited, format).unwrap()).unwrap();

            // A writer holds the published original while it is read back, so the readback fails.
            let held = Rc::new(RefCell::new(None));
            let retained = Rc::clone(&held);
            crate::observe_next_save_readback(move |published| {
                *retained.borrow_mut() = Some(fs::OpenOptions::new().write(true).share_mode(7).open(published).unwrap());
            });
            assert_eq!(editor.convert_to_protected_original(edited, &password, &password, &mut scope),
                Err(ProtectedConversionError::OutcomeUnknown));
            assert!(held.borrow_mut().take().is_some(), "the readback was never contested");
            let published = fs::read(&path).unwrap();
            assert_ne!(published, saved);
            assert!(matches!(rhwp_wrap::open_document(&published), Err(rhwp_wrap::OpenDocumentError::ProtectedDocument)));
            assert_eq!(scope.phase(), RecoveryScopePhase::Converting);
            assert_eq!(drafts.drafts().unwrap(), vec![plain_id.clone()]);
            let writer = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
            assert_eq!(writer.publish_if_current(|| ()), Err(RecoveryScopeError::Converting));
            // While this process still runs the conversion, a start elsewhere leaves it alone.
            assert_eq!(crate::resume_protected_conversions(&root).unwrap(), Vec::new());

            // The process ends; the next start finds the published original by its recorded bytes.
            drop(scope);
            assert_eq!(crate::resume_protected_conversions(&root).unwrap(),
                vec![crate::ConversionResume::Finished { original: path.clone(), discarded: 1 }]);
            assert!(drafts.drafts().unwrap().is_empty());
            assert_eq!(RecoveryScopePin::pin(&root, &workspace, key).unwrap().phase(), RecoveryScopePhase::Protected);
            assert_eq!(fs::read(&path).unwrap(), published);
        }
    }
}
