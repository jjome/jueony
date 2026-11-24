use ::rhwp::{
    model::{
        control::{Control, Field, FieldType, CTRL_CHAR_CODE_UNITS},
        paragraph::{CharShapeRef, FieldRange, Paragraph},
        raw_provenance::section_model_digest,
    },
    DocumentCore,
};

use super::{
    has_unmapped_annotations, has_unmapped_paragraph_metadata,
    preservation::{character_shapes, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild},
    EngineDocument,
};
use crate::{BodyMemo, BodyMemoAddress, BodyMemoError, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn body_memos(&self) -> Result<Vec<BodyMemo>, BodyMemoError> {
        let mut memos = Vec::new();
        for (section, value) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in value.paragraphs.iter().enumerate() {
                let anchor = BodyParagraph { section, paragraph };
                for range in owner.field_ranges.iter().filter(|range| is_point(range)) {
                    let Some(Control::Field(field)) = owner.controls.get(range.control_idx) else { continue };
                    if field.field_type != FieldType::Memo {
                        continue;
                    }
                    let byte = owner.text.char_indices().map(|(byte, _)| byte)
                        .chain(std::iter::once(owner.text.len())).nth(range.start_char_idx)
                        .ok_or(BodyMemoError::UnsupportedContent)?;
                    let author = field.command.strip_prefix("MEMO/").and_then(|rest| rest.split('/').nth(4)).unwrap_or("");
                    memos.push(BodyMemo {
                        address: BodyMemoAddress { anchor, control: range.control_idx, field_id: field.field_id },
                        position: TextPosition { paragraph: anchor, byte },
                        author: author.to_owned(),
                        text: field.memo_paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("\n"),
                    });
                }
            }
        }
        Ok(memos)
    }

    pub(crate) fn update_body_memo(&mut self, address: BodyMemoAddress, text: &str) -> Result<bool, BodyMemoError> {
        if text.is_empty() || text.encode_utf16().count() > 4000 || text.chars().any(char::is_control) {
            return Err(BodyMemoError::InvalidText);
        }
        let (_, _, field) = self.memo_target(address)?;
        let [memo] = field.memo_paragraphs.as_slice() else { return Err(BodyMemoError::UnsupportedContent) };
        if memo.char_shapes.len() != 1 || !memo.controls.is_empty() || !memo.tab_extended.is_empty()
            || has_unmapped_annotations(memo)
        {
            return Err(BodyMemoError::UnsupportedContent);
        }
        if memo.text == text {
            return Ok(false);
        }
        let before = memo.text.clone();
        self.edit_memo(address, false, |owner| {
            let Control::Field(field) = &mut owner.controls[address.control] else {
                return Err(BodyMemoError::NotFound);
            };
            let memo = &mut field.memo_paragraphs[0];
            let char_shape_id = memo.char_shapes[0].char_shape_id;
            memo.delete_text_at(0, memo.text.chars().count());
            memo.insert_text_at(0, text);
            memo.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id }];
            memo.invalidate_layout_inputs();
            Ok(())
        }, |core| {
            core.update_comment_text_v1(address.field_id, &before, text).map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        })?;
        Ok(true)
    }

    pub(crate) fn delete_body_memo(&mut self, address: BodyMemoAddress) -> Result<(), BodyMemoError> {
        let (owner, range, _) = self.memo_target(address)?;
        if owner.field_ranges.len() != 1
            || has_unmapped_paragraph_metadata(owner)
            || owner.text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
            || owner.ctrl_data_records.len() > owner.controls.len()
            || !owner.controls.iter().enumerate().all(|(index, ctrl)| {
                index == address.control || matches!(ctrl, Control::SectionDef(_) | Control::ColumnDef(_))
            })
        {
            return Err(BodyMemoError::UnsupportedContent);
        }
        let scalar = range.start_char_idx;
        self.edit_memo(address, true, |owner| {
            let styles = character_shapes(owner).ok_or(BodyMemoError::UnsupportedContent)?;
            let units = u32::try_from(owner.text.encode_utf16().count()).map_err(|_| BodyMemoError::UnsupportedContent)?;
            let control_units = u32::try_from(owner.controls.len()).map_err(|_| BodyMemoError::UnsupportedContent)?
                .checked_mul(CTRL_CHAR_CODE_UNITS).ok_or(BodyMemoError::UnsupportedContent)?;
            let before_end = units.checked_add(control_units).and_then(|value| value.checked_add(CTRL_CHAR_CODE_UNITS))
                .ok_or(BodyMemoError::UnsupportedContent)?;
            let point_end = owner.char_offsets.get(scalar).copied().unwrap_or(before_end);
            let previous_end = if scalar == 0 {
                0
            } else {
                let previous = scalar - 1;
                let ch = owner.text.chars().nth(previous).ok_or(BodyMemoError::UnsupportedContent)?;
                owner.char_offsets[previous].checked_add(ch.len_utf16() as u32).ok_or(BodyMemoError::UnsupportedContent)?
            };
            let slots = 2 * CTRL_CHAR_CODE_UNITS;
            let point_start = point_end.checked_sub(slots).filter(|&value| value >= previous_end)
                .ok_or(BodyMemoError::UnsupportedContent)?;
            let shift = |position: &mut u32| {
                if *position > point_start {
                    *position = position.saturating_sub(slots).max(point_start);
                }
            };
            owner.char_offsets.iter_mut().for_each(shift);
            let shapes = std::mem::take(&mut owner.char_shapes);
            for mut shape in shapes {
                shift(&mut shape.start_pos);
                if owner.char_shapes.last().is_some_and(|last| last.start_pos == shape.start_pos) {
                    owner.char_shapes.pop();
                }
                owner.char_shapes.push(shape);
            }
            owner.char_count = before_end - slots + 1;
            owner.field_ranges.clear();
            owner.controls.remove(address.control);
            if address.control < owner.ctrl_data_records.len() {
                owner.ctrl_data_records.remove(address.control);
            }
            owner.invalidate_layout_inputs();
            if character_shapes(owner).as_ref() != Some(&styles) {
                return Err(BodyMemoError::UnsupportedContent);
            }
            Ok(())
        }, |core| {
            core.remove_comment_v1(address.field_id).map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        })
    }

    fn memo_target(&self, address: BodyMemoAddress) -> Result<(&Paragraph, &FieldRange, &Field), BodyMemoError> {
        let owner = super::body_paragraph(&self.core, address.anchor).ok_or(BodyMemoError::NotFound)?;
        let Some(Control::Field(field)) = owner.controls.get(address.control) else { return Err(BodyMemoError::NotFound) };
        if field.field_type != FieldType::Memo || field.field_id != address.field_id {
            return Err(BodyMemoError::NotFound);
        }
        let mut ranges = owner.field_ranges.iter().enumerate().filter(|(_, range)| range.control_idx == address.control);
        let (range_index, range) = ranges.next().ok_or(BodyMemoError::UnsupportedContent)?;
        let mut fields = self.core.collect_all_fields().into_iter().filter(|info| info.field.field_id == address.field_id);
        let info = fields.next().ok_or(BodyMemoError::UnsupportedContent)?;
        if ranges.next().is_some() || !is_point(range) || range.start_char_idx > owner.text.chars().count()
            || fields.next().is_some() || info.location.section_index != address.anchor.section
            || info.location.para_index != address.anchor.paragraph || !info.location.nested_path.is_empty()
            || info.field_range_index != range_index
        {
            return Err(BodyMemoError::UnsupportedContent);
        }
        Ok((owner, range, field))
    }

    fn edit_memo(
        &mut self, address: BodyMemoAddress, repaginates: bool,
        prepare: impl FnOnce(&mut Paragraph) -> Result<(), BodyMemoError>,
        apply: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<(), BodyMemoError> {
        let BodyParagraph { section: section_index, paragraph: paragraph_index } = address.anchor;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(BodyMemoError::UnsupportedContent);
        }
        prepare(&mut expected.paragraphs[paragraph_index])?;
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            apply(core)?;
            let document = core.document();
            let actual = &document.sections[section_index];
            if repaginates {
                for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                    before.line_segs.clone_from(&after.line_segs);
                    before.hwpx_axis_shift = after.hwpx_axis_shift;
                    before.layout_only_fill_lines = after.layout_only_fill_lines;
                    before.stored_text_partition_dirty = after.stored_text_partition_dirty;
                }
            }
            if section_model_digest(actual) != section_model_digest(&expected)
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => BodyMemoError::RecoveryFailed,
            _ => BodyMemoError::UpdateFailed,
        })
    }
}

