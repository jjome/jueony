use super::{font_table_state, Document, Font};
use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};
use ::rhwp::{
    model::{raw_provenance::record_digest, style::CharShapeMods},
    parser::{doc_info::parse_doc_info, record::Record, tags},
    serializer::{
        doc_info::{serialize_char_shape, serialize_doc_info, serialize_face_name},
        record_writer::{write_record, write_records},
    },
};

const FONT_COUNT_START: usize = 4;
const CHAR_SHAPE_COUNT: usize = 36;

fn advance_count(payload: &mut [u8], offset: usize, expected: usize, delta: u32) -> Option<()> {
    let field = payload.get_mut(offset..offset + 4)?;
    let count = u32::from_le_bytes(field.try_into().ok()?);
    if usize::try_from(count).ok()? != expected {
        return None;
    }
    field.copy_from_slice(&count.checked_add(delta)?.to_le_bytes());
    Some(())
}

fn insertion_after_contiguous(records: &[Record], tag: u16, expected: usize, after: usize) -> Option<usize> {
    let positions: Vec<_> = records.iter().enumerate().filter(|(_, record)| record.tag_id == tag)
        .map(|(index, record)| (index, record.level)).collect();
    let &(start, _) = positions.first()?;
    if positions.len() != expected || after == 0 || after > expected
        || positions.iter().enumerate().any(|(offset, &(index, level))| index != start + offset || level != 1)
    {
        return None;
    }
    Some(start + after)
}

// Independent oracle for the only binary differences the typed writer may emit.
fn expected_doc_info(
    raw: &[u8], faces: &[usize; 7], language: usize, shape_count: usize, face: &[u8], shape: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let mut records = Record::read_all(raw).ok()?;
    if write_records(&records) != raw || faces.get(language).is_none_or(|count| *count == 0) {
        return None;
    }
    let face_count: usize = faces.iter().sum();
    let prefix_count: usize = faces[..=language].iter().sum();
    let face_at = insertion_after_contiguous(&records, tags::HWPTAG_FACE_NAME,
        face_count, prefix_count)?;
    let face_start = face_at.checked_sub(prefix_count)?;
    let face_end = face_start.checked_add(face_count)?;
    let shape_at = insertion_after_contiguous(&records, tags::HWPTAG_CHAR_SHAPE, shape_count, shape_count)?;
    let shape_start = shape_at - shape_count;
    // The typed writer emits binary data, faces, borders, then character shapes.
    if face_end > shape_start || records.iter().enumerate().any(|(index, record)| {
        match record.tag_id {
            tags::HWPTAG_BIN_DATA => index >= face_start,
            tags::HWPTAG_BORDER_FILL => !(face_end..shape_start).contains(&index),
            _ => false,
        }
    }) {
        return None;
    }
    let mut mappings = records.iter_mut().enumerate().filter(|(_, record)| record.tag_id == tags::HWPTAG_ID_MAPPINGS);
    let (mapping_at, mapping) = mappings.next()?;
    if mapping.level != 0 || mapping_at >= face_start || mappings.next().is_some() {
        return None;
    }
    for (slot, count) in faces.iter().copied().enumerate() {
        advance_count(&mut mapping.data, FONT_COUNT_START + 4 * slot, count, u32::from(slot == language))?;
    }
    advance_count(&mut mapping.data, CHAR_SHAPE_COUNT, shape_count, u32::from(shape.is_some()))?;
    let mut encoded = Vec::new();
    for (index, record) in records.iter().enumerate() {
        encoded.extend(write_record(record.tag_id, record.level, &record.data));
        if index + 1 == face_at {
            encoded.extend(write_record(tags::HWPTAG_FACE_NAME, 1, face));
        }
        if let Some(shape) = shape.filter(|_| index + 1 == shape_at) {
            encoded.extend(write_record(tags::HWPTAG_CHAR_SHAPE, 1, shape));
        }
    }
    Some(encoded)
}

