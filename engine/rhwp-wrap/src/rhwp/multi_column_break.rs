//! 다단 설정 나누기 (N021 3차, 한글 Ctrl+Alt+Enter).
//!
//! 캐럿에서 본문 문단을 나누고 뒤 문단 머리에 새 단 정의를 둔다. 뒤 문단은 다단 나눔
//! (HWP 나누기 비트 0x02)으로 새 단 영역을 시작한다. 새 정의는 캐럿 문단을 다스리던
//! 정의를 복사하고 단 수와 간격만 바꾼다. 엔진 패치 `…-nr16-mcol.patch`의
//! `insert_multi_column_break_native`를 쓰고, 결과는 예상 구역 모델과 비교해 맞지
//! 않으면 원자적으로 되돌린다.

use ::rhwp::model::{
    control::Control,
    document::Section,
    page::ColumnDef,
    paragraph::{ColumnBreakType, Paragraph},
    raw_provenance::section_model_digest,
};
use ::rhwp::DocumentCore;

use super::columns::read_columns;
use super::preservation::{
    character_shapes, copy_section_model, document_resource_state, other_section_state,
};
use super::{EngineDocument, parse_body_caret_rect, scalar_json_field, structurally_editable_paragraph};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, PageLength, TextPosition};

/// HWP 문단 머리의 나누기 종류 중 다단 나누기 비트.
const MULTI_COLUMN_BREAK: u8 = 0x02;
/// 단 정의 확장 제어문자가 차지하는 UTF-16 자리.
const COLUMN_DEF_UNITS: u32 = 8;

impl EngineDocument {
    /// 캐럿 문단을 다스리는 단 수와 간격(HWPUNIT). 단 정의가 없으면 한 단이다.
    pub(crate) fn region_columns_at(&self, at: BodyParagraph) -> Result<(u8, PageLength), EditDocumentError> {
        let section = self.core.document().sections.get(at.section).ok_or(EditDocumentError::ParagraphNotFound)?;
        if at.paragraph >= section.paragraphs.len() {
            return Err(EditDocumentError::ParagraphNotFound);
        }
        match governing_columns(section, at.paragraph) {
            Some(columns) => read_columns(columns).map_err(|_| EditDocumentError::UnsupportedContent),
            None => Ok((1, PageLength(0))),
        }
    }

    pub(crate) fn insert_multi_column_break(
        &mut self, at: TextPosition, count: u8, gap: PageLength,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if self.can_break_beside_objects(at) {
            let spacing = self.multi_column_spacing(at.paragraph.section, count, gap)?;
            return self.break_beside_objects(at, ColumnBreakType::MultiColumn, |core, section, paragraph, offset| {
                core.insert_multi_column_break_native(section, paragraph, offset, u16::from(count), spacing)
            });
        }
        let (plan, expected) = self.multi_column_break_plan(at, count, gap)?;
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

    /// 캐럿 자리에서 다단 설정 나누기를 할 수 있는지(단 수·간격과 무관한 조건).
    pub(crate) fn can_insert_multi_column_break(&self, at: TextPosition) -> bool {
        self.can_break_beside_objects(at) || self.multi_column_break_plan(at, 1, PageLength(0)).is_ok()
    }

    /// The space between `count` columns on the section's page, for columns that fit it.
    fn multi_column_spacing(&self, section_index: usize, count: u8, gap: PageLength) -> Result<i16, EditDocumentError> {
        let setup = self.section_page_setup(section_index).map_err(|_| EditDocumentError::UnsupportedContent)?;
        if !super::page_setup::valid_geometry(setup) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        // 한 단이면 간격은 뜻이 없다. 단 사이 간격을 합친 폭이 본문 폭을 넘으면 거절한다.
        let gap = if count == 1 { PageLength(0) } else { gap };
        let spacing = i16::try_from(gap.0).map_err(|_| EditDocumentError::InvalidRange)?;
        let margins = setup.margins;
        let body_width = setup.oriented_size().0.0 - margins.left.0 - margins.right.0 - margins.gutter.0;
        if count == 0 || u32::from(count) + u32::from(count - 1) * gap.0 > body_width {
            return Err(EditDocumentError::InvalidRange);
        }
        Ok(spacing)
    }

    fn multi_column_break_plan(
        &self, at: TextPosition, count: u8, gap: PageLength,
    ) -> Result<(MultiColumnBreak, Section), EditDocumentError> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph)?;
        let prefix = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?;
        let offset = prefix.chars().count();
        let section_index = at.paragraph.section;
        let section = &self.core.document().sections[section_index];
        let spacing = self.multi_column_spacing(section_index, count, gap)?;
        let mut columns = governing_columns(section, at.paragraph.paragraph).cloned().unwrap_or_default();
        columns.column_count = u16::from(count);
        columns.same_width = true;
        columns.widths.clear();
        columns.gaps.clear();
        columns.spacing = spacing;
        columns.raw_attr = 0;
        let plan = MultiColumnBreak { at, offset, count, spacing, columns };
        let expected = plan.expected_section(section)?;
        Ok((plan, expected))
    }
}

