//! 문서 연결: the next document a document links to, kept in HWPX `<hh:linkinfo path>`.
//! HWP keeps its own link in a stream this engine does not read, so an HWP save does not carry
//! one set here.

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError};

impl EngineDocument {
    /// The linked document's path, as written in the file; `None` without a link.
    pub(crate) fn linked_document(&self) -> Option<String> {
        self.core.document().doc_info.link_path.clone()
    }

    /// Links the document to `path` (`None` or blank removes the link), as one undo step.
    pub(crate) fn set_linked_document(&mut self, path: Option<&str>) -> Result<AppliedEdit, EditDocumentError> {
        let path = path.map(str::trim).filter(|path| !path.is_empty()).map(str::to_owned);
        if path.as_ref().is_some_and(|path| path.len() > 1024 || path.chars().any(char::is_control)) {
            return Err(EditDocumentError::InvalidRange);
        }
        let first = BodyParagraph { section: 0, paragraph: 0 };
        if self.core.document().doc_info.link_path == path {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        self.atomic_edit(|core| {
            core.document_mut().doc_info.link_path = path;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    #[test]
    fn a_link_is_kept_in_hwpx_changed_and_removed() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫 문서" }).unwrap();
        assert_eq!(document.linked_document(), None);
        assert!(document.set_linked_document(Some("C:\\문서\\둘째 & <다음>.hwpx")).unwrap().changed);
        assert!(!document.set_linked_document(Some("  C:\\문서\\둘째 & <다음>.hwpx ")).unwrap().changed, "same link");
        assert!(document.set_linked_document(Some("bad\npath")).is_err());
        let saved = document.encode(DocumentFormat::Hwpx).unwrap();
        let mut reopened = open_document(&saved).unwrap();
        assert_eq!(reopened.linked_document().as_deref(), Some("C:\\문서\\둘째 & <다음>.hwpx"));
        assert_eq!(reopened.paragraph_text(paragraph).unwrap(), "첫 문서");
        // An opened file rewrites the link inside the head it keeps.
        reopened.set_linked_document(Some("D:\\셋째.hwp")).unwrap();
        let again = open_document(&reopened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(again.linked_document().as_deref(), Some("D:\\셋째.hwp"));
        reopened.set_linked_document(None).unwrap();
        let cleared = open_document(&reopened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(cleared.linked_document(), None);
        // Undo takes the link back.
        let mut undone = open_document(&saved).unwrap();
        let checkpoint = undone.checkpoint().unwrap();
        undone.set_linked_document(None).unwrap();
        undone.restore_checkpoint(&checkpoint).unwrap();
        assert!(undone.linked_document().is_some());
        // HWP does not carry it; the text is unharmed.
        let hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(hwp.linked_document(), None);
        assert_eq!(hwp.paragraph_text(paragraph).unwrap(), "첫 문서");
    }
}
