//! 단 나누기 (N021 2차, 한글 Ctrl+Shift+Enter).
//!
//! 쪽 나누기와 같은 방식으로 문단을 나누되 뒤 문단을 다음 단에서 시작한다. 한글 2024처럼
//! 단 하나인 구역에서도 나누며, 그때 다음 단은 다음 쪽의 단이다. 한글도 이때 뒤 문단에
//! 단 나누기(HWPX `columnBreak="1"`, HWP 나누기 비트 0x08)를 적고 쪽 나누기로 바꾸지 않는다.
//! 결과는 예상 구역 모델과 비교하고 맞지 않으면 원자적으로 되돌린다.

use ::rhwp::model::{
    document::Section,
    paragraph::ColumnBreakType,
    raw_provenance::section_model_digest,
};
use ::rhwp::DocumentCore;

use super::preservation::{
    character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
};
use super::{EngineDocument, parse_body_caret_rect, scalar_json_field, structurally_editable_paragraph};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

/// HWP 문단 머리의 나누기 종류 중 단 나누기 비트.
const COLUMN_BREAK: u8 = 0x08;

impl EngineDocument {
    pub(crate) fn insert_column_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        if self.column_break_marks_paragraph(at) {
            return self.mark_column_break(at);
        }
        let (plan, expected) = self.column_break_plan(at)?;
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

    pub(crate) fn can_insert_column_break(&self, at: TextPosition) -> bool {
        self.column_break_marks_paragraph(at) || self.column_break_plan(at).is_ok()
    }

    /// 한글 2024(12-17 측정, 개인 COM 인스턴스): 문단 맨 앞의 Ctrl+Shift+Enter 는 문단을 나누지
    /// 않고 그 문단에 단 나누기를 적는다(`Beta` 앞에서 → 두 문단, `Beta` 에 `columnBreak="1"`).
    /// 표 만들기 뒤 표 아래 빈 문단에서 단 나누기를 해도 빈 줄이 남지 않는다. 첫 문단과 이미
    /// 나누기가 있는 문단은 전처럼 나눈다.
    fn column_break_marks_paragraph(&self, at: TextPosition) -> bool {
        if at.byte != 0 || at.paragraph.paragraph == 0 {
            return false;
        }
        let Ok(paragraph) = structurally_editable_paragraph(&self.core, at.paragraph) else { return false };
        let section = &self.core.document().sections[at.paragraph.section];
        paragraph.column_type == ColumnBreakType::None && paragraph.raw_break_type & 0x0F == 0
            && section.section_def.text_direction == 0
            && self.section_page_setup(at.paragraph.section).is_ok_and(super::page_setup::valid_geometry)
            && raw_section_can_rebuild(section, &copy_section_model(section))
    }

    fn mark_column_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let BodyParagraph { section, paragraph } = at.paragraph;
        let mut expected = copy_section_model(&self.core.document().sections[section]);
        let target = &mut expected.paragraphs[paragraph];
        target.column_type = ColumnBreakType::Column;
        target.raw_break_type |= COLUMN_BREAK;
        let document = self.core.document();
        let neighbors = other_section_state(document, section);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            if !matches!(core.mark_column_break_at_paragraph_start_native(section, paragraph), Ok(true)) {
                return Err(failed);
            }
            let document = core.document();
            let actual = document.sections.get(section).ok_or(failed)?;
            if expected.paragraphs.len() != actual.paragraphs.len() {
                return Err(failed);
            }
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(actual)
                || other_section_state(document, section) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: at.paragraph, insertion_end: Some(at) })
    }

    fn column_break_plan(&self, at: TextPosition) -> Result<(ColumnBreak, Section), EditDocumentError> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph)?;
        let prefix = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?;
        let offset = prefix.chars().count();
        let section_index = at.paragraph.section;
        let section = &self.core.document().sections[section_index];
        let setup = self.section_page_setup(section_index).map_err(|_| EditDocumentError::UnsupportedContent)?;
        if !super::page_setup::valid_geometry(setup) || section.section_def.text_direction != 0 {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let plan = ColumnBreak { at, offset };
        let expected = plan.expected_section(section)?;
        Ok((plan, expected))
    }
}

struct ColumnBreak {
    at: TextPosition,
    offset: usize,
}

impl ColumnBreak {
    fn next(&self) -> BodyParagraph {
        BodyParagraph { paragraph: self.at.paragraph.paragraph + 1, ..self.at.paragraph }
    }

