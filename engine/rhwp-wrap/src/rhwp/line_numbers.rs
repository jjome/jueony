use ::rhwp::model::{control::Control, document::LineNumberSettings};

use super::preservation::{copy_section_model, document_resource_state, other_section_state};
use super::section_content::laid_out_again;
use super::EngineDocument;
use crate::{BodyParagraph, EditDocumentError, PageSetupError};

/// Restart numbering at each page, at the beginning of the section, or go on from the section
/// before (이전 번호에 이어서 매기기).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineNumberRestart {
    Page = 1,
    Section = 2,
    Continue = 3,
}

/// Body line numbering of one horizontal section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionLineNumbers {
    pub enabled: bool,
    pub restart: LineNumberRestart,
    pub start: u16,
    pub interval: u16,
    /// Distance from the body in HWPUNIT (1/7200 inch).
    pub distance: u16,
}

impl Default for SectionLineNumbers {
    fn default() -> Self {
        Self { enabled: false, restart: LineNumberRestart::Section, start: 1, interval: 1, distance: 0 }
    }
}

impl EngineDocument {
    pub(crate) fn section_line_numbers(&self, index: usize) -> Result<SectionLineNumbers, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;

        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let editable = self.core.get_line_number_settings_native(index).ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|raw| raw["editable"].as_bool()) == Some(true);
        if !editable {
            return Err(unsupported);
        }
        let settings = &section.section_def.line_numbers;
        // Hangul writes zeros in places while the numbers are off: those read as the defaults.
        if settings == &LineNumberSettings::default()
            || (!settings.enabled && (settings.restart_type == 0 || settings.start_number == 0 || settings.count_by == 0))
        {
            return Ok(SectionLineNumbers::default());
        }
        let restart = match settings.restart_type {
            1 => LineNumberRestart::Page,
            2 => LineNumberRestart::Section,
            3 => LineNumberRestart::Continue,
            _ => return Err(unsupported),
        };
        Ok(SectionLineNumbers {
            enabled: settings.enabled,
            restart,
            start: u16::try_from(settings.start_number).ok().filter(|v| *v != 0).ok_or(unsupported)?,
            interval: u16::try_from(settings.count_by).ok().filter(|v| *v != 0).ok_or(unsupported)?,
            distance: u16::try_from(settings.distance).ok().filter(|v| *v <= 14173).ok_or(unsupported)?,
        })
    }

    pub(crate) fn set_section_line_numbers(&mut self, index: usize, settings: SectionLineNumbers) -> Result<bool, PageSetupError> {
        let current = self.section_line_numbers(index)?;
        let document = self.core.document();
        let original = &document.sections[index];
        if settings.start == 0 || settings.interval == 0 || settings.distance > 14173
            || u32::from(settings.distance) >= original.section_def.page_def.margin_left
        {
            return Err(PageSetupError::InvalidGeometry);
        }
        if current == settings {
            return Ok(false);
        }
        let mut expected = copy_section_model(original);
        let stored = LineNumberSettings {
            enabled: settings.enabled,
            restart_type: settings.restart as u32,
            start_number: settings.start.into(),
            count_by: settings.interval.into(),
            distance: settings.distance.into(),
        };
        for control in expected.paragraphs.iter_mut().flat_map(|p| &mut p.controls) {
            if let Control::SectionDef(definition) = control {
                definition.line_numbers = stored.clone();
            }
        }
        expected.section_def.line_numbers = stored;
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let json = serde_json::json!({
            "enabled": settings.enabled, "restartType": settings.restart as u32,
            "startNumber": settings.start, "countBy": settings.interval, "distance": settings.distance,
        }).to_string();
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            core.set_line_number_settings_native(index, &json).map_err(|_| failed)?;
            let document = core.document();
            let actual = document.sections.get(index).ok_or(failed)?;
            if !laid_out_again(&expected, actual)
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

    /// Whether 현재 문단 건너뜀 is on for a body paragraph: its lines have no number and are not
    /// counted.
    pub(crate) fn paragraph_skips_line_numbers(&self, at: BodyParagraph) -> Result<bool, EditDocumentError> {
        let paragraph = super::body_paragraph(&self.core, at).ok_or(EditDocumentError::ParagraphNotFound)?;
        let shapes = &self.core.document().doc_info.para_shapes;
        Ok(shapes.get(usize::from(paragraph.para_shape_id)).is_some_and(|shape| shape.suppress_line_numbers))
    }

    /// Turns 현재 문단 건너뜀 on or off for a run of body paragraphs of one section.
    pub(crate) fn set_paragraphs_skip_line_numbers(
        &mut self, section: usize, paragraphs: std::ops::RangeInclusive<usize>, skip: bool,
    ) -> Result<bool, EditDocumentError> {
        let texts = |document: &::rhwp::model::document::Document| document.sections.get(section).map(|section| {
            section.paragraphs.iter().map(|paragraph| (paragraph.text.clone(), paragraph.controls.len())).collect::<Vec<_>>()
        });
        let before = texts(self.core.document()).ok_or(EditDocumentError::ParagraphNotFound)?;
        self.atomic_edit(|core| {
            let changed = core.set_paragraph_skips_line_numbers_native(section, paragraphs, skip)
                .map_err(|_| EditDocumentError::InvalidRange)?;
            if texts(core.document()) != Some(before) {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(changed)
        })
    }
}
