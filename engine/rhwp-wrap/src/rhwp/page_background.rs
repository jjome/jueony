use ::rhwp::model::{
    control::Control,
    document::{DocInfo, SectionDef},
    raw_provenance::record_digest,
    style::{BorderFill, Fill, FillType, SolidFill},
};

use super::page_setup::matches_updated_section;
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::EngineDocument;
use crate::{BackgroundParity, EditDocumentError, PageSetupError};

impl BackgroundParity {
    fn slot(self) -> usize {
        match self { Self::Even => 0, Self::Odd => 1 }
    }

    fn engine_kind(self) -> &'static str {
        match self { Self::Even => "even", Self::Odd => "odd" }
    }
}

impl EngineDocument {
    pub(crate) fn section_solid_background(&self, index: usize) -> Result<Option<[u8; 3]>, PageSetupError> {
        let document = self.core.document();
        let definition = &document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?.section_def;
        self.solid_background_token(index, "both")?;
        let current = read_color(&border_fill(&document.doc_info, definition.page_border_fill.border_fill_id)?)?;
        for row in &definition.extra_page_border_fills {
            if current != read_color(&border_fill(&document.doc_info, row.border_fill_id)?)? {
                return Err(PageSetupError::UnsupportedContent);
            }
        }
        Ok(current)
    }

    pub(crate) fn set_section_solid_background(
        &mut self, index: usize, color: Option<[u8; 3]>,
    ) -> Result<bool, PageSetupError> {
        self.update_solid_background(index, None, color)
    }

    pub(crate) fn section_parity_background(
        &self, index: usize, parity: BackgroundParity,
    ) -> Result<Option<[u8; 3]>, PageSetupError> {
        let document = self.core.document();
        let definition = &document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?.section_def;
        self.solid_background_token(index, parity.engine_kind())?;
        let slot = definition.extra_page_border_fills.get(parity.slot()).unwrap_or(&definition.page_border_fill);
        read_color(&border_fill(&document.doc_info, slot.border_fill_id)?)
    }

    pub(crate) fn update_solid_background(
        &mut self, index: usize, parity: Option<BackgroundParity>, color: Option<[u8; 3]>,
    ) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let document = self.core.document();
        let original = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let scope = parity.map_or("both", BackgroundParity::engine_kind);
        let token = self.solid_background_token(index, scope)?;
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) || !doc_info_can_rebuild(document) {
            return Err(unsupported);
        }
        let mut info = document.doc_info.clone();
        if !update_background_slots(&mut expected.section_def, &mut info, parity, color)? {
            return Ok(false);
        }
        let mut owners = expected.paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls).filter_map(|control| {
            match control {
                Control::SectionDef(owner) => Some(owner),
                _ => None,
            }
        });
        let owner = owners.next().ok_or(unsupported)?;
        // HWPX resolves external master references after parsing the section control.
        let mut previous_owner = owner.as_ref().clone();
        let mut previous_definition = original.section_def.clone();
        previous_owner.master_pages.clear();
        previous_definition.master_pages.clear();
        if owners.next().is_some() || record_digest(&previous_owner) != record_digest(&previous_definition) {
            return Err(unsupported);
        }
        **owner = expected.section_def.clone();
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state_with_doc_info(document, &info);
        let [red, green, blue] = color.unwrap_or_default();
        let kind = if color.is_some() { "solid" } else { "none" };
        let json = format!(r##"{{"fillType":"{kind}","color":"#{red:02x}{green:02x}{blue:02x}","token":"{token}"}}"##);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            core.set_agent_page_background_native(index, scope, &json).map_err(|_| failed)?;
            let document = core.document();
            let section = document.sections.get(index).ok_or(failed)?;
            if !matches_updated_section(expected, section, false)
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }

    fn solid_background_token(&self, index: usize, scope: &str) -> Result<String, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let reply = self.core.get_agent_page_background_native(index, scope).map_err(|_| unsupported)?;
        // The engine emits a fixed-width hex token or null for unsupported fills.
        let token = reply.split_once(r#""token":""#).and_then(|(_, tail)| tail.split_once('"'))
            .map(|(token, _)| token)
            .filter(|token| token.len() == 64 && token.as_bytes().iter().all(u8::is_ascii_hexdigit))
            .ok_or(unsupported)?;
        Ok(token.to_owned())
    }
}

