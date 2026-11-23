use ::rhwp::model::{control::Control, raw_provenance::record_digest};
use ::rhwp::DocumentCore;

use super::page_setup::{matches_updated_section, valid_geometry};
use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{has_unmapped_annotations, supports_body_text_edit, EngineDocument};
use crate::{EditDocumentError, PageLength, PageSetupError};

const DEFAULT_TAB_SPACING: u32 = 8000;

impl EngineDocument {
    pub(crate) fn section_default_tab_spacing(&self, index: usize) -> Result<PageLength, PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let stored = section.section_def.default_tab_spacing;
        let effective = if stored == 0 { DEFAULT_TAB_SPACING } else { stored };
        if effective % 2 != 0 {
            return Err(PageSetupError::UnsupportedContent);
        }
        Ok(PageLength(effective / 2))
    }

    pub(crate) fn set_section_default_tab_spacing(
        &mut self, index: usize, spacing: PageLength,
    ) -> Result<bool, PageSetupError> {
        self.update_section_tabs(index, spacing, |core, index, json| {
            core.set_section_def_native(index, json).map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn update_section_tabs(
        &mut self, index: usize, spacing: PageLength,
        apply: impl FnOnce(&mut DocumentCore, usize, &str) -> Result<(), EditDocumentError>,
    ) -> Result<bool, PageSetupError> {
        let current = self.section_default_tab_spacing(index)?;
        let unsupported = PageSetupError::UnsupportedContent;
        if !(10..=999_900).contains(&spacing.0) {
            return Err(PageSetupError::InvalidGeometry);
        }
        if current == spacing {
            return Ok(false);
        }
        let document = self.core.document();
        let original = &document.sections[index];
        let definition = &original.section_def;
        if !valid_geometry(self.section_page_setup(index)?)
            || definition.text_direction != 0
            || original.paragraphs.iter().any(|paragraph| {
                !supports_body_text_edit(paragraph) || has_unmapped_annotations(paragraph)
                    || paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t')
                    || paragraph.controls.iter().any(|control| {
                        matches!(control, Control::ColumnDef(columns) if columns.column_count != 1)
                    })
            })
        {
            return Err(unsupported);
        }
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) {
            return Err(unsupported);
        }
        let mut owners = expected.paragraphs.iter_mut().enumerate().flat_map(|(index, paragraph)| {
            paragraph.controls.iter_mut().filter_map(move |control| match control {
                Control::SectionDef(owner) => Some((index, owner)),
                _ => None,
            })
        });
        let Some((0, owner)) = owners.next() else { return Err(unsupported) };
        if owners.next().is_some() || record_digest(owner.as_ref()) != record_digest(definition) {
            return Err(unsupported);
        }
        let stored = spacing.0 * 2;
        expected.section_def.default_tab_spacing = stored;
        owner.default_tab_spacing = stored;
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let json = format!(r#"{{"defaultTabSpacing":{stored}}}"#);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            apply(core, index, &json)?;
            let document = core.document();
            let actual = document.sections.get(index).ok_or(failed)?;
            if !matches_updated_section(expected, actual, true)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, Document, DocumentFormat, NewDocument, PageRange};

    #[test]
    fn tab_spacing_reopens_and_keeps_neighbor_and_failed_edits_unchanged() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "가\t탭").unwrap();
        core.insert_section_break_native(0, 0, 3).unwrap();
        core.insert_text_native(1, 0, 0, "나\t다음").unwrap();
        let tab_x = |document: &Document| {
            let rect = document.inner.core.get_cursor_rect_native(0, 0, 2).unwrap();
            super::super::parse_body_caret_rect(&rect).unwrap().x
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let neighbor = document.layout(PageRange(1..2)).unwrap();
            let neighbor_tabs = document.section_default_tab_spacing(1).unwrap();
            let old_x = tab_x(&document);
            assert_eq!(document.set_section_default_tab_spacing(0, PageLength(0)), Err(PageSetupError::InvalidGeometry));
            let spacing = PageLength(6500);
            assert_eq!(document.inner.update_section_tabs(0, spacing, |core, index, json| {
                core.set_section_def_native(index, json).unwrap();
                core.insert_text_native(1, 0, 0, "unexpected ").unwrap();
                Ok(())
            }), Err(PageSetupError::UpdateFailed));
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(document.layout(PageRange(1..2)).unwrap(), neighbor);
            assert_eq!(document.set_section_default_tab_spacing(0, spacing), Ok(true), "{format:?}");
            assert_eq!(document.set_section_default_tab_spacing(0, spacing), Ok(false));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_default_tab_spacing(0), Ok(spacing));
            assert_eq!(reopened.section_default_tab_spacing(1), Ok(neighbor_tabs));
            assert!(tab_x(&reopened) > old_x + 20.0, "{format:?}");
            assert_eq!(reopened.layout(PageRange(1..2)).unwrap(), neighbor);
        }
    }
}
