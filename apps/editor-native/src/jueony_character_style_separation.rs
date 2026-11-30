//! N012: public editor API for separating a named character style from a
//! record it shares.

use super::super::Jueony;
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Jueony {
    /// Gives a character style that shares its record with other styles a
    /// record of its own and moves the `picked` ranges to it, as one undoable
    /// edit. `picked` holds indexes into the `listed` linked ranges that
    /// `character_style_link` returned with `definition` for this revision.
    /// The other ranges keep the shared record and their look. Master page
    /// ranges cannot be picked.
    pub fn separate_character_style_ranges(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32], listed: usize, picked: &[usize],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        self.host.separate_character_style_ranges(version, style, definition, listed, picked)
    }

    /// Moves all of a character style's text to a record of its own when
    /// numbering heads or bullets draw with the same record, as one undoable
    /// edit. The numbering and bullet definitions keep the previous record, so
    /// a later definition edit does not change them.
    pub fn separate_character_style_from_resources(
        &mut self, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        self.host.separate_character_style_from_resources(version, style, definition)
    }
}
