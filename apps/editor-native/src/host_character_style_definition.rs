//! N012: host binding for the stored link of a named character style.

use super::Host;
use crate::contracts::{DocumentError, DocumentStyleReads};
#[cfg(windows)]
use crate::file_storage::{FileBinding, FileError};
use crate::model::DocumentVersion;

impl Host {
    pub(crate) fn character_style_link(
        &self, version: DocumentVersion, style: u8,
    ) -> Result<crate::CharacterStyleLink, DocumentError> {
        self.engine().character_style_link(self.current_document(version)?.engine_document(), style)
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
        change: crate::CharacterStyleDefinitionChange,
    ) -> Result<(DocumentVersion, crate::CharacterStyleDefinitionEdit), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_character_style_definition(document, version, style, definition, change)
    }

    pub(crate) fn create_owned_body_character_style(
        &mut self, version: DocumentVersion, range: crate::TextRange, name: &str, link_selection: bool,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.create_owned_body_character_style(document, version, range, name, link_selection)
    }

    pub(crate) fn import_owned_character_style(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_owned_character_style(document, version, source_bytes, style, name)
    }

    /// Reads a portable v1 character style file and imports it onto a record of its own.
    #[cfg(windows)]
    pub(crate) fn import_owned_portable_character_style(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        self.current_document(version)?;
        let (_package_hold, styles) = crate::workspaces::hold_portable_styles(
            source, crate::workspaces::PortableStyleScope::AllSupported,
        ).map_err(|_| DocumentError::Unsupported)?;
        let _source_hold = self.hold_bound_source(version)?;
        let saved_format = self.files.get(&version.document).map(FileBinding::format);
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_owned_portable_character_style(document, version, &styles, saved_format)
    }

    /// N011: imports an outline paragraph style with its section outline definition.
    pub(crate) fn import_outline_paragraph_style_with_definition(
        &mut self, version: DocumentVersion, source_bytes: &[u8], style: u8, name: &str,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_outline_paragraph_style_with_definition(document, version, source_bytes, style, name)
    }

    /// N011: the same into a chosen section of a document with several sections.
    pub(crate) fn import_outline_paragraph_style_into_section(
        &mut self, version: DocumentVersion, source_bytes: &[u8], source_section: usize, style: u8, name: &str,
        target_section: usize,
    ) -> Result<(DocumentVersion, u8), DocumentError> {
        #[cfg(windows)]
        let _source_hold = self.hold_bound_source(version)?;
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_outline_paragraph_style_into_section(
            document, version, source_bytes, source_section, style, name, target_section,
        )
    }

    /// N011: reads a portable v1 style file and imports it, building the
    /// paragraph and character shapes the document lacks.
    #[cfg(windows)]
    pub(crate) fn import_portable_styles_constructing(
        &mut self, version: DocumentVersion, source: &std::path::Path,
    ) -> Result<(DocumentVersion, Vec<u8>), DocumentError> {
        self.current_document(version)?;
        let (_package_hold, styles) = crate::workspaces::hold_portable_styles(
            source, crate::workspaces::PortableStyleScope::AllSupported,
        ).map_err(|_| DocumentError::Unsupported)?;
        let _source_hold = self.hold_bound_source(version)?;
        let saved_format = self.files.get(&version.document).map(FileBinding::format);
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.import_portable_styles_constructing(document, version, &styles, saved_format)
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

#[path = "host_character_style_separation.rs"]
mod separation;
