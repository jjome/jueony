//! N012: public editor API for a named character style's stored link.

use super::Jueony;
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Jueony {
    /// Reads whether a named character style owns its stored shape and which
    /// body and table-cell text currently stores it.
    pub fn character_style_link(
        &self, version: DocumentVersion, style: u8,
    ) -> Result<crate::CharacterStyleLink, DocumentError> {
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
        change: crate::CharacterStyleDefinitionChange,
    ) -> Result<(DocumentVersion, crate::CharacterStyleDefinitionEdit), DocumentError> {
        self.host.set_character_style_definition(version, style, definition, change)
    }

    /// Creates a character style from a uniformly formatted body selection on
    /// a character-shape record of its own, so its definition edits reach only
    /// its own text. With `link_selection` the selection receives the style in
    /// the same undo step.
    pub fn create_owned_body_character_style(
        &mut self, version: DocumentVersion, range: crate::TextRange, name: &str, link_selection: bool,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.create_owned_body_character_style(version, range, name, link_selection)
    }

    /// Imports a character style from another document onto a record of its own.
    pub fn import_owned_character_style(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.import_owned_character_style(version, source_bytes, style, name)
    }

    /// Imports a portable v1 character style file onto a record of its own.
    #[cfg(windows)]
    pub fn import_owned_portable_character_style(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.import_owned_portable_character_style(version, source)
    }

    /// N011: imports an outline paragraph style from another document as one
    /// undoable edit. When the two section outline definitions differ, the
    /// source definition moves into this document's single section. Refused
    /// while any paragraph here uses an outline shape.
    pub fn import_outline_paragraph_style_with_definition(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.import_outline_paragraph_style_with_definition(version, source_bytes, style, name)
    }

    /// N011: like `import_outline_paragraph_style_with_definition` for
    /// documents with several sections. The user picks the source section
    /// whose outline definition moves and the target section that receives
    /// it; that target section must not number any paragraph with an outline.
    pub fn import_outline_paragraph_style_into_section(
        &mut self, version: DocumentVersion, source_bytes: &[u8], source_section: usize, style: u8, name: &str,
        target_section: usize,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.host.import_outline_paragraph_style_into_section(
            version, source_bytes, source_section, style, name, target_section,
        )
    }

    /// N011: imports a portable v1 style file as one undoable edit. Unlike
    /// `import_portable_styles`, it builds paragraph shapes, character
    /// shapes, tab definitions and basic borders the document lacks, and
    /// accepts them only when they project back to exactly the file's values.
    #[cfg(windows)]
    pub fn import_portable_styles_building_shapes(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.host.import_portable_styles_constructing(version, source)
    }
}

#[path = "jueony_character_style_separation.rs"]
mod separation;
