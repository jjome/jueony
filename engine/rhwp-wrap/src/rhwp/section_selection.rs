//! 구역 설정 (한글 Ctrl+N,G)의 적용 범위 가운데 블록이 있을 때만 나오는 두 가지.
//!
//! 한글 2024에서 자동화로 재어 본 동작(12-12, `ModifySection`의 ApplyTo 1과 0):
//! - 선택된 문자열: 블록 앞과 뒤에서 구역을 나눠 블록만의 구역을 만들고 그 구역에만 설정을
//!   쓴다. 블록이 문단 가운데서 시작하거나 끝나면 그 문단을 쪼개고, 문단 처음이나 끝이면 문단은
//!   그대로 두고 문단 경계에서 나눈다(빈 문단이 생기지 않는다). 블록이 구역 처음이나 끝까지면 그쪽은
//!   나누지 않는다. 블록 안에 구역 경계가 있으면 문단은 그대로 둔 채 경계를 없애 한 구역으로 만든다.
//! - 선택된 구역: 블록이 걸친 구역마다 같은 설정을 쓴다. 블록이 둘 이상의 구역에 걸칠 때 나온다.
//!
//! 나뉜 뒤 구역은 엔진의 구역 나누기처럼 쪽·개체 번호를 앞에서 이어 받는다. 모든 단계는 한
//! 체크포인트 안에서 하고, 결과를 문서의 형식(새 문서면 HWP와 HWPX 둘 다)으로 저장해 다시 열어
//! 구역마다 문단과 설정이 예상과 같은지 확인한다. 어긋나면 편집 전으로 되돌린다.

use std::ops::RangeInclusive;

use ::rhwp::model::{control::Control, paragraph::{ColumnBreakType, Paragraph}, raw_provenance::record_digest};

use super::preservation::{
    character_shapes, copy_section_model, doc_info_can_rebuild, document_resource_state, other_section_state,
    raw_section_can_rebuild, resource_state,
};
use super::section_settings::{SectionPageStart, SectionSettings};
use super::{EngineDocument, parse_body_caret_rect, structurally_editable_paragraph, supports_plain_body_edit};
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, TextPosition};

/// Where a section boundary goes in one section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cut {
    /// Before a paragraph, which moves whole into the next section.
    Before(usize),
    /// Inside a paragraph at a UTF-8 byte, which splits it.
    Inside(usize, usize),
}

/// The cuts before and after the block `start..end` in a section whose paragraphs read `texts`,
/// as Hangul makes them: a block that starts at a paragraph's end starts at the next paragraph,
/// and an edge at the section's start or end needs no cut.
fn block_cuts(texts: &[String], start: (usize, usize), end: (usize, usize)) -> Result<(Option<Cut>, Option<Cut>), EditDocumentError> {
    use EditDocumentError::InvalidRange;
    let text = |index: usize| texts.get(index).map(String::as_str).ok_or(InvalidRange);
    let (mut first, mut byte) = start;
    let (last, end_byte) = end;
    if !text(first)?.is_char_boundary(byte) || !text(last)?.is_char_boundary(end_byte) || (first, byte) >= (last, end_byte) {
        return Err(InvalidRange);
    }
    if byte == text(first)?.len() && first + 1 < texts.len() {
        first += 1;
        byte = 0;
    }
    if (first, byte) >= (last, end_byte) {
        // Only a paragraph break was selected.
        return Err(InvalidRange);
    }
    let before = match (first, byte) {
        (0, 0) => None,
        (first, 0) => Some(Cut::Before(first)),
        (first, byte) => Some(Cut::Inside(first, byte)),
    };
    let after = if end_byte == 0 {
        Some(Cut::Before(last))
    } else if end_byte == text(last)?.len() {
        (last + 1 < texts.len()).then_some(Cut::Before(last + 1))
    } else {
        Some(Cut::Inside(last, end_byte))
    };
    Ok((before, after))
}

/// The paragraph texts of each section the cuts leave, in order.
fn pieces(texts: &[String], before: Option<Cut>, after: Option<Cut>) -> Vec<Vec<String>> {
    let mut sections = vec![texts.to_vec()];
    // The later cut first, so the earlier one's indices still hold in the first piece.
    for cut in [after, before].into_iter().flatten() {
        let current = sections.remove(0);
        let (left, right) = match cut {
            Cut::Before(index) => (current[..index].to_vec(), current[index..].to_vec()),
            Cut::Inside(index, byte) => {
                let mut left = current[..=index].to_vec();
                let mut right = current[index..].to_vec();
                left[index].truncate(byte);
                right[0] = current[index][byte..].to_owned();
                (left, right)
            }
        };
        sections.insert(0, right);
        sections.insert(0, left);
    }
    sections
}

