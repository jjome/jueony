use std::collections::HashMap;

use ::rhwp::model::{
    document::Document,
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{CharShape, CharShapeMods},
};
use ::rhwp::serializer::doc_info::serialize_char_shape;

use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::{character_shapes_match, replacement_source, structurally_editable_paragraph, EngineDocument};
use crate::{AppliedEdit, CharacterFormatQueryError, EditDocumentError, TextPosition, TextRange};

impl EngineDocument {
    pub(crate) fn initialize_blank_fonts(&mut self, font_ids: [u16; 7]) -> Result<(), crate::CreateDocumentError> {
        let mut document = self.core.document().clone();
        if font_ids.iter().enumerate().any(|(language, id)| {
            document.doc_info.font_faces.get(language).and_then(|faces| faces.get(usize::from(*id))).is_none()
        }) {
            return Err(crate::CreateDocumentError);
        }
        for shape in &mut document.doc_info.char_shapes {
            if shape.font_ids != font_ids {
                shape.font_ids = font_ids;
                shape.raw_data = None;
                document.doc_info.raw_stream_dirty = true;
            }
        }
        self.core.set_document(document);
        Ok(())
    }
    pub(crate) fn font_declarations(&self, language: usize) -> Result<Vec<(u16, String)>, EditDocumentError> {
        if language >= 7 {
            return Err(EditDocumentError::InvalidRange);
        }
        let Some(faces) = self.core.document().doc_info.font_faces.get(language) else {
            return Ok(Vec::new());
        };
        faces.iter().enumerate().map(|(id, face)| {
            let id = u16::try_from(id).map_err(|_| EditDocumentError::UnsupportedContent)?;
            Ok((id, face.name.clone()))
        }).collect()
    }
    pub(crate) fn is_plain_ttf_font(&self, language: usize, id: u16) -> Result<bool, EditDocumentError> {
        use ::rhwp::model::style::FontTypeOrigin;
        use ::rhwp::serializer::doc_info::serialize_face_name;

        let font = self.core.document().doc_info.font_faces.get(language)
            .and_then(|faces| faces.get(usize::from(id))).ok_or(EditDocumentError::InvalidRange)?;
        if font.name.trim().is_empty() || font.name.len() > 512 || font.name.chars().any(char::is_control) {
            return Ok(false);
        }
        let native_face = serialize_face_name(font);
        Ok(font.alt_type == 1 && native_face.first() == Some(&1)
            && matches!(font.hwpx_type_origin.as_ref(), None | Some(FontTypeOrigin::TrueType))
            && !font.is_embedded && font.bin_item_id_ref.is_empty() && font.resolved_bin_data_id.is_none()
            && font.alt_name.is_none() && font.type_info.is_none()
            && font.default_name.is_none() && font.subst_font.is_none()
            && font.raw_data.as_ref().is_none_or(|raw| raw == &native_face))
    }

    pub(crate) fn body_font_ids_at(&self, position: TextPosition) -> Result<[u16; 7], CharacterFormatQueryError> {
        self.body_character_shape_at(position).map(|shape| shape.font_ids)
    }

