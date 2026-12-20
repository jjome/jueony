use ::rhwp::model::{
    control::Control,
    document::Section,
    paragraph::ColumnBreakType,
    raw_provenance::section_model_digest,
};
use ::rhwp::DocumentCore;

use super::preservation::{
    character_shapes, copy_section_model, document_resource_state, other_section_state,
};
use super::{EngineDocument, parse_body_caret_rect, scalar_json_field, structurally_editable_paragraph};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

const PAGE_BREAK: u8 = 0x04;

impl EngineDocument {
    pub(crate) fn insert_page_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        if self.can_page_break_beside_objects(at) {
            return self.break_beside_objects(at, ColumnBreakType::Page, DocumentCore::insert_page_break_native);
        }
        let (plan, expected) = self.page_break_plan(at)?;
        let section_index = at.paragraph.section;
        let document = self.core.document();
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let reply = plan.apply_native(core)?;
            plan.verify(core, expected, &reply)?;
            let document = core.document();
            if other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        Ok(AppliedEdit {
            changed: true,
            affected_from: at.paragraph,
            insertion_end: Some(TextPosition { paragraph: plan.next(), byte: 0 }),
        })
    }

    pub(crate) fn can_insert_page_break(&self, at: TextPosition) -> bool {
        self.can_page_break_beside_objects(at) || self.page_break_plan(at).is_ok()
    }

    fn can_page_break_beside_objects(&self, at: TextPosition) -> bool {
        self.can_break_beside_objects(at)
            && self.core.document().sections.get(at.paragraph.section).is_some_and(page_break_columns)
    }

    fn page_break_plan(&self, at: TextPosition) -> Result<(PageBreak, Section), EditDocumentError> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph)?;
        let prefix = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?;
        let offset = prefix.chars().count();
        let section_index = at.paragraph.section;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let setup = self.section_page_setup(section_index).map_err(|_| EditDocumentError::UnsupportedContent)?;
        if !super::page_setup::valid_geometry(setup)
            || !page_break_columns(section)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let plan = PageBreak { at, offset };
        let expected = plan.expected_section(section)?;
        Ok((plan, expected))
    }
}

/// Whether 쪽 나누기 is known in the section's columns.
fn page_break_columns(section: &Section) -> bool {
    !section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls).any(|control| {
        // 평행 다단은 한글 2024 처럼 다음 쪽의 같은 단에서 잇는다(12-16).
        matches!(control, Control::ColumnDef(columns) if columns.column_count > 1
            && columns.column_type != ::rhwp::model::page::ColumnType::Parallel)
    })
}

struct PageBreak {
    at: TextPosition,
    offset: usize,
}

impl PageBreak {
    fn next(&self) -> BodyParagraph {
        BodyParagraph { paragraph: self.at.paragraph.paragraph + 1, ..self.at.paragraph }
    }

