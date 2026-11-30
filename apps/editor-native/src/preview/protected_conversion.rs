//! R05: the open plain original becomes a password-protected original at the same path.
//!
//! The engine closes the plain document once the protected original is verified, so this view
//! must not keep showing it. A blank successor is created before the conversion and shown in its
//! place afterwards: the tab then holds nothing that could save or recover the plain content, and
//! a failed conversion leaves the plain document exactly as it was.
use super::Preview;
use jueony_editor_native::view_preferences::NewDocumentDefaults;
use jueony_editor_native::{
    DocumentVersion, FileError, ProtectedConversionError, RecoveryScopeKey, RecoveryScopePin,
};
use std::path::PathBuf;

/// What happened to the plain drafts of a converted original.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConvertedDrafts {
    /// Every plain draft was removed and the conversion was recorded as finished.
    Removed(usize),
    /// The cleanup stopped part way; the next start-up removes these and finishes the record.
    Remaining(usize),
}

/// A conversion that published and verified the protected original.
#[derive(Debug)]
pub(crate) struct ProtectedConversion {
    /// The original, now protected, to open again as a protected file.
    pub(crate) original: PathBuf,
    pub(crate) drafts: ConvertedDrafts,
}

impl Preview {
    /// The identity of the bound original of `version`, for pinning its recovery scope.
    pub(crate) fn recovery_scope_key(&self, version: DocumentVersion) -> Result<RecoveryScopeKey, FileError> {
        if self.version != version {
            return Err(FileError::ExternalChange);
        }
        self.editor.recovery_scope_key(version)
    }

    /// Converts the bound plain original of `version` to a protected original inside `scope`.
    /// On success this view shows a new, unchanged blank document made from `defaults`; on any
    /// refusal the plain document stays shown and open.
    pub(crate) fn convert_to_protected_original(
        &mut self, version: DocumentVersion, password: &[u8], confirmation: &[u8],
        scope: &mut RecoveryScopePin, defaults: NewDocumentDefaults,
    ) -> Result<ProtectedConversion, ProtectedConversionError> {
        if self.version != version {
            return Err(ProtectedConversionError::File(FileError::ExternalChange));
        }
        let refused = |error| ProtectedConversionError::File(FileError::Document(error));
        let blank = self.editor.create_document_with_defaults(defaults.paper, defaults.font_ids).map_err(refused)?;
        let page = match super::first_page(&self.editor, blank) {
            Ok(page) => page,
            Err(error) => {
                let _ = self.editor.close_document(blank);
                return Err(refused(error));
            }
        };
        let (receipt, drafts) = match self.editor.convert_to_protected_original(version, password, confirmation, scope) {
            Ok((receipt, removed)) => (receipt, ConvertedDrafts::Removed(removed)),
            Err(ProtectedConversionError::Unsettled { receipt, remaining }) => (receipt, ConvertedDrafts::Remaining(remaining)),
            Err(error) => {
                // The plain document is still open, even when the outcome is unknown.
                let _ = self.editor.close_document(blank);
                return Err(error);
            }
        };
        // The engine already closed the plain document; show the successor without closing it again.
        self.show_document(blank, page);
        self.saved_version = Some(blank);
        self.file = None;
        self.recovered_format = None;
        Ok(ProtectedConversion { original: receipt.path, drafts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{DraftRecovery, PreparedFileOpen, RecoveryScopePhase};

    #[test]
    fn a_converted_original_leaves_an_unchanged_blank_view_and_a_refusal_keeps_the_plain_view() {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("NativeRecovery");
        let workspace = root.join("workspace-1");
        std::fs::create_dir_all(&workspace).unwrap();
        let path = scratch.path().join("원본.hwpx");
        let mut preview = Preview::new().unwrap();
        preview.save_new_file(path.clone()).unwrap();
        let version = preview.version;
        let key = preview.recovery_scope_key(version).unwrap();
        let mut scope = RecoveryScopePin::pin(&root, &workspace, key).unwrap();
        let drafts = DraftRecovery::open(&workspace).unwrap();
        drafts.publish(None, &preview.recovery_snapshot(version).unwrap()).unwrap();
        let password = [b'k'; 12];

        // A refusal keeps the plain document shown and bound, and leaves no successor behind.
        let refused = preview.convert_to_protected_original(
            version, &password, b"other", &mut scope, NewDocumentDefaults::default(),
        ).unwrap_err();
        assert_eq!(refused, ProtectedConversionError::InvalidConfirmation);
        assert_eq!((preview.version, preview.file_path()), (version, Some(path.as_path())));
        assert!(!preview.has_unsaved_changes());
        assert_eq!(preview.convert_to_protected_original(
            DocumentVersion { revision: version.revision + 1, ..version }, &password, &password, &mut scope,
            NewDocumentDefaults::default(),
        ).unwrap_err(), ProtectedConversionError::File(FileError::ExternalChange));

        let converted = preview.convert_to_protected_original(
            version, &password, &password, &mut scope, NewDocumentDefaults::default(),
        ).unwrap();
        assert_eq!((converted.original.as_path(), converted.drafts), (path.as_path(), ConvertedDrafts::Removed(1)));
        assert_ne!(preview.version.document, version.document);
        assert!(preview.file_path().is_none() && !preview.has_unsaved_changes() && preview.page().is_some());
        assert!(drafts.drafts().unwrap().is_empty());
        assert_eq!(scope.phase(), RecoveryScopePhase::Protected);
        assert!(matches!(preview.prepare_file_open(path), Ok(PreparedFileOpen::Protected(_))));
    }
}
