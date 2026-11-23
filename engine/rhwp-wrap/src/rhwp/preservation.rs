use ::rhwp::model::{
    bin_data::BinDataBytes,
    document::{DocInfo, Document as EngineModel, Section},
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, doc_info_model_digest, section_model_digest, SectionSeal},
};
use ::rhwp::serializer::body_text::serialize_section;

pub(super) type Digest = [u8; 32];

pub(super) fn copy_section_model(section: &Section) -> Section {
    Section {
        section_def: section.section_def.clone(),
        paragraphs: section.paragraphs.clone(),
        ..Section::default()
    }
}

/// A native structural setter invalidates the original BodyText stream.
pub(super) fn raw_section_can_rebuild(original: &Section, model: &Section) -> bool {
    original.raw_stream.as_deref().is_none_or(|raw| raw == serialize_section(model))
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

pub(super) fn document_resource_state_with_doc_info(document: &EngineModel, doc_info: &DocInfo) -> ResourceState {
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
        doc_info: doc_info_model_digest(doc_info, &document.doc_properties),
        assets,
        hwp_streams: streams(&document.extra_streams),
        hwpx_entries: streams(&document.hwpx_aux_entries),
    }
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