#[test]
fn g113_hwp_single_slot_doc_info_regeneration_requires_exact_raw_delta() {
    let mut seed = new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    seed.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "한A끝",
    }).unwrap();
    let saved = seed.encode(DocumentFormat::Hwp).unwrap();
    let original = open_document(&saved).unwrap();
    let opened_bytes = original.encode(DocumentFormat::Hwp).unwrap();
    let at = |byte| TextPosition { paragraph, byte };
    let old_refs = original.body_font_ids_at(at(3)).unwrap();
    let neighbor_refs = original.body_font_ids_at(at(4)).unwrap();
    let model = original.inner.core.document();
    let info = &model.doc_info;
    let raw = info.raw_stream.as_deref().unwrap();
    let old_tables = font_table_state(&info.font_faces);
    assert_eq!(info.font_faces.len(), 7);
    let faces: [usize; 7] = std::array::from_fn(|slot| info.font_faces[slot].len());

    let mut planned = Document { doc_info: info.clone(), ..Document::default() };
    let language = 1;
    let new_id = u16::try_from(faces[language]).unwrap();
    let face = Font { name: "G113 Synthetic Binary Slot".into(), alt_type: 1, ..Font::default() };
    let face_record = serialize_face_name(&face);
    planned.doc_info.font_faces[language].push(face);
    // Select the original character shape of ASCII A, leaving both neighbors alone.
    let source_id = super::effective_shape_ids(&model.sections[0].paragraphs[0]).nth(1).unwrap();
    let mut refs = old_refs;
    refs[language] = new_id;
    let original_shapes = info.char_shapes.len();
    let new_shape = planned.find_or_create_char_shape(source_id, &CharShapeMods {
        font_ids: Some(refs), ..CharShapeMods::default()
    }) as usize;
    assert_eq!(new_shape, original_shapes);
    assert_eq!(planned.doc_info.char_shapes.len(), original_shapes + 1);
    assert_eq!(planned.doc_info.char_shapes[new_shape].font_ids, refs);
    let new_shape_record = serialize_char_shape(&planned.doc_info.char_shapes[new_shape]);

    let expected = expected_doc_info(raw, &faces, language, original_shapes, &face_record, Some(&new_shape_record))
        .expect("canonical ordered source records");
    planned.doc_info.raw_stream_dirty = true;
    let regenerated = serialize_doc_info(&planned.doc_info, &model.doc_properties);
    assert_eq!(regenerated, expected, "typed writer changed more than the two new records and counters");
    let (readback, _) = parse_doc_info(&regenerated).unwrap();
    let tables = font_table_state(&readback.font_faces);
    for slot in 0..7 {
        assert_eq!(tables[slot].len(), faces[slot] + usize::from(slot == language));
        assert!(tables[slot].starts_with(&old_tables[slot]));
    }
    assert_eq!(readback.char_shapes[new_shape].font_ids, refs);
    for (before, after) in info.char_shapes.iter().zip(&readback.char_shapes) {
        assert_eq!(record_digest(before), record_digest(after));
    }

    // Unexpected framing and counters must refuse even this otherwise valid plan.
    let mut trailing = raw.to_vec();
    trailing.push(0);
    assert!(expected_doc_info(&trailing, &faces, language, original_shapes, &face_record, Some(&new_shape_record)).is_none());
    let mut bad_counts = faces;
    bad_counts[language] += 1;
    assert!(expected_doc_info(raw, &bad_counts, language, original_shapes, &face_record, Some(&new_shape_record)).is_none());
    assert_eq!(original.paragraph_text(paragraph).unwrap(), "한A끝");
    assert_eq!(original.body_font_ids_at(at(4)).unwrap(), neighbor_refs);
    assert_eq!(original.encode(DocumentFormat::Hwp).unwrap(), opened_bytes);
}

