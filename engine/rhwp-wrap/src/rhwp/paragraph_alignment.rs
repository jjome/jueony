use ::rhwp::model::{
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{Alignment, ParaShape, ParaShapeMods, ParagraphTextDirection, TabDef, TabItem},
};
use ::rhwp::serializer::doc_info::serialize_para_shape;
use ::rhwp::DocumentCore;

use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state, document_resource_state_with_doc_info,
    other_section_state, raw_section_can_rebuild,
};
use super::{EngineDocument, structurally_editable_paragraph};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, ParagraphAlignment, ParagraphTabStop, ParagraphTabs};

impl EngineDocument {
    pub(crate) fn body_paragraph_tabs(&self, target: BodyParagraph) -> Result<ParagraphTabs, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let tab = self.core.document().doc_info.tab_defs.get(usize::from(shape.tab_def_id))
            .ok_or(EditDocumentError::UnsupportedContent)?;
        Ok(ParagraphTabs {
            stops: tab.tabs.iter().map(|item| ParagraphTabStop {
                position: item.position, alignment: item.tab_type, leader: item.fill_type,
            }).collect(),
            auto_left: tab.auto_tab_left,
            auto_right: tab.auto_tab_right,
        })
    }

    pub(crate) fn set_body_paragraph_tabs(
        &mut self, target: BodyParagraph, tabs: ParagraphTabs,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if tabs.stops.len() > 32
            || tabs.stops.iter().any(|stop| !(1..=283465).contains(&stop.position) || stop.alignment > 3 || stop.leader > 3)
            || tabs.stops.windows(2).any(|pair| pair[0].position >= pair[1].position)
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let before = self.body_paragraph_tabs(target)?;
        let state: serde_json::Value = serde_json::from_str(
            &self.core.get_agent_paragraph_tabs_native(target.section, target.paragraph)
                .map_err(|_| EditDocumentError::EditFailed)?,
        ).map_err(|_| EditDocumentError::EditFailed)?;
        let token = state.get("token").and_then(serde_json::Value::as_str)
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if before == tabs {
            return Ok(applied(target, false));
        }
        let definition = TabDef {
            raw_data: None,
            attr: u32::from(tabs.auto_left) | (u32::from(tabs.auto_right) << 1),
            tabs: tabs.stops.iter().map(|stop| TabItem {
                position: stop.position, tab_type: stop.alignment, fill_type: stop.leader,
            }).collect(),
            auto_tab_left: tabs.auto_left,
            auto_tab_right: tabs.auto_right,
        };
        let document = self.core.document();
        let definitions = &document.doc_info.tab_defs;
        let existing = definitions.iter().position(|value| value == &definition);
        let id = u16::try_from(existing.unwrap_or(definitions.len()))
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        let appended = existing.is_none().then_some(definition);
        if appended.is_some() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let stops: Vec<_> = tabs.stops.iter().map(|stop| serde_json::json!({
            "position": stop.position, "type": stop.alignment, "fill": stop.leader
        })).collect();
        let request = serde_json::json!({
            "token": token, "tabStops": stops, "tabAutoLeft": tabs.auto_left, "tabAutoRight": tabs.auto_right
        }).to_string();
        let mods = ParaShapeMods { tab_def_id: Some(id), ..ParaShapeMods::default() };
        self.apply_body_paragraph_shape_with(target, &mods, appended, |core| {
            core.set_agent_paragraph_tabs_native(target.section, target.paragraph, &request)
                .map(|_| ()).map_err(|_| EditDocumentError::UnsupportedContent)
        })
    }

    pub(crate) fn body_paragraph_alignment(&self, target: BodyParagraph) -> Result<ParagraphAlignment, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        Ok(match shape.alignment {
            Alignment::Justify => ParagraphAlignment::Justify,
            Alignment::Left => ParagraphAlignment::Left,
            Alignment::Right => ParagraphAlignment::Right,
            Alignment::Center => ParagraphAlignment::Center,
            Alignment::Distribute => ParagraphAlignment::Distribute,
            Alignment::Split => ParagraphAlignment::Split,
        })
    }

    pub(crate) fn set_body_paragraph_alignment(
        &mut self, target: BodyParagraph, alignment: ParagraphAlignment,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (_, shape) = supported_shape(&self.core, target)?;
        let (native, properties) = native_alignment(alignment);
        if shape.alignment == native {
            return Ok(applied(target, false));
        }
        let mods = ParaShapeMods { alignment: Some(native), ..ParaShapeMods::default() };
        self.apply_body_paragraph_shape_with(target, &mods, None, |core| {
            core.apply_para_format_native(target.section, target.paragraph, properties)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn apply_body_paragraph_shape_with(
        &mut self, target: BodyParagraph, mods: &ParaShapeMods, appended_tab: Option<TabDef>,
        apply: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let (source_id, current_shape) = supported_shape(&self.core, target)?;
        let desired = mods.apply_to(current_shape);
        if &desired == current_shape {
            return Ok(applied(target, false));
        }
        if !raw_shape_can_rebuild(current_shape) {
            return Err(EditDocumentError::UnsupportedContent);
        }

        let document = self.core.document();
        let original = &document.sections[target.section];
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let resources = &document.doc_info;
        let existing = resources.para_shapes.iter().position(|shape| shape == &desired);
        let expected_id = u16::try_from(existing.unwrap_or(resources.para_shapes.len()))
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        debug_assert_ne!(source_id, expected_id);
        let expected_resources = if existing.is_some() && appended_tab.is_none() {
            document_resource_state(document)
        } else {
            let mut resources = resources.clone();
            if existing.is_none() {
                resources.para_shapes.push(desired.clone());
            }
            if let Some(tab) = appended_tab {
                resources.tab_defs.push(tab);
                resources.raw_stream_dirty = true;
            }
            document_resource_state_with_doc_info(document, &resources)
        };
        expected.paragraphs[target.paragraph].para_shape_id = expected_id;
        let expected_section = section_model_digest(&expected);
        let other_sections = other_section_state(document, target.section);
        let raw_doc_info = resources.raw_stream.as_deref().map(bytes_digest);
        let original_doc_info_seal = resources.raw_provenance.clone();

        self.atomic_edit(|core| {
            apply(core)?;
            let document = core.document();
            let (_, shape) = supported_shape(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            if !same_target_shape(shape, &desired)
                || section_model_digest(&document.sections[target.section]) != expected_section
                || other_section_state(document, target.section) != other_sections
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw_doc_info
                || document.doc_info.raw_provenance != original_doc_info_seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        Ok(applied(target, true))
    }
}

fn supported_shape(core: &DocumentCore, target: BodyParagraph) -> Result<(u16, &ParaShape), EditDocumentError> {
    let paragraph = structurally_editable_paragraph(core, target)?;
    let document = core.document();
    let section = &document.sections[target.section];
    let shape = document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
        .ok_or(EditDocumentError::UnsupportedContent)?;
    let unsupported_alignment = shape.raw_data.as_deref().is_some_and(|raw| {
        raw.get(..4).and_then(|flag| <[u8; 4]>::try_from(flag).ok())
            .is_none_or(|flag| (u32::from_le_bytes(flag) >> 2) & 0x07 > 5)
    });
    if document.header.distribution || document.header.encrypted || section.section_def.text_direction != 0
        || matches!(shape.hwpx_text_direction, Some(ParagraphTextDirection::Rtl | ParagraphTextDirection::Unknown(_)))
        || unsupported_alignment
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((paragraph.para_shape_id, shape))
}

fn raw_shape_can_rebuild(shape: &ParaShape) -> bool {
    shape.raw_data.as_deref().is_none_or(|raw| raw == serialize_para_shape(shape))
}

fn same_target_shape(actual: &ParaShape, desired: &ParaShape) -> bool {
    if !raw_shape_can_rebuild(actual) {
        return false;
    }
    if actual.raw_data.is_none() {
        return record_digest(actual) == record_digest(desired);
    }
    let mut without_raw = actual.clone();
    without_raw.raw_data = None;
    record_digest(&without_raw) == record_digest(desired)
}

fn native_alignment(alignment: ParagraphAlignment) -> (Alignment, &'static str) {
    match alignment {
        ParagraphAlignment::Justify => (Alignment::Justify, r#"{"alignment":"justify"}"#),
        ParagraphAlignment::Left => (Alignment::Left, r#"{"alignment":"left"}"#),
        ParagraphAlignment::Right => (Alignment::Right, r#"{"alignment":"right"}"#),
        ParagraphAlignment::Center => (Alignment::Center, r#"{"alignment":"center"}"#),
        ParagraphAlignment::Distribute => (Alignment::Distribute, r#"{"alignment":"distribute"}"#),
        ParagraphAlignment::Split => (Alignment::Split, r#"{"alignment":"split"}"#),
    }
}

fn applied(target: BodyParagraph, changed: bool) -> AppliedEdit {
    AppliedEdit { changed, affected_from: target, insertion_end: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, NewDocument, PageRange};

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13,
        73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
        8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0,
        12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2,
        0, 2, 31, 63, 212, 17, 101, 144, 0, 0, 0, 0,
        73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn named_styles_and_other_section_assets_are_preserved() {
        // A minimal embedded asset is owned by the other section.
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "앞🙂뒤편").unwrap();
        document.core.insert_section_break_native(0, 0, "앞🙂".chars().count()).unwrap();
        document.core.apply_para_format_native(0, 0, r#"{"marginLeft":3600,"marginRight":1200,"indent":600,"lineSpacing":170}"#).unwrap();
        document.core.insert_picture_native(
            1, 0, 0, &[], PNG, 1800, 1800, 1, 1, "png", "정렬과 무관한 이미지", None, None,
        ).unwrap();

        for format in FORMATS {
            let mut reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let source = reopened.core.document();
            let styles = record_digest(&source.doc_info.styles);
            let neighbors = other_section_state(source, 0);
            let (_, shape) = supported_shape(&reopened.core, BODY).unwrap();
            let geometry = (shape.margin_left, shape.margin_right, shape.indent, shape.line_spacing);
            let previous = reopened.body_paragraph_alignment(BODY).unwrap();
            let checkpoint = reopened.checkpoint().unwrap();
            let original_file = reopened.encode(format).unwrap();

            assert!(reopened.set_body_paragraph_alignment(BODY, ParagraphAlignment::Right).unwrap().changed);
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Right));
            assert_eq!(reopened.paragraph_text(BODY), Ok("앞🙂"));
            assert_eq!(other_section_state(reopened.core.document(), 0), neighbors);
            assert_eq!(record_digest(&reopened.core.document().doc_info.styles), styles);
            let (_, shape) = supported_shape(&reopened.core, BODY).unwrap();
            assert_eq!((shape.margin_left, shape.margin_right, shape.indent, shape.line_spacing), geometry);

            let roundtrip = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(roundtrip.body_paragraph_alignment(BODY), Ok(ParagraphAlignment::Right));
            let (_, shape) = supported_shape(&roundtrip.core, BODY).unwrap();
            assert_eq!((shape.margin_left, shape.margin_right, shape.indent, shape.line_spacing), geometry);
            let asset = &roundtrip.core.document().bin_data_content[0];
            assert_eq!(asset.extension, "png");
            assert_eq!(asset.data.load(), PNG);
            reopened.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(previous));
            assert_eq!(reopened.encode(format).unwrap(), original_file);
        }
    }

    #[test]
    fn semantically_different_reused_shape_rolls_back_the_native_edit() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.insert_text_native(0, 0, 0, "비교할 본문").unwrap();
        let (_, current) = supported_shape(&document.core, BODY).unwrap();
        let mut misleading = ParaShapeMods {
            alignment: Some(Alignment::Center), ..ParaShapeMods::default()
        }.apply_to(current);
        misleading.hwpx_plain_para_margin = !misleading.hwpx_plain_para_margin;
        let shapes = &mut document.core.document_mut().doc_info.para_shapes;
        if let Some(index) = shapes.iter().position(|shape| shape == &misleading) {
            shapes[index] = misleading;
        } else {
            shapes.push(misleading);
        }
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        let layout = document.layout(PageRange(0..1)).unwrap();
        let original = document.body_paragraph_alignment(BODY).unwrap();
        let section = section_model_digest(&document.core.document().sections[0]);
        let resources = document_resource_state(document.core.document());

        assert_eq!(document.set_body_paragraph_alignment(BODY, ParagraphAlignment::Center), Err(EditDocumentError::EditFailed));
        assert_eq!(document.body_paragraph_alignment(BODY), Ok(original));
        assert_eq!(section_model_digest(&document.core.document().sections[0]), section);
        assert!(document_resource_state(document.core.document()) == resources);
        assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout);
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }

    #[test]
    fn an_opaque_body_stream_and_an_unmodeled_shape_refuse_changes() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let section = &mut document.core.document_mut().sections[0];
        section.raw_stream.as_mut().unwrap().extend_from_slice(&[0x44, 0x51, 0x5a]);
        section.seal_raw_provenance();
        let before = document.encode(DocumentFormat::Hwp).unwrap();
        let mut reopened = EngineDocument::open(&before).unwrap();
        let original = reopened.body_paragraph_alignment(BODY).unwrap();
        assert_eq!(reopened.set_body_paragraph_alignment(BODY, ParagraphAlignment::Right), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(reopened.body_paragraph_alignment(BODY), Ok(original));
        assert_eq!(reopened.encode(DocumentFormat::Hwp).unwrap(), before);

        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let (id, shape) = supported_shape(&document.core, BODY).unwrap();
        let mut raw = serialize_para_shape(shape);
        raw.push(0xff);
        document.core.document_mut().doc_info.para_shapes[usize::from(id)].raw_data = Some(raw);
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        assert_eq!(document.set_body_paragraph_alignment(BODY, ParagraphAlignment::Right), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }
}
