use ::rhwp::model::{
    bin_data::BinDataBytes,
    document::{DocInfo, DocProperties, Document as EngineModel, Section},
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, doc_info_model_digest, section_model_digest, SectionSeal},
};
use ::rhwp::parser::tags::HWPTAG_DOCUMENT_PROPERTIES;
use ::rhwp::serializer::body_text::serialize_section;
use ::rhwp::serializer::doc_info::serialize_doc_info;

pub(super) type Digest = [u8; 32];

pub(super) fn copy_section_model(section: &Section) -> Section {
    Section {
        section_def: section.section_def.clone(),
        paragraphs: section.paragraphs.clone(),
        ..Section::default()
    }
}

/// A native structural setter invalidates the original BodyText stream, so what is written from
/// the model must say what that stream says.
pub(super) fn raw_section_can_rebuild(original: &Section, model: &Section) -> bool {
    original.raw_stream.as_deref().is_none_or(|raw| {
        let made = serialize_section(model);
        raw == made || says_the_same(raw, &made)
    })
}

/// Whether the model writes the original stream again byte for byte, for edits that otherwise put
/// the stored records of the untouched paragraphs back.
pub(super) fn raw_section_is_rewritten(original: &Section, model: &Section) -> bool {
    original.raw_stream.as_deref().is_none_or(|raw| raw == serialize_section(model))
}

/// Whether two section streams read as the same content: every record but the line layout is
/// there, nothing but zeros is cut off one, and the model read from them is the same.
fn says_the_same(raw: &[u8], made: &[u8]) -> bool {
    use ::rhwp::parser::{body_text::parse_body_text_section, record::Record, tags::HWPTAG_PARA_LINE_SEG};
    let records = |bytes: &[u8]| {
        Record::read_all(bytes).ok().map(|records| {
            records.into_iter().filter(|record| record.tag_id != HWPTAG_PARA_LINE_SEG).collect::<Vec<_>>()
        })
    };
    // Bytes after the last whole record would be lost.
    let whole = Record::read_all(raw).is_ok_and(|all| ::rhwp::serializer::record_writer::write_records(&all) == raw);
    let (Some(before), Some(after)) = (records(raw), records(made)) else { return false };
    let order = |records: &[Record]| {
        let mut order: Vec<_> = records.iter().map(|record| (record.tag_id, record.level)).collect();
        order.sort_unstable();
        order
    };
    let cut = |(before, after): (&Record, &Record)| {
        (before.tag_id, before.level) == (after.tag_id, after.level)
            && before.data.get(after.data.len()..).is_some_and(|rest| rest.iter().any(|byte| *byte != 0))
    };
    if !whole || order(&before) != order(&after) || before.iter().zip(&after).any(cut) {
        return false;
    }
    let read = |bytes: &[u8]| {
        let mut section = parse_body_text_section(bytes).ok()?;
        section.raw_stream = None;
        section.raw_provenance = None;
        forget_layout(&mut section.paragraphs);
        Some(section_model_digest(&section))
    };
    read(raw).is_some_and(|before| read(made) == Some(before))
}

/// Takes out the stored lines, which the engine lays out again, in paragraphs at any depth.
fn forget_layout(paragraphs: &mut [Paragraph]) {
    use ::rhwp::model::control::Control;
    for paragraph in paragraphs {
        paragraph.line_segs.clear();
        // How many lines were stored.
        if let Some(count) = paragraph.raw_header_extra.get_mut(4..6) {
            count.fill(0);
        }
        for control in &mut paragraph.controls {
            match control {
                Control::Table(table) => table.cells.iter_mut().for_each(|cell| forget_layout(&mut cell.paragraphs)),
                Control::Field(field) => forget_layout(&mut field.memo_paragraphs),
                Control::Footnote(note) => forget_layout(&mut note.paragraphs),
                Control::Endnote(note) => forget_layout(&mut note.paragraphs),
                Control::Header(story) => forget_layout(&mut story.paragraphs),
                Control::Footer(story) => forget_layout(&mut story.paragraphs),
                _ => {}
            }
        }
    }
}