/// 문단까지 마지막으로 선언된 단 정의. 엔진의 `find_column_def_for_paragraph`와 같은 규칙이다.
pub(super) fn governing_columns(section: &Section, paragraph: usize) -> Option<&ColumnDef> {
    section.paragraphs.iter().take(paragraph + 1)
        .flat_map(|paragraph| &paragraph.controls)
        .filter_map(|control| match control {
            Control::ColumnDef(columns) => Some(columns),
            _ => None,
        })
        .last()
}

struct MultiColumnBreak {
    at: TextPosition,
    offset: usize,
    count: u8,
    spacing: i16,
    /// 뒤 문단 머리에 들어갈 단 정의.
    columns: ColumnDef,
}

impl MultiColumnBreak {
    fn next(&self) -> BodyParagraph {
        BodyParagraph { paragraph: self.at.paragraph.paragraph + 1, ..self.at.paragraph }
    }

    /// 앞 문단은 엔진과 같은 분할 결과를 갖고, 뒤 문단은 단 정의를 넣기 전 모양으로 둔다.
    /// 단 정의 자리를 넣는 일은 엔진 내부 함수라 `verify`가 실제 뒤 문단을 따로 따진다.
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
        let original_tabs = left.tab_extended.clone();
        let mut right = left.split_at(self.offset);
        let before_tabs = left.text.chars().filter(|ch| *ch == '\t').count().min(original_tabs.len());
        left.tab_extended = original_tabs[..before_tabs].to_vec();
        right.tab_extended = original_tabs[before_tabs..].to_vec();
        let (left_shapes, right_shapes) = original_shapes.split_at(self.offset);
        if left.text != original.text[..self.at.byte] || right.text != original.text[self.at.byte..]
            || character_shapes(left).as_deref() != Some(left_shapes)
            || character_shapes(&right).as_deref() != Some(right_shapes)
            || !right.controls.is_empty()
            || right.char_count.checked_add(COLUMN_DEF_UNITS).is_none()
        {
            return Err(unsupported);
        }
        expected.paragraphs.insert(self.next().paragraph, right);
        Ok(expected)
    }

    fn apply_native(&self, core: &mut DocumentCore) -> Result<String, EditDocumentError> {
        let BodyParagraph { section, paragraph } = self.at.paragraph;
        core.insert_multi_column_break_native(section, paragraph, self.offset, u16::from(self.count), self.spacing)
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
        let planned = &expected.paragraphs[next];
        let installed = &actual.paragraphs[next];
        if !installs_columns(planned, installed) {
            return Err(failed);
        }
        // 뒤 문단은 실제 것을 쓰되 단 정의만 계획한 값으로 바꿔 끼운다. 그러면 다이제스트
        // 비교가 단 정의의 모든 필드와 나머지 문단 전부를 함께 확인한다.
        let mut candidate = installed.clone();
        candidate.controls[0] = Control::ColumnDef(self.columns.clone());
        expected.paragraphs[next] = candidate;
        for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
            // 새 단 영역의 문단은 새 폭으로 다시 접힌다.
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
        // 새 단 영역은 앞 영역 아래(같은 쪽) 또는 다음 쪽에서 시작한다.
        let below = new.page_index > old.page_index || (new.page_index == old.page_index && new.y > old.y);
        if !below || new.page_index >= core.page_count() {
            return Err(failed);
        }
        Ok(())
    }
}

