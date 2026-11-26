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
