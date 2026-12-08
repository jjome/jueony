use ::rhwp::model::{
    control::Control,
    document::Section,
    page::{ColumnDef, ColumnDirection, ColumnType},
};

use super::page_setup::{matches_updated_section, valid_geometry};
use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{supports_plain_body_edit, EngineDocument};
use crate::{EditDocumentError, PageLength, PageSetupError};

impl EngineDocument {
    pub(crate) fn section_columns(&self, index: usize) -> Result<(u8, PageLength), PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        read_columns(column_owner(section)?.1)
    }

    pub(crate) fn set_section_columns(&mut self, index: usize, count: u8, gap: PageLength) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let geometry = PageSetupError::InvalidGeometry;
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let current = read_columns(current)?;
        let setup = self.section_page_setup(index)?;
        let spacing = i16::try_from(gap.0).map_err(|_| geometry)?;
        if count == 0 || (count == 1 && gap.0 != 0) || !valid_geometry(setup) {
            return Err(geometry);
        }
        let margins = setup.margins;
        let body_width = setup.oriented_size().0.0 - margins.left.0 - margins.right.0 - margins.gutter.0;
        if u32::from(count) + u32::from(count - 1) * gap.0 > body_width {
            return Err(geometry);
        }
        if current == (count, gap) {
            return Ok(false);
        }
        if section.section_def.text_direction != 0
            || !section.paragraphs.iter().all(supports_plain_body_edit)
        {
            return Err(unsupported);
        }
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let Control::ColumnDef(columns) = &mut expected.paragraphs[0].controls[owner] else {
            return Err(unsupported);
        };
        columns.column_count = u16::from(count);
        columns.spacing = spacing;
        columns.raw_attr = 0;
        columns.widths.clear();
        columns.gaps.clear();
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            core.set_column_def_native(index, u16::from(count), 0, true, spacing).map_err(|_| failed)?;
            let document = core.document();
            let updated = document.sections.get(index).ok_or(failed)?;
            if !matches_updated_section(expected, updated, true)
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

impl EngineDocument {
    /// Whether the section's columns have a 구분선 between them.
    pub(crate) fn section_column_separator(&self, index: usize) -> Result<bool, PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let definition = column_owner(section)?.1;
        read_columns(definition)?;
        Ok(definition.separator_type != 0)
    }

    /// Puts a thin solid 구분선 between the section's columns, or takes it away. A section
    /// with one column takes none.
    pub(crate) fn set_section_column_separator(&mut self, index: usize, on: bool) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let (count, gap) = read_columns(current)?;
        if (current.separator_type != 0) == on {
            return Ok(false);
        }
        if on && count < 2 {
            return Err(PageSetupError::InvalidGeometry);
        }
        if section.section_def.text_direction != 0 || !section.paragraphs.iter().all(supports_plain_body_edit) {
            return Err(unsupported);
        }
        let spacing = i16::try_from(gap.0).map_err(|_| PageSetupError::InvalidGeometry)?;
        let (kind, width) = if on { (1, 1) } else { (0, 0) };
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let Control::ColumnDef(columns) = &mut expected.paragraphs[0].controls[owner] else {
            return Err(unsupported);
        };
        columns.separator_type = kind;
        columns.separator_width = width;
        columns.separator_color = 0;
        columns.raw_attr = 0;
        columns.widths.clear();
        columns.gaps.clear();
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let Some(Control::ColumnDef(columns)) = core.document_mut().sections.get_mut(index)
                .and_then(|section| section.paragraphs.first_mut()).and_then(|first| first.controls.get_mut(owner))
            else {
                return Err(failed);
            };
            columns.separator_type = kind;
            columns.separator_width = width;
            columns.separator_color = 0;
            // The same call a count change makes, so the pages are laid out again with the line.
            core.set_column_def_native(index, u16::from(count), 0, true, spacing).map_err(|_| failed)?;
            let document = core.document();
            let updated = document.sections.get(index).ok_or(failed)?;
            // The wrap width is unchanged, so the lines may be kept as they were or built again.
            if !(matches_updated_section(expected.clone(), updated, false) || matches_updated_section(expected, updated, true))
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