fn border_fill(info: &DocInfo, id: u16) -> Result<BorderFill, PageSetupError> {
    if id == 0 {
        return Ok(BorderFill::default());
    }
    info.border_fills.get(usize::from(id) - 1).cloned().ok_or(PageSetupError::UnsupportedContent)
}

fn read_color(border: &BorderFill) -> Result<Option<[u8; 3]>, PageSetupError> {
    match (&border.fill.fill_type, border.fill.solid) {
        (FillType::None, None) => Ok(None),
        (FillType::Solid, Some(solid)) => {
            let [red, green, blue, _] = solid.background_color.to_le_bytes();
            Ok(Some([red, green, blue]))
        }
        _ => Err(PageSetupError::UnsupportedContent),
    }
}

fn update_background_slots(
    definition: &mut SectionDef, info: &mut DocInfo, parity: Option<BackgroundParity>, color: Option<[u8; 3]>,
) -> Result<bool, PageSetupError> {
    if let Some(parity) = parity {
        let index = parity.slot();
        let mut slot = definition.extra_page_border_fills.get(index).unwrap_or(&definition.page_border_fill).clone();
        if !update_slot(&mut slot, info, color)? {
            return Ok(false);
        }
        if definition.extra_page_border_fills.len() <= index {
            definition.extra_page_border_fills.resize(index + 1, definition.page_border_fill.clone());
        }
        definition.extra_page_border_fills[index] = slot;
        return Ok(true);
    }
    let mut changed = false;
    for slot in std::iter::once(&mut definition.page_border_fill).chain(&mut definition.extra_page_border_fills) {
        changed |= update_slot(slot, info, color)?;
    }
    Ok(changed)
}

