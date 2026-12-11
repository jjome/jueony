//! 문서 끼워 넣기 (Hangul's Ctrl+O): another HWP or HWPX file's body, tables and pictures go in at
//! a body position, with their character and paragraph shapes. The engine refuses what it cannot
//! carry (several sections, fields, headers, shapes); then nothing changes.
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::EngineDocument;
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, TextPosition};

impl EngineDocument {
    /// Inserts the file `bytes` at `at` and returns the position just after what went in. The
    /// document must still save and open again in HWP and HWPX, or it is left as it was.
    pub(crate) fn insert_document(&mut self, at: TextPosition, bytes: &[u8]) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let BodyParagraph { section, paragraph } = at.paragraph;
        let document = self.core.document();
        let body = document.sections.get(section).ok_or(InvalidRange)?;
        let text = &body.paragraphs.get(paragraph).ok_or(InvalidRange)?.text;
        let prefix = text.get(..at.byte).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(body, &copy_section_model(body)) {
            return Err(UnsupportedContent);
        }
        let char_offset = prefix.chars().count();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            let reply = self.atomic_edit(|core| {
                core.insert_document_bytes_native(section, paragraph, char_offset, bytes).map_err(|_| UnsupportedContent)
            })?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let after_paragraph = reply["paraIdx"].as_u64().and_then(|value| usize::try_from(value).ok()).ok_or(EditFailed)?;
            let after_char = reply["charOffset"].as_u64().and_then(|value| usize::try_from(value).ok()).ok_or(EditFailed)?;
            let text = &self.core.document().sections.get(section).ok_or(EditFailed)?
                .paragraphs.get(after_paragraph).ok_or(EditFailed)?.text;
            let byte = text.char_indices().nth(after_char).map_or(text.len(), |(index, _)| index);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
            }
            Ok(TextPosition { paragraph: BodyParagraph { section, paragraph: after_paragraph }, byte })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn another_documents_paragraphs_go_in_at_the_caret() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        source.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "끼워 넣을 글" }).unwrap();
        let mut target = new_document(NewDocument::default()).unwrap();
        target.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&target.encode(format).unwrap()).unwrap();
            let at = TextPosition { byte: "앞".len(), ..start };
            let after = copy.insert_document(at, &source.encode(format).unwrap()).unwrap();
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            let all = reopened.inner.core.document().sections[0].paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("|");
            assert!(all.contains("끼워 넣을 글"), "{format:?}: {all}");
            assert!(all.starts_with('앞'), "{format:?}: {all}");
            assert!(after.paragraph.paragraph < 8, "{format:?}");
            assert!(copy.insert_document(at, b"not a document").is_err(), "{format:?}: a bad file changes nothing");
        }
    }
}
