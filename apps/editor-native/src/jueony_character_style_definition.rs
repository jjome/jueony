//! N012: public editor API for a named character style's stored link.

use super::Jueony;
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Jueony {
    /// Reads whether a named character style owns its stored shape and which
    /// body and table-cell text currently stores it.
    pub fn character_style_link(
        &self, version: DocumentVersion, style: u8,
    ) -> Result<rhwp_wrap::CharacterStyleLink, DocumentError> {
        self.host.character_style_link(version, style)
    }

    /// Gives a character style its own shape record so later applications are
    /// linked to it alone. `definition` is the value read by
    /// `character_style_link` for this revision.
    pub fn dedicate_character_style_shape(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        self.host.dedicate_character_style_shape(version, style, definition)
    }

    /// Changes an owned character style definition and moves its linked text
    /// to it as one undoable edit. Shared or externally referenced shapes are
    /// refused without a change.
    pub fn set_character_style_definition(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
        change: rhwp_wrap::CharacterStyleDefinitionChange,
    ) -> Result<(DocumentVersion, rhwp_wrap::CharacterStyleDefinitionEdit), DocumentError> {
        self.host.set_character_style_definition(version, style, definition, change)
    }
}