fn is_point(range: &FieldRange) -> bool {
    range.start_char_idx == range.end_char_idx && range.inner_slot_count == 0
}

pub(super) fn is_memo_control(control: &Control) -> bool {
    matches!(control, Control::Field(field) if field.field_type == FieldType::Memo)
}

pub(super) fn only_point_memo_ranges(paragraph: &Paragraph) -> bool {
    paragraph.field_ranges.iter().all(|range| {
        is_point(range) && paragraph.controls.get(range.control_idx).is_some_and(is_memo_control)
    }) && paragraph.controls.iter().enumerate().filter(|(_, control)| is_memo_control(control))
        .all(|(index, _)| paragraph.field_ranges.iter().filter(|range| range.control_idx == index).count() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    #[test]
    fn point_memo_update_and_delete_preserve_text_author_and_anchor() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "가😀나다다른구역").unwrap();
        core.insert_section_break_native(0, 0, 4).unwrap();
        core.insert_comment_at_cursor_v1(0, 0, 2, "원래 메모", "작성자").unwrap();
        core.insert_comment_at_cursor_v1(1, 0, 1, "다른 메모", "다른 작성자").unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let position = TextPosition { paragraph: anchor, byte: "가😀".len() };
        for storage in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&fixture.encode(storage).unwrap()).unwrap();
            let memos = document.body_memos().unwrap();
            assert_eq!(memos.len(), 2);
            let original = &memos[0];
            let neighbor = &memos[1];
            assert_eq!(original.position, position);
            assert_eq!(original.author, "작성자");
            assert_eq!(original.text, "원래 메모");
            assert!(document.caret_rect(position).is_ok());
            assert_eq!(document.update_body_memo(original.address, "줄\n바꿈"), Err(BodyMemoError::InvalidText));
            assert!(!document.update_body_memo(original.address, "원래 메모").unwrap());
            assert!(document.update_body_memo(original.address, "새 메모😀").unwrap());
            let mut document = open_document(&document.encode(storage).unwrap()).unwrap();
            let edited = document.body_memos().unwrap();
            assert_eq!(edited[0], BodyMemo { text: "새 메모😀".into(), ..original.clone() });
            assert_eq!(&edited[1], neighbor);
            let checkpoint = document.checkpoint().unwrap();
            document.delete_body_memo(edited[0].address).unwrap();
            let reopened = open_document(&document.encode(storage).unwrap()).unwrap();
            assert_eq!(reopened.body_memos().unwrap(), vec![neighbor.clone()]);
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "가😀나다");
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.body_memos().unwrap(), edited);
        }
    }
}