/// 실제 뒤 문단이 계획한 뒤 문단에 단 정의 하나만 머리에 더한 모양인지 확인한다.
fn installs_columns(planned: &Paragraph, installed: &Paragraph) -> bool {
    let units = COLUMN_DEF_UNITS;
    installed.text == planned.text
        && character_shapes(installed) == character_shapes(planned)
        && installed.para_shape_id == planned.para_shape_id
        && installed.style_id == planned.style_id
        && matches!(installed.controls.as_slice(), [Control::ColumnDef(_)])
        && installed.ctrl_data_records.len() == 1
        && installed.column_type == ColumnBreakType::MultiColumn
        && installed.raw_break_type == MULTI_COLUMN_BREAK
        && Some(installed.char_count) == planned.char_count.checked_add(units)
        && installed.char_offsets.len() == planned.char_offsets.len()
        && installed.char_offsets.iter().zip(&planned.char_offsets).all(|(&after, &before)| {
            before.checked_add(units) == Some(after)
        })
}

#[cfg(test)]
mod tests {
    use crate::{
        BodyParagraph, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, new_document,
        open_document,
    };

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn at(paragraph: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: BodyParagraph { paragraph, ..FIRST }, byte }
    }

    #[test]
    fn n021_multi_column_break_starts_a_new_column_region_and_reopens() {
        let mut source = new_document(NewDocument::default()).unwrap();
        source.inner.core.insert_text_native(0, 0, 0, "한 단 영역🙂두 단 영역").unwrap();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let split = at(0, "한 단 영역🙂".len());
            assert_eq!(document.region_columns_at(FIRST), Ok((1, PageLength(0))));
            assert!(document.can_insert_multi_column_break(split), "{format:?}");
            // 바이트 1은 세 바이트 글자 "한"의 한가운데라 글자 경계가 아니다.
            assert_eq!(
                document.insert_multi_column_break(at(0, 1), 2, PageLength(1200)),
                Err(EditDocumentError::InvalidRange),
            );
            assert_eq!(document.insert_multi_column_break(split, 0, PageLength(0)), Err(EditDocumentError::InvalidRange));
            assert_eq!(
                document.insert_multi_column_break(split, 2, PageLength(u32::MAX)),
                Err(EditDocumentError::InvalidRange),
            );
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}: rejected input changes nothing");

            let applied = document
                .insert_multi_column_break(split, 2, PageLength(1200))
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(applied.insertion_end, Some(at(1, 0)));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                assert_eq!(document.paragraph_text(FIRST).unwrap(), "한 단 영역🙂");
                assert_eq!(document.paragraph_text(at(1, 0).paragraph).unwrap(), "두 단 영역");
                assert_eq!(document.region_columns_at(FIRST), Ok((1, PageLength(0))), "{format:?}: earlier region kept");
                assert_eq!(document.region_columns_at(at(1, 0).paragraph), Ok((2, PageLength(1200))), "{format:?}");
                let upper = document.caret_rect(at(0, 0)).unwrap();
                let lower = document.caret_rect(at(1, 0)).unwrap();
                assert_eq!(upper.page_index, lower.page_index, "{format:?}: short text stays on one page");
                assert!(lower.y > upper.y, "{format:?}: the new region starts below");
            }
            // 새 영역에서 단 나누기는 이제 다음 단으로 간다.
            assert!(document.can_insert_column_break(at(1, "두 단".len())), "{format:?}");
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn n021_multi_column_break_back_to_one_column_ends_the_region() {
        let mut source = new_document(NewDocument::default()).unwrap();
        source.inner.core.insert_text_native(0, 0, 0, "두 단 본문|한 단 꼬리").unwrap();
        assert_eq!(source.set_section_columns(0, 2, PageLength(1200)), Ok(true));
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let split = at(0, "두 단 본문|".len());
            assert_eq!(document.region_columns_at(FIRST), Ok((2, PageLength(1200))));
            // 한 단으로 돌아갈 때 간격은 0으로 맞춘다.
            document.insert_multi_column_break(split, 1, PageLength(1200)).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for document in [&document, &reopened] {
                assert_eq!(document.region_columns_at(at(1, 0).paragraph), Ok((1, PageLength(0))), "{format:?}");
                // 한글처럼 한 단 영역에서도 단을 나눌 수 있다(다음 단은 다음 쪽).
                assert!(document.can_insert_column_break(at(1, "한".len())), "{format:?}: a one-column region breaks too");
            }
        }
    }
}