    fn expected_section(&self, section: &Section) -> Result<Section, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let mut expected = copy_section_model(section);
        let original = &section.paragraphs[self.at.paragraph.paragraph];
        let original_shapes = character_shapes(original).ok_or(unsupported)?;
        if !original.char_offsets.is_sorted()
            || !original.char_offsets.iter().zip(original.text.chars()).all(|(&offset, ch)| {
                offset.checked_add(ch.len_utf16() as u32).is_some()
            })
        {
            return Err(unsupported);
        }
        let left = &mut expected.paragraphs[self.at.paragraph.paragraph];
        let mut right = left.split_at(self.offset);
        let (left_shapes, right_shapes) = original_shapes.split_at(self.offset);
        if left.text != original.text[..self.at.byte] || right.text != original.text[self.at.byte..]
            || character_shapes(left).as_deref() != Some(left_shapes)
            || character_shapes(&right).as_deref() != Some(right_shapes)
        {
            return Err(unsupported);
        }
        right.column_type = ColumnBreakType::Page;
        right.raw_break_type = PAGE_BREAK;
        expected.paragraphs.insert(self.next().paragraph, right);
        Ok(expected)
    }

    fn apply_native(&self, core: &mut DocumentCore) -> Result<String, EditDocumentError> {
        let BodyParagraph { section, paragraph } = self.at.paragraph;
        core.insert_page_break_native(section, paragraph, self.offset)
            .map_err(|_| EditDocumentError::EditFailed)
    }

    fn verify(&self, core: &DocumentCore, mut expected: Section, reply: &str) -> Result<(), EditDocumentError> {
        let failed = EditDocumentError::EditFailed;
        let BodyParagraph { section, paragraph } = self.at.paragraph;
        let next = self.next().paragraph;
        let fields = reply.trim().strip_prefix("{\"ok\":true,").and_then(|value| value.strip_suffix('}')).ok_or(failed)?;
        let mut fields = fields.split(',');
        if fields.next().and_then(|field| scalar_json_field(field, "\"paraIdx\"")) != Some(next)
            || fields.next().and_then(|field| scalar_json_field::<usize>(field, "\"charOffset\"")) != Some(0)
            || fields.next().is_some()
        {
            return Err(failed);
        }
        let actual = core.document().sections.get(section).ok_or(failed)?;
        if expected.paragraphs.len() != actual.paragraphs.len() {
            return Err(failed);
        }
        for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
            // Explicit page flow can regenerate the section's line caches.
            before.line_segs.clone_from(&after.line_segs);
            before.layout_only_fill_lines = after.layout_only_fill_lines;
            before.hwpx_axis_shift = after.hwpx_axis_shift;
        }
        if section_model_digest(&expected) != section_model_digest(actual) {
            return Err(failed);
        }
        let caret_page = |paragraph, offset| {
            core.get_cursor_rect_native(section, paragraph, offset).ok()
                .and_then(|rect| parse_body_caret_rect(&rect)).map(|rect| rect.page_index)
        };
        let old_page = caret_page(paragraph, self.offset).ok_or(failed)?;
        let new_page = caret_page(next, 0).ok_or(failed)?;
        if old_page.checked_add(1) != Some(new_page) || new_page >= core.page_count() {
            return Err(failed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::model::raw_provenance::record_digest;
    use crate::{
        CellParagraph, Document, DocumentEdit, DocumentFormat, FontSlant, FontWeight, NewDocument,
        PageLength, PageRange, TableAddress, new_document, open_document,
    };

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const ASSET_BODY: BodyParagraph = BodyParagraph { section: 1, paragraph: 0 };
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
        0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
        120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    fn encode_both(document: &Document) -> [Vec<u8>; 2] {
        FORMATS.map(|format| document.encode(format).unwrap())
    }

    fn position(paragraph: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: BodyParagraph { paragraph, ..FIRST }, byte }
    }

    fn caret_page(document: &Document, paragraph: usize, byte: usize) -> u32 {
        document.caret_rect(position(paragraph, byte)).unwrap().page_index
    }

    fn hard_break(document: &Document, index: usize) -> bool {
        let paragraph = &document.inner.core.document().sections[0].paragraphs[index];
        paragraph.column_type == ColumnBreakType::Page && paragraph.raw_break_type & PAGE_BREAK != 0
            && !paragraph.page_break_synthesized
    }

    fn rich_sample() -> Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤😀").unwrap();
        core.apply_char_format_native(0, 0, 2, 4, r#"{"bold":true,"italic":true}"#).unwrap();
        core.insert_section_break_native(0, 0, 4).unwrap();
        core.create_table_native(0, 0, 4, 1, 2).unwrap();
        core.insert_text_in_cell_native(0, 1, 0, 1, 0, 0, "표📝").unwrap();
        core.insert_text_native(1, 0, 0, "다음 구역").unwrap();
        document.insert_inline_png(TextPosition { paragraph: ASSET_BODY, byte: 0 }, PageLength(1800), PageLength(1800), PNG).unwrap();
        document
    }

    fn verify_reopened(document: &Document) {
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "앞🙂");
        assert_eq!(document.paragraph_text(position(1, 0).paragraph).unwrap(), "뒤😀");
        assert_eq!(caret_page(document, 0, "앞🙂".len()), 0);
        assert_eq!(caret_page(document, 1, 0), 1);
        assert!(hard_break(document, 1));
        let pages = document.layout(PageRange(0..3)).unwrap();
        assert_eq!(pages.total_pages, 3);
        let styled_prefix: String = pages.pages[1].text.iter()
            .take_while(|run| run.font_weight == FontWeight::Bold && run.font_slant == FontSlant::Italic)
            .map(|run| run.text.as_str())
            .collect();
        // The following table can inherit the same formatting at creation.
        assert!(styled_prefix.starts_with("뒤😀"), "{styled_prefix:?}");
        let table = document.tables_in_paragraph(position(2, 0).paragraph).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 1, paragraph: 0 };
        assert_eq!(document.cell_paragraph_text(cell).unwrap(), "표📝");
        let picture = document.pictures_in_paragraph(ASSET_BODY).unwrap()[0];
        assert_eq!(document.body_png_picture(picture).unwrap().png, PNG);
        let neighbor_text: String = pages.pages[2].text.iter().map(|run| run.text.as_str()).collect();
        assert!(neighbor_text.contains("다음 구역"), "{neighbor_text:?}");
    }

    #[test]
    fn explicit_break_reopens_on_a_new_physical_page_while_enter_does_not() {
        let source = rich_sample();
        for (format, bytes) in FORMATS.into_iter().zip(encode_both(&source)) {
            let mut document = open_document(&bytes).unwrap();
            let mut enter = open_document(&bytes).unwrap();
            let at = position(0, "앞🙂".len());
            let before = encode_both(&document);
            let checkpoint = document.checkpoint().unwrap();
            let neighbor = document.layout(PageRange(1..2)).unwrap().pages.remove(0);
            let table = document.tables_in_paragraph(position(1, 0).paragraph).unwrap()[0];
            let table_state = record_digest(super::super::body_table(&document.inner.core, table).unwrap());

            let ordinary = enter.apply(DocumentEdit::SplitParagraph { at }).unwrap();
            assert_eq!(ordinary.insertion_end, Some(position(1, 0)));
            let enter = open_document(&enter.encode(format).unwrap()).unwrap();
            assert_eq!(enter.layout(PageRange(0..2)).unwrap().total_pages, 2);
            assert_eq!(caret_page(&enter, 1, 0), 0);

            let applied = document.insert_page_break(at).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(applied, AppliedEdit { changed: true, affected_from: FIRST, insertion_end: Some(position(1, 0)) });
            verify_reopened(&document);
            let moved = TableAddress { anchor: position(2, 0).paragraph, ..table };
            assert_eq!(record_digest(super::super::body_table(&document.inner.core, moved).unwrap()), table_state);
            let mut shifted_neighbor = document.layout(PageRange(2..3)).unwrap().pages.remove(0);
            shifted_neighbor.index = neighbor.index;
            assert_eq!(shifted_neighbor, neighbor);

            let edited = document.checkpoint().unwrap();
            let edited_bytes = encode_both(&document);
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(encode_both(&document), before);
            document.restore_checkpoint(&edited).unwrap();
            assert_eq!(encode_both(&document), edited_bytes);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            verify_reopened(&reopened);
        }
    }

    #[test]
    fn break_in_middle_section_preserves_adjacent_story_owners_and_paper() {
        use crate::{HeaderFooterKind, PageOrientation};

        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞구역왼쪽오른쪽뒤구역").unwrap();
        core.insert_section_break_native(0, 0, "앞구역".chars().count()).unwrap();
        core.insert_section_break_native(1, 0, "왼쪽오른쪽".chars().count()).unwrap();
        let mut letter = source.section_page_setup(1).unwrap();
        letter.paper_width = PageLength(61_200);
        letter.paper_height = PageLength(79_200);
        letter.orientation = PageOrientation::Landscape;
        assert_eq!(source.set_section_page_setup(1, letter), Ok(true));
        for (section, header, text) in [(0, true, "앞 머리말"), (2, false, "뒤 꼬리말")] {
            let core = &mut source.inner.core;
            core.create_header_footer_native(section, header, 0).unwrap();
            core.insert_text_in_header_footer_native(section, header, 0, 0, 0, text).unwrap();
        }

        let at = TextPosition { paragraph: BodyParagraph { section: 1, paragraph: 0 }, byte: "왼쪽".len() };
        let right = TextPosition { paragraph: BodyParagraph { section: 1, paragraph: 1 }, byte: 0 };
        for (format, bytes) in FORMATS.into_iter().zip(encode_both(&source)) {
            let mut live = open_document(&bytes).unwrap();
            let before = live.layout(PageRange(0..3)).unwrap();
            assert_eq!(before.total_pages, 3);
            let paper = [0, 1, 2].map(|section| live.section_page_setup(section).unwrap());
            let header = live.page_header_footer(0, HeaderFooterKind::Header).unwrap().unwrap();
            let footer = live.page_header_footer(2, HeaderFooterKind::Footer).unwrap().unwrap();
            assert_eq!(header.anchor.section, 0);
            assert_eq!(footer.anchor.section, 2);
            let checkpoint = live.checkpoint().unwrap();
            assert_eq!(live.insert_page_break(at).unwrap().insertion_end, Some(right));
            let reopened = open_document(&live.encode(format).unwrap()).unwrap();
            for document in [&live, &reopened] {
                let after = document.layout(PageRange(0..4)).unwrap();
                assert_eq!(after.total_pages, 4, "{format:?}");
                assert_eq!(document.caret_rect(at).unwrap().page_index, 1);
                assert_eq!(document.caret_rect(right).unwrap().page_index, 2);
                let page_info: serde_json::Value = serde_json::from_str(
                    &document.inner.core.get_page_info_native(3).unwrap(),
                ).unwrap();
                assert_eq!(page_info["sectionIndex"].as_u64(), Some(2));
                assert_eq!([0, 1, 2].map(|section| document.section_page_setup(section).unwrap()), paper);
                assert_eq!(after.pages[1].size, before.pages[1].size);
                assert_eq!(after.pages[2].size, before.pages[1].size);
                assert_eq!(after.pages[0], before.pages[0]);
                let mut shifted = after.pages[3].clone();
                shifted.index = before.pages[2].index;
                assert_eq!(shifted, before.pages[2]);
                assert_eq!(document.page_header_footer(0, HeaderFooterKind::Header), Ok(Some(header)));
                assert_eq!(document.page_header_footer(2, HeaderFooterKind::Header), Ok(Some(header)));
                assert_eq!(document.page_header_footer(3, HeaderFooterKind::Footer), Ok(Some(footer)));
                assert_eq!(document.header_footer_text(header), Ok("앞 머리말"));
                assert_eq!(document.header_footer_text(footer), Ok("뒤 꼬리말"));
            }
            live.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(live.layout(PageRange(0..3)).unwrap(), before);
        }
    }

    #[test]
    fn blank_paragraph_end_and_existing_page_break_follow_ctrl_enter_semantics() {
        for format in FORMATS {
            let blank = new_document(NewDocument::default()).unwrap();
            let mut document = open_document(&blank.encode(format).unwrap()).unwrap();
            assert_eq!(document.insert_page_break(position(0, 0)).unwrap().insertion_end, Some(position(1, 0)));
            assert_eq!(caret_page(&document, 1, 0), 1);
            let mut document = open_document(&document.encode(format).unwrap()).unwrap();
            document.insert_page_break(position(1, 0)).unwrap();
            let document = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(hard_break(&document, 1) && hard_break(&document, 2));
            assert_eq!(caret_page(&document, 1, 0), 1);
            assert_eq!(caret_page(&document, 2, 0), 2);
            assert_eq!(document.layout(PageRange(0..3)).unwrap().total_pages, 3);

            let mut source = new_document(NewDocument::default()).unwrap();
            source.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
            let mut end = open_document(&source.encode(format).unwrap()).unwrap();
            end.insert_page_break(position(0, "앞🙂뒤".len())).unwrap();
            let end = open_document(&end.encode(format).unwrap()).unwrap();
            assert_eq!(end.paragraph_text(position(1, 0).paragraph).unwrap(), "");
            assert_eq!(caret_page(&end, 1, 0), 1);

            source.apply(DocumentEdit::SplitParagraph { at: position(0, "앞🙂".len()) }).unwrap();
            let mut between = open_document(&source.encode(format).unwrap()).unwrap();
            let next = between.insert_page_break(position(1, 0)).unwrap();
            assert_eq!(next.insertion_end, Some(position(2, 0)));
            let between = open_document(&between.encode(format).unwrap()).unwrap();
            assert_eq!(between.paragraph_text(position(1, 0).paragraph).unwrap(), "");
            assert_eq!(between.paragraph_text(position(2, 0).paragraph).unwrap(), "뒤");
            assert_eq!(caret_page(&between, 1, 0), 0);
            assert_eq!(caret_page(&between, 2, 0), 1);
        }
    }

    #[test]
    fn unsupported_anchors_bad_utf8_and_failed_native_postconditions_preserve_both_encodings() {
        let source = rich_sample();
        for bytes in encode_both(&source) {
            let mut document = open_document(&bytes).unwrap();
            let before = encode_both(&document);
            let plan = PageBreak { at: position(0, "앞🙂".len()), offset: 2 };
            assert_eq!(document.insert_page_break(position(0, "앞".len() + 1)), Err(EditDocumentError::InvalidRange));
            // A paragraph that holds a table is divided too: the table goes to the next page.
            assert!(document.can_insert_page_break(position(1, 0)));
            assert_eq!(document.insert_page_break(position(usize::MAX, 0)), Err(EditDocumentError::ParagraphNotFound));
            let projected = plan.expected_section(&document.inner.core.document().sections[0]).unwrap();
            let result = document.inner.atomic_edit(|core| {
                let reply = plan.apply_native(core)?;
                assert_eq!(core.page_count(), 3);
                core.insert_text_native(0, 1, 0, "예기치 않은 변경").unwrap();
                plan.verify(core, projected, &reply)
            });
            assert_eq!(result, Err(EditDocumentError::EditFailed));
            assert_eq!(encode_both(&document), before);
            assert_eq!(document.layout(PageRange(0..2)).unwrap().total_pages, 2);
            assert!(!hard_break(&document, 1));
        }
    }
}
