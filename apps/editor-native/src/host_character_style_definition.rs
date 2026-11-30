//! N012: host binding for the stored link of a named character style.

use super::Host;
use crate::contracts::DocumentError;
#[cfg(windows)]
use crate::file_storage::{FileBinding, FileError};
use crate::model::DocumentVersion;

impl Host {
    pub(crate) fn character_style_link(
        &self, version: DocumentVersion, style: u8,
    ) -> Result<rhwp_wrap::CharacterStyleLink, DocumentError> {
        self.current_document(version)?.engine_document().character_style_link(style)
            .map_err(crate::adapters::edit_error)
    }

    pub(crate) fn dedicate_character_style_shape(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.dedicate_character_style_shape(document, version, style, definition)
    }

    pub(crate) fn set_character_style_definition(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
        change: rhwp_wrap::CharacterStyleDefinitionChange,
    ) -> Result<(DocumentVersion, rhwp_wrap::CharacterStyleDefinitionEdit), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_character_style_definition(document, version, style, definition, change)
    }

    /// Holds a bound file while the edit runs, like the style rename command.
    #[cfg(windows)]
    fn hold_bound_source(&self, version: DocumentVersion) -> Result<Option<std::fs::File>, DocumentError> {
        self.files.get(&version.document)
            .map(FileBinding::hold_verified_source).transpose().map_err(|error| match error {
                FileError::ExternalChange | FileError::NotFound => DocumentError::StaleVersion,
                FileError::PermissionDenied => DocumentError::ProtectedDocument,
                _ => DocumentError::EngineFailure,
            })
    }
}
