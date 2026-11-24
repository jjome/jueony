use ::rhwp::model::{control::Control, document::LineNumberSettings};

use super::page_setup::matches_updated_section;
use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{has_unmapped_annotations, supports_body_text_edit, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, PageSetupError};

/// Restart numbering at each page or at the beginning of the section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineNumberRestart {
    Page = 1,
    Section = 2,
}

/// Basic horizontal HWPX body line numbering for one section.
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
        if self.opened_format != Some(DocumentFormat::Hwpx) {
            return Err(unsupported);
        }
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let editable = self.core.get_line_number_settings_native(index).ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|raw| raw["editable"].as_bool()) == Some(true);
        if !editable || !section.paragraphs.iter().all(|paragraph| {
            supports_body_text_edit(paragraph) && !has_unmapped_annotations(paragraph)
                && !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t')
        })
            || !section.section_def.master_pages.is_empty() || !section.section_def.extra_child_records.is_empty()
            || section.paragraphs.iter().flat_map(|p| &p.controls).any(|control| {
                matches!(control, Control::ColumnDef(columns) if columns.column_count != 1)
            })
        {
            return Err(unsupported);
        }
        let settings = &section.section_def.line_numbers;
        if settings == &LineNumberSettings::default() {
            return Ok(SectionLineNumbers::default());
        }
        let restart = match settings.restart_type {
            1 => LineNumberRestart::Page,
            2 => LineNumberRestart::Section,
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
        if !raw_section_can_rebuild(original, &expected) {
            return Err(PageSetupError::UnsupportedContent);
        }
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
            if !matches_updated_section(expected, actual, false)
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
}