    pub(crate) fn set_body_font_ids(
        &mut self, range: TextRange, font_ids: [u16; 7],
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        let paragraph = structurally_editable_paragraph(&self.core, target)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let document = self.core.document();
        let resources = &document.doc_info;
        if font_ids.iter().enumerate().any(|(language, &id)| {
            resources.font_faces.get(language).and_then(|faces| faces.get(usize::from(id))).is_none()
        }) {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut receipt = AppliedEdit { changed: false, affected_from: target, insertion_end: None };
        let start = before.chars().count();
        let end = start + selected.chars().count();
        if start == end || character_shapes_match(&self.core, paragraph, start..end, &|shape| Ok(shape.font_ids == font_ids))? {
            return Ok(receipt);
        }

        let section = &document.sections[target.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mods = CharShapeMods { font_ids: Some(font_ids), ..CharShapeMods::default() };
        // Resolve reuse with the same rules as the engine, including style-owned IDs.
        let mut planned = Document { doc_info: resources.clone(), ..Document::default() };
        let mut mapped = HashMap::new();
        for id in effective_shape_ids(paragraph).skip(start).take(end - start) {
            if mapped.contains_key(&id) {
                continue;
            }
            let source = resources.char_shapes.get(id as usize).ok_or(EditDocumentError::UnsupportedContent)?;
            if !raw_shape_can_rebuild(source) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let replacement = planned.find_or_create_char_shape(id, &mods);
            let mut actual = planned.doc_info.char_shapes[replacement as usize].clone();
            if !raw_shape_can_rebuild(&actual) {
                return Err(EditDocumentError::UnsupportedContent);
            }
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
        let properties = serde_json::json!({ "fontIds": font_ids }).to_string();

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

pub(super) fn effective_shape_ids(paragraph: &Paragraph) -> impl Iterator<Item = u32> + '_ {
    let mut shapes = paragraph.char_shapes.iter().peekable();
    let mut current = shapes.next().map_or(0, |shape| shape.char_shape_id);
    paragraph.char_offsets.iter().map(move |&offset| {
        while let Some(shape) = shapes.next_if(|shape| shape.start_pos <= offset) {
            current = shape.char_shape_id;
        }
        current
    })
}

fn raw_shape_can_rebuild(shape: &CharShape) -> bool {
    shape.raw_data.as_deref().is_none_or(|raw| raw == serialize_char_shape(shape))
}


#[cfg(test)]
mod tests {
    use crate::{
        new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat,
        EditDocumentError, EncodeDocumentError, NewDocument, TextPosition, TextRange,
    };
    use ::rhwp::model::style::FontTypeOrigin;

    #[test]
    fn g113_new_ttf_declarations_and_language_references_survive_both_formats() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let text = "한A字あ📝 끝";
        let selected = "한A字あ📝".len();
        let at = |byte| TextPosition { paragraph, byte };
        let range = || TextRange { paragraph, bytes: 0..selected };
        source.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: text,
        }).unwrap();
        let original = source.body_font_ids_at(at(0)).unwrap();
        let declarations = |document: &crate::Document| {
            std::array::from_fn::<_, 7, _>(|slot| document.font_declarations(slot).unwrap())
        };
        let existing = declarations(&source);
        let faces = ["G113 Synthetic A", "G113 Synthetic B"];
        for name in faces {
            let added = source.inner.core.find_or_create_font_id_native(name);
            assert!(added >= 0);
            assert_eq!(source.inner.core.find_or_create_font_id_native(name), added);
        }
        let all = declarations(&source);
        let wanted = std::array::from_fn(|slot| {
            assert!(all[slot].starts_with(&existing[slot]));
            assert_eq!(all[slot].len(), existing[slot].len() + faces.len());
            let added = &all[slot][existing[slot].len()..];
            assert!(added.iter().map(|(_, name)| name.as_str()).eq(faces));
            added[slot % faces.len()].0
        });
        let assert_declarations = |document: &crate::Document, format| {
            assert_eq!(declarations(document), all);
            for (slot, id) in wanted.iter().copied().enumerate() {
                assert!(document.is_plain_ttf_font(slot, id).unwrap());
            }
            for (slot, fonts) in document.inner.core.document().doc_info.font_faces.iter().enumerate() {
                for font in &fonts[existing[slot].len()..] {
                    assert_eq!(font.alt_type, 1);
                    match format {
                        DocumentFormat::Hwp => {
                            assert_eq!(font.hwpx_type_origin, None);
                            assert_eq!(font.raw_data.as_ref().unwrap()[0] & 3, 1);
                        }
                        DocumentFormat::Hwpx => {
                            assert_eq!(font.hwpx_type_origin, Some(FontTypeOrigin::TrueType));
                        }
                    }
                    assert!(!font.is_embedded);
                    assert!(font.resolved_bin_data_id.is_none());
                }
            }
        };

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let input = source.encode(format).unwrap();
            let mut document = open_document(&input).unwrap();
            assert_declarations(&document, format);
            let before = document.encode(format).unwrap();
            let resources = super::document_resource_state(document.inner.core.document());
            let font_records = |document: &crate::Document| {
                serde_json::to_value(&document.inner.core.document().doc_info.font_faces).unwrap()
            };
            let original_fonts = font_records(&document);
            let mut invalid = wanted;
            invalid[3] = u16::MAX;
            assert_eq!(document.set_body_font_ids(range(), invalid), Err(EditDocumentError::InvalidRange));
            assert_eq!(document.encode(format).unwrap(), before);
            assert!(super::document_resource_state(document.inner.core.document()) == resources);

            assert!(document.set_body_font_ids(range(), wanted).unwrap().changed);
            assert!(!document.set_body_font_ids(range(), wanted).unwrap().changed);
            let saved = document.encode(format).unwrap();
            let reopened = open_document(&saved).unwrap();
            assert_declarations(&reopened, format);
            assert_eq!(font_records(&reopened), original_fonts);
            assert_eq!(reopened.paragraph_text(paragraph).unwrap(), text);
            for (byte, _) in text.char_indices() {
                let expected = if byte < selected { wanted } else { original };
                assert_eq!(reopened.body_font_ids_at(at(byte)).unwrap(), expected);
            }
            assert_eq!(source.encode(format).unwrap(), input);
        }

        // A pre-existing REP declaration can be copied as HWPX only.
        let font = source.inner.core.document_mut().doc_info.font_faces[0].last_mut().unwrap();
        font.alt_type = 0;
        font.hwpx_type_origin = Some(FontTypeOrigin::Representative);
        let hwpx = source.encode(DocumentFormat::Hwpx).unwrap();
        let unsupported = open_document(&hwpx).unwrap();
        assert!(matches!(unsupported.encode(DocumentFormat::Hwp), Err(EncodeDocumentError::ContentLoss)));
        let rep_id = unsupported.font_declarations(0).unwrap().last().unwrap().0;
        assert!(!unsupported.is_plain_ttf_font(0, rep_id).unwrap());
        let copy = open_document(&unsupported.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(
            copy.inner.core.document().doc_info.font_faces[0].last().unwrap().hwpx_type_origin,
            Some(FontTypeOrigin::Representative),
        );
    }
}