#[test]
fn g113_hwp_doc_info_oracle_preserves_opaque_records_and_language_order() {
    use tags::{
        HWPTAG_BORDER_FILL, HWPTAG_CHAR_SHAPE, HWPTAG_DOCUMENT_PROPERTIES, HWPTAG_FACE_NAME,
        HWPTAG_ID_MAPPINGS,
    };

    let faces = [1, 2, 1, 1, 1, 1, 1];
    let mut mappings = vec![0; 44];
    for (slot, count) in faces.iter().enumerate() {
        let offset = FONT_COUNT_START + 4 * slot;
        mappings[offset] = *count as u8;
    }
    mappings[CHAR_SHAPE_COUNT] = 2;
    mappings[40..].copy_from_slice(&[17, 18, 19, 20]);
    let mut raw = write_record(HWPTAG_DOCUMENT_PROPERTIES, 0, b"properties");
    raw.extend(write_record(HWPTAG_ID_MAPPINGS, 0, &mappings));
    for face in b"abcdefgh" {
        raw.extend(write_record(HWPTAG_FACE_NAME, 1, &[*face]));
    }
    raw.extend(write_record(HWPTAG_BORDER_FILL, 1, b"border"));
    raw.extend(write_record(HWPTAG_CHAR_SHAPE, 1, b"shape-a"));
    raw.extend(write_record(HWPTAG_CHAR_SHAPE, 1, b"shape-b"));
    raw.extend(write_record(0x3ff, 1, b"opaque"));

    let expected = expected_doc_info(&raw, &faces, 1, 2, b"new-face", Some(b"new-shape")).unwrap();
    let mut records = Record::read_all(&expected).unwrap();
    assert_eq!(records[5].tag_id, HWPTAG_FACE_NAME);
    assert_eq!(records[5].data, b"new-face");
    assert_eq!(records[14].tag_id, HWPTAG_CHAR_SHAPE);
    assert_eq!(records[14].data, b"new-shape");

    let mut expected_mappings = mappings.clone();
    expected_mappings[FONT_COUNT_START + 4] = 3;
    expected_mappings[CHAR_SHAPE_COUNT] = 3;
    assert_eq!(records[1].data, expected_mappings);
    records.remove(14);
    records.remove(5);
    records[1].data = mappings;
    assert_eq!(write_records(&records), raw);

    // Moving the first face past the border leaves all eight faces contiguous.
    records.swap(2, 10);
    let border_before_faces = write_records(&records);
    assert!(expected_doc_info(&border_before_faces, &faces, 1, 2, b"new-face", Some(b"new-shape")).is_none());
    records.swap(2, 10);

    // An opaque record may follow the shape block but cannot split the face block.
    records.swap(5, 13);
    let opaque_between_faces = write_records(&records);
    assert!(expected_doc_info(&opaque_between_faces, &faces, 1, 2, b"new-face", Some(b"new-shape")).is_none());
}

