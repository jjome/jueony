use ::rhwp::model::{
    control::Control,
    document::{DocInfo, SectionDef},
    raw_provenance::record_digest,
    style::{BorderFill, Fill, FillType, GradientFill, SolidFill},
};

use super::page_setup::matches_updated_section;
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::EngineDocument;
use crate::{BackgroundParity, EditDocumentError, PageGradient, PageSetupError};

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
        let scope = parity.map_or("both", BackgroundParity::engine_kind);
        let token = self.solid_background_token(index, scope)?;
        let kind = if color.is_some() { "solid" } else { "none" };
        let json = serde_json::json!({ "fillType": kind, "color": css_color(color.unwrap_or_default()), "token": token });
        self.update_background(index, parity, Some(json), |border| solid_fill(border, color))
    }

    pub(crate) fn section_page_gradient(
        &self, index: usize, parity: Option<BackgroundParity>,
    ) -> Result<Option<PageGradient>, PageSetupError> {
        let document = self.core.document();
        let definition = &document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?.section_def;
        self.background_token(index, parity.map_or("both", BackgroundParity::engine_kind), "gradientToken")?;
        let slot = parity.and_then(|side| definition.extra_page_border_fills.get(side.slot()))
            .unwrap_or(&definition.page_border_fill);
        let fill = border_fill(&document.doc_info, slot.border_fill_id)?;
        let Some(gradient) = fill.fill.gradient else { return Ok(None) };
        let [start, end] = gradient.colors.as_slice() else { return Err(PageSetupError::UnsupportedContent) };
        Ok(Some(PageGradient { start: rgb(*start), end: rgb(*end), angle: gradient.angle as u16 }))
    }

    pub(crate) fn set_section_page_gradient(
        &mut self, index: usize, parity: Option<BackgroundParity>, gradient: PageGradient,
    ) -> Result<bool, PageSetupError> {
        if gradient.angle > 360 || gradient.start == gradient.end {
            return Err(PageSetupError::InvalidGeometry);
        }
        let token = self.background_token(index, parity.map_or("both", BackgroundParity::engine_kind), "gradientToken")?;
        let json = serde_json::json!({
            "fillType": "gradient", "color": css_color(gradient.start), "endColor": css_color(gradient.end),
            "angle": gradient.angle, "token": token,
        });
        self.update_background(index, parity, Some(json), |border| {
            let mut shape = border.fill.gradient.clone().unwrap_or_else(|| GradientFill {
                gradient_type: 1, center_x: 50, center_y: 50, blur: 100, step_center: 50, ..GradientFill::default()
            });
            shape.colors = [gradient.start, gradient.end].map(|[r, g, b]| u32::from_le_bytes([r, g, b, 0])).into();
            shape.angle = gradient.angle as i16;
            Ok(Fill { fill_type: FillType::Gradient, gradient: Some(shape), ..Fill::default() })
        })
    }

    pub(crate) fn replace_section_page_gradient(
        &mut self, index: usize, parity: Option<BackgroundParity>, color: Option<[u8; 3]>,
    ) -> Result<bool, PageSetupError> {
        self.background_token(index, parity.map_or("both", BackgroundParity::engine_kind), "gradientToken")?;
        self.update_background(index, parity, None, |border| {
            if border.fill.fill_type != FillType::Gradient {
                return Ok(border.fill.clone());
            }
            // Preserve the existing border definition while changing its fill.
            solid_fill(&BorderFill::default(), color)
        })
    }

    fn update_background(
        &mut self, index: usize, parity: Option<BackgroundParity>, command: Option<serde_json::Value>,
        replacement: impl Fn(&BorderFill) -> Result<Fill, PageSetupError>,
    ) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let document = self.core.document();
        let original = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let scope = parity.map_or("both", BackgroundParity::engine_kind);
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) || !doc_info_can_rebuild(document) {
            return Err(unsupported);
        }
        let mut info = document.doc_info.clone();
        if !update_background_slots(&mut expected.section_def, &mut info, parity, replacement)? {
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
        let updated = command.is_none().then(|| {
            let mut updated = document.clone();
            info.raw_stream_dirty = true;
            updated.doc_info = info;
            let section = &mut updated.sections[index];
            section.section_def = expected.section_def.clone();
            section.paragraphs.clone_from(&expected.paragraphs);
            section.raw_stream = None;
            updated
        });
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            if let Some(updated) = updated {
                core.set_document(updated);
            } else if let Some(command) = command {
                core.set_agent_page_background_native(index, scope, &command.to_string()).map_err(|_| failed)?;
            }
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
        self.background_token(index, scope, "token")
    }

    fn background_token(&self, index: usize, scope: &str, key: &str) -> Result<String, PageSetupError> {
        if self.core.document().sections.get(index).is_none() {
            return Err(PageSetupError::SectionNotFound);
        }
        let unsupported = PageSetupError::UnsupportedContent;
        let reply = self.core.get_agent_page_background_native(index, scope).map_err(|_| unsupported)?;
        let value: serde_json::Value = serde_json::from_str(&reply).map_err(|_| unsupported)?;
        value[key].as_str()
            .filter(|token| token.len() == 64 && token.as_bytes().iter().all(u8::is_ascii_hexdigit))
            .map(str::to_owned).ok_or(unsupported)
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

pub(super) fn update_background_slots(
    definition: &mut SectionDef, info: &mut DocInfo, parity: Option<BackgroundParity>, replacement: impl Fn(&BorderFill) -> Result<Fill, PageSetupError>,
) -> Result<bool, PageSetupError> {
    if let Some(parity) = parity {
        let index = parity.slot();
        let mut slot = definition.extra_page_border_fills.get(index).unwrap_or(&definition.page_border_fill).clone();
        if !update_slot(&mut slot, info, &replacement)? {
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
        changed |= update_slot(slot, info, &replacement)?;
    }
    Ok(changed)
}

fn solid_fill(border: &BorderFill, color: Option<[u8; 3]>) -> Result<Fill, PageSetupError> {
    if read_color(border)? == color {
        return Ok(border.fill.clone());
    }
    let solid = color.map(|[red, green, blue]| SolidFill {
        background_color: u32::from_le_bytes([red, green, blue, 0]),
        pattern_color: border.fill.solid.map_or(0, |fill| fill.pattern_color),
        pattern_type: border.fill.solid.map_or(-1, |fill| fill.pattern_type),
    });
    Ok(Fill { fill_type: if solid.is_some() { FillType::Solid } else { FillType::None }, solid, ..Fill::default() })
}

fn update_slot(
    slot: &mut ::rhwp::model::page::PageBorderFill, info: &mut DocInfo,
    replacement: &impl Fn(&BorderFill) -> Result<Fill, PageSetupError>,
) -> Result<bool, PageSetupError> {
    let mut border = border_fill(info, slot.border_fill_id)?;
    let next = replacement(&border)?;
    if border.fill == next {
        return Ok(false);
    }
    border.fill = next;
    border.raw_data = None;
    let id = u16::try_from(info.border_fills.len() + 1).ok().filter(|&id| id < u16::MAX)
        .ok_or(PageSetupError::UnsupportedContent)?;
    info.border_fills.push(border);
    slot.border_fill_id = id;
    Ok(true)
}

pub(super) fn rgb(color: u32) -> [u8; 3] {
    let [r, g, b, _] = color.to_le_bytes();
    [r, g, b]
}

fn css_color([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument, PageRange};

    #[test]
    fn gradient_rejects_radial_and_image_background_without_mutation() {
        const PNG: &[u8] = &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
            0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
            120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
            0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        let gradient = PageGradient { start: [10, 20, 30], end: [140, 180, 220], angle: 30 };
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let core = &mut fixture.inner.core;
        let asset: serde_json::Value = serde_json::from_str(&core.register_page_background_image_native(PNG, "png").unwrap()).unwrap();
        let settings = [
            serde_json::json!({"fillType": "gradient", "gradient": {
                "type": 2, "angle": 0, "centerX": 50, "centerY": 50, "blur": 100, "stepCenter": 50,
                "colors": ["#112233", "#667788"],
            }}),
            serde_json::json!({"fillType": "image", "image": {
                "binDataId": asset["binDataId"], "brightness": 0, "contrast": 0, "effect": 0, "mode": "center",
            }}),
        ];
        for settings in settings {
            fixture.inner.core.set_page_border_fill_entry_native(0, "odd", &settings.to_string()).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut doc = open_document(&fixture.encode(format).unwrap()).unwrap();
                let original = doc.encode(format).unwrap();
                for parity in [None, Some(BackgroundParity::Odd)] {
                    assert_eq!(doc.set_section_page_gradient(0, parity, gradient), Err(PageSetupError::UnsupportedContent));
                    assert_eq!(doc.replace_section_page_gradient(0, parity, Some([32, 64, 96])), Err(PageSetupError::UnsupportedContent));
                    assert_eq!(doc.replace_section_page_gradient(0, parity, None), Err(PageSetupError::UnsupportedContent));
                }
                assert_eq!(doc.encode(format).unwrap(), original);
                doc.set_section_page_gradient(0, Some(BackgroundParity::Even), gradient).unwrap();
                assert_eq!(doc.section_page_gradient(0, Some(BackgroundParity::Odd)), Err(PageSetupError::UnsupportedContent));
            }
        }
    }

    #[test]
    fn gradient_preserves_first_page_and_border_region() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let core = &mut fixture.inner.core;
        core.insert_text_native(0, 0, 0, "앞뒤").unwrap();
        core.insert_page_break_native(0, 0, 1).unwrap();
        core.set_page_border_fill_entry_native(0, "both", r##"{
            "basis":"page","fillArea":"border","firstPageFill":true,"firstPageBorder":false,"headerInside":true,"footerInside":true,
            "spacingLeft":650,"spacingRight":500,"fillType":"solid","fillColor":"#90B0C0"
        }"##).unwrap();
        let gradient = PageGradient { start: [10, 20, 30], end: [140, 180, 220], angle: 30 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&fixture.encode(format).unwrap()).unwrap();
            let region = doc.layout(PageRange(0..2)).unwrap().pages[0].solid_background.unwrap().0;
            assert_eq!(doc.set_section_page_gradient(0, None, gradient), Ok(true));
            let mut reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            let pages = reopened.layout(PageRange(0..2)).unwrap().pages;
            assert_eq!(pages[0].gradient_background.as_ref().unwrap().bounds, region);
            assert!(pages[1].gradient_background.is_none());
            let svg = reopened.inner.core.render_page_svg_native(0).unwrap();
            assert!(svg.contains("linearGradient"));
            assert!(svg.to_ascii_lowercase().contains("#0a141e"));
            let before = &reopened.inner.core.document().sections[0].section_def;
            let policy = (before.flags, before.page_border_fill.attr, before.page_border_fill.spacing_left,
                before.page_border_fill.spacing_right);
            assert_eq!(reopened.replace_section_page_gradient(0, None, Some([32, 64, 96])), Ok(true));
            let mut solid = open_document(&reopened.encode(format).unwrap()).unwrap();
            let after = &solid.inner.core.document().sections[0].section_def;
            assert_eq!((after.flags, after.page_border_fill.attr, after.page_border_fill.spacing_left,
                after.page_border_fill.spacing_right), policy);
            assert!(after.first_page_fill);
            let pages = solid.layout(PageRange(0..2)).unwrap().pages;
            assert_eq!(pages[0].solid_background, Some((region, [32, 64, 96])));
            assert_eq!(pages[1].solid_background.unwrap().1, [255, 255, 255]);
            assert_eq!(solid.replace_section_page_gradient(0, None, None), Ok(false));
        }
    }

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
