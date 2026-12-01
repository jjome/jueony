//! N012: undoable separation of a named character style from a record it
//! shares with other styles or with numbering heads and bullets.
//!
//! The wrapper copies the record and moves the text the separation names in
//! the same edit. This module binds that edit to the revision and history.

use super::super::{Editing, EngineDocument};
use crate::adapters::{edit_error, RhwpWrap};
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Editing<RhwpWrap> {
    /// Gives a style shared with other styles its own record and moves the
    /// picked linked ranges to it as one undoable edit.
    pub(crate) fn separate_character_style_ranges(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, style: u8, definition: [u8; 32],
        listed: usize, picked: &[usize],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |_, document| {
            document.separate_character_style_ranges(style, definition, listed, picked).map_err(edit_error)
        })
    }

    /// Moves all of a style's text to its own record, leaving numbering heads
    /// and bullets on the previous one, as one undoable edit.
    pub(crate) fn separate_character_style_from_resources(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |_, document| {
            document.separate_character_style_from_resources(style, definition).map_err(edit_error)
        })
    }
}
