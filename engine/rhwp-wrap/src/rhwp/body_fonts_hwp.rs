use ::rhwp::{parser::{record::Record, tags}, serializer::record_writer::{write_record, write_records}};

pub(super) const FONT_COUNT_START: usize = 4;
pub(super) const CHAR_SHAPE_COUNT: usize = 36;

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
pub(super) fn expected_doc_info(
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


use std::ops::Range;

use ::rhwp::{
    model::{document::DocInfo, paragraph::{LineSeg, Paragraph}},
    serializer::doc_info::{serialize_char_shape, serialize_face_name},
    DocumentCore,
};

use super::{effective_shape_ids, EngineDocument, Font};
use crate::{BodyParagraph, EditDocumentError};

enum FontContext {
    Hangul,
    Latin,
}

impl FontContext {
    fn for_slot(slot: usize) -> Option<Self> {
        match slot {
            0 => Some(Self::Hangul),
            1 => Some(Self::Latin),
            _ => None,
        }
    }

    fn accepts(&self, ch: char) -> bool {
        match self {
            Self::Hangul => matches!(ch, '\u{ac00}'..='\u{d7a3}'),
            Self::Latin => ch.is_ascii_alphabetic(),
        }
    }

    fn continues(&self, ch: char) -> bool {
        self.accepts(ch) || matches!(self, Self::Hangul) && matches!(ch,
            '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{a960}'..='\u{a97f}'
                | '\u{d7b0}'..='\u{d7ff}' | '\u{ffa0}'..='\u{ffdc}')
    }
}

#[test]
fn g113_hwp_hangul_context_rejects_non_composed_letters() {
    let hangul = FontContext::for_slot(0).unwrap();
    for ch in ['가', '힣'] {
        assert!(hangul.accepts(ch));
    }
    for ch in ['ᄀ', 'ㄱ', 'ﾡ'] {
        assert!(!hangul.accepts(ch));
        assert!(hangul.continues(ch));
    }
    for ch in ['A', '字', ' '] {
        assert!(!hangul.continues(ch));
    }
}

pub(super) struct FontRunProof {
    doc_info: Vec<u8>,
    section: Vec<u8>,
}

impl FontRunProof {
    pub(super) fn prepare(
        core: &DocumentCore, target: BodyParagraph, range: Range<usize>, selected: &str,
        ids: [u16; 7], language: usize, face: &Font, planned: &DocInfo,
    ) -> Option<Self> {
        let context = FontContext::for_slot(language)?;
        if core.page_count() != 1 || target.section != 0 || target.paragraph != 0
            || selected.is_empty() || !selected.chars().all(|ch| context.accepts(ch))
        {
            return None;
        }
        let model = core.document();
        let [section] = model.sections.as_slice() else { return None };
        let [para] = section.paragraphs.as_slice() else { return None };
        let [old_run] = para.char_shapes.as_slice() else { return None };
        let before = range.start.checked_sub(1)?;
        if context.continues(para.text.chars().nth(before)?)
            || context.continues(para.text.chars().nth(range.end)?)
        {
            return None;
        }
        let info = &model.doc_info;
        let old_refs = info.char_shapes.get(old_run.char_shape_id as usize)?.font_ids;
        if ids.iter().zip(old_refs).enumerate().any(|(slot, (&id, old))| slot != language && id != old) {
            return None;
        }
        let [new_shape] = planned.char_shapes.get(info.char_shapes.len()..)? else { return None };
        let new_id = u32::try_from(info.char_shapes.len()).ok()?;
        let counts = std::array::from_fn(|slot| info.font_faces[slot].len());
        let doc_info = expected_doc_info(
            info.raw_stream.as_deref()?, &counts, language, info.char_shapes.len(),
            &serialize_face_name(face), Some(&serialize_char_shape(new_shape)),
        )?;
        let raw = section.raw_stream.as_deref()?;
        let mut records = Record::read_all(raw).ok()?;
        if write_records(&records) != raw {
            return None;
        }
        let mut header_count = 0;
        let mut shape_count = 0;
        let mut line_count = 0;
        for record in &mut records {
            match record.tag_id {
                tags::HWPTAG_PARA_HEADER => {
                    header_count += 1;
                    let count = record.data.get_mut(12..14)?;
                    if &*count != 1u16.to_le_bytes().as_slice() {
                        return None;
                    }
                    count.copy_from_slice(&3u16.to_le_bytes());
                }
                tags::HWPTAG_PARA_CHAR_SHAPE => {
                    shape_count += 1;
                    if record.data.len() != 8 || record.data[4..] != old_run.char_shape_id.to_le_bytes() {
                        return None;
                    }
                    for (offset, id) in [(range.start, new_id), (range.end, old_run.char_shape_id)] {
                        record.data.extend(para.char_offsets.get(offset)?.to_le_bytes());
                        record.data.extend(id.to_le_bytes());
                    }
                    record.size = u32::try_from(record.data.len()).ok()?;
                }
                tags::HWPTAG_PARA_LINE_SEG => {
                    line_count += 1;
                    if record.data.len() != 36 {
                        return None;
                    }
                    let field = &mut record.data[32..36];
                    let tag = u32::from_le_bytes((&*field).try_into().ok()?);
                    if tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0 {
                        return None;
                    }
                    field.copy_from_slice(&(tag | LineSeg::TAG_IMPLEMENTATION_PROPERTY).to_le_bytes());
                }
                _ => {}
            }
        }
        if (header_count, shape_count, line_count) != (1, 1, 1) {
            return None;
        }
        Some(Self { doc_info, section: write_records(&records) })
    }

    pub(super) fn verify(
        &self, core: &DocumentCore, target: BodyParagraph, edited: &Paragraph,
    ) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let copy = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| unsupported)?;
        if !copy.content_loss().is_empty() {
            return Err(unsupported);
        }
        let reopened = EngineDocument::open(&copy.into_bytes()).map_err(|_| unsupported)?;
        let actual = reopened.core.document();
        let [section] = actual.sections.as_slice() else { return Err(unsupported) };
        let paragraph = section.paragraphs.get(target.paragraph).ok_or(unsupported)?;
        if reopened.core.page_count() != 1
            || actual.doc_info.raw_stream.as_deref() != Some(self.doc_info.as_slice())
            || section.raw_stream.as_deref() != Some(self.section.as_slice())
            || actual.extra_streams != core.document().extra_streams
            || paragraph.text != edited.text
            || !effective_shape_ids(paragraph).eq(effective_shape_ids(edited))
        {
            return Err(unsupported);
        }
        Ok(())
    }
}
