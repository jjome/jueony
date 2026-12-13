use ::rhwp::model::{control::Control, document::Section, paragraph::ColumnBreakType, raw_provenance::record_digest};

use super::page_setup::matches_updated_section;
use super::preservation::{
    character_shapes, copy_section_model, doc_info_can_rebuild, document_resource_state,
    other_section_state, raw_section_can_rebuild, resource_state,
};
use super::table_rows::{simple_grid_page, simple_table_anchor, supports_unbroken_simple_table};
use super::{EngineDocument, supports_plain_body_edit};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TableAddress, TextPosition};

#[derive(Clone, Copy)]
struct MergeTable {
    address: TableAddress,
    rows: u16,
    columns: u16,
}

impl EngineDocument {
    pub(crate) fn section_merge_fingerprint(&self, right: usize) -> Result<[u8; 32], EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let (left_model, right_model, _) = self.section_merge_pair(right)?;
        let index = left_model.paragraphs.len().checked_sub(1).ok_or(unsupported)?;
        let byte = left_model.paragraphs[index].text.len();
        if byte == 0 || right_model.paragraphs.first().is_none_or(|p| p.text.is_empty()) {
            return Err(unsupported);
        }
        let left = TextPosition { paragraph: BodyParagraph { section: right - 1, paragraph: index }, byte };
        let next = TextPosition { paragraph: BodyParagraph { section: right, paragraph: 0 }, byte: 0 };
        let left_page = self.caret_rect(left).map_err(|_| unsupported)?.page_index;
        let right_page = self.caret_rect(next).map_err(|_| unsupported)?.page_index;
        if left_page.checked_add(1) != Some(right_page) {
            return Err(unsupported);
        }
        Ok(record_digest(&(right, index, byte, left_page, right_page,
            ::rhwp::model::raw_provenance::section_model_digest(&left_model),
            ::rhwp::model::raw_provenance::section_model_digest(&right_model))))
    }

    fn section_merge_pair(&self, right: usize) -> Result<(Section, Section, Option<MergeTable>), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let left = right.checked_sub(1).ok_or(EditDocumentError::InvalidRange)?;
        let document = self.core.document();
        let right_model = document.sections.get(right).ok_or(EditDocumentError::InvalidRange)?;
        let left_model = &document.sections[left];
        let expected = copy_section_model(left_model);
        let right_copy = copy_section_model(right_model);
        let table = self.section_merge_table(right, right_model)?;
        if [(left, left_model), (right, right_model)].into_iter().any(|(index, section)| {
            let definition = &section.section_def;
            definition.text_direction != 0 || !definition.master_pages.is_empty() || definition.line_numbers.enabled
                || !definition.extra_child_records.is_empty()
                || !section.paragraphs.iter().enumerate().all(|(paragraph, body)| {
                    (index == right && paragraph == 1 && table.is_some()) || supports_plain_body_edit(body)
                })
                || section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls).any(|control| {
                    matches!(control, Control::ColumnDef(columns) if columns.column_count != 1)
                })
        })
            || !doc_info_can_rebuild(document)
            || !raw_section_can_rebuild(left_model, &expected)
            || !raw_section_can_rebuild(right_model, &right_copy)
        {
            return Err(unsupported);
        }
        Ok((expected, right_copy, table))
    }

    fn section_merge_table(&self, right: usize, section: &Section) -> Result<Option<MergeTable>, EditDocumentError> {
        let Some(anchor) = section.paragraphs.get(1) else { return Ok(None) };
        let [Control::Table(table)] = anchor.controls.as_slice() else { return Ok(None) };
        let address = TableAddress { anchor: BodyParagraph { section: right, paragraph: 1 }, control: 0 };
        let unsupported = EditDocumentError::UnsupportedContent;
        if !simple_table_anchor(&self.core, address) || !supports_unbroken_simple_table(table) {
            return Err(unsupported);
        }
        let owner_start = TextPosition { paragraph: BodyParagraph { section: right, paragraph: 0 }, byte: 0 };
        let page = self.caret_rect(owner_start).map_err(|_| unsupported)?.page_index;
        if simple_grid_page(&self.core, address, table.row_count, table.col_count)? != Some(page) {
            return Err(unsupported);
        }
        Ok(Some(MergeTable { address, rows: table.row_count, columns: table.col_count }))
    }

    pub(crate) fn merge_section_boundary(&mut self, right: usize) -> Result<AppliedEdit, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let (mut expected, right_copy, table) = self.section_merge_pair(right)?;
        let left = right - 1;
        let document = self.core.document();
        let paragraph = expected.paragraphs.len().checked_sub(1).ok_or(unsupported)?;
        let prefix = &mut expected.paragraphs[paragraph];
        let mut suffix = right_copy.paragraphs.first().cloned().ok_or(unsupported)?;
        if prefix.text.is_empty() || suffix.text.is_empty() {
            return Err(unsupported);
        }
        let byte = prefix.text.len();
        let mut shapes = character_shapes(prefix).ok_or(unsupported)?;
        shapes.extend(character_shapes(&suffix).ok_or(unsupported)?);
        let definitions = suffix.controls.len();
        let released = (definitions * 8) as u32;
        if definitions > 2 || suffix.char_offsets.first() != Some(&released) || !suffix.char_offsets.is_sorted() {
            return Err(unsupported);
        }
        suffix.controls.clear();
        suffix.ctrl_data_records.clear();
        if released != 0 {
            for offset in &mut suffix.char_offsets {
                *offset -= released;
            }
            if let Some(first) = suffix.char_shapes.iter().rposition(|shape| shape.start_pos <= released) {
                suffix.char_shapes.drain(..first);
            }
            for shape in &mut suffix.char_shapes {
                shape.start_pos = shape.start_pos.saturating_sub(released);
            }
            suffix.char_count = suffix.char_count.checked_sub(released).ok_or(unsupported)?;
        }
        suffix.column_type = ColumnBreakType::None;
        suffix.raw_break_type = 0;
        suffix.page_break_synthesized = false;
        prefix.merge_from(&suffix);
        prefix.invalidate_layout_inputs();
        if character_shapes(prefix).as_deref() != Some(shapes.as_slice()) {
            return Err(unsupported);
        }
        expected.paragraphs.extend(right_copy.paragraphs.into_iter().skip(1));
        let mut properties = document.doc_properties.clone();
        properties.section_count = u16::try_from(document.sections.len() - 1).map_err(|_| unsupported)?;
        properties.raw_data = None;
        let resources = resource_state(document, &document.doc_info, &properties);
        let neighbors = other_section_state(document, right);
        self.atomic_edit(|core| {
            core.merge_section_boundary_native(right).map_err(|_| unsupported)?;
            let document = core.document();
            let actual = document.sections.get(left).ok_or(failed)?;
            if !matches_updated_section(expected, actual, true)
                || other_section_state(document, left).into_iter().ne(
                    neighbors.into_iter().enumerate().filter(|(index, _)| *index != left).map(|(_, state)| state),
                )
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            if let Some(table) = table {
                let address = TableAddress {
                    anchor: BodyParagraph { section: left, paragraph: paragraph + 1 },
                    ..table.address
                };
                if simple_grid_page(core, address, table.rows, table.columns)?.is_none() {
                    return Err(unsupported);
                }
            }
            Ok(())
        })?;
        let paragraph = BodyParagraph { section: left, paragraph };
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
    fn section_with_a_new_body_table_merges_unless_it_has_a_title_row() {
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
            let before = titled.encode(format).unwrap();
            assert_eq!(titled.merge_section_boundary(1), Err(EditDocumentError::UnsupportedContent), "{format:?}");
            assert!(titled.encode(format).unwrap() == before, "{format:?}");
        }
    }
}
