//! N012: undoable edits of a named character style definition.
//!
//! The wrapper decides whether the stored shape belongs to the style alone and
//! moves every linked body or table-cell range in the same edit. This module
//! only binds those wrapper edits to the document revision and history.

use super::{Editing, EngineDocument};
use crate::adapters::{edit_error, RhwpWrap};
use crate::contracts::DocumentError;
use crate::model::DocumentVersion;

impl Editing<RhwpWrap> {
    /// Gives the style its own copy of the shape it declares. Text that
    /// already stores the previous shape keeps it.
    pub(crate) fn dedicate_character_style_shape(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, style: u8, definition: [u8; 32],
    ) -> Result<(DocumentVersion, u16), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |_, document| {
            document.dedicate_character_style_shape(style, definition).map_err(edit_error)
        })
    }

    /// Changes an owned character style definition and its linked text as one
    /// undoable edit. An unchanged definition keeps the revision.
    pub(crate) fn set_character_style_definition(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, style: u8, definition: [u8; 32],
        change: crate::CharacterStyleDefinitionChange,
    ) -> Result<(DocumentVersion, crate::CharacterStyleDefinitionEdit), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let edit = crate::contracts::DocumentApprovals::set_character_style_definition(engine, document, style, definition, change)?;
            Ok((edit, edit.changed))
        })
    }

    /// Creates a character style from a uniform body selection on a record of
    /// its own. With `link_selection` the selection is linked in the same step.
    pub(crate) fn create_owned_body_character_style(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, range: crate::TextRange,
        name: &str, link_selection: bool,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| {
            crate::contracts::DocumentApprovals::create_owned_body_character_style(engine, document, range, name, link_selection)
        })
    }

    /// Imports a character style from another document onto a record of its own.
    pub(crate) fn import_owned_character_style(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, source_bytes: &[u8],
        style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        use crate::contracts::DocumentEngine;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let source = self.engine.open(source_bytes)?;
        self.record_change(document, |engine, document| {
            crate::contracts::DocumentApprovals::import_owned_character_style(engine, document, &source, style, name)
        })
    }

    /// Imports a checked portable character style onto a record of its own.
    #[cfg(windows)]
    pub(crate) fn import_owned_portable_character_style(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion,
        styles: &crate::model::PortableStyles, saved_format: Option<crate::contracts::DocumentFormat>,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| {
            crate::contracts::DocumentApprovals::import_owned_portable_character_style(engine, document, styles, saved_format)
        })
    }

    /// N011: imports an outline paragraph style with its section outline
    /// definition as one undoable edit.
    pub(crate) fn import_outline_paragraph_style_with_definition(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, source_bytes: &[u8],
        style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        use crate::contracts::DocumentEngine;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let source = self.engine.open(source_bytes)?;
        self.record_change(document, |_, document| {
            RhwpWrap::import_outline_paragraph_style_with_definition(document, &source, style, name)
        })
    }

    /// N011: the same into a chosen section of a document with several sections.
    pub(crate) fn import_outline_paragraph_style_into_section(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion, source_bytes: &[u8],
        source_section: usize, style: u8, name: &str, target_section: usize,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        use crate::contracts::DocumentEngine;
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        let source = self.engine.open(source_bytes)?;
        self.record_change(document, |_, document| {
            RhwpWrap::import_outline_paragraph_style_into_section(
                document, &source, source_section, style, name, target_section,
            )
        })
    }

    /// N011: imports a checked portable package as one undoable edit, building
    /// the paragraph and character shapes the document lacks.
    #[cfg(windows)]
    pub(crate) fn import_portable_styles_constructing(
        &self, document: &mut EngineDocument<RhwpWrap>, version: DocumentVersion,
        styles: &crate::model::PortableStyles, saved_format: Option<crate::contracts::DocumentFormat>,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        if document.version() != version {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |_, document| {
            RhwpWrap::import_portable_styles_constructing(document, styles, saved_format)
        })
    }
}

#[path = "character_style_separation.rs"]
mod separation;
