//! Host routing for the 쪽 메뉴 edits (`domain/services/section_tool_edits.rs`).
use super::*;

impl Host {
    pub(crate) fn insert_document_with(
        &mut self, version: DocumentVersion, at: TextPosition, bytes: &[u8], options: &crate::DocumentInsertOptions,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_document_with(document, version, at, bytes, options)
    }

    pub(crate) fn insert_page_number_text(
        &mut self, version: DocumentVersion, at: TextPosition, what: crate::PageNumberText, format: u8,
    ) -> Result<EditReceipt, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_page_number_text(document, version, at, what, format)
    }

    pub(crate) fn insert_page_number_in(
        &mut self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, what: crate::PageNumberText, format: u8,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.insert_page_number_in(document, version, place, byte, what, format)
    }

    pub(crate) fn paragraph_skips_line_numbers(&self, version: DocumentVersion, at: Paragraph) -> Result<bool, DocumentError> {
        self.editing.paragraph_skips_line_numbers(self.current_document(version)?, at)
    }

    pub(crate) fn set_paragraphs_skip_line_numbers(
        &mut self, version: DocumentVersion, section: usize, paragraphs: std::ops::RangeInclusive<usize>, skip: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        let document = self.documents.get_mut(&version.document).ok_or(DocumentError::DocumentNotFound)?;
        self.editing.set_paragraphs_skip_line_numbers(document, version, section, paragraphs, skip)
    }
}
