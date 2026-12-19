use ::rhwp::model::control::Control;

use super::preservation::{copy_section_model, document_resource_state, resource_state};
use super::section_content::{flat_content, other_content, split_offset};
use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn section_break_fingerprint(&self, at: TextPosition) -> Result<[u8; 32], EditDocumentError> {
        self.section_break_offset(at)?;
        let section = &self.core.document().sections[at.paragraph.section];
        Ok(::rhwp::model::raw_provenance::section_model_digest(&copy_section_model(section)))
    }

    /// The core's offset for a section break at `at`. Like Hangul 2024, the caret may sit
    /// anywhere in the body: in a blank document, at the start or end of a paragraph and among
    /// notes, objects and fields, which go with their text.
    fn section_break_offset(&self, at: TextPosition) -> Result<usize, EditDocumentError> {
        let paragraph = super::body_paragraph(&self.core, at.paragraph).ok_or(EditDocumentError::ParagraphNotFound)?;
        let prefix = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?;
        let section = &self.core.document().sections[at.paragraph.section];
        if section.section_def.text_direction != 0 {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(split_offset(paragraph, prefix.chars().count()))
    }

    pub(crate) fn insert_section_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let offset = self.section_break_offset(at)?;
        let BodyParagraph { section, paragraph: index } = at.paragraph;
        let next_section = section + 1;
        let document = self.core.document();
        let mut properties = document.doc_properties.clone();
        properties.section_count = u16::try_from(document.sections.len() + 1).map_err(|_| unsupported)?;
        properties.raw_data = None;
        let resources = resource_state(document, &document.doc_info, &properties);
        let content = flat_content(&document.sections[section..=section]);
        let others = other_content(document, section..next_section);

        let caret = self.atomic_edit(|core| {
            let reply = core.insert_section_break_native(section, index, offset).map_err(|_| unsupported)?;
            let caret = serde_json::from_str::<serde_json::Value>(&reply).ok()
                .and_then(|reply| reply["paraIdx"].as_u64()).and_then(|value| usize::try_from(value).ok()).ok_or(failed)?;
            let document = core.document();
            let parts = document.sections.get(section..=next_section).ok_or(failed)?;
            if parts.iter().any(|section| section.paragraphs.is_empty())
                || !matches!(parts[1].paragraphs[0].controls.first(), Some(Control::SectionDef(_)))
                || parts[1].paragraphs.get(caret).is_none()
                || flat_content(parts) != content
                || other_content(document, section..next_section + 1) != others
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            Ok(caret)
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: at.paragraph,
            insertion_end: Some(TextPosition { paragraph: BodyParagraph { section: next_section, paragraph: caret }, byte: 0 }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, FontWeight, NewDocument, PageRange};

    #[test]
    fn interior_split_preserves_formatting_and_shifts_the_neighbor_section_in_both_formats() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        core.apply_char_format_native(0, 0, 2, 3, r#"{"bold":true}"#).unwrap();
        core.insert_section_break_native(0, 0, 3).unwrap();
        core.insert_text_native(1, 0, 0, "주변 구역").unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let second = BodyParagraph { section: 1, paragraph: 0 };
        let neighbor = BodyParagraph { section: 2, paragraph: 0 };
        let at = TextPosition { paragraph: first, byte: "앞🙂".len() };
        let end = TextPosition { paragraph: second, byte: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = source.encode(format).unwrap();
            let mut document = open_document(&bytes).unwrap();
            let original = document.encode(format).unwrap();
            let setup = document.section_page_setup(0).unwrap();
            let mut old_neighbor = document.layout(PageRange(1..2)).unwrap().pages.remove(0);
            let invalid = TextPosition { paragraph: first, byte: "앞".len() + 1 };
            assert_eq!(document.insert_section_break(invalid), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.encode(format).unwrap(), original);
            assert_eq!(document.insert_section_break(at).unwrap().insertion_end, Some(end));

            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(first).unwrap(), "앞🙂");
            assert_eq!(reopened.paragraph_text(second).unwrap(), "뒤");
            assert_eq!(reopened.paragraph_text(neighbor).unwrap(), "주변 구역");
            assert_eq!(reopened.section_page_setup(0).unwrap(), setup);
            assert_eq!(reopened.section_page_setup(1).unwrap(), setup);
            assert_eq!(reopened.caret_rect(end).unwrap().page_index, 1);
            let layout = reopened.layout(PageRange(0..3)).unwrap();
            assert_eq!(layout.total_pages, 3);
            assert!(layout.pages[1].text.iter().any(|run| run.text == "뒤" && run.font_weight == FontWeight::Bold));
            old_neighbor.index = 2;
            assert_eq!(layout.pages[2], old_neighbor);
        }
    }
}
