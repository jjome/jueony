//! 글자 모양's per-language 장평, 자간, 상대 크기 and 글자 위치 for body text.

use std::collections::HashMap;

use ::rhwp::model::{
    document::Document,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::CharShapeMods,
};

use super::body_fonts::effective_shape_ids;
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::{character_shapes_match, replacement_source, structurally_editable_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyCharacterMetrics, CharacterFormatQueryError, EditDocumentError, TextPosition, TextRange};

/// Whether every value lies in the range Hangul's 글자 모양 accepts.
fn metrics_in_range(metrics: &BodyCharacterMetrics) -> bool {
    metrics.ratios.iter().all(|value| (50..=200).contains(value))
        && metrics.spacings.iter().all(|value| (-50..=50).contains(value))
        && metrics.relative_sizes.iter().all(|value| (10..=250).contains(value))
        && metrics.offsets.iter().all(|value| (-100..=100).contains(value))
}

impl EngineDocument {
    pub(crate) fn body_character_metrics_at(&self, position: TextPosition) -> Result<BodyCharacterMetrics, CharacterFormatQueryError> {
        self.body_character_shape_at(position).map(|shape| BodyCharacterMetrics {
            ratios: shape.ratios,
            spacings: shape.spacings,
            relative_sizes: shape.relative_sizes,
            offsets: shape.char_offsets,
        })
    }

    pub(crate) fn set_body_character_metrics(
        &mut self, range: TextRange, metrics: BodyCharacterMetrics,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if !metrics_in_range(&metrics) {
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
        if start == end || character_shapes_match(&self.core, paragraph, start..end, &|shape| Ok(
            shape.ratios == metrics.ratios && shape.spacings == metrics.spacings
                && shape.relative_sizes == metrics.relative_sizes && shape.char_offsets == metrics.offsets
        ))? {
            return Ok(receipt);
        }

        let section = &document.sections[target.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = CharShapeMods {
            ratios: Some(metrics.ratios),
            spacings: Some(metrics.spacings),
            relative_sizes: Some(metrics.relative_sizes),
            char_offsets: Some(metrics.offsets),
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
            "ratios": metrics.ratios,
            "spacings": metrics.spacings,
            "relativeSizes": metrics.relative_sizes,
            "charOffsets": metrics.offsets,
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
    fn character_metrics_change_only_the_range_and_survive_saving() {
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: first, bytes: 0..0 },
            replacement: "가나다라",
        }).unwrap();
        let at = |byte| TextPosition { paragraph: first, byte };
        let original = document.body_character_metrics_at(at(0)).unwrap();
        let wanted = BodyCharacterMetrics { ratios: [80; 7], spacings: [-10; 7], relative_sizes: [120; 7], offsets: [5; 7] };
        let range = TextRange { paragraph: first, bytes: 3..9 };
        assert_eq!(document.set_body_character_metrics(range.clone(), BodyCharacterMetrics { ratios: [10; 7], ..wanted }),
            Err(EditDocumentError::InvalidRange));
        assert!(document.set_body_character_metrics(range.clone(), wanted).unwrap().changed);
        assert!(!document.set_body_character_metrics(range, wanted).unwrap().changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_character_metrics_at(at(0)).unwrap(), original, "{format:?}");
            assert_eq!(reopened.body_character_metrics_at(at(3)).unwrap(), wanted, "{format:?}");
            assert_eq!(reopened.body_character_metrics_at(at(9)).unwrap(), original, "{format:?}");
        }
    }
}
