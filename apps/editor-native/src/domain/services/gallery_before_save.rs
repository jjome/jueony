//! N013: undoable import of institution styles into a document created in memory.

use super::{Editing, EngineDocument};
use crate::adapters::RhwpWrap;
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Editing<RhwpWrap> {
    /// Imports a checked package into a never-saved document as one undoable edit.
    /// The wrapper proves it on an HWP and an HWPX copy of this revision.
    #[cfg(windows)]
    pub(crate) fn import_portable_styles_before_first_save(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion,
        styles: &crate::model::PortableStyles,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |_, document| RhwpWrap::import_portable_styles_before_first_save(document, styles))
    }
}
