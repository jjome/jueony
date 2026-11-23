use crate::contracts::{DocumentEngine, DocumentError, DocumentFormat};
use crate::model::{DocumentId, DocumentVersion, PageLayout, Paragraph, ReplaceText};
use std::ops::Range;

pub(crate) struct Editing<E> {
    engine: E,
}

pub(crate) struct OpenDocument<D> {
    document: D,
    version: DocumentVersion,
}

impl<D> OpenDocument<D> {
    pub(crate) fn version(&self) -> DocumentVersion {
        self.version
    }
}

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn new(engine: E) -> Self {
        Self { engine }
    }

    pub(crate) fn create(&self, id: DocumentId) -> Result<OpenDocument<E::Document>, DocumentError> {
        Ok(OpenDocument {
            document: self.engine.create()?,
            version: DocumentVersion::initial(id),
        })
    }

    pub(crate) fn open(
        &self,
        id: DocumentId,
        bytes: &[u8],
    ) -> Result<OpenDocument<E::Document>, DocumentError> {
        Ok(OpenDocument {
            document: self.engine.open(bytes)?,
            version: DocumentVersion::initial(id),
        })
    }

    pub(crate) fn paragraph<'a>(
        &self,
        document: &'a OpenDocument<E::Document>,
        paragraph: Paragraph,
    ) -> Result<&'a str, DocumentError> {
        self.engine.paragraph(&document.document, paragraph)
    }

    pub(crate) fn replace(
        &self,
        document: &mut OpenDocument<E::Document>,
        request: ReplaceText<'_>,
    ) -> Result<DocumentVersion, DocumentError> {
        if request.version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.paragraph(document, request.range.paragraph)?;
        if !request.range.is_valid_in(text) {
            return Err(DocumentError::InvalidRange);
        }
        if text[request.range.bytes.clone()] == *request.replacement {
            return Ok(document.version());
        }
        let next = document.version().next().ok_or(DocumentError::RevisionExhausted)?;
        self.engine.replace(&mut document.document, request.range, request.replacement)?;
        document.version = next;
        Ok(next)
    }

    pub(crate) fn encode(
        &self,
        document: &OpenDocument<E::Document>,
        format: DocumentFormat,
    ) -> Result<Vec<u8>, DocumentError> {
        self.engine.encode(&document.document, format)
    }

    pub(crate) fn layout(
        &self,
        document: &OpenDocument<E::Document>,
        pages: Range<u32>,
    ) -> Result<PageLayout, DocumentError> {
        self.engine.layout(&document.document, pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TextRange;

    const FIRST_PARAGRAPH: Paragraph = Paragraph { section: 0, index: 0 };

    struct TestEngine;

    impl DocumentEngine for TestEngine {
        type Document = String;

        fn create(&self) -> Result<String, DocumentError> {
            Ok(String::new())
        }

        fn open(&self, bytes: &[u8]) -> Result<String, DocumentError> {
            String::from_utf8(bytes.to_vec()).map_err(|_| DocumentError::InvalidDocument)
        }

        fn paragraph<'a>(&self, doc: &'a String, _: Paragraph) -> Result<&'a str, DocumentError> {
            Ok(doc)
        }

        fn replace(&self, doc: &mut String, range: TextRange, value: &str) -> Result<(), DocumentError> {
            if value == "실패" {
                return Err(DocumentError::EngineFailure);
            }
            doc.replace_range(range.bytes, value);
            Ok(())
        }

        fn encode(&self, doc: &String, _: DocumentFormat) -> Result<Vec<u8>, DocumentError> {
            Ok(doc.as_bytes().to_vec())
        }

        fn layout(&self, _: &String, _: Range<u32>) -> Result<PageLayout, DocumentError> {
            Err(DocumentError::Unsupported)
        }
    }

    fn replace(version: DocumentVersion, bytes: Range<usize>, replacement: &str) -> ReplaceText<'_> {
        ReplaceText { version, range: TextRange { paragraph: FIRST_PARAGRAPH, bytes }, replacement }
    }

    #[test]
    fn stale_or_failed_edits_keep_the_current_version_and_text() {
        let editing = Editing::new(TestEngine);
        let mut doc = editing.create(DocumentId(1)).unwrap();
        let old = doc.version();
        let current = editing.replace(&mut doc, replace(old, 0..0, "한글")).unwrap();

        assert_eq!(editing.replace(&mut doc, replace(old, 0..3, "대체")), Err(DocumentError::StaleVersion));
        assert_eq!(editing.replace(&mut doc, replace(current, 0..1, "대체")), Err(DocumentError::InvalidRange));
        assert_eq!(editing.replace(&mut doc, replace(current, 0..3, "실패")), Err(DocumentError::EngineFailure));
        assert_eq!(doc.version(), current);
        assert_eq!(editing.encode(&doc, DocumentFormat::Hwp).unwrap(), "한글".as_bytes());
    }

    #[test]
    fn edit_with_same_bytes_keeps_the_reopened_version() {
        let editing = Editing::new(TestEngine);
        let mut doc = editing.open(DocumentId(3), "한글".as_bytes()).unwrap();
        let current = doc.version();

        assert_eq!(editing.replace(&mut doc, replace(current, 0..3, "한")), Ok(current));
    }
}
