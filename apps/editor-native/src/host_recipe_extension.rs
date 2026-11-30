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
}
