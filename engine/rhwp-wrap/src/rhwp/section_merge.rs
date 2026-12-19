use super::preservation::{copy_section_model, document_resource_state, resource_state};
use super::section_content::{flat_content, other_content};
use super::EngineDocument;
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn section_merge_fingerprint(&self, right: usize) -> Result<[u8; 32], EditDocumentError> {
        let (index, byte) = self.section_merge_end(right)?;
        let sections = &self.core.document().sections;
        Ok(record_digest(&(right, index, byte,
            section_model_digest(&copy_section_model(&sections[right - 1])),
            section_model_digest(&copy_section_model(&sections[right])))))
    }

    /// The last paragraph of the section before `right` and its length: where the two join.
    fn section_merge_end(&self, right: usize) -> Result<(usize, usize), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let left = right.checked_sub(1).ok_or(EditDocumentError::InvalidRange)?;
        let sections = &self.core.document().sections;
        let right = sections.get(right).ok_or(EditDocumentError::InvalidRange)?;
        let left = &sections[left];
        if left.section_def.text_direction != right.section_def.text_direction || right.paragraphs.is_empty() {
            return Err(unsupported);
        }
        let index = left.paragraphs.len().checked_sub(1).ok_or(unsupported)?;
        Ok((index, left.paragraphs[index].text.len()))
    }

    /// Takes the boundary before section `right` away, as Delete at the end of a section does in
    /// Hangul 2024: its first paragraph goes on from the last one before it and everything
    /// takes the settings of the section before, objects, notes and fields going along.
    pub(crate) fn merge_section_boundary(&mut self, right: usize) -> Result<AppliedEdit, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let (index, byte) = self.section_merge_end(right)?;
        let left = right - 1;
        let document = self.core.document();
        let mut properties = document.doc_properties.clone();
        properties.section_count = u16::try_from(document.sections.len() - 1).map_err(|_| unsupported)?;
        properties.raw_data = None;
        let resources = resource_state(document, &document.doc_info, &properties);
        let content = flat_content(&document.sections[left..=right]);
        let others = other_content(document, left..right + 1);
        let paragraphs = document.sections[left].paragraphs.len() + document.sections[right].paragraphs.len() - 1;
        self.atomic_edit(|core| {
            core.merge_section_boundary_native(right).map_err(|_| unsupported)?;
            let document = core.document();
            let joined = document.sections.get(left).ok_or(failed)?;
            if joined.paragraphs.len() != paragraphs
                || flat_content(std::slice::from_ref(joined)) != content
                || other_content(document, left..right) != others
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            Ok(())
        })?;
        let paragraph = BodyParagraph { section: left, paragraph: index };
        Ok(AppliedEdit { changed: true, affected_from: paragraph, insertion_end: Some(TextPosition { paragraph, byte }) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, FontWeight, NewDocument, PageRange};

    #[test]
    fn merged_boundary_keeps_left_settings_and_both_character_shapes() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        core.apply_char_format_native(0, 0, 2, 3, r#"{"bold":true}"#).unwrap();
        core.insert_section_break_native(0, 0, 2).unwrap();
        core.insert_section_break_native(1, 0, 1).unwrap();
        core.insert_text_native(2, 0, 0, "이후 구역").unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let setup = document.section_page_setup(0).unwrap();
            let mut neighbor = document.layout(PageRange(2..3)).unwrap().pages.remove(0);
            let before = document.encode(format).unwrap();
            assert_eq!(document.merge_section_boundary(0), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(
                document.merge_section_boundary(1).unwrap().insertion_end,
                Some(TextPosition { paragraph: first, byte: "앞🙂".len() }),
            );
            let document = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(document.section_page_setup(0).unwrap(), setup);
            assert_eq!(document.paragraph_text(first).unwrap(), "앞🙂뒤");
            let layout = document.layout(PageRange(0..2)).unwrap();
            assert_eq!(layout.total_pages, 2);
            assert!(layout.pages[0].text.iter().any(|run| run.text == "뒤" && run.font_weight == FontWeight::Bold));
            neighbor.index = 1;
            assert_eq!(layout.pages[1], neighbor);
        }
    }

    /// A section whose second paragraph holds a new body table, which splits at a page edge with
    /// 제목 줄 자동 반복 and no title cell as Hangul 2024's Ctrl+N,T table does (12-13), merges
    /// with the section before it; with a title row the table stays out.
    #[test]
    fn section_with_a_new_body_table_merges_with_or_without_a_title_row() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞뒤").unwrap();
        core.insert_section_break_native(0, 0, 1).unwrap();
        core.split_paragraph_native(1, 0, 1, None).unwrap();
        let host = BodyParagraph { section: 1, paragraph: 1 };
        let table = source.insert_table_with_width(TextPosition { paragraph: host, byte: 0 }, 2, 2, crate::PageLength(41_954)).unwrap().table;
        assert_eq!(table.anchor, host);
        assert_eq!(source.table_pagination(table).unwrap(),
            crate::TablePagination { page_break: crate::TablePageBreak::Row, header_rows: 0, repeat_header: true });
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = source.encode(format).unwrap();
            let mut document = open_document(&bytes).unwrap();
            document.merge_section_boundary(1).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let merged = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(merged.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "앞뒤", "{format:?}");
            assert_eq!(merged.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap().len(), 1, "{format:?}");

            let mut titled = open_document(&bytes).unwrap();
            titled.set_table_pagination(table, crate::TablePagination {
                page_break: crate::TablePageBreak::Row, header_rows: 1, repeat_header: true,
            }).unwrap();
            titled.merge_section_boundary(1).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let merged = open_document(&titled.encode(format).unwrap()).unwrap();
            let tables = merged.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap();
            assert_eq!(merged.table_pagination(tables[0]).unwrap().header_rows, 1, "{format:?}: the title row stays");
        }
    }
}
