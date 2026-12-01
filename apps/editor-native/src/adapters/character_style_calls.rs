//! N012: adapter calls for character styles that start with a record of their own.

use super::*;

impl RhwpWrap {
    /// Creates a character style from a uniform body selection on its own record.
    pub(crate) fn create_owned_body_character_style(
        document: &mut Document, range: crate::TextRange, name: &str, link_selection: bool,
    ) -> Result<u8, DocumentError> {
        let range = rhwp_wrap::TextRange { paragraph: body_paragraph(range.paragraph), bytes: range.bytes };
        document.create_owned_body_character_style(range, name, link_selection).map_err(edit_error)
    }

    /// Imports a character style from another document onto its own record.
    pub(crate) fn import_owned_character_style(
        document: &mut Document, source: &Document, style: u8, name: &str,
    ) -> Result<u8, DocumentError> {
        document.import_owned_character_style(source, style, name).map_err(edit_error)
    }

    /// Imports a checked portable character style package onto its own record.
    #[cfg(windows)]
    pub(crate) fn import_owned_portable_character_style(
        document: &mut Document, styles: &crate::model::PortableStyles, saved_format: Option<DocumentFormat>,
    ) -> Result<u8, DocumentError> {
        let rhwp_wrap::PortableStylePackage::Character(style) = engine_calls::engine_portable_styles(styles) else {
            return Err(DocumentError::InvalidRange);
        };
        let saved_format = saved_format.map(|format| match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        });
        document.import_owned_portable_character_style(&style, saved_format).map_err(edit_error)
    }

    /// N011: imports an outline paragraph style with its section outline definition.
    pub(crate) fn import_outline_paragraph_style_with_definition(
        document: &mut Document, source: &Document, style: u8, name: &str,
    ) -> Result<u8, DocumentError> {
        document.import_outline_paragraph_style_with_definition(source, style, name).map_err(edit_error)
    }

    /// N011: the same for documents with several sections, into a chosen section.
    pub(crate) fn import_outline_paragraph_style_into_section(
        document: &mut Document, source: &Document, source_section: usize, style: u8, name: &str,
        target_section: usize,
    ) -> Result<u8, DocumentError> {
        document.import_outline_paragraph_style_into_section(source, source_section, style, name, target_section)
            .map_err(edit_error)
    }

    /// N011: imports a checked portable package, building the shapes the target lacks.
    #[cfg(windows)]
    pub(crate) fn import_portable_styles_constructing(
        document: &mut Document, styles: &crate::model::PortableStyles, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError> {
        let package = engine_calls::engine_portable_styles(styles);
        let saved_format = saved_format.map(|format| match format {
            DocumentFormat::Hwp => rhwp_wrap::DocumentFormat::Hwp,
            DocumentFormat::Hwpx => rhwp_wrap::DocumentFormat::Hwpx,
        });
        document.import_portable_styles_constructing(&package, saved_format).map_err(edit_error)
    }
}
