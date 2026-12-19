//! 쪽 메뉴 edits on the facade.
use super::*;

impl Jueony {
    /// 문서 끼워 넣기 of one or more files in order with the choices of Hangul's dialog, as one
    /// edit; the caret goes after the last.
    pub fn insert_document_with(
        &mut self, version: DocumentVersion, at: TextPosition, documents: &[(Vec<u8>, crate::DocumentInsertOptions)],
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_document_with(version, at, documents)
    }

    /// 쪽 번호 넣기: the page number, the page count or both at a body caret, in number shape
    /// `format` (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a …).
    pub fn insert_page_number_text(
        &mut self, version: DocumentVersion, at: TextPosition, what: crate::PageNumberText, format: u8,
    ) -> Result<EditReceipt, DocumentError> {
        self.host.insert_page_number_text(version, at, what, format)
    }

    /// [`Self::insert_page_number_text`] in a table cell, a nested cell or a text box; gives the
    /// byte after what went in.
    pub fn insert_page_number_in(
        &mut self, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize, what: crate::PageNumberText, format: u8,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        self.host.insert_page_number_in(version, place, byte, what, format)
    }

    /// Whether 줄 번호 leaves the body paragraph out (현재 문단 건너뜀).
    pub fn paragraph_skips_line_numbers(&self, version: DocumentVersion, at: Paragraph) -> Result<bool, DocumentError> {
        self.host.paragraph_skips_line_numbers(version, at)
    }

    /// 현재 문단 건너뜀 on or off for a run of one section's paragraphs.
    pub fn set_paragraphs_skip_line_numbers(
        &mut self, version: DocumentVersion, section: usize, paragraphs: std::ops::RangeInclusive<usize>, skip: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        self.host.set_paragraphs_skip_line_numbers(version, section, paragraphs, skip)
    }
}
