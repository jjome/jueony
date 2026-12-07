//! 글자 모양's 확장 settings for body text: 그림자, 밑줄 and 취소선 모양, 외곽선, 강조점 and 커닝.

use std::collections::HashMap;

use ::rhwp::model::{
    document::Document,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{CharShape, CharShapeMods},
};

use super::body_fonts::effective_shape_ids;
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::{character_shapes_match, replacement_source, structurally_editable_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyCharacterEffects, CharacterFormatQueryError, EditDocumentError, TextPosition, TextRange};

/// Whether every value lies in the range Hangul's 글자 모양 accepts.
fn effects_in_range(effects: &BodyCharacterEffects) -> bool {
    effects.outline <= 6 && effects.shadow <= 2 && effects.underline_shape <= 10 && effects.strike_shape <= 10
        && effects.emphasis <= 6
        && (-100..=100).contains(&effects.shadow_x) && (-100..=100).contains(&effects.shadow_y)
}

fn colour([red, green, blue]: [u8; 3]) -> u32 {
    u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16)
}

fn rgb(colour: u32) -> [u8; 3] {
    [colour as u8, (colour >> 8) as u8, (colour >> 16) as u8]
}

fn css([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

fn read_effects(shape: &CharShape) -> BodyCharacterEffects {
    BodyCharacterEffects {
        outline: shape.outline_type,
        shadow: shape.shadow_type,
        shadow_x: shape.shadow_offset_x,
        shadow_y: shape.shadow_offset_y,
        shadow_color: rgb(shape.shadow_color),
        underline_shape: shape.underline_shape,
        underline_color: rgb(shape.underline_color),
        strike_shape: shape.strike_shape,
        strike_color: rgb(shape.strike_color),
        emphasis: shape.emphasis_dot,
        kerning: shape.kerning,
    }
}

impl EngineDocument {
    pub(crate) fn body_character_effects_at(&self, position: TextPosition) -> Result<BodyCharacterEffects, CharacterFormatQueryError> {
        self.body_character_shape_at(position).map(read_effects)
    }

    pub(crate) fn set_body_character_effects(
        &mut self, range: TextRange, effects: BodyCharacterEffects,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if !effects_in_range(&effects) {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = range.paragraph;
        let paragraph = structurally_editable_paragraph(&self.core, target)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let document = self.core.document();
        let resources = &document.doc_info;
        let mut receipt = AppliedEdit { changed: false, affected_from: target, insertion_end: None };
        let start = before.chars().count();
        let end = start + selected.chars().count();
        if start == end || character_shapes_match(&self.core, paragraph, start..end, &|shape| Ok(read_effects(shape) == effects))? {
            return Ok(receipt);
        }

        let section = &document.sections[target.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = CharShapeMods {
            outline_type: Some(effects.outline),
            shadow_type: Some(effects.shadow),
            shadow_offset_x: Some(effects.shadow_x),
            shadow_offset_y: Some(effects.shadow_y),
            shadow_color: Some(colour(effects.shadow_color)),
            underline_shape: Some(effects.underline_shape),
            underline_color: Some(colour(effects.underline_color)),
            strike_shape: Some(effects.strike_shape),
            strike_color: Some(colour(effects.strike_color)),
            emphasis_dot: Some(effects.emphasis),
            kerning: Some(effects.kerning),
            ..CharShapeMods::default()
        };
        let mut planned = Document { doc_info: resources.clone(), ..Document::default() };
        // Resolve reuse with the same rules as the engine, including style-owned IDs.
        let mut mapped = HashMap::new();
        for id in effective_shape_ids(paragraph).skip(start).take(end - start) {
            if mapped.contains_key(&id) {
                continue;
            }
            let source = resources.char_shapes.get(id as usize).ok_or(EditDocumentError::UnsupportedContent)?;
            let replacement = planned.find_or_create_char_shape(id, &mods);
            let mut actual = planned.doc_info.char_shapes[replacement as usize].clone();
            actual.raw_data = None;
            if record_digest(&actual) != record_digest(&mods.apply_to(source)) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            mapped.insert(id, replacement);
        }
        if planned.doc_info.char_shapes.len() != resources.char_shapes.len() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let expected_resources = document_resource_state_with_doc_info(document, &planned.doc_info);
        drop(planned);
        let other_sections = other_section_state(document, target.section);
        let raw = resources.raw_stream.as_deref().map(bytes_digest);
        let seal = resources.raw_provenance.clone();
        let properties = serde_json::json!({
            "outlineType": effects.outline,
            "shadowType": effects.shadow,
            "shadowOffsetX": effects.shadow_x,
            "shadowOffsetY": effects.shadow_y,
            "shadowColor": css(effects.shadow_color),
            "underlineShape": effects.underline_shape,
            "underlineColor": css(effects.underline_color),
            "strikeShape": effects.strike_shape,
            "strikeColor": css(effects.strike_color),
            "emphasisDot": effects.emphasis,
            "kerning": effects.kerning,
        }).to_string();

        self.atomic_edit(|core| {
            core.apply_char_format_native(target.section, target.paragraph, start, end, &properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let section = &document.sections[target.section];
            let actual = section.paragraphs.get(target.paragraph).ok_or(EditDocumentError::EditFailed)?;
            let expected_paragraph = &mut expected.paragraphs[target.paragraph];
            if !actual.char_shapes.is_sorted_by_key(|shape| shape.start_pos) {
                return Err(EditDocumentError::EditFailed);
            }
            for (offset, (old, new)) in effective_shape_ids(expected_paragraph).zip(effective_shape_ids(actual)).enumerate() {
                let wanted = if (start..end).contains(&offset) { mapped.get(&old).copied() } else { Some(old) };
                if Some(new) != wanted {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            expected_paragraph.char_shapes.clone_from(&actual.char_shapes);
            expected_paragraph.line_segs.clone_from(&actual.line_segs);
            expected_paragraph.layout_only_fill_lines = actual.layout_only_fill_lines;
            expected_paragraph.hwpx_axis_shift = actual.hwpx_axis_shift;
            if section_model_digest(section) != section_model_digest(&expected)
                || other_section_state(document, target.section) != other_sections
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        receipt.changed = true;
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, NewDocument};

    #[test]
    fn character_effects_change_only_the_range_and_survive_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라",
        }).unwrap();
        let at = |byte| TextPosition { paragraph: first, byte };
        let original = document.body_character_effects_at(at(0)).unwrap();
        let wanted = BodyCharacterEffects {
            outline: 1, shadow: 2, shadow_x: 15, shadow_y: -20, shadow_color: [10, 20, 30],
            underline_shape: 3, underline_color: [200, 0, 0], strike_shape: 2, strike_color: [0, 0, 200],
            emphasis: 1, kerning: true,
        };
        let range = TextRange { paragraph: first, bytes: 3..9 };
        // HWPX stores 취소선 모양 only on text that is struck through.
        document.set_body_strike(range.clone(), true).unwrap();
        assert_eq!(document.set_body_character_effects(range.clone(), BodyCharacterEffects { outline: 9, ..wanted }),
            Err(EditDocumentError::InvalidRange));
        assert!(document.set_body_character_effects(range.clone(), wanted).unwrap().changed);
        assert!(!document.set_body_character_effects(range, wanted).unwrap().changed);
        assert_eq!(document.body_character_effects_at(at(3)).unwrap(), wanted);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_character_effects_at(at(0)).unwrap(), original, "{format:?}");
            assert_eq!(reopened.body_character_effects_at(at(3)).unwrap(), wanted, "{format:?}");
            assert_eq!(reopened.body_character_effects_at(at(9)).unwrap(), original, "{format:?}");
        }
    }
}