fn texts_of(document: &EngineDocument, section: usize) -> Option<Vec<String>> {
    let section = document.core.document().sections.get(section)?;
    Some(section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect())
}

fn model_digest(paragraph: &Paragraph) -> [u8; 32] {
    let mut paragraph = paragraph.clone();
    paragraph.line_segs.clear();
    paragraph.layout_only_fill_lines = 0;
    paragraph.hwpx_axis_shift = Default::default();
    record_digest(&paragraph)
}

/// A section the selection edits may restructure: plain body paragraphs in one column, with
/// the section's definitions only on its first paragraph.
fn plain_section(document: &::rhwp::model::document::Document, index: usize) -> bool {
    let Some(section) = document.sections.get(index) else { return false };
    let definition = &section.section_def;
    definition.text_direction == 0 && definition.master_pages.is_empty() && !definition.line_numbers.enabled
        && definition.extra_child_records.is_empty()
        && section.paragraphs.iter().all(supports_plain_body_edit)
        && section.paragraphs.iter().enumerate().all(|(paragraph, body)| body.controls.iter().all(|control| match control {
            Control::SectionDef(_) => paragraph == 0,
            Control::ColumnDef(columns) => paragraph == 0 && columns.column_count == 1,
            _ => false,
        }))
        && raw_section_can_rebuild(section, &copy_section_model(section))
}

/// The settings a section split off the end of `original` starts with: the engine's split
/// continues the page and object numbers instead of restarting them.
fn continued(original: SectionSettings) -> SectionSettings {
    SectionSettings { page_start: SectionPageStart::Continue, picture_start: 0, table_start: 0, equation_start: 0, ..original }
}

