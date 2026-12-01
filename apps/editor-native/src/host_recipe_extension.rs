//! NR-23 G088·N038: host routing for edits published together with a workspace recording.
use super::*;

impl Host {
    pub(crate) fn set_section_page_border_policy_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, settings: crate::SectionPageBorderPolicy,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_border_policy_with_recording(document, version, section, settings, publish)
    }

    pub(crate) fn set_section_parity_background_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, parity: crate::BackgroundParity,
        color: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_parity_background_with_recording(document, version, section, parity, color, publish)
    }

    pub(crate) fn set_cell_fill_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, color: Option<[u8; 3]>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_cell_fill_with_recording(document, version, cell, color, publish)
    }

    pub(crate) fn set_table_cell_padding_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, padding: Option<[i16; 4]>,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_cell_padding_with_recording(document, version, cell, padding, publish)
    }

    pub(crate) fn set_table_cell_size_with_recording<P>(
        &mut self, version: DocumentVersion, cell: CellParagraph, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_cell_size_with_recording(document, version, cell, size, publish)
    }

    pub(crate) fn set_table_margins_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, inner: bool, margins: [i16; 4],
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_table_margins_with_recording(document, version, table, inner, margins, publish)
    }

    pub(crate) fn replace_body_object_text_with_recording<P>(
        &mut self, request: ReplaceBodyObjectText<'_>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&request.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_body_object_text_with_recording(document, request, publish)
    }

    // NR-23 2차.

    pub(crate) fn set_section_page_gradient_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, parity: Option<crate::BackgroundParity>,
        gradient: crate::PageGradient, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_page_gradient_with_recording(document, version, section, parity, gradient, publish)
    }

    pub(crate) fn set_section_png_background_with_recording<P>(
        &mut self, version: DocumentVersion, section: usize, bytes: &[u8], sha256: [u8; 32],
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_section_png_background_with_recording(document, version, section, bytes, sha256, publish)
    }

    pub(crate) fn set_page_hide_flags_with_recording<P>(
        &mut self, version: DocumentVersion, page: u32, target: &crate::adapters::PageHideTarget,
        flags: crate::PageHideFlags, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_page_hide_flags_with_recording(document, version, page, target, flags, publish)
    }

    #[cfg(windows)]
    pub(crate) fn set_page_number_placement_with_recording<P>(
        &mut self, version: DocumentVersion, anchor: Paragraph, previous: Option<crate::PageNumberPlacement>,
        position: crate::PageNumberLocation, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_page_number_placement_with_recording(document, version, anchor, previous, position, publish)
    }

    pub(crate) fn insert_section_break_with_recording<P>(
        &mut self, version: DocumentVersion, at: TextPosition, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<EditReceipt, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_section_break_with_recording(document, version, at, publish)
    }

    pub(crate) fn merge_section_boundary_with_recording<P>(
        &mut self, version: DocumentVersion, right_section: usize, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<EditReceipt, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.merge_section_boundary_with_recording(document, version, right_section, publish)
    }

    pub(crate) fn edit_table_span_with_recording<P>(
        &mut self, version: DocumentVersion, table: TableAddress, edit: crate::model::TableSpanEdit,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_table_span_with_recording(document, version, table, edit, publish)
    }

    pub(crate) fn edit_nested_table_span_with_recording<P>(
        &mut self, version: DocumentVersion, path: &crate::view_preferences::CellTablePath,
        edit: crate::model::TableSpanEdit, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.edit_nested_table_span_with_recording(document, version, path, edit, publish)
    }

    pub(crate) fn replace_nested_cell_match_with_recording<P>(
        &mut self, found: crate::NestedCellTextMatch, needle: &str, replacement: &str,
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&found.version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_nested_cell_match_with_recording(document, found, needle, replacement, publish)
    }

    #[cfg(windows)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn replace_inline_equation_script_with_recording<P>(
        &mut self, version: DocumentVersion, format: DocumentFormat, page: u32, owner: BodyObjectAddress,
        original: &str, script: Option<&str>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.replace_inline_equation_script_with_recording(
            document, version, format, page, owner, original, script, publish,
        )
    }

    /// NR-23 3차: the plain fill of one direct body rectangle in the current version.
    pub(crate) fn body_rectangle_fill(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<Option<[u8; 3]>, DocumentError> {
        self.editing.body_rectangle_fill(self.current_document(version)?, owner)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_body_rectangle_fill_with_recording<P>(
        &mut self, version: DocumentVersion, format: DocumentFormat, owner: BodyObjectAddress,
        expected: Option<[u8; 3]>, fill: Option<[u8; 3]>, publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_body_rectangle_fill_with_recording(document, version, format, owner, expected, fill, publish)
    }

    /// NR-23 3차: the extension, embedded-byte digest and size of one inline picture.
    pub(crate) fn inline_picture(
        &self, version: DocumentVersion, owner: BodyObjectAddress,
    ) -> Result<(&'static str, [u8; 32], (PageLength, PageLength)), DocumentError> {
        self.editing.inline_picture(self.current_document(version)?, owner)
    }

    pub(crate) fn body_pictures(
        &self, version: DocumentVersion, paragraph: Paragraph,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        self.editing.body_pictures(self.current_document(version)?, paragraph)
    }

    pub(crate) fn insert_inline_picture(
        &mut self, version: DocumentVersion, at: TextPosition, size: (PageLength, PageLength), bytes: &[u8],
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_inline_picture(document, version, at, size, bytes)
    }

    pub(crate) fn resize_inline_picture_with_recording<P>(
        &mut self, version: DocumentVersion, owner: BodyObjectAddress, size: (PageLength, PageLength),
        publish: impl FnOnce() -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.resize_inline_picture_with_recording(document, version, owner, size, publish)
    }
}