pub(super) fn column_owner(section: &Section) -> Result<(usize, &ColumnDef), PageSetupError> {
    let unsupported = PageSetupError::UnsupportedContent;
    let mut columns = section.paragraphs.iter().enumerate().flat_map(|(paragraph, owner)| {
        owner.controls.iter().enumerate().filter_map(move |(index, control)| match control {
            Control::ColumnDef(definition) => Some((paragraph, index, definition)),
            _ => None,
        })
    });
    let Some((0, index, definition)) = columns.next() else { return Err(unsupported) };
    if columns.next().is_some() {
        return Err(unsupported);
    }
    Ok((index, definition))
}

pub(super) fn read_columns(definition: &ColumnDef) -> Result<(u8, PageLength), PageSetupError> {
    let unsupported = PageSetupError::UnsupportedContent;
    if !definition.same_width || definition.direction != ColumnDirection::LeftToRight
        || definition.column_type != ColumnType::Normal || definition.column_count == 0
    {
        return Err(unsupported);
    }
    let count = u8::try_from(definition.column_count).map_err(|_| unsupported)?;
    let spacing = u32::try_from(definition.spacing).map_err(|_| unsupported)?;
    Ok((count, PageLength(spacing)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, BodyParagraph, DocumentFormat, NewDocument, PageRange};

    #[test]
    fn equal_columns_reopen_with_visible_second_column_and_preserve_neighbor() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        let text = "본문 조판 ".repeat(400);
        core.insert_text_native(0, 0, 0, &text).unwrap();
        core.insert_section_break_native(0, 0, text.chars().count()).unwrap();
        core.insert_text_native(1, 0, 0, "다음 구역").unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let original_layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            let mut neighbor = original_layout.pages.last().unwrap().clone();
            let page_setup = document.section_page_setup(0).unwrap();
            assert_eq!(document.set_section_columns(0, 3, PageLength(32_767)), Err(PageSetupError::InvalidGeometry));
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(document.set_section_columns(0, 2, PageLength(1200)), Ok(true), "{format:?}");
            assert_eq!(document.set_section_columns(0, 2, PageLength(1200)), Ok(false));
            let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_columns(0), Ok((2, PageLength(1200))));
            assert_eq!(reopened.section_columns(1), Ok((1, PageLength(0))));
            assert_eq!(reopened.paragraph_text(first).unwrap(), text);
            assert_eq!(reopened.section_page_setup(0).unwrap(), page_setup);
            let layout = reopened.layout(PageRange(0..reopened.inner.core.page_count())).unwrap();
            let page = &layout.pages[0];
            assert!(page.text.iter().any(|run| run.bounds.x > page.size.width / 2.0), "{format:?}");
            let after = layout.pages.last().unwrap();
            neighbor.index = after.index;
            assert_eq!(*after, neighbor);
            // 구분선: needs two columns, survives a save, and comes off again.
            assert_eq!(reopened.section_column_separator(0), Ok(false));
            assert_eq!(reopened.set_section_column_separator(0, true), Ok(true), "{format:?}");
            assert_eq!(reopened.set_section_column_separator(0, true), Ok(false));
            let mut lined = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(lined.section_column_separator(0), Ok(true), "{format:?}");
            assert_eq!(lined.section_columns(0), Ok((2, PageLength(1200))));
            assert_eq!(lined.set_section_column_separator(0, false), Ok(true));
            assert_eq!(lined.section_column_separator(1), Ok(false));
            assert_eq!(lined.set_section_column_separator(1, true), Err(PageSetupError::InvalidGeometry));
            assert_eq!(reopened.set_section_column_separator(0, false), Ok(true));
            assert_eq!(reopened.set_section_columns(0, 1, PageLength(0)), Ok(true));
            let reopened = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_columns(0), Ok((1, PageLength(0))));
        }
    }
}