fn update_slot(slot: &mut ::rhwp::model::page::PageBorderFill, info: &mut DocInfo, color: Option<[u8; 3]>) -> Result<bool, PageSetupError> {
    let mut border = border_fill(info, slot.border_fill_id)?;
    if read_color(&border)? == color {
        return Ok(false);
    }
    let solid = color.map(|[red, green, blue]| SolidFill {
        background_color: u32::from_le_bytes([red, green, blue, 0]),
        pattern_color: border.fill.solid.map_or(0, |fill| fill.pattern_color),
        pattern_type: border.fill.solid.map_or(-1, |fill| fill.pattern_type),
    });
    border.fill = Fill { fill_type: if solid.is_some() { FillType::Solid } else { FillType::None }, solid, ..Fill::default() };
    border.raw_data = None;
    let id = u16::try_from(info.border_fills.len() + 1).ok().filter(|&id| id < u16::MAX)
        .ok_or(PageSetupError::UnsupportedContent)?;
    info.border_fills.push(border);
    slot.border_fill_id = id;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument, PageRange};

    #[test]
    fn parity_background_round_trip_keeps_other_slots_and_restores_checkpoint() {
        use BackgroundParity::{Even, Odd};
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "첫 쪽둘째 쪽").unwrap();
        core.insert_page_break_native(0, 0, 3).unwrap();
        core.insert_section_break_native(0, 1, 4).unwrap();
        core.insert_text_native(1, 0, 0, "다음 구역").unwrap();
        let both = Some([207, 229, 250]);
        let odd = Some([235, 205, 179]);
        source.set_section_solid_background(0, both).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&source.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let neighbor = doc.layout(PageRange(2..3)).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            assert_eq!(doc.set_section_parity_background(0, Odd, both), Ok(false));
            assert_eq!(doc.set_section_parity_background(0, Odd, odd), Ok(true));
            assert_eq!(doc.set_section_parity_background(0, Odd, odd), Ok(false));
            assert_eq!(doc.section_parity_background(0, Even), Ok(both));
            let edited = doc.encode(format).unwrap();
            let mut reopened = open_document(&edited).unwrap();
            assert_eq!(reopened.section_parity_background(0, Odd), Ok(odd));
            assert_eq!(reopened.section_solid_background(0), Err(PageSetupError::UnsupportedContent));
            let pages = reopened.layout(PageRange(0..2)).unwrap().pages;
            assert_eq!(pages[0].solid_background.unwrap().1, odd.unwrap());
            assert_eq!(pages[1].solid_background.unwrap().1, both.unwrap());
            assert_eq!(reopened.layout(PageRange(2..3)).unwrap(), neighbor);
            assert_eq!(reopened.set_section_parity_background(0, Even, None), Ok(true));
            let cleared = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(cleared.section_parity_background(0, Even), Ok(None));
            assert_eq!(cleared.section_parity_background(0, Odd), Ok(odd));
            assert_eq!(cleared.layout(PageRange(2..3)).unwrap(), neighbor);
            let after = doc.checkpoint().unwrap();
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.section_solid_background(0), Ok(both));
            doc.restore_checkpoint(&after).unwrap();
            assert_eq!(doc.encode(format).unwrap(), edited);
        }
    }

    #[test]
    fn solid_background_reopens_in_both_formats_without_changing_other_sections() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "본문").unwrap();
        core.insert_section_break_native(0, 0, 2).unwrap();
        core.insert_text_native(1, 0, 0, "다음 구역").unwrap();
        let color = Some([207, 229, 250]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let layout = document.layout(PageRange(0..2)).unwrap();
            let neighbor_color = document.section_solid_background(1).unwrap();
            let svg = document.inner.core.render_page_svg_native(1).unwrap();
            let previous = document.inner.core.document().doc_info.border_fills.iter().map(record_digest).collect::<Vec<_>>();
            assert_eq!(document.set_section_solid_background(0, color), Ok(true), "{format:?}");
            assert_eq!(document.set_section_solid_background(0, color), Ok(false));
            assert!(document.inner.core.document().doc_info.border_fills.iter()
                .take(previous.len()).map(record_digest).eq(previous));
            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_solid_background(0), Ok(color));
            assert_eq!(reopened.section_solid_background(1), Ok(neighbor_color));
            let mut projected = reopened.layout(PageRange(0..2)).unwrap();
            assert_eq!(projected.pages[0].solid_background.unwrap().1, color.unwrap());
            projected.pages[0].solid_background = layout.pages[0].solid_background;
            assert_eq!(projected, layout);
            assert_eq!(reopened.inner.core.render_page_svg_native(1).unwrap(), svg);
            assert!(reopened.inner.core.render_page_svg_native(0).unwrap().to_ascii_lowercase().contains("#cfe5fa"), "{format:?}");
            assert_eq!(reopened.set_section_solid_background(0, None), Ok(true));
            let reopened = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_solid_background(0), Ok(None));
        }
    }

    #[test]
    fn solid_recording_port_refuses_gradient_and_image_without_changing_bytes() {
        use ::rhwp::model::style::{FillType, GradientFill, ImageFill};
        for fill_type in [FillType::Gradient, FillType::Image] {
            let mut source = new_document(NewDocument::default()).unwrap();
            source.set_section_solid_background(0, Some([1, 2, 3])).unwrap();
            let model = source.inner.core.document_mut();
            let id = model.sections[0].section_def.page_border_fill.border_fill_id;
            let fill = &mut model.doc_info.border_fills[usize::from(id) - 1].fill;
            fill.fill_type = fill_type;
            fill.solid = None;
            if fill_type == FillType::Gradient {
                fill.gradient = Some(GradientFill {
                    gradient_type: 1, colors: vec![0x000000, 0xffffff], ..Default::default()
                });
            } else {
                fill.image = Some(ImageFill { bin_data_id: 1, ..Default::default() });
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let fixture = source.encode(format).unwrap();
                let mut reopened = open_document(&fixture).unwrap();
                let before = reopened.encode(format).unwrap();
                assert_eq!(reopened.section_solid_background(0), Err(PageSetupError::UnsupportedContent), "{fill_type:?} {format:?}");
                assert_eq!(reopened.set_section_solid_background(0, Some([3, 2, 1])),
                    Err(PageSetupError::UnsupportedContent), "{fill_type:?} {format:?}");
                assert_eq!(reopened.encode(format).unwrap(), before);
            }
        }
    }
}