pub(super) fn doc_info_can_rebuild(document: &EngineModel) -> bool {
    let original = &document.doc_info;
    if original.raw_stream.is_none() {
        return true;
    }
    let mut regenerated = original.clone();
    regenerated.raw_stream = None;
    let before = serialize_doc_info(original, &document.doc_properties);
    let after = serialize_doc_info(&regenerated, &document.doc_properties);
    if before == after {
        return true;
    }

    // A body edit updates the typed caret independently of the original raw
    // DocInfo. Its first standard record holds 14 bytes of document fields
    // then 12 bytes of caret coordinates. Only that cached caret may differ.
    const PROPERTIES_HEADER_BYTES: usize = 4;
    const PROPERTIES_CARET_OFFSET: usize = PROPERTIES_HEADER_BYTES + 14;
    const PROPERTIES_END: usize = PROPERTIES_HEADER_BYTES + 26;
    let properties_header = ((26u32 << 20) | u32::from(HWPTAG_DOCUMENT_PROPERTIES)).to_le_bytes();
    before.len() >= PROPERTIES_END && before.len() == after.len()
        && before.starts_with(&properties_header)
        && before[..PROPERTIES_CARET_OFFSET] == after[..PROPERTIES_CARET_OFFSET]
        && before[PROPERTIES_END..] == after[PROPERTIES_END..]
}

pub(super) fn other_section_state(document: &EngineModel, target: usize) -> Vec<(Digest, Option<Digest>, Option<SectionSeal>)> {
    document.sections.iter().enumerate().filter(|(index, _)| *index != target).map(|(_, section)| {
        (
            section_model_digest(section),
            section.raw_stream.as_deref().map(bytes_digest),
            section.raw_provenance.clone(),
        )
    }).collect()
}

#[derive(PartialEq, Eq)]
enum AssetSource {
    Bytes(Digest),
    Resolver(*const (), String),
}

#[derive(PartialEq, Eq)]
pub(super) struct ResourceState {
    doc_info: Digest,
    assets: Vec<(u16, String, AssetSource)>,
    hwp_streams: Vec<(String, Digest)>,
    hwpx_entries: Vec<(String, Digest)>,
}

pub(super) fn document_resource_state(document: &EngineModel) -> ResourceState {
    document_resource_state_with_doc_info(document, &document.doc_info)
}

pub(super) fn form_resource_state(document: &EngineModel) -> ResourceState {
    let mut properties = document.doc_properties.clone();
    // A detached edit may move the saved caret without changing the form.
    properties.caret_list_id = 0;
    properties.caret_para_id = 0;
    properties.caret_char_pos = 0;
    resource_state(document, &document.doc_info, &properties)
}

pub(super) fn erase_text_for_structure_check(paragraph: &mut Paragraph) {
    paragraph.text.clear();
    paragraph.char_count = 0;
    paragraph.has_para_text = false;
    paragraph.char_offsets.clear();
    paragraph.char_shapes.clear();
    paragraph.line_segs.clear();
    paragraph.hwpx_axis_shift = 0;
    paragraph.layout_only_fill_lines = 0;
}

pub(super) fn document_resource_state_with_doc_info(document: &EngineModel, doc_info: &DocInfo) -> ResourceState {
    resource_state(document, doc_info, &document.doc_properties)
}

pub(super) fn resource_state(document: &EngineModel, doc_info: &DocInfo, properties: &DocProperties) -> ResourceState {
    let streams = |entries: &[(String, Vec<u8>)]| entries.iter().map(|(path, bytes)| {
        (path.clone(), bytes_digest(bytes))
    }).collect();
    let assets = document.bin_data_content.iter().map(|asset| {
        let source = match &asset.data {
            BinDataBytes::Loaded(bytes) => AssetSource::Bytes(bytes_digest(bytes)),
            BinDataBytes::Lazy { resolver, key } => AssetSource::Resolver(
                std::sync::Arc::as_ptr(resolver).cast::<()>(), key.clone(),
            ),
        };
        (asset.id, asset.extension.clone(), source)
    }).collect();
    ResourceState {
        doc_info: doc_info_model_digest(doc_info, properties),
        assets,
        hwp_streams: streams(&document.extra_streams),
        hwpx_entries: streams(&document.hwpx_aux_entries),
    }
}

