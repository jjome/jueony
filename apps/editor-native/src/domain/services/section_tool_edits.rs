//! 쪽 메뉴 edits: 문서 끼워 넣기 with its options, 쪽 번호 넣기 and 현재 문단 건너뜀, each one undo step.
use super::*;

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn insert_document_with(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, bytes: &[u8],
        options: &crate::DocumentInsertOptions,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_document_with(document, at, bytes, options))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn insert_page_number_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, at: TextPosition, what: crate::PageNumberText, format: u8,
    ) -> Result<EditReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let (version, caret) = self.record_change(document, |engine, document| engine.insert_page_number_text(document, at, what, format))?;
        Ok(EditReceipt { version, caret })
    }

    pub(crate) fn insert_page_number_in(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, place: &crate::CommentParagraph, byte: usize,
        what: crate::PageNumberText, format: u8,
    ) -> Result<(DocumentVersion, usize), DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_change(document, |engine, document| engine.insert_page_number_in(document, place, byte, what, format))
    }

    pub(crate) fn paragraph_skips_line_numbers(&self, document: &EngineDocument<E>, at: Paragraph) -> Result<bool, DocumentError> {
        self.engine.paragraph_skips_line_numbers(&document.document, at)
    }

    pub(crate) fn set_paragraphs_skip_line_numbers(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, section: usize,
        paragraphs: std::ops::RangeInclusive<usize>, skip: bool,
    ) -> Result<DocumentVersion, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        self.record_optional_change(document, |engine, document| {
            let changed = engine.set_paragraphs_skip_line_numbers(document, section, paragraphs, skip)?;
            Ok(((), changed))
        }).map(|(version, ())| version)
    }
}