#[test]
fn g113_hwp_single_latin_run_font_roundtrip_and_checkpoint_undo() {
    use ::rhwp::model::paragraph::LineSeg;
    use super::super::preservation::{copy_section_model, doc_info_can_rebuild, raw_section_can_rebuild};
    use super::{effective_shape_ids, section_model_digest};
    use crate::EditDocumentError;
    use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            for name in ["original.hwp", "copy.hwp"] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("g113-hwp-{}-{nonce}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let scratch = Scratch(dir);
    let original_path = scratch.0.join("original.hwp");
    let copy_path = scratch.0.join("copy.hwp");

    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    let text = "한AB끝";
    let mut seed = new_document(NewDocument::default()).unwrap();
    seed.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
    }).unwrap();
    let original_bytes = seed.encode(DocumentFormat::Hwp).unwrap();
    fs::write(&original_path, &original_bytes).unwrap();
    let mut target = open_document(&fs::read(&original_path).unwrap()).unwrap();
    let at = |byte| TextPosition { paragraph, byte };
    let selected = &text[3..5];
    assert_eq!(selected, "AB");
    assert_eq!((text[..3].chars().count(), text[..5].chars().count()), (1, 3));

    let model = target.inner.core.document();
    assert!(doc_info_can_rebuild(model));
    let [section] = model.sections.as_slice() else { panic!("expected one synthetic section") };
    assert!(raw_section_can_rebuild(section, &copy_section_model(section)));
    let [para] = section.paragraphs.as_slice() else { panic!("expected one synthetic paragraph") };
    assert_eq!(para.text, text);
    let old_ids: Vec<_> = effective_shape_ids(para).collect();
    let [old_id, a, b, right] = old_ids.as_slice() else { panic!("expected four character IDs") };
    assert_eq!((a, b, right), (old_id, old_id, old_id));
    let old_id = *old_id;
    let old_refs = target.body_font_ids_at(at(3)).unwrap();
    let language = 1;
    let name = "G113 HWP Latin Run TTF";
    assert!(target.font_declarations(language).unwrap().iter().all(|(_, face)| face != name));
    let info = &model.doc_info;
    assert_eq!(info.font_faces.len(), 7);
    let old_faces = font_table_state(&info.font_faces);
    let counts = std::array::from_fn(|slot| old_faces[slot].len());
    let mut refs = old_refs;
    refs[language] = u16::try_from(counts[language]).unwrap();
    let face = Font { name: name.into(), alt_type: 1, ..Font::default() };
    let mods = CharShapeMods { font_ids: Some(refs), ..CharShapeMods::default() };
    let mut planned = Document { doc_info: info.clone(), ..Document::default() };
    planned.doc_info.font_faces[language].push(face.clone());
    let new_id = planned.find_or_create_char_shape(old_id, &mods);
    assert_eq!(new_id as usize, info.char_shapes.len());
    let expected_doc = expected_doc_info(
        info.raw_stream.as_deref().unwrap(), &counts, language, info.char_shapes.len(),
        &serialize_face_name(&face), Some(&serialize_char_shape(&planned.doc_info.char_shapes[new_id as usize])),
    ).expect("canonical input DocInfo");
    let old_shape_digests: Vec<_> = info.char_shapes.iter().map(record_digest).collect();

    // This one-line fixture reflows on font formatting. The writer emits the
    // synthetic row's tag verbatim; no other line metric or flag may change.
    let raw_section = section.raw_stream.as_deref().unwrap();
    let mut records = Record::read_all(raw_section).unwrap();
    assert_eq!(write_records(&records), raw_section);
    let mut line_records = records.iter_mut().filter(|record| record.tag_id == tags::HWPTAG_PARA_LINE_SEG);
    let line_record = line_records.next().expect("one stored line");
    assert!(line_records.next().is_none());
    assert_eq!(line_record.data.len(), 36);
    let tag = u32::from_le_bytes(line_record.data[32..36].try_into().unwrap());
    assert_eq!(tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY, 0);
    line_record.data[32..36].copy_from_slice(&(tag | LineSeg::TAG_IMPLEMENTATION_PROPERTY).to_le_bytes());
    let expected_reflow_only = write_records(&records);

    // In addition to that single bit, permit only the shape count and run references.
    let mut shape_records = 0;
    let mut headers = 0;
    for record in &mut records {
        match record.tag_id {
            tags::HWPTAG_PARA_HEADER => {
                headers += 1;
                assert_eq!(&record.data[12..14], &1u16.to_le_bytes());
                record.data[12..14].copy_from_slice(&3u16.to_le_bytes());
            }
            tags::HWPTAG_PARA_CHAR_SHAPE => {
                shape_records += 1;
                assert_eq!(record.data.len(), 8);
                assert_eq!(&record.data[4..8], &old_id.to_le_bytes());
                for (offset, id) in [(para.char_offsets[1], new_id), (para.char_offsets[3], old_id)] {
                    record.data.extend(offset.to_le_bytes());
                    record.data.extend(id.to_le_bytes());
                }
                record.size = u32::try_from(record.data.len()).unwrap();
            }
            _ => {}
        }
    }
    assert_eq!((headers, shape_records), (1, 1));
    let expected_section = write_records(&records);

    let snapshot = |doc: &crate::Document| {
        let model = doc.inner.core.document();
        (
            doc.encode(DocumentFormat::Hwp).unwrap(),
            model.doc_info.raw_stream.clone(),
            model.doc_info.raw_provenance.clone(),
            font_table_state(&model.doc_info.font_faces),
            model.doc_info.char_shapes.iter().map(record_digest).collect::<Vec<_>>(),
            model.sections[0].raw_stream.clone(),
            model.sections[0].raw_provenance.clone(),
            section_model_digest(&model.sections[0]),
        )
    };
    let before = snapshot(&target);
    let range = TextRange { paragraph, bytes: 3..5 };
    let mut control = open_document(&original_bytes).unwrap();
    assert!(snapshot(&control) == before, "untouched HWP open/encode diverged");
    assert!(!control.set_body_font_ids(range, old_refs).unwrap().changed);
    assert!(snapshot(&control) == before, "wrapper no-op changed the stored line");
    let unchanged_properties = serde_json::json!({ "fontIds": old_refs }).to_string();
    control.inner.core.apply_char_format_native(0, 0, 1, 3, &unchanged_properties).unwrap();
    let control_copy = open_document(&control.encode(DocumentFormat::Hwp).unwrap()).unwrap();
    let control_model = control_copy.inner.core.document();
    assert_eq!(control_model.doc_info.raw_stream, before.1);
    assert_eq!(control_model.sections[0].raw_stream.as_deref().unwrap(), expected_reflow_only);

    let undo = target.checkpoint().unwrap();
    target.inner.atomic_edit(|core| {
        core.document_mut().doc_info.font_faces[language].push(face);
        let properties = serde_json::json!({ "fontIds": refs }).to_string();
        core.apply_char_format_native(0, 0, 1, 3, &properties)
            .map_err(|_| EditDocumentError::EditFailed)?;
        Ok(())
    }).unwrap();
    let wanted_ids = [old_id, new_id, new_id, old_id];
    assert_eq!(effective_shape_ids(&target.inner.core.document().sections[0].paragraphs[0]).collect::<Vec<_>>(), wanted_ids);
    let after = snapshot(&target);
    let redo = target.checkpoint().unwrap();
    fs::write(&copy_path, &after.0).unwrap();
    let reopened = open_document(&fs::read(&copy_path).unwrap()).unwrap();
    let saved = reopened.inner.core.document();
    assert_eq!(saved.doc_info.raw_stream.as_deref().unwrap(), expected_doc);
    assert_eq!(saved.sections[0].raw_stream.as_deref().unwrap(), expected_section);
    let faces = font_table_state(&saved.doc_info.font_faces);
    for slot in 0..7 {
        assert_eq!(&faces[slot][..counts[slot]], old_faces[slot].as_slice());
        assert_eq!(faces[slot].len(), counts[slot] + usize::from(slot == language));
    }
    assert_eq!(reopened.font_declarations(language).unwrap().last(), Some(&(refs[language], name.to_owned())));
    assert!(reopened.is_plain_ttf_font(language, refs[language]).unwrap());
    assert_eq!(saved.doc_info.char_shapes.len(), old_shape_digests.len() + 1);
    assert_eq!(saved.doc_info.char_shapes[new_id as usize].font_ids, refs);
    for (shape, digest) in saved.doc_info.char_shapes.iter().zip(&old_shape_digests) {
        assert_eq!(&record_digest(shape), digest);
    }
    assert_eq!(reopened.paragraph_text(paragraph).unwrap(), text);
    assert_eq!(effective_shape_ids(&saved.sections[0].paragraphs[0]).collect::<Vec<_>>(), wanted_ids);
    for (byte, expected) in [(0, old_refs), (3, refs), (4, refs), (5, old_refs)] {
        assert_eq!(reopened.body_font_ids_at(at(byte)).unwrap(), expected);
    }

    target.restore_checkpoint(&undo).unwrap();
    assert!(snapshot(&target) == before, "Undo changed the original model or bytes");
    target.restore_checkpoint(&redo).unwrap();
    assert!(snapshot(&target) == after, "Redo changed the edited model or bytes");
    assert_eq!(fs::read(&original_path).unwrap(), original_bytes);
}