pub(super) fn body_weight_resource_state(document: &EngineModel, doc_info: &DocInfo) -> ResourceState {
    let mut state = resource_state(document, doc_info, &DocProperties::default());
    for ((path, contents), (_, digest)) in document.hwpx_aux_entries.iter().zip(&mut state.hwpx_entries) {
        if path == "settings.xml" {
            if let Some(normalized) = settings_without_caret_coordinates(contents) {
                *digest = bytes_digest(normalized.as_bytes());
            }
        }
    }
    state
}

fn settings_without_caret_coordinates(contents: &[u8]) -> Option<String> {
    let xml = std::str::from_utf8(contents).ok()?;
    let (prefix, caret) = xml.split_once("<ha:CaretPosition ")?;
    let (attributes, suffix) = caret.split_once("/>")?;
    let (list, rest) = attributes.strip_prefix("listIDRef=\"")?.split_once("\" paraIDRef=\"")?;
    let (paragraph, position) = rest.split_once("\" pos=\"")?;
    let position = position.strip_suffix('"')?;
    if [list, paragraph, position].into_iter().any(|value| {
        value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit())
    }) {
        return None;
    }
    Some(format!("{prefix}<ha:CaretPosition listIDRef=\"0\" paraIDRef=\"0\" pos=\"0\"/>{suffix}"))
}

pub(super) fn resource_state_without_new_asset(document: &EngineModel) -> Option<ResourceState> {
    let mut state = document_resource_state(document);
    let mut doc_info = document.doc_info.clone();
    state.assets.pop()?;
    doc_info.bin_data_list.pop()?;
    state.doc_info = doc_info_model_digest(&doc_info, &document.doc_properties);
    Some(state)
}

pub(super) fn character_shapes(paragraph: &Paragraph) -> Option<Vec<u32>> {
    if paragraph.text.chars().count() != paragraph.char_offsets.len()
        || !paragraph.char_shapes.is_sorted_by_key(|shape| shape.start_pos)
    {
        return None;
    }
    let initial = paragraph.char_shapes.first().map_or(0, |shape| shape.char_shape_id);
    Some(paragraph.char_offsets.iter().map(|&offset| {
        let index = paragraph.char_shapes.partition_point(|shape| shape.start_pos <= offset);
        paragraph.char_shapes.get(index.saturating_sub(1)).map_or(initial, |shape| shape.char_shape_id)
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream Hangul 2024 wrote with a memo and a form object, which this engine writes with
    /// other line layout and key order.
    #[test]
    fn streams_that_differ_only_in_layout_say_the_same() {
        use crate::{AnnotationEdit, BodyParagraph, CommentParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};
        let at = BodyParagraph { section: 0, paragraph: 0 };
        let mut document = crate::new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: at, bytes: 0..0 }, replacement: "메모 낱말" }).unwrap();
        document.edit_annotation(&AnnotationEdit::InsertMemo {
            paragraph: CommentParagraph::Body(at), bytes: 0..6, last: None, word: false, text: "글".into(), author: "가온".into(), created: 134_000_000_000_000_000,
        }).unwrap();
        let raw = {
            let bytes = document.encode(DocumentFormat::Hwp).unwrap();
            let opened = crate::open_document(&bytes).unwrap();
            opened.inner.core.document().sections[0].raw_stream.clone().unwrap()
        };
        assert!(says_the_same(&raw, &raw));
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: at, byte: 3 } }).unwrap();
        let other = {
            let bytes = document.encode(DocumentFormat::Hwp).unwrap();
            crate::open_document(&bytes).unwrap().inner.core.document().sections[0].raw_stream.clone().unwrap()
        };
        assert!(!says_the_same(&raw, &other));
        let mut trailing = raw.clone();
        trailing.extend_from_slice(&[0x44, 0x51, 0x5a]);
        assert!(!says_the_same(&trailing, &raw));
        // Bytes that say something must not be cut off.
        let mut longer = ::rhwp::parser::record::Record::read_all(&raw).unwrap();
        let last = longer.last_mut().unwrap();
        last.data.push(7);
        last.size += 1;
        let longer = ::rhwp::serializer::record_writer::write_records(&longer);
        assert!(!says_the_same(&longer, &raw));
    }
}
