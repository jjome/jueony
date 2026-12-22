use std::collections::HashMap;

use ::rhwp::model::{
    document::Document,
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{CharShape, CharShapeMods, Font, FontTypeOrigin},
};
use ::rhwp::serializer::doc_info::serialize_char_shape;

use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::{character_shapes_match, replacement_source, EngineDocument};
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
        use ::rhwp::serializer::doc_info::serialize_face_name;

        let font = self.core.document().doc_info.font_faces.get(language)
            .and_then(|faces| faces.get(usize::from(id))).ok_or(EditDocumentError::InvalidRange)?;
        if font.name.trim().is_empty() || font.name.len() > 512 || font.name.chars().any(char::is_control) {
            return Ok(false);
        }
        let native_face = serialize_face_name(font);
        // 0x20 is the 기본 글꼴 name the writer fills in from its measured table, not the face's own.
        Ok(font.alt_type == 1 && native_face.first().map(|attr| attr & !0x20) == Some(1)
            && matches!(font.hwpx_type_origin.as_ref(), None | Some(FontTypeOrigin::TrueType))
            && !font.is_embedded && font.bin_item_id_ref.is_empty() && font.resolved_bin_data_id.is_none()
            && font.alt_name.is_none() && font.type_info.is_none()
            && font.default_name.is_none() && font.subst_font.is_none()
            && font.raw_data.as_ref().is_none_or(|raw| raw == &native_face))
    }

    pub(crate) fn body_font_ids_at(&self, position: TextPosition) -> Result<[u16; 7], CharacterFormatQueryError> {
        self.body_character_shape_at(position).map(|shape| shape.font_ids)
    }

    /// Add missing, verified TTF declarations within the opened format's supported scope.
    /// A new, never-saved document's 글꼴 choice of an installed face: the face joins each
    /// confirmed slot that lacks it as a TrueType declaration, and the block takes `names`.
    fn add_fonts_to_new_document(
        &mut self, range: TextRange, names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<AppliedEdit, EditDocumentError> {
        if self.core.document().doc_info.font_faces.len() != 7 || names.iter().any(|name| {
                name.trim().is_empty() || name.len() > 512 || name.chars().any(char::is_control)
            })
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if range.bytes.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = range.paragraph;
        // Linked text takes a font too: the core keeps each link mark with its text.
        let paragraph = super::formattable_paragraph(&self.core, target)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let start = before.chars().count();
        let end = start + selected.chars().count();
        self.atomic_edit(|core| {
            let mut ids = [0u16; 7];
            for (language, (name, confirmed)) in names.into_iter().zip(confirmed_ttf).enumerate() {
                let table = &mut core.document_mut().doc_info.font_faces[language];
                let index = match table.iter().position(|face| face.name == name) {
                    Some(index) => index,
                    None if confirmed => {
                        table.push(Font {
                            name: name.to_owned(), alt_type: 1,
                            hwpx_type_origin: Some(FontTypeOrigin::TrueType), ..Font::default()
                        });
                        table.len() - 1
                    }
                    None => return Err(EditDocumentError::UnsupportedContent),
                };
                ids[language] = u16::try_from(index).map_err(|_| EditDocumentError::UnsupportedContent)?;
            }
            let properties = serde_json::json!({ "fontIds": ids }).to_string();
            core.apply_char_format_native(target.section, target.paragraph, start, end, &properties)
                .map_err(|_| EditDocumentError::EditFailed)?;
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end: None })
    }

    pub(crate) fn add_verified_ttf_to_body_fonts(
        &mut self, range: TextRange, names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<AppliedEdit, EditDocumentError> {
        let doc_info = &self.core.document().doc_info;
        let hwp = match self.opened_format {
            Some(crate::DocumentFormat::Hwp) if doc_info.raw_stream.is_some()
                && doc_info.raw_provenance.is_some() => true,
            Some(crate::DocumentFormat::Hwpx) if doc_info.raw_stream.is_none()
                && doc_info.raw_provenance.is_none() => false,
            // A new document has no stored original to prove against.
            None => return self.add_fonts_to_new_document(range, names, confirmed_ttf),
            _ => return Err(EditDocumentError::UnsupportedContent),
        };
        if doc_info.font_faces.len() != 7 || names.iter().any(|name| {
                name.trim().is_empty() || name.len() > 512 || name.chars().any(char::is_control)
            })
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut ids = [0; 7];
        let mut additions = Vec::new();
        for (language, (name, confirmed)) in names.into_iter().zip(confirmed_ttf).enumerate() {
            let table = &doc_info.font_faces[language];
            let mut matches = table.iter().enumerate().filter(|(_, face)| face.name == name);
            ids[language] = match matches.next() {
                Some((index, _)) => {
                    let id = u16::try_from(index).map_err(|_| EditDocumentError::UnsupportedContent)?;
                    if matches.next().is_some() || (confirmed && !self.is_plain_ttf_font(language, id)?) {
                        return Err(EditDocumentError::UnsupportedContent);
                    }
                    id
                }
                None if confirmed && table.len() < usize::from(u16::MAX) => {
                    let id = table.len() as u16;
                    let face = Font {
                        name: name.to_owned(), alt_type: 1,
                        hwpx_type_origin: (!hwp).then_some(FontTypeOrigin::TrueType), ..Font::default()
                    };
                    // A plain TrueType record; 0x20 is the 기본 글꼴 name the writer adds for a face
                    // it knows (함초롬돋움 확장, Hangul 2024 12-22).
                    if ::rhwp::serializer::doc_info::serialize_face_name(&face).first().map(|attr| attr & !0x20) != Some(1) {
                        return Err(EditDocumentError::UnsupportedContent);
                    }
                    additions.push((language, face));
                    id
                }
                None => return Err(EditDocumentError::UnsupportedContent),
            };
        }
        if additions.is_empty() || range.bytes.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        self.set_body_font_ids_with_additions(range, ids, additions)
    }

    #[cfg(test)]
    fn transfer_plain_ttf_body_fonts(
        &mut self, range: TextRange, donor: &Self, donor_ids: [u16; 7],
    ) -> Result<AppliedEdit, EditDocumentError> {
        // This donor transfer exercises the HWPX-only contract independently
        // of the representative menu's limited HWP declaration path.
        if self.opened_format != Some(crate::DocumentFormat::Hwpx) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let mut names = [""; 7];
        for (language, id) in donor_ids.into_iter().enumerate() {
            if !donor.is_plain_ttf_font(language, id)? {
                return Err(EditDocumentError::UnsupportedContent);
            }
            names[language] = &donor.core.document().doc_info.font_faces[language][usize::from(id)].name;
        }
        self.add_verified_ttf_to_body_fonts(range, names, [true; 7])
    }

    pub(crate) fn set_body_font_ids(
        &mut self, range: TextRange, font_ids: [u16; 7],
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.set_body_font_ids_with_additions(range, font_ids, Vec::new())
    }

    fn set_body_font_ids_with_additions(
        &mut self, range: TextRange, font_ids: [u16; 7], additions: Vec<(usize, Font)>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let target = range.paragraph;
        // Linked text takes a font too: the core keeps each link mark with its text.
        let paragraph = super::formattable_paragraph(&self.core, target)?;
        let (before, selected) = replacement_source(&paragraph.text, &range.bytes, "")?;
        let document = self.core.document();
        let resources = &document.doc_info;
        if font_ids.iter().enumerate().any(|(language, &id)| {
            let Some(table) = resources.font_faces.get(language) else { return true };
            let adds_here = additions.iter().any(|(slot, _)| *slot == language);
            usize::from(id) >= table.len() + usize::from(adds_here)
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
        let mut planned = Document { doc_info: resources.clone(), ..Document::default() };
        for (language, face) in &additions {
            planned.doc_info.font_faces[*language].push(face.clone());
        }
        // Resolve reuse with the same rules as the engine, including style-owned IDs.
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
        let opened_hwp = self.opened_format == Some(crate::DocumentFormat::Hwp) && !additions.is_empty();
        // The byte-exact proof covers a one-run paragraph; any other opened HWP is proven by
        // writing it as HWP and reading it back (see `hwp_round_trip_holds`).
        let hwp_proof = if opened_hwp {
            hwp::FontRunProof::prepare(&self.core, target, start..end, selected, font_ids, &additions, &planned.doc_info)
        } else {
            None
        };
        let hwp_round_trip = opened_hwp && hwp_proof.is_none();
        if hwp_round_trip && !hwp::fits_font_context(&paragraph.text, start..end, &additions) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let expected_resources = document_resource_state_with_doc_info(document, &planned.doc_info);
        let expected_faces = (!additions.is_empty()).then(|| font_table_state(&planned.doc_info.font_faces));
        drop(planned);
        let other_sections = other_section_state(document, target.section);
        let raw = resources.raw_stream.as_deref().map(bytes_digest);
        let seal = resources.raw_provenance.clone();
        let properties = serde_json::json!({ "fontIds": font_ids }).to_string();

        self.atomic_edit(|core| {
            for (language, face) in additions {
                core.document_mut().doc_info.font_faces[language].push(face);
            }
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
                || expected_faces.as_ref().is_some_and(|expected| *expected != font_table_state(&document.doc_info.font_faces))
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw
                || document.doc_info.raw_provenance != seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some(proof) = &hwp_proof {
                proof.verify(core, target, actual)?;
            } else if hwp_round_trip {
                hwp_round_trip_holds(core, range.clone(), font_ids)?;
            } else if let Some(expected_faces) = &expected_faces {
                let copy = core.export_hwpx_native_with_report().map_err(|_| EditDocumentError::EditFailed)?;
                if !copy.content_loss().is_empty() {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                let reopened = Self::open(&copy.into_bytes()).map_err(|_| EditDocumentError::EditFailed)?;
                let reopened_document = reopened.core.document();
                let reopened_text = &reopened_document.sections.get(target.section)
                    .and_then(|section| section.paragraphs.get(target.paragraph))
                    .ok_or(EditDocumentError::EditFailed)?.text;
                if reopened_text != &actual.text
                    || font_table_state(&reopened_document.doc_info.font_faces) != *expected_faces
                    || reopened.body_font_range_ids(range).ok() != Some((font_ids, [false; 7]))
                {
                    return Err(EditDocumentError::EditFailed);
                }
            }
            Ok(())
        })?;
        receipt.changed = true;
        Ok(receipt)
    }
}

#[path = "body_fonts_hwp.rs"]
mod hwp;

fn font_table_state(faces: &[Vec<Font>]) -> Vec<Vec<([u8; 32], Option<[u8; 32]>)>> {
    faces.iter().map(|table| table.iter().map(|face| {
        (record_digest(face), face.raw_data.as_deref().map(bytes_digest))
    }).collect()).collect()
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

/// An opened HWP the byte proof does not cover takes new faces only when writing it as HWP and
/// reading that back reports nothing lost and gives every paragraph's text, fields and controls,
/// the font table (names and kinds, in order: a written face gains stored bytes) and the range's
/// fonts exactly as they are now.
fn hwp_round_trip_holds(core: &::rhwp::DocumentCore, range: TextRange, font_ids: [u16; 7]) -> Result<(), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let copy = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| unsupported)?;
    if !copy.content_loss().is_empty() {
        return Err(unsupported);
    }
    let reopened = EngineDocument::open(&copy.into_bytes()).map_err(|_| EditDocumentError::EditFailed)?;
    let shape = |document: &Document| -> Vec<Vec<(String, usize, usize)>> {
        document.sections.iter().map(|section| section.paragraphs.iter()
            .map(|paragraph| (paragraph.text.clone(), paragraph.field_ranges.len(), paragraph.controls.len())).collect()).collect()
    };
    let faces = |document: &Document| -> Vec<Vec<(String, u8)>> {
        document.doc_info.font_faces.iter().map(|table| table.iter().map(|face| (face.name.clone(), face.alt_type)).collect()).collect()
    };
    let read = reopened.core.document();
    if shape(core.document()) != shape(read)
        || faces(core.document()) != faces(read)
        || reopened.body_font_range_ids(range).ok() != Some((font_ids, [false; 7]))
    {
        return Err(EditDocumentError::EditFailed);
    }
    Ok(())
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
    fn g113_single_hwpx_slot_transfer_is_checkpointed_and_hwp_is_rejected() {
        use std::{fs, io::Write, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
        use super::{bytes_digest, document_resource_state, font_table_state, section_model_digest};

        struct OriginalFile(PathBuf);
        impl OriginalFile {
            fn new(ext: &str, bytes: &[u8]) -> Self {
                let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
                let path = std::env::temp_dir().join(format!("g113-{}-{nonce}.{ext}", std::process::id()));
                let mut file = fs::OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
                let result = Self(path);
                file.write_all(bytes).unwrap();
                result
            }

            fn read(&self) -> Vec<u8> { fs::read(&self.0).unwrap() }
        }

        impl Drop for OriginalFile {
            fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
        }

        let mut seed = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let text = "한A字あ📝 끝";
        let end = "한A字あ📝".len();
        let range = || TextRange { paragraph, bytes: 0..end };
        let at = |byte| TextPosition { paragraph, byte };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
        }).unwrap();
        let name = "G113 Single Slot Synthetic";
        assert!(seed.inner.core.find_or_create_font_id_native(name) >= 0);
        let donor_bytes = seed.encode(DocumentFormat::Hwpx).unwrap();
        let donor_file = OriginalFile::new("hwpx", &donor_bytes);
        let donor = open_document(&donor_file.read()).unwrap();
        let ids = std::array::from_fn(|slot| {
            donor.font_declarations(slot).unwrap().into_iter().find(|(_, face)| face == name).unwrap().0
        });

        seed.inner.core.document_mut().doc_info.font_faces[6].pop().unwrap();
        let target_bytes = seed.encode(DocumentFormat::Hwpx).unwrap();
        let target_file = OriginalFile::new("hwpx", &target_bytes);
        let mut target = open_document(&target_file.read()).unwrap();
        let capture = |document: &crate::Document, format| {
            let model = document.inner.core.document();
            let info = &model.doc_info;
            (
                document.encode(format).unwrap(),
                document_resource_state(model),
                font_table_state(&info.font_faces),
                info.raw_stream.as_deref().map(bytes_digest),
                info.raw_provenance.clone(),
                model.sections.iter().map(|section| (
                    section_model_digest(section),
                    section.raw_stream.as_deref().map(bytes_digest),
                    section.raw_provenance.clone(),
                )).collect::<Vec<_>>(),
                document.body_font_ids_at(at(0)).unwrap(),
                document.body_font_ids_at(at(end)).unwrap(),
                document.paragraph_text(paragraph).unwrap().to_owned(),
            )
        };
        let untouched = capture(&target, DocumentFormat::Hwpx);
        let untouched_control = open_document(&target_file.read()).unwrap();
        assert!(untouched_control.encode(DocumentFormat::Hwpx).unwrap() == untouched.0,
            "independent untouched opens produce different serializations");
        println!("untouched HWPX open/encode matches external bytes: {}", untouched.0 == target_bytes);
        let donor_before = capture(&donor, DocumentFormat::Hwpx);
        let old_faces = font_table_state(&target.inner.core.document().doc_info.font_faces);
        let original_refs = target.body_font_ids_at(at(0)).unwrap();
        let expected_id = u16::try_from(old_faces[6].len()).unwrap();
        assert!(target.inner.transfer_plain_ttf_body_fonts(
            TextRange { paragraph, bytes: 1..end }, &donor.inner, ids,
        ).is_err());
        assert_eq!(font_table_state(&target.inner.core.document().doc_info.font_faces), old_faces);
        assert!(capture(&target, DocumentFormat::Hwpx) == untouched, "rejected UTF-8 range changed the opened target");
        assert!(target_file.read() == target_bytes, "rejected UTF-8 range changed the stored original");
        let before_edit = capture(&target, DocumentFormat::Hwpx);
        let checkpoint = target.checkpoint().unwrap();
        assert!(target.inner.transfer_plain_ttf_body_fonts(range(), &donor.inner, ids).unwrap().changed);
        let after_faces = font_table_state(&target.inner.core.document().doc_info.font_faces);
        assert_eq!(after_faces[..6], old_faces[..6]);
        assert_eq!(after_faces[6].len(), old_faces[6].len() + 1);
        assert!(after_faces[6].starts_with(&old_faces[6]));
        assert_eq!(target.font_declarations(6).unwrap().last(), Some(&(expected_id, name.to_owned())));
        let reopened = open_document(&target.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let mut expected_refs = ids;
        expected_refs[6] = expected_id;
        assert_eq!(reopened.body_font_ids_at(at(0)).unwrap(), expected_refs);
        assert_eq!(reopened.body_font_ids_at(at(end)).unwrap(), original_refs);
        assert_eq!(reopened.paragraph_text(paragraph).unwrap(), text);
        assert_eq!(font_table_state(&reopened.inner.core.document().doc_info.font_faces), after_faces);
        assert!(capture(&donor, DocumentFormat::Hwpx) == donor_before, "donor state changed");
        assert!(donor_file.read() == donor_bytes, "donor source file changed");
        target.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(font_table_state(&target.inner.core.document().doc_info.font_faces), old_faces);
        assert_eq!(target.body_font_ids_at(at(0)).unwrap(), original_refs);
        assert!(capture(&target, DocumentFormat::Hwpx) == before_edit, "checkpoint did not restore the pre-edit target");
        assert!(target_file.read() == target_bytes, "edit or checkpoint changed the stored original");

        let hwp_bytes = seed.encode(DocumentFormat::Hwp).unwrap();
        let hwp_file = OriginalFile::new("hwp", &hwp_bytes);
        let mut hwp = open_document(&hwp_file.read()).unwrap();
        let before_hwp = capture(&hwp, DocumentFormat::Hwp);
        assert!(matches!(hwp.inner.transfer_plain_ttf_body_fonts(range(), &donor.inner, ids),
            Err(EditDocumentError::UnsupportedContent)));
        assert!(capture(&hwp, DocumentFormat::Hwp) == before_hwp, "HWP rejection changed the opened target");
        let donor_names = std::array::from_fn(|slot| {
            donor.inner.core.document().doc_info.font_faces[slot][usize::from(ids[slot])].name.as_str()
        });
        assert!(hwp.add_verified_ttf_to_body_fonts(range(), donor_names, [true; 7]).is_err());
        assert!(capture(&hwp, DocumentFormat::Hwp) == before_hwp, "representative path accepted or changed the mixed HWP range");
        assert!(hwp_file.read() == hwp_bytes, "HWP rejection changed the stored original");

        let mut two_missing = open_document(&target_bytes).unwrap();
        two_missing.inner.core.document_mut().doc_info.font_faces[5].pop().unwrap();
        let part = "Scripts/g113-two-slots.xml";
        let auxiliary = br#"<test xmlns="urn:jueony:g113">preserved</test>"#;
        two_missing.inner.core.document_mut().hwpx_aux_entries.push((part.to_owned(), auxiliary.to_vec()));
        let before_two_missing = capture(&two_missing, DocumentFormat::Hwpx);
        let checkpoint = two_missing.checkpoint().unwrap();
        assert!(two_missing.inner.transfer_plain_ttf_body_fonts(range(), &donor.inner, ids).unwrap().changed);
        let reopened = open_document(&two_missing.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(reopened.body_font_range_ids(range()).unwrap(), (ids, [false; 7]));
        assert_eq!(reopened.body_font_ids_at(at(end)).unwrap(), original_refs);
        let model = reopened.inner.core.document();
        assert_eq!(model.hwpx_aux_entry(part), Some(auxiliary.as_slice()));
        let after_faces = font_table_state(&model.doc_info.font_faces);
        for (slot, (after, before)) in after_faces.iter().zip(&before_two_missing.2).enumerate() {
            assert_eq!(after.len(), before.len() + usize::from(slot >= 5));
            assert!(after.starts_with(before));
        }
        two_missing.restore_checkpoint(&checkpoint).unwrap();
        assert!(capture(&two_missing, DocumentFormat::Hwpx) == before_two_missing, "two-slot checkpoint did not restore the target");

        let mut collision = open_document(&target_bytes).unwrap();
        collision.inner.core.document_mut().doc_info.font_faces[6].push(::rhwp::model::style::Font {
            name: name.into(), hwpx_type_origin: Some(FontTypeOrigin::Representative),
            ..Default::default()
        });
        let before_collision = capture(&collision, DocumentFormat::Hwpx);
        assert!(matches!(collision.inner.transfer_plain_ttf_body_fonts(range(), &donor.inner, ids),
            Err(EditDocumentError::UnsupportedContent)));
        assert!(capture(&collision, DocumentFormat::Hwpx) == before_collision, "same-name REP rejection changed the opened target");
        assert!(target_file.read() == target_bytes && donor_file.read() == donor_bytes);
    }

    #[test]
    fn g113_hwpx_new_other_slot_preserves_saved_font_refs_and_auxiliary_part() {
        use super::{font_table_state, record_digest};

        const SLOT: usize = 4;
        const PART: &str = "Scripts/g113-synthetic.xml";
        const AUX: &[u8] = br#"<synthetic xmlns="urn:jueony:test:g113">retain</synthetic>"#;
        const EXISTING: [&str; 2] = ["G113 Stored Synthetic A", "G113 Stored Synthetic B"];
        const ADDED: &str = "G113 Other Slot Synthetic";

        let format = DocumentFormat::Hwpx;
        let mut seed = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let text = "한A字あ📝 끝";
        let start = "한A字あ".len();
        let end = "한A字あ📝".len();
        let at = |byte| TextPosition { paragraph, byte };
        seed.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: text,
        }).unwrap();
        for name in EXISTING {
            assert!(seed.inner.core.find_or_create_font_id_native(name) >= 0);
        }
        let mut seed = open_document(&seed.encode(format).unwrap()).unwrap();
        let stored_names = std::array::from_fn(|slot| EXISTING[slot % EXISTING.len()]);
        let stored_refs = std::array::from_fn(|slot| {
            seed.font_declarations(slot).unwrap().into_iter()
                .find(|(_, name)| name == stored_names[slot]).unwrap().0
        });
        assert_ne!(stored_refs[0], stored_refs[1]);
        assert!(seed.set_body_font_ids(
            TextRange { paragraph, bytes: 0..text.len() }, stored_refs,
        ).unwrap().changed);
        seed.inner.core.document_mut().hwpx_aux_entries.push((PART.to_owned(), AUX.to_vec()));

        let input = seed.encode(format).unwrap();
        let mut target = open_document(&input).unwrap();
        let model = target.inner.core.document();
        assert_eq!(model.hwpx_aux_entry(PART), Some(AUX));
        let old_faces = font_table_state(&model.doc_info.font_faces);
        let old_shapes: Vec<_> = model.doc_info.char_shapes.iter().map(record_digest).collect();
        for (byte, _) in text.char_indices() {
            assert_eq!(target.body_font_ids_at(at(byte)).unwrap(), stored_refs);
        }

        let mut names = stored_names;
        names[SLOT] = ADDED;
        let mut confirmed = [false; 7];
        confirmed[SLOT] = true;
        assert!(target.add_verified_ttf_to_body_fonts(
            TextRange { paragraph, bytes: start..end }, names, confirmed,
        ).unwrap().changed);
        let reopened = open_document(&target.encode(format).unwrap()).unwrap();
        let model = reopened.inner.core.document();
        assert_eq!(model.hwpx_aux_entry(PART), Some(AUX));
        let faces = font_table_state(&model.doc_info.font_faces);
        assert_eq!(faces.len(), old_faces.len());
        for (slot, (saved, original)) in faces.iter().zip(&old_faces).enumerate() {
            assert_eq!(saved.len(), original.len() + usize::from(slot == SLOT));
            assert!(saved.starts_with(original), "stored font table {slot} changed");
        }
        let added_id = u16::try_from(old_faces[SLOT].len()).unwrap();
        assert_eq!(reopened.font_declarations(SLOT).unwrap().last(), Some(&(added_id, ADDED.to_owned())));
        assert!(reopened.is_plain_ttf_font(SLOT, added_id).unwrap());
        let shapes: Vec<_> = model.doc_info.char_shapes.iter().map(record_digest).collect();
        assert_eq!(shapes.len(), old_shapes.len() + 1);
        assert!(shapes.starts_with(&old_shapes));
        assert_eq!(reopened.paragraph_text(paragraph).unwrap(), text);
        let mut expected = stored_refs;
        expected[SLOT] = added_id;
        for (byte, _) in text.char_indices() {
            assert_eq!(reopened.body_font_ids_at(at(byte)).unwrap(),
                if (start..end).contains(&byte) { expected } else { stored_refs });
        }
    }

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

    #[test]
    fn linked_text_in_a_new_document_takes_an_installed_font_and_stays_linked() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "link text" }).unwrap();
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: 0..4 }, uri: "https://example.com/" }).unwrap();
        let original = document.body_font_ids_at(TextPosition { paragraph, byte: 0 }).unwrap();
        let names: [String; 7] = std::array::from_fn(|slot| {
            document.font_declarations(slot).unwrap().into_iter().find(|(id, _)| *id == original[slot]).unwrap().1
        });
        let mut names: [&str; 7] = std::array::from_fn(|slot| names[slot].as_str());
        names[1] = "Jueony Link Face";
        let mut confirmed = [false; 7];
        confirmed[1] = true;
        document.add_verified_ttf_to_body_fonts(TextRange { paragraph, bytes: 0..4 }, names, confirmed).unwrap();
        assert_eq!(document.body_font_range_ids(TextRange { paragraph, bytes: 0..4 }).unwrap().1, [false; 7], "edited");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.body_hyperlinks(paragraph), vec![(0..4, "https://example.com/".to_owned())], "{format:?}");
            let ids = reopened.body_font_ids_at(TextPosition { paragraph, byte: 0 }).unwrap();
            let latin = reopened.font_declarations(1).unwrap();
            assert_eq!(latin.iter().find(|(id, _)| *id == ids[1]).unwrap().1, "Jueony Link Face", "{format:?}");
            // The whole link takes it, not only its first letters.
            assert_eq!(reopened.body_font_range_ids(TextRange { paragraph, bytes: 0..4 }).unwrap().1, [false; 7], "{format:?}");
            assert_eq!(reopened.body_font_ids_at(TextPosition { paragraph, byte: 5 }).unwrap(), original, "{format:?}");
        }
    }

    #[test]
    fn linked_text_in_an_opened_file_takes_an_installed_font_and_stays_linked() {
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        let mut source = new_document(NewDocument::default()).unwrap();
        source.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "link text" }).unwrap();
        source.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph, bytes: 0..4 }, uri: "https://example.com/" }).unwrap();
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let original = document.body_font_ids_at(TextPosition { paragraph, byte: 0 }).unwrap();
            let names: [String; 7] = std::array::from_fn(|slot| {
                document.font_declarations(slot).unwrap().into_iter().find(|(id, _)| *id == original[slot]).unwrap().1
            });
            let mut names: [&str; 7] = std::array::from_fn(|slot| names[slot].as_str());
            names[1] = "Jueony Opened Face";
            let mut confirmed = [false; 7];
            confirmed[1] = true;
            let before = document.encode(format).unwrap();
            let result = document.add_verified_ttf_to_body_fonts(TextRange { paragraph, bytes: 0..4 }, names, confirmed);
            // An opened HWP's linked line is beyond the byte proof; writing it back proves it.
            assert!(result.is_ok(), "{format:?}: {result:?}");
            assert!(document.encode(format).unwrap() != before, "{format:?}");
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let Ok(bytes) = document.encode(saved) else { continue };
                let reopened = open_document(&bytes).unwrap();
                assert_eq!(reopened.body_hyperlinks(paragraph), vec![(0..4, "https://example.com/".to_owned())], "{format:?} -> {saved:?}");
                let (ids, mixed) = reopened.body_font_range_ids(TextRange { paragraph, bytes: 0..4 }).unwrap();
                assert_eq!(mixed, [false; 7], "{format:?} -> {saved:?}");
                let latin = reopened.font_declarations(1).unwrap();
                assert_eq!(latin.iter().find(|(id, _)| *id == ids[1]).unwrap().1, "Jueony Opened Face", "{format:?} -> {saved:?}");
                assert_eq!(reopened.body_font_ids_at(TextPosition { paragraph, byte: 5 }).unwrap(), original, "{format:?} -> {saved:?}");
            }
        }
    }

    #[test]
    fn a_new_document_takes_an_installed_font_that_both_formats_keep() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞Latin끝" }).unwrap();
        let at = |byte| TextPosition { paragraph, byte };
        let original = document.body_font_ids_at(at(0)).unwrap();
        let mut names: [String; 7] = std::array::from_fn(|slot| {
            document.font_declarations(slot).unwrap().into_iter().find(|(id, _)| *id == original[slot]).unwrap().1
        });
        names[1] = "Jueony Installed Face".to_owned();
        let mut confirmed = [false; 7];
        confirmed[1] = true;
        let block = TextRange { paragraph, bytes: 3..8 };
        let applied = document.add_verified_ttf_to_body_fonts(block, std::array::from_fn(|slot| names[slot].as_str()), confirmed).unwrap();
        assert!(applied.changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let ids = reopened.body_font_ids_at(at(3)).unwrap();
            let latin = reopened.font_declarations(1).unwrap();
            assert_eq!(latin.iter().find(|(id, _)| *id == ids[1]).unwrap().1, "Jueony Installed Face", "{format:?}");
            assert!(reopened.is_plain_ttf_font(1, ids[1]).unwrap(), "{format:?}");
            assert_eq!((ids[0], ids[2]), (original[0], original[2]), "{format:?}");
            assert_eq!(reopened.body_font_ids_at(at(0)).unwrap(), original, "{format:?}");
        }
    }
}

#[cfg(test)]
#[path = "body_fonts_hwp_proof.rs"]
mod hwp_proof;