    fn expected_section(&self, section: &Section) -> Result<Section, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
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
        right.column_type = ColumnBreakType::Column;
        right.raw_break_type = COLUMN_BREAK;
        expected.paragraphs.insert(self.next().paragraph, right);
        Ok(expected)
    }

    fn apply_native(&self, core: &mut DocumentCore) -> Result<String, EditDocumentError> {
        let BodyParagraph { section, paragraph } = self.at.paragraph;
        core.insert_column_break_native(section, paragraph, self.offset)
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
            // 다단 흐름이 바뀌면 구역의 줄 캐시를 다시 만든다.
            before.line_segs.clone_from(&after.line_segs);
            before.layout_only_fill_lines = after.layout_only_fill_lines;
            before.hwpx_axis_shift = after.hwpx_axis_shift;
        }
        if section_model_digest(&expected) != section_model_digest(actual) {
            return Err(failed);
        }
        let caret = |paragraph, offset| {
            core.get_cursor_rect_native(section, paragraph, offset).ok().and_then(|rect| parse_body_caret_rect(&rect))
        };
        let old = caret(paragraph, self.offset).ok_or(failed)?;
        let new = caret(next, 0).ok_or(failed)?;
        // 뒤 문단은 같은 쪽의 오른쪽 단이나 다음 쪽에서 시작해야 한다. 배분 다단에서는 한글
        // 2024 처럼 앞 줄을 단마다 나눈 띠 아래의 새 띠에서 시작한다(12-16).
        // 평행 다단에서는 앞 단이 다음 쪽까지 내려갔어도 뒤 단을 행이 시작한 쪽에서 연다(12-16).
        let parallel = actual.paragraphs[..=paragraph].iter().rev()
            .find_map(|paragraph| paragraph.controls.iter().find_map(|control| match control {
                ::rhwp::model::control::Control::ColumnDef(definition) => Some(definition.column_type),
                _ => None,
            }))
            .is_some_and(|kind| kind == ::rhwp::model::page::ColumnType::Parallel);
        let moved = new.page_index > old.page_index
            || (new.page_index == old.page_index && (new.x > old.x || new.y > old.y + 0.5))
            || (parallel && new.x > old.x);
        if !moved || new.page_index >= core.page_count() {
            return Err(failed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        BodyParagraph, BodyScript, BodyUnderline, CharacterFormat, DocumentFormat, EditDocumentError, FontSlant,
        FontWeight, NewDocument, PageLength, TextPosition, TextRange, new_document, open_document,
    };

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn at(paragraph: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: BodyParagraph { paragraph, ..FIRST }, byte }
    }

    #[test]
    fn n021_column_break_starts_the_rest_in_the_next_column_and_reopens() {
        let mut source = new_document(NewDocument::default()).unwrap();
        source.inner.core.insert_text_native(0, 0, 0, "왼쪽 단🙂오른쪽 단").unwrap();
        for format in FORMATS {
            let mut single = open_document(&source.encode(format).unwrap()).unwrap();
            let split = at(0, "왼쪽 단🙂".len());
            assert_eq!(single.set_section_columns(0, 2, PageLength(1200)), Ok(true));
            let mut document = open_document(&single.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.can_insert_column_break(split));
            assert_eq!(document.insert_column_break(at(0, "왼".len() + 1)), Err(EditDocumentError::InvalidRange));
            let applied = document.insert_column_break(split).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(applied.insertion_end, Some(at(1, 0)));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                assert_eq!(document.paragraph_text(FIRST).unwrap(), "왼쪽 단🙂");
                assert_eq!(document.paragraph_text(at(1, 0).paragraph).unwrap(), "오른쪽 단");
                let left = document.caret_rect(at(0, 0)).unwrap();
                let right = document.caret_rect(at(1, 0)).unwrap();
                assert_eq!(left.page_index, right.page_index, "{format:?}: short text stays on one page");
                assert!(right.x > left.x, "{format:?}: the rest starts in the right column");
            }
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    /// 한글 2024(12-13 측정): 단 하나인 구역에서도 Ctrl+Shift+Enter가 뒤 문단에 단 나누기를
    /// 적고(`columnBreak="1"`), 뒤 문단은 다음 쪽 맨 위(vertpos 0)에서 시작한다.
    #[test]
    fn n021_column_break_in_one_column_section_starts_the_next_page_as_hangul_does() {
        use ::rhwp::model::paragraph::ColumnBreakType;
        let mut source = new_document(NewDocument::default()).unwrap();
        source.inner.core.insert_text_native(0, 0, 0, "가나다라마").unwrap();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let split = at(0, "가나다".len());
            assert!(document.can_insert_column_break(split), "{format:?}");
            let applied = document.insert_column_break(split).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(applied.insertion_end, Some(at(1, 0)));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                assert_eq!(document.paragraph_text(FIRST).unwrap(), "가나다");
                assert_eq!(document.paragraph_text(at(1, 0).paragraph).unwrap(), "라마");
                let stored = &document.inner.core.document().sections[0].paragraphs[1];
                assert_eq!(stored.column_type, ColumnBreakType::Column, "{format:?}: a column break, not a page break");
                assert_eq!(stored.raw_break_type & 0x0C, 0x08, "{format:?}");
                let left = document.caret_rect(at(0, 0)).unwrap();
                let right = document.caret_rect(at(1, 0)).unwrap();
                assert_eq!(right.page_index, left.page_index + 1, "{format:?}: the next column is on the next page");
                assert!((right.x - left.x).abs() < 1.0, "{format:?}: same body column");
                assert!(right.y <= left.y + 1.0, "{format:?}: at the top of the next page");
            }
        }
    }

    /// 한글 2024(12-17 측정): 문단 맨 앞의 Ctrl+Shift+Enter 는 문단을 나누지 않고 그 문단에 단
    /// 나누기를 적는다(`Beta` 앞 → 두 문단, `Beta` 에 `columnBreak="1"`).
    #[test]
    fn column_break_at_a_paragraph_start_marks_the_paragraph_as_hangul_does() {
        use ::rhwp::model::paragraph::ColumnBreakType;
        let mut source = new_document(NewDocument::default()).unwrap();
        source.inner.core.insert_text_native(0, 0, 0, "AlphaBeta").unwrap();
        source.inner.core.split_paragraph_native(0, 0, 5, None).unwrap();
        assert_eq!(source.set_section_columns(0, 2, PageLength(0)), Ok(true));
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            assert!(document.can_insert_column_break(at(1, 0)), "{format:?}");
            let applied = document.insert_column_break(at(1, 0)).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(applied.insertion_end, Some(at(1, 0)));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                let paragraphs = &document.inner.core.document().sections[0].paragraphs;
                assert_eq!(paragraphs.len(), 2, "{format:?}: no empty paragraph is left");
                assert_eq!(paragraphs[1].text, "Beta");
                assert_eq!(paragraphs[1].column_type, ColumnBreakType::Column, "{format:?}");
                assert_eq!(paragraphs[1].raw_break_type & 0x0C, 0x08, "{format:?}");
                let left = document.caret_rect(at(0, 0)).unwrap();
                let right = document.caret_rect(at(1, 0)).unwrap();
                assert!(right.x > left.x, "{format:?}: Beta starts the right column");
            }
        }
    }

    #[test]
    fn n021_plain_shape_clears_attributes_in_one_edit_and_keeps_neighbors() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "가나다라마").unwrap();
        core.apply_char_format_native(0, 0, 1, 4, r#"{"bold":true,"italic":true,"underlineType":"Bottom","superscript":true}"#).unwrap();
        core.apply_char_format_native(0, 0, 4, 5, r#"{"bold":true}"#).unwrap();
        let selected = TextRange { paragraph: FIRST, bytes: "가".len().."가나다라".len() };
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let applied = document.set_plain_body_character_shape(selected.clone()).unwrap();
            assert!(applied.changed, "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                let inside = at(0, "가".len());
                let plain = CharacterFormat { weight: Some(FontWeight::Regular), slant: Some(FontSlant::Upright) };
                let current = document.body_character_format_at(inside).unwrap();
                assert_eq!((Some(current.weight), Some(current.slant)), (plain.weight, plain.slant));
                assert_eq!(document.body_underline_at(inside).unwrap(), BodyUnderline::Off);
                assert_eq!(document.body_script_at(inside).unwrap(), BodyScript::Normal);
                let after = at(0, "가나다라".len());
                assert_eq!(document.body_character_format_at(after).unwrap().weight, FontWeight::Bold, "{format:?}: neighbor kept");
            }
            assert!(!document.set_plain_body_character_shape(selected.clone()).unwrap().changed, "{format:?}: already plain");
        }
    }
}
