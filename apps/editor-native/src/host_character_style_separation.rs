//! N012: host binding for separating a character style from a shared record.

use super::super::Host;
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Host {
    pub(crate) fn separate_character_style_ranges(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32], listed: usize, picked: &[usize],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.separate_character_style_ranges(document, version, style, definition, listed, picked)
    }

    pub(crate) fn separate_character_style_from_resources(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.separate_character_style_from_resources(document, version, style, definition)
    }
}
