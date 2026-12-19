//! 문서 끼워 넣기 (Hangul's Ctrl+O): another document's whole content goes in at a body position:
//! text, tables, pictures, shapes, notes, fields and 머리말·꼬리말, from one or more sections.
//! Hangul's options say what comes along of the other document's styles and page layout.
use super::section_content::split_offset;
use super::EngineDocument;
use crate::{BodyParagraph, DocumentEdit, EditDocumentError, TextPosition};

/// The choices of Hangul 2024's 문서 끼워 넣기 dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentInsertOptions {
    /// 스타일의 글자 모양 유지: text in a style both documents have keeps its own look.
    pub keep_characters: bool,
    /// 스타일의 문단 모양 유지: so do its paragraphs.
    pub keep_paragraphs: bool,
    /// 스타일 유지: a style of the same name but another look comes as `이름 사본(1)`.
    pub keep_styles: bool,
    /// 쪽 모양 유지: the document goes in as sections of its own, with its paper and columns.
    pub keep_pages: bool,
    /// 파일 이름으로 책갈피 넣기: a bookmark of this name where the document starts.
    pub bookmark: Option<String>,
}

impl EngineDocument {
    /// Inserts the file `bytes` at `at`, its text looking as it does there, and returns the
    /// position just after what went in. The document must still save and open again.
    pub(crate) fn insert_document(&mut self, at: TextPosition, bytes: &[u8]) -> Result<TextPosition, EditDocumentError> {
        let options = DocumentInsertOptions { keep_characters: true, keep_paragraphs: true, ..Default::default() };
        self.insert_document_with(at, bytes, &options)
    }

    /// Puts several files in one after another, each from a paragraph of its own; all or none.
    pub(crate) fn insert_documents(
        &mut self, at: TextPosition, documents: &[(Vec<u8>, DocumentInsertOptions)],
    ) -> Result<TextPosition, EditDocumentError> {
        let checkpoint = self.checkpoint().map_err(|_| EditDocumentError::EditFailed)?;
        let mut place = Ok(at);
        for (index, (bytes, options)) in documents.iter().enumerate() {
            place = place.and_then(|mut at: TextPosition| {
                if index > 0 && at.byte > 0 {
                    self.apply(DocumentEdit::SplitParagraph { at })?;
                    at = TextPosition { paragraph: BodyParagraph { paragraph: at.paragraph.paragraph + 1, ..at.paragraph }, byte: 0 };
                }
                self.insert_document_with(at, bytes, options)
            });
        }
        if place.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        place
    }

    pub(crate) fn insert_document_with(
        &mut self, at: TextPosition, bytes: &[u8], options: &DocumentInsertOptions,
    ) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let BodyParagraph { section, paragraph } = at.paragraph;
        let body = self.core.document().sections.get(section).ok_or(InvalidRange)?;
        body.paragraphs.get(paragraph).ok_or(InvalidRange)?.text.get(..at.byte).ok_or(InvalidRange)?;
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            if let Some(name) = &options.bookmark {
                // A name the document already has gets a number, as Hangul's list needs each once.
                let taken: Vec<String> = self.core.document().sections.iter().flat_map(|section| &section.paragraphs)
                    .flat_map(|paragraph| &paragraph.controls)
                    .filter_map(|control| match control {
                        ::rhwp::model::control::Control::Bookmark(bookmark) => Some(bookmark.name.clone()),
                        _ => None,
                    }).collect();
                let free = std::iter::once(name.clone()).chain((2..).map(|number| format!("{name}({number})")))
                    .find(|name| !taken.contains(name)).ok_or(EditFailed)?;
                let owner = super::body_paragraph(&self.core, at.paragraph).ok_or(InvalidRange)?;
                let scalar = owner.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
                self.atomic_edit(|core| {
                    core.add_bookmark_native(section, paragraph, scalar, &free).map_err(|_| UnsupportedContent).map(|_| ())
                })?;
            }
            let owner = super::body_paragraph(&self.core, at.paragraph).ok_or(InvalidRange)?;
            let offset = split_offset(owner, owner.text.get(..at.byte).ok_or(InvalidRange)?.chars().count());
            let keep = [options.keep_characters, options.keep_paragraphs, options.keep_styles, options.keep_pages];
            let reply = self.atomic_edit(|core| {
                core.insert_document_bytes_with_options_native(section, paragraph, offset, bytes, keep).map_err(|_| UnsupportedContent)
            })?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let place = |name: &str| reply[name].as_u64().and_then(|value| usize::try_from(value).ok()).ok_or(EditFailed);
            let after = BodyParagraph { section: place("sectionIdx")?, paragraph: place("paraIdx")? };
            let after_char = place("charOffset")?;
            let text = &super::body_paragraph(&self.core, after).ok_or(EditFailed)?.text;
            let byte = text.char_indices().nth(after_char).map_or(text.len(), |(index, _)| index);
            for format in self.saved_formats() {
                EngineDocument::open(&self.encode(*format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
            }
            Ok(TextPosition { paragraph: after, byte })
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
