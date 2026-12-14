use ::rhwp::model::{
    control::Control,
    paragraph::{ColumnBreakType, Paragraph},
    raw_provenance::record_digest,
};

use super::preservation::{
    character_shapes, copy_section_model, doc_info_can_rebuild, document_resource_state,
    raw_section_can_rebuild, resource_state,
};
use super::notes::structure::{
    neighbors_kept, numbered_neighbors, paragraphs_digest_without_note_numbers, supports_structure_edit,
};
use super::{EngineDocument, parse_body_caret_rect, structurally_editable_paragraph};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn section_break_fingerprint(&self, at: TextPosition) -> Result<[u8; 32], EditDocumentError> {
        self.section_break_source(at)?;
        self.caret_rect(at).map_err(|_| EditDocumentError::UnsupportedContent)?;
        let section = &self.core.document().sections[at.paragraph.section];
        Ok(::rhwp::model::raw_provenance::section_model_digest(&copy_section_model(section)))
    }

    /// The paragraph a section break at `at` splits. Like Hangul 2024 (12-14), the caret may sit
    /// among footnotes and endnotes, which go with their text, and at the start of any paragraph
    /// but the first, where the section ends before that paragraph.
    fn section_break_source(&self, at: TextPosition) -> Result<&Paragraph, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let paragraph = match structurally_editable_paragraph(&self.core, at.paragraph) {
            Err(EditDocumentError::UnsupportedContent) => {
                let paragraph = super::body_paragraph(&self.core, at.paragraph).ok_or(EditDocumentError::ParagraphNotFound)?;
                supports_structure_edit(paragraph).then_some(paragraph).ok_or(unsupported)?
            }
            other => other?,
        };
        let prefix = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?;
        let suffix = &paragraph.text[at.byte..];
        let section = at.paragraph.section;
        let document = self.core.document();
        let original = &document.sections[section];
        let setup = self.section_page_setup(section).map_err(|_| unsupported)?;
        if (prefix.is_empty() && at.paragraph.paragraph == 0) || suffix.is_empty()
            || !super::page_setup::valid_geometry(setup)
            || original.section_def.text_direction != 0
            || original.paragraphs.iter().flat_map(|paragraph| &paragraph.controls).any(|control| {
                !matches!(control, Control::SectionDef(_) | Control::Footnote(_) | Control::Endnote(_))
                    && !matches!(control, Control::ColumnDef(columns) if columns.column_count == 1)
            })
            || !raw_section_can_rebuild(original, &copy_section_model(original))
            || !doc_info_can_rebuild(document)
        {
            return Err(unsupported);
        }
        Ok(paragraph)
    }

    pub(crate) fn insert_section_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let paragraph = self.section_break_source(at)?;
        let (prefix, suffix) = paragraph.text.split_at(at.byte);
        let scalar = prefix.chars().count();
        // The core splits at a logical offset, where each note counts as one character.
        let offset = super::notes::body_caret_offset(paragraph, scalar);
        // At the start of a paragraph the section ends before it and nothing is split.
        let whole = scalar == 0;
        let BodyParagraph { section, paragraph: index } = at.paragraph;
        let document = self.core.document();
        let original = &document.sections[section];
        let prefix = prefix.to_owned();
        let suffix = suffix.to_owned();
        let shapes = character_shapes(paragraph).ok_or(unsupported)?;
        let (left_shapes, right_shapes) = shapes.split_at(scalar);
        let (left_shapes, right_shapes) = (left_shapes.to_vec(), right_shapes.to_vec());
        let positions = paragraph.control_text_positions();
        let notes = |after: bool| notes_digest(paragraph.controls.iter().zip(&positions)
            .filter(|(_, position)| (**position >= scalar) == after).map(|(control, _)| control));
        let (left_notes, right_notes) = (notes(false), notes(true));
        let paragraph_shape = paragraph.para_shape_id;
        let style = paragraph.style_id;
        // Note numbers may change: the new section takes its numbering from the old one.
        let earlier = paragraphs_digest_without_note_numbers(&original.paragraphs[..index]);
        let later = paragraphs_digest_without_note_numbers(&original.paragraphs[index + 1..]);
        let left_count = if whole { index } else { index + 1 };
        let later_count = original.paragraphs.len() - index - 1;
        let old_definition = record_digest(&original.section_def);
        let mut new_definition = original.section_def.clone();
        new_definition.page_num = 0;
        new_definition.page_num_type = 0;
        new_definition.flags &= !(3 << 20);
        new_definition.picture_num = 0;
        new_definition.table_num = 0;
        new_definition.equation_num = 0;
        let next_section = section + 1;
        let mut properties = document.doc_properties.clone();
        properties.section_count = u16::try_from(document.sections.len() + 1).map_err(|_| unsupported)?;
        properties.raw_data = None;
        let neighbors = numbered_neighbors(document, section);
        let resources = resource_state(document, &document.doc_info, &properties);

        self.atomic_edit(|core| {
            core.insert_section_break_native(section, index, offset).map_err(|_| unsupported)?;
            let document = core.document();
            let left = document.sections.get(section).ok_or(failed)?;
            let right = document.sections.get(next_section).ok_or(failed)?;
            let mut others = numbered_neighbors(document, section);
            if others.len() > section {
                others.remove(section);
            }
            if record_digest(&left.section_def) != old_definition
                || record_digest(&right.section_def) != record_digest(&new_definition)
                || left.paragraphs.len() != left_count
                || right.paragraphs.len() != later_count + 1
                || paragraphs_digest_without_note_numbers(&left.paragraphs[..index]) != earlier
                || paragraphs_digest_without_note_numbers(&right.paragraphs[1..]) != later
                || !neighbors_kept(&others, &neighbors)
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            let first = &right.paragraphs[0];
            let same_style = |paragraph: &Paragraph| paragraph.para_shape_id == paragraph_shape && paragraph.style_id == style;
            if first.text != suffix || !same_style(first)
                || character_shapes(first).as_deref() != Some(right_shapes.as_slice())
                || first.column_type != ColumnBreakType::Section
                || !matches!(first.controls.as_slice(), [Control::SectionDef(section), Control::ColumnDef(columns), ..]
                    if record_digest(section.as_ref()) == record_digest(&new_definition) && columns.column_count == 1)
                || notes_digest(first.controls[2..].iter()) != right_notes
            {
                return Err(failed);
            }
            if !whole {
                let last = &left.paragraphs[index];
                if last.text != prefix || !same_style(last)
                    || character_shapes(last).as_deref() != Some(left_shapes.as_slice())
                    || notes_digest(last.controls.iter()) != left_notes
                {
                    return Err(failed);
                }
            }
            let page = |section, index, offset| {
                core.get_cursor_rect_native(section, index, offset).ok()
                    .and_then(|rect| parse_body_caret_rect(&rect)).map(|rect| rect.page_index)
            };
            let last = left.paragraphs.last().ok_or(failed)?;
            let end = super::notes::body_caret_offset(last, last.text.chars().count());
            let before = page(section, left.paragraphs.len() - 1, end).ok_or(failed)?;
            if before.checked_add(1) != page(next_section, 0, 0) {
                return Err(failed);
            }
            Ok(())
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: at.paragraph,
            insertion_end: Some(TextPosition { paragraph: BodyParagraph { section: next_section, paragraph: 0 }, byte: 0 }),
        })
    }
}

/// The footnotes and endnotes among `controls`, numbers left out.
fn notes_digest<'a>(controls: impl Iterator<Item = &'a Control>) -> [u8; 32] {
    let mut holder = Paragraph::default();
    holder.controls = controls.filter(|control| matches!(control, Control::Footnote(_) | Control::Endnote(_))).cloned().collect();
    paragraphs_digest_without_note_numbers(std::slice::from_ref(&holder))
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