impl EngineDocument {
    /// 선택된 구역: 구역 `sections`마다 `settings`를 쓴다. 하나라도 실패하면 아무것도 바꾸지 않는다.
    /// 바뀐 것이 있으면 `Ok(true)`.
    pub(crate) fn set_selected_sections_settings(
        &mut self, sections: RangeInclusive<usize>, settings: SectionSettings,
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed};
        let count = self.core.document().sections.len();
        if sections.is_empty() || *sections.end() >= count {
            return Err(InvalidRange);
        }
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let mut changed = false;
        let result = sections.clone().try_for_each(|index| {
            changed |= self.set_section_settings(index, settings)?;
            Ok::<(), EditDocumentError>(())
        }).and_then(|()| {
            let check = |document: &EngineDocument| sections.clone().all(|index| document.section_settings(index) == Ok(settings));
            check(self).then_some(()).ok_or(EditFailed)?;
            for format in self.check_formats() {
                let reopened = EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                if !check(&reopened) || reopened.core.document().sections.len() != count {
                    return Err(EditFailed);
                }
            }
            Ok(())
        });
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| changed)
    }

    /// 선택된 문자열: 블록 `start..end`만의 구역을 만들어 `settings`를 쓴다. 그 구역의 처음을 돌려준다.
    pub(crate) fn set_selected_text_section_settings(
        &mut self, start: TextPosition, end: TextPosition, settings: SectionSettings,
    ) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let first = start.paragraph.section;
        let last = end.paragraph.section;
        let count = self.core.document().sections.len();
        if first > last || last >= count {
            return Err(InvalidRange);
        }
        // Everything the block covers, as one section's paragraphs, and the block in it.
        let mut texts = Vec::new();
        let mut end_paragraph = end.paragraph.paragraph;
        for index in first..=last {
            let section = texts_of(self, index).ok_or(InvalidRange)?;
            if index < last {
                end_paragraph += section.len();
            }
            texts.extend(section);
        }
        if (first..=last).any(|index| !plain_section(self.core.document(), index)) || !doc_info_can_rebuild(self.core.document()) {
            return Err(UnsupportedContent);
        }
        let (before, after) = block_cuts(&texts, (start.paragraph.paragraph, start.byte), (end_paragraph, end.byte))?;
        let expected = pieces(&texts, before, after);
        let middle = first + usize::from(before.is_some());
        let originals = (0..count).map(|index| self.section_settings(index)).collect::<Result<Vec<_>, _>>()?;
        let outside = |index: usize| index < first || index > last;
        let others: Vec<String> = (0..count).filter(|index| outside(*index))
            .flat_map(|index| texts_of(self, index).unwrap_or_default()).collect();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            for right in (first + 1..=last).rev() {
                self.absorb_next_section(right - 1)?;
            }
            for cut in [after, before].into_iter().flatten() {
                match cut {
                    Cut::Before(paragraph) => self.insert_section_break_before(BodyParagraph { section: first, paragraph })?,
                    Cut::Inside(paragraph, byte) => {
                        self.insert_section_break(TextPosition { paragraph: BodyParagraph { section: first, paragraph }, byte })?;
                    }
                }
            }
            self.set_section_settings(middle, settings)?;
            let left = originals[first];
            let check = |document: &EngineDocument| -> bool {
                let sections = document.core.document().sections.len();
                let pieces = expected.len();
                sections + (last - first) + 1 == count + pieces
                    && expected.iter().enumerate().all(|(offset, texts)| texts_of(document, first + offset).as_ref() == Some(texts))
                    && document.section_settings(middle) == Ok(settings)
                    && (before.is_none() || document.section_settings(first) == Ok(left))
                    && (after.is_none() || document.section_settings(first + pieces - 1) == Ok(continued(left)))
                    && (0..first).all(|index| document.section_settings(index) == Ok(originals[index]))
                    && (last + 1..count).all(|index| document.section_settings(index + pieces - 1 - (last - first)) == Ok(originals[index]))
                    && (0..sections).filter(|index| *index < first || *index >= first + pieces)
                        .flat_map(|index| texts_of(document, index).unwrap_or_default()).eq(others.iter().cloned())
            };
            if !check(self) {
                return Err(EditFailed);
            }
            for format in self.check_formats() {
                let reopened = EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                if !check(&reopened) {
                    return Err(EditFailed);
                }
            }
            Ok(TextPosition { paragraph: BodyParagraph { section: middle, paragraph: 0 }, byte: 0 })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// The formats an edit is checked in: the document's own, or both for a new document.
    fn check_formats(&self) -> Vec<DocumentFormat> {
        match self.opened_format {
            Some(format) => vec![format],
            None => vec![DocumentFormat::Hwp, DocumentFormat::Hwpx],
        }
    }

    /// Starts a new section at body paragraph `at`, which moves whole with the rest of its section
    /// (Hangul's split at a paragraph boundary). The new section takes the current one's page setup
    /// and continues its numbers.
    fn insert_section_break_before(&mut self, at: BodyParagraph) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let BodyParagraph { section, paragraph: index } = at;
        let document = self.core.document();
        let original = document.sections.get(section).ok_or(InvalidRange)?;
        if index == 0 || index >= original.paragraphs.len() {
            return Err(InvalidRange);
        }
        let moved = structurally_editable_paragraph(&self.core, at)?;
        let setup = self.section_page_setup(section).map_err(|_| UnsupportedContent)?;
        if !super::page_setup::valid_geometry(setup) || !plain_section(document, section)
            || moved.column_type != ColumnBreakType::None || !doc_info_can_rebuild(document)
        {
            return Err(UnsupportedContent);
        }
        let earlier: Vec<_> = original.paragraphs[..index].iter().map(model_digest).collect();
        let later: Vec<_> = original.paragraphs[index + 1..].iter().map(model_digest).collect();
        let moved_text = moved.text.clone();
        let moved_shapes = character_shapes(moved).ok_or(UnsupportedContent)?;
        let (paragraph_shape, style) = (moved.para_shape_id, moved.style_id);
        let old_definition = record_digest(&original.section_def);
        let mut new_definition = original.section_def.clone();
        new_definition.page_num = 0;
        new_definition.page_num_type = 0;
        new_definition.flags &= !(3 << 20);
        new_definition.picture_num = 0;
        new_definition.table_num = 0;
        new_definition.equation_num = 0;
        let new_definition = record_digest(&new_definition);
        let mut properties = document.doc_properties.clone();
        properties.section_count = u16::try_from(document.sections.len() + 1).map_err(|_| UnsupportedContent)?;
        properties.raw_data = None;
        let neighbors = other_section_state(document, section);
        let resources = resource_state(document, &document.doc_info, &properties);
        self.atomic_edit(|core| {
            core.insert_section_break_native(section, index, 0).map_err(|_| UnsupportedContent)?;
            let document = core.document();
            let left = document.sections.get(section).ok_or(EditFailed)?;
            let right = document.sections.get(section + 1).ok_or(EditFailed)?;
            if record_digest(&left.section_def) != old_definition
                || record_digest(&right.section_def) != new_definition
                || left.paragraphs.len() != earlier.len()
                || right.paragraphs.len() != later.len() + 1
                || !left.paragraphs.iter().map(model_digest).eq(earlier)
                || !right.paragraphs[1..].iter().map(model_digest).eq(later)
                || other_section_state(document, section).into_iter().enumerate()
                    .filter(|(index, _)| *index != section).map(|(_, state)| state).ne(neighbors)
                || document_resource_state(document) != resources
            {
                return Err(EditFailed);
            }
            let first = &right.paragraphs[0];
            if first.text != moved_text || first.para_shape_id != paragraph_shape || first.style_id != style
                || character_shapes(first).as_deref() != Some(moved_shapes.as_slice())
                || first.column_type != ColumnBreakType::Section
                || !matches!(first.controls.as_slice(), [Control::SectionDef(definition), Control::ColumnDef(columns)]
                    if record_digest(definition.as_ref()) == new_definition && columns.column_count == 1)
            {
                return Err(EditFailed);
            }
            let end = left.paragraphs[index - 1].text.chars().count();
            let page = |section: usize, paragraph: usize, offset: usize| {
                core.get_cursor_rect_native(section, paragraph, offset).ok()
                    .and_then(|rect| parse_body_caret_rect(&rect)).map(|rect| rect.page_index)
            };
            let before = page(section, index - 1, end).ok_or(EditFailed)?;
            if before.checked_add(1) != page(section + 1, 0, 0) {
                return Err(EditFailed);
            }
            Ok(())
        })
    }

    /// Removes the boundary between section `left` and the next one without joining paragraphs:
    /// the next section's paragraphs follow `left`'s and take its settings (Hangul's 선택된 문자열
    /// over a section boundary).
    fn absorb_next_section(&mut self, left: usize) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let right = left + 1;
        let document = self.core.document();
        if right >= document.sections.len() {
            return Err(InvalidRange);
        }
        if !plain_section(document, left) || !plain_section(document, right) || !doc_info_can_rebuild(document) {
            return Err(UnsupportedContent);
        }
        let mut staged = document.clone();
        let mut moved = staged.sections.remove(right).paragraphs;
        let first = moved.first_mut().ok_or(UnsupportedContent)?;
        let shapes = character_shapes(first).ok_or(UnsupportedContent)?;
        let definitions = first.controls.len();
        let released = (definitions * 8) as u32;
        if first.text.is_empty() || definitions != 2 || first.char_offsets.first() != Some(&released) || !first.char_offsets.is_sorted() {
            return Err(UnsupportedContent);
        }
        first.controls.clear();
        first.ctrl_data_records.clear();
        for offset in &mut first.char_offsets {
            *offset -= released;
        }
        if let Some(start) = first.char_shapes.iter().rposition(|shape| shape.start_pos <= released) {
            first.char_shapes.drain(..start);
        }
        for shape in &mut first.char_shapes {
            shape.start_pos = shape.start_pos.saturating_sub(released);
        }
        first.char_count = first.char_count.checked_sub(released).ok_or(UnsupportedContent)?;
        first.control_mask &= !(1 << 2);
        first.column_type = ColumnBreakType::None;
        first.raw_break_type = 0;
        first.page_break_synthesized = false;
        first.invalidate_layout_inputs();
        if character_shapes(first).as_deref() != Some(shapes.as_slice()) {
            return Err(UnsupportedContent);
        }
        let mut expected = texts_of(self, left).ok_or(InvalidRange)?;
        expected.extend(moved.iter().map(|paragraph| paragraph.text.clone()));
        let target = staged.sections.get_mut(left).ok_or(InvalidRange)?;
        target.paragraphs.extend(moved);
        target.raw_stream = None;
        target.raw_provenance = None;
        staged.doc_properties.section_count = u16::try_from(staged.sections.len()).map_err(|_| UnsupportedContent)?;
        staged.doc_properties.raw_data = None;
        staged.doc_info.raw_stream_dirty = true;
        let settings = self.section_settings(left)?;
        let count = staged.sections.len();
        self.core.set_document(staged);
        (texts_of(self, left) == Some(expected)
            && self.core.document().sections.len() == count
            && self.section_settings(left) == Ok(settings)
            && plain_section(self.core.document(), left))
            .then_some(()).ok_or(EditFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, NewDocument};

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn strings(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    fn at(section: usize, paragraph: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: BodyParagraph { section, paragraph }, byte }
    }

    fn settings() -> SectionSettings {
        SectionSettings {
            page_start: SectionPageStart::Number(5),
            picture_start: 0,
            table_start: 0,
            equation_start: 0,
            hide_first_header: true,
            hide_first_footer: false,
            hide_first_master_page: false,
            hide_first_border: false,
            hide_first_fill: false,
            hide_empty_lines: false,
            column_spacing: crate::PageLength(1134),
        }
    }

    /// Three paragraphs in one section, as in the document measured in Hangul.
    fn three_paragraphs() -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "첫문단가나다").unwrap();
        core.split_paragraph_native(0, 0, 6, None).unwrap();
        core.insert_text_native(0, 1, 0, "둘째라마바사").unwrap();
        core.split_paragraph_native(0, 1, 6, None).unwrap();
        core.insert_text_native(0, 2, 0, "셋째아자차").unwrap();
        document
    }

    fn all_texts(document: &crate::Document) -> Vec<Vec<String>> {
        let inner = &document.inner;
        (0..inner.core.document().sections.len()).map(|index| texts_of(inner, index).unwrap()).collect()
    }

    #[test]
    fn cuts_follow_hangul_at_paragraph_edges() {
        let texts = strings(&["첫문단가나다", "둘째라마바사", "셋째아자차"]);
        let byte = |text: &str, chars: usize| text.char_indices().nth(chars).map_or(text.len(), |(index, _)| index);
        let two = byte(&texts[1], 2);
        let four = byte(&texts[1], 4);
        // Inside one paragraph: 둘째 | 라마 | 바사.
        assert_eq!(block_cuts(&texts, (1, two), (1, four)), Ok((Some(Cut::Inside(1, two)), Some(Cut::Inside(1, four)))));
        assert_eq!(pieces(&texts, Some(Cut::Inside(1, two)), Some(Cut::Inside(1, four))),
            vec![strings(&["첫문단가나다", "둘째"]), strings(&["라마"]), strings(&["바사", "셋째아자차"])]);
        // A whole paragraph moves whole; no empty paragraph appears.
        let whole = block_cuts(&texts, (1, 0), (1, texts[1].len())).unwrap();
        assert_eq!(whole, (Some(Cut::Before(1)), Some(Cut::Before(2))));
        assert_eq!(pieces(&texts, whole.0, whole.1),
            vec![strings(&["첫문단가나다"]), strings(&["둘째라마바사"]), strings(&["셋째아자차"])]);
        // Ending at the next paragraph's start is the same block.
        assert_eq!(block_cuts(&texts, (0, texts[0].len()), (2, 0)), Ok(whole));
        // From the section's start, and to its end, need no cut there.
        assert_eq!(block_cuts(&texts, (0, 0), (0, 3)), Ok((None, Some(Cut::Inside(0, 3)))));
        assert_eq!(block_cuts(&texts, (2, byte(&texts[2], 2)), (2, texts[2].len())), Ok((Some(Cut::Inside(2, byte(&texts[2], 2))), None)));
        // Nothing, a bare paragraph break, or a broken character is refused.
        assert_eq!(block_cuts(&texts, (1, two), (1, two)), Err(EditDocumentError::InvalidRange));
        assert_eq!(block_cuts(&texts, (0, texts[0].len()), (1, 0)), Err(EditDocumentError::InvalidRange));
        assert_eq!(block_cuts(&texts, (1, 1), (1, four)), Err(EditDocumentError::InvalidRange));
    }

    #[test]
    fn selected_text_becomes_its_own_section_in_both_formats() {
        let source = three_paragraphs();
        let second = "둘째라마바사";
        let byte = |chars: usize| second.char_indices().nth(chars).unwrap().0;
        let cases = [
            ((1, byte(2)), (1, byte(4)), vec![strings(&["첫문단가나다", "둘째"]), strings(&["라마"]), strings(&["바사", "셋째아자차"])], 1),
            ((1, 0), (1, second.len()), vec![strings(&["첫문단가나다"]), strings(&[second]), strings(&["셋째아자차"])], 1),
            ((0, 0), (1, byte(2)), vec![strings(&["첫문단가나다", "둘째"]), strings(&["라마바사", "셋째아자차"])], 0),
            ((1, byte(4)), (2, "셋째아자차".len()), vec![strings(&["첫문단가나다", "둘째라마"]), strings(&["바사", "셋째아자차"])], 1),
        ];
        for format in FORMATS {
            for (start, end, expected, middle) in &cases {
                let mut document = open_document(&source.encode(format).unwrap()).unwrap();
                let base = document.section_settings(0).unwrap();
                let caret = document.inner.set_selected_text_section_settings(at(0, start.0, start.1), at(0, end.0, end.1), settings());
                assert_eq!(caret, Ok(at(*middle, 0, 0)), "{format:?} {start:?}");
                assert_eq!(&all_texts(&document), expected, "{format:?} {start:?}");
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(&all_texts(&reopened), expected, "{format:?} {start:?}");
                for index in 0..expected.len() {
                    let wanted = if index == *middle { settings() } else if index < *middle { base } else { continued(base) };
                    assert_eq!(reopened.section_settings(index), Ok(wanted), "{format:?} {start:?} {index}");
                }
            }
        }
    }

    #[test]
    fn selected_text_over_a_section_boundary_keeps_its_paragraphs() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "영구역일구역").unwrap();
        core.insert_section_break_native(0, 0, 3).unwrap();
        core.insert_section_break_native(1, 0, 3).unwrap();
        core.insert_text_native(2, 0, 0, "이구역").unwrap();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            assert_eq!(all_texts(&document), vec![strings(&["영구역"]), strings(&["일구역"]), strings(&["이구역"])]);
            let third = document.section_settings(2).unwrap();
            // 구역 → 일구 of the next section: 영 | 구역 / 일구 | 역.
            let start = at(0, 0, "영".len());
            let end = at(1, 0, "일구".len());
            assert_eq!(document.inner.set_selected_text_section_settings(start, end, settings()), Ok(at(1, 0, 0)), "{format:?}");
            let expected = vec![strings(&["영"]), strings(&["구역", "일구"]), strings(&["역"]), strings(&["이구역"])];
            assert_eq!(all_texts(&document), expected, "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(all_texts(&reopened), expected, "{format:?}");
            assert_eq!(reopened.section_settings(1), Ok(settings()), "{format:?}");
            assert_eq!(reopened.section_settings(3), Ok(third), "{format:?}");
        }
    }

    #[test]
    fn selected_sections_all_take_the_settings_or_none_do() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "가나다").unwrap();
        core.insert_section_break_native(0, 0, 1).unwrap();
        core.insert_section_break_native(1, 0, 1).unwrap();
        for format in FORMATS {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let last = document.section_settings(2).unwrap();
            assert_eq!(document.inner.set_selected_sections_settings(0..=1, settings()), Ok(true), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_settings(0), Ok(settings()));
            assert_eq!(reopened.section_settings(1), Ok(settings()));
            assert_eq!(reopened.section_settings(2), Ok(last));
            assert_eq!(document.inner.set_selected_sections_settings(0..=1, settings()), Ok(false));
            let before = document.encode(format).unwrap();
            assert_eq!(document.inner.set_selected_sections_settings(1..=3, settings()), Err(EditDocumentError::InvalidRange));
            let bad = SectionSettings { page_start: SectionPageStart::Number(0), ..settings() };
            assert_eq!(document.inner.set_selected_sections_settings(1..=2, bad), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
        }
    }

    #[test]
    fn a_refused_selection_changes_nothing() {
        let mut document = three_paragraphs();
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        let second = "둘째라마바사";
        assert_eq!(document.inner.set_selected_text_section_settings(at(0, 1, 1), at(0, 1, second.len()), settings()),
            Err(EditDocumentError::InvalidRange));
        assert_eq!(document.inner.set_selected_text_section_settings(at(0, 1, 3), at(0, 1, 3), settings()),
            Err(EditDocumentError::InvalidRange));
        assert_eq!(document.inner.set_selected_text_section_settings(at(0, 0, 0), at(1, 0, 0), settings()),
            Err(EditDocumentError::InvalidRange));
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
    }
}
