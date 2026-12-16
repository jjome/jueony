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
        read_any_direction(column_owner(section)?.1)
    }

    pub(crate) fn set_section_columns(&mut self, index: usize, count: u8, gap: PageLength) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let geometry = PageSetupError::InvalidGeometry;
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let column_kind = kind_code(current.column_type);
        let same = current.same_width;
        let current = read_any_direction(current)?;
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
        // Columns of their own widths are made equal again even when count and gap stay.
        if current == (count, gap) && same {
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
        columns.same_width = true;
        columns.raw_attr = 0;
        columns.widths.clear();
        columns.gaps.clear();
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            core.set_column_def_native(index, u16::from(count), column_kind, true, spacing).map_err(|_| failed)?;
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
    /// The 구분선 between the section's columns: its line kind, width step and colour.
    pub(crate) fn section_column_separator(&self, index: usize) -> Result<Option<(u8, u8, u32)>, PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let definition = column_owner(section)?.1;
        read_any_direction(definition)?;
        Ok((definition.separator_type != 0).then_some((definition.separator_type, definition.separator_width, definition.separator_color)))
    }

    /// Puts a 구분선 of one line kind (1-5), width step (0-15) and colour between the section's
    /// columns, or takes it away. A section
    /// with one column takes none.
    pub(crate) fn set_section_column_separator(&mut self, index: usize, line: Option<(u8, u8, u32)>) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let (count, gap) = read_any_direction(current)?;
        let same = current.same_width;
        let column_kind = kind_code(current.column_type);
        if line.is_some_and(|(kind, width, colour)| !(1..=5).contains(&kind) || width > 15 || colour > 0x00FF_FFFF) {
            return Err(PageSetupError::InvalidGeometry);
        }
        let (kind, width, colour) = line.unwrap_or((0, 0, 0));
        if (current.separator_type, current.separator_width, current.separator_color) == (kind, width, colour) {
            return Ok(false);
        }
        if line.is_some() && count < 2 {
            return Err(PageSetupError::InvalidGeometry);
        }
        if section.section_def.text_direction != 0 || !section.paragraphs.iter().all(supports_plain_body_edit) {
            return Err(unsupported);
        }
        let spacing = i16::try_from(gap.0).map_err(|_| PageSetupError::InvalidGeometry)?;
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let Control::ColumnDef(columns) = &mut expected.paragraphs[0].controls[owner] else {
            return Err(unsupported);
        };
        columns.separator_type = kind;
        columns.separator_width = width;
        columns.separator_color = colour;
        columns.raw_attr = 0;
        // Columns of their own widths keep them.
        if same {
            columns.widths.clear();
            columns.gaps.clear();
        }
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
            columns.separator_color = colour;
            // The same call a count change makes, so the pages are laid out again with the line.
            core.set_column_def_native(index, u16::from(count), column_kind, same, spacing).map_err(|_| failed)?;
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

impl EngineDocument {
    /// 단 방향: 0 fills the columns from the left, 1 from the right, 2 mirrors on even pages.
    pub(crate) fn section_column_direction(&self, index: usize) -> Result<u8, PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let definition = column_owner(section)?.1;
        read_any_direction(definition)?;
        Ok(direction_code(definition.direction))
    }

    /// Changes the side the section's columns are filled from. One column has no side.
    pub(crate) fn set_section_column_direction(&mut self, index: usize, direction: u8) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let wanted = match direction {
            0 => ColumnDirection::LeftToRight,
            1 => ColumnDirection::RightToLeft,
            2 => ColumnDirection::Mirror,
            _ => return Err(PageSetupError::InvalidGeometry),
        };
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let (count, gap) = read_any_direction(current)?;
        let same = current.same_width;
        let column_kind = kind_code(current.column_type);
        if current.direction == wanted {
            return Ok(false);
        }
        if count < 2 {
            return Err(PageSetupError::InvalidGeometry);
        }
        if section.section_def.text_direction != 0 || !section.paragraphs.iter().all(supports_plain_body_edit) {
            return Err(unsupported);
        }
        let spacing = i16::try_from(gap.0).map_err(|_| PageSetupError::InvalidGeometry)?;
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let Control::ColumnDef(columns) = &mut expected.paragraphs[0].controls[owner] else {
            return Err(unsupported);
        };
        columns.direction = wanted;
        columns.raw_attr = 0;
        // Columns of their own widths keep them.
        if same {
            columns.widths.clear();
            columns.gaps.clear();
        }
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let format = self.opened_format;
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let Some(Control::ColumnDef(columns)) = core.document_mut().sections.get_mut(index)
                .and_then(|section| section.paragraphs.first_mut()).and_then(|first| first.controls.get_mut(owner))
            else {
                return Err(failed);
            };
            columns.direction = wanted;
            core.set_column_def_native(index, u16::from(count), column_kind, same, spacing).map_err(|_| failed)?;
            let document = core.document();
            let updated = document.sections.get(index).ok_or(failed)?;
            if !(matches_updated_section(expected.clone(), updated, false) || matches_updated_section(expected, updated, true))
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            // The side is kept only when the document's own format stores it.
            let saved = match format {
                Some(crate::DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
                _ => core.export_hwp_with_adapter_snapshot_with_report(),
            }.map_err(|_| failed)?;
            let reopened = Self::open(&saved.into_bytes()).map_err(|_| failed)?;
            let kept = reopened.core.document().sections.get(index).and_then(|section| column_owner(section).ok())
                .map(|(_, definition)| definition.direction);
            if kept != Some(wanted) {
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
    /// 단 종류: 0 일반 단, 1 배분 단 (the columns of a page end level), 2 평행 단.
    pub(crate) fn section_column_kind(&self, index: usize) -> Result<u8, PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let definition = column_owner(section)?.1;
        read_any_direction(definition)?;
        Ok(kind_code(definition.column_type))
    }

    /// Changes the kind of the section's columns. One column has no kind.
    pub(crate) fn set_section_column_kind(&mut self, index: usize, wanted_kind: u8) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let wanted = match wanted_kind {
            0 => ColumnType::Normal,
            1 => ColumnType::Distribute,
            2 => ColumnType::Parallel,
            _ => return Err(PageSetupError::InvalidGeometry),
        };
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let (count, gap) = read_any_direction(current)?;
        let same = current.same_width;
        if current.column_type == wanted {
            return Ok(false);
        }
        if count < 2 {
            return Err(PageSetupError::InvalidGeometry);
        }
        if section.section_def.text_direction != 0 || !section.paragraphs.iter().all(supports_plain_body_edit) {
            return Err(unsupported);
        }
        let spacing = i16::try_from(gap.0).map_err(|_| PageSetupError::InvalidGeometry)?;
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let Control::ColumnDef(columns) = &mut expected.paragraphs[0].controls[owner] else {
            return Err(unsupported);
        };
        columns.column_type = wanted;
        columns.raw_attr = 0;
        // Columns of their own widths keep them.
        if same {
            columns.widths.clear();
            columns.gaps.clear();
        }
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let format = self.opened_format;
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let Some(Control::ColumnDef(columns)) = core.document_mut().sections.get_mut(index)
                .and_then(|section| section.paragraphs.first_mut()).and_then(|first| first.controls.get_mut(owner))
            else {
                return Err(failed);
            };
            columns.column_type = wanted;
            core.set_column_def_native(index, u16::from(count), wanted_kind, same, spacing).map_err(|_| failed)?;
            let document = core.document();
            let updated = document.sections.get(index).ok_or(failed)?;
            if !(matches_updated_section(expected.clone(), updated, false) || matches_updated_section(expected, updated, true))
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            // The kind is kept only when the document's own format stores it.
            let saved = match format {
                Some(crate::DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
                _ => core.export_hwp_with_adapter_snapshot_with_report(),
            }.map_err(|_| failed)?;
            let reopened = Self::open(&saved.into_bytes()).map_err(|_| failed)?;
            let kept = reopened.core.document().sections.get(index).and_then(|section| column_owner(section).ok())
                .map(|(_, definition)| definition.column_type);
            if kept != Some(wanted) {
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
    /// The body width the section's columns share, in HWPUNIT.
    pub(super) fn column_body_width(&self, index: usize) -> Result<u32, PageSetupError> {
        let setup = self.section_page_setup(index)?;
        let margins = setup.margins;
        Ok(setup.oriented_size().0.0.saturating_sub(margins.left.0 + margins.right.0 + margins.gutter.0))
    }

    /// Each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    pub(crate) fn section_column_widths(&self, index: usize) -> Result<Vec<(PageLength, PageLength)>, PageSetupError> {
        let section = self.core.document().sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let definition = column_owner(section)?.1;
        let (count, gap) = read_any_direction(definition)?;
        column_dimensions(definition, count, gap, self.column_body_width(index)?)
    }

    /// Each column's width and the gap after it under `definition`, one of the section's column
    /// definitions, in HWPUNIT.
    pub(super) fn column_widths_under(&self, index: usize, definition: &ColumnDef) -> Result<Vec<(PageLength, PageLength)>, PageSetupError> {
        let (count, gap) = read_any_direction(definition)?;
        column_dimensions(definition, count, gap, self.column_body_width(index)?)
    }

    /// Gives the section's two or more columns widths of their own (단 너비 동일하게 off): each
    /// column's width and the gap after it, in HWPUNIT, the last gap unused. They are kept as
    /// shares of the body width, as Hangul's HWP files keep them, so they always fill the body.
    pub(crate) fn set_section_column_widths(&mut self, index: usize, wanted: &[(PageLength, PageLength)]) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let geometry = PageSetupError::InvalidGeometry;
        let body = self.column_body_width(index)?;
        let document = self.core.document();
        let section = document.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let (owner, current) = column_owner(section)?;
        let (count, gap) = read_any_direction(current)?;
        let column_kind = kind_code(current.column_type);
        let last = wanted.len().saturating_sub(1);
        if count < 2 || wanted.len() != usize::from(count) || wanted.iter().any(|(width, _)| width.0 == 0) {
            return Err(geometry);
        }
        let used: u64 = wanted.iter().enumerate()
            .map(|(at, (width, gap))| u64::from(width.0) + if at < last { u64::from(gap.0) } else { 0 }).sum();
        // A little over the body is rounding in millimetres; more does not fit.
        if used > u64::from(body) + u64::from(count) * 4 {
            return Err(geometry);
        }
        // Shares of 32768 across widths and gaps, the rounding left on the last column.
        let mut shares: Vec<(u16, u16)> = wanted.iter().enumerate().map(|(at, (width, gap))| {
            let share = |value: u32| ((u64::from(value) * 32_768 + used / 2) / used) as u16;
            (share(width.0).max(1), if at < last { share(gap.0) } else { 0 })
        }).collect();
        let others: u32 = shares.iter().map(|(width, gap)| u32::from(*width) + u32::from(*gap)).sum::<u32>() - u32::from(shares[last].0);
        let tail = 32_768_u32.checked_sub(others).filter(|tail| *tail > 0).ok_or(geometry)?;
        shares[last].0 = u16::try_from(tail).map_err(|_| geometry)?;
        let scaled: Vec<(PageLength, PageLength)> = wanted.iter().enumerate().map(|(at, (width, gap))| {
            let fit = |value: u32| PageLength(((u64::from(value) * u64::from(body) + used / 2) / used) as u32);
            (fit(width.0), if at < last { fit(gap.0) } else { PageLength(0) })
        }).collect();
        // Shares of 32768 and 0.1 mm fields round by a few HWPUNIT.
        let tolerance = 8;
        let close = |have: &[(PageLength, PageLength)]| have.len() == scaled.len()
            && have.iter().zip(&scaled).all(|(have, want)| have.0.0.abs_diff(want.0.0) <= tolerance && have.1.0.abs_diff(want.1.0) <= tolerance);
        if !current.same_width && column_dimensions(current, count, gap, body).is_ok_and(|have| close(&have)) {
            return Ok(false);
        }
        if section.section_def.text_direction != 0 || !section.paragraphs.iter().all(supports_plain_body_edit) {
            return Err(unsupported);
        }
        let spacing = i16::try_from(gap.0).map_err(|_| geometry)?;
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(unsupported);
        }
        let apply = |columns: &mut ColumnDef| {
            columns.same_width = false;
            columns.proportional_widths = true;
            columns.widths = shares.iter().map(|(width, _)| *width as i16).collect();
            columns.gaps = shares.iter().map(|(_, gap)| *gap as i16).collect();
            columns.raw_attr = 0;
        };
        let Control::ColumnDef(columns) = &mut expected.paragraphs[0].controls[owner] else {
            return Err(unsupported);
        };
        apply(columns);
        let neighbors = other_section_state(document, index);
        let resources = document_resource_state(document);
        let format = self.opened_format;
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let Some(Control::ColumnDef(columns)) = core.document_mut().sections.get_mut(index)
                .and_then(|section| section.paragraphs.first_mut()).and_then(|first| first.controls.get_mut(owner))
            else {
                return Err(failed);
            };
            apply(columns);
            // The widths match the count, so the engine keeps them while it lays the pages out again.
            core.set_column_def_native(index, u16::from(count), column_kind, false, spacing).map_err(|_| failed)?;
            let document = core.document();
            let updated = document.sections.get(index).ok_or(failed)?;
            // The lines are built again for the new widths, or kept when the engine lays them
            // out only on the next draw.
            if !(matches_updated_section(expected.clone(), updated, false) || matches_updated_section(expected, updated, true))
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(failed);
            }
            let saved = match format {
                Some(crate::DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
                _ => core.export_hwp_with_adapter_snapshot_with_report(),
            }.map_err(|_| failed)?;
            let reopened = Self::open(&saved.into_bytes()).map_err(|_| failed)?;
            let kept = reopened.core.document().sections.get(index).and_then(|section| column_owner(section).ok())
                .and_then(|(_, definition)| (!definition.same_width).then(|| column_dimensions(definition, count, gap, body).ok()).flatten());
            if !kept.is_some_and(|have| close(&have)) {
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

/// Each column's width and following gap across `body` HWPUNIT, from equal columns or the
/// widths the section stores: shares of the body (HWP) or HWPUNIT (HWPX).
fn column_dimensions(definition: &ColumnDef, count: u8, gap: PageLength, body: u32) -> Result<Vec<(PageLength, PageLength)>, PageSetupError> {
    let count = usize::from(count);
    let last = count.saturating_sub(1);
    if definition.same_width || count < 2 {
        let gaps = gap.0.saturating_mul(last as u32);
        let width = body.saturating_sub(gaps) / count.max(1) as u32;
        return Ok((0..count).map(|at| (PageLength(width), PageLength(if at < last { gap.0 } else { 0 }))).collect());
    }
    if definition.widths.len() < count {
        return Err(PageSetupError::UnsupportedContent);
    }
    let word = |value: i16| if definition.proportional_widths { f64::from(value as u16) } else { f64::from(value.max(0)) };
    let raw: Vec<(f64, f64)> = (0..count)
        .map(|at| (word(definition.widths[at]), definition.gaps.get(at).map_or(0.0, |gap| word(*gap))))
        .collect();
    let scale = if definition.proportional_widths {
        let total: f64 = raw.iter().map(|(width, gap)| width + gap).sum();
        if total <= 0.0 {
            return Err(PageSetupError::UnsupportedContent);
        }
        f64::from(body) / total
    } else {
        1.0
    };
    Ok(raw.into_iter().enumerate()
        .map(|(at, (width, gap))| (PageLength((width * scale).round() as u32), PageLength(if at < last { (gap * scale).round() as u32 } else { 0 })))
        .collect())
}

fn kind_code(kind: ColumnType) -> u8 {
    match kind {
        ColumnType::Normal => 0,
        ColumnType::Distribute => 1,
        ColumnType::Parallel => 2,
    }
}

fn direction_code(direction: ColumnDirection) -> u8 {
    match direction {
        ColumnDirection::LeftToRight => 0,
        ColumnDirection::RightToLeft => 1,
        ColumnDirection::Mirror => 2,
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
    if definition.direction != ColumnDirection::LeftToRight || definition.column_type != ColumnType::Normal || !definition.same_width {
        return Err(PageSetupError::UnsupportedContent);
    }
    read_any_direction(definition)
}

/// Columns of any kind and widths, filled from either side: their count and the gap equal
/// columns would have.
fn read_any_direction(definition: &ColumnDef) -> Result<(u8, PageLength), PageSetupError> {
    let unsupported = PageSetupError::UnsupportedContent;
    if definition.column_count == 0 {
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
    fn distributed_columns_end_level_on_the_last_page() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let text = "배분 단 시험 문장입니다. ".repeat(30);
        source.inner.core.insert_text_native(0, 0, 0, &text).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            assert_eq!(document.set_section_columns(0, 2, PageLength(1200)), Ok(true));
            let bottoms = |document: &crate::Document| {
                let layout = document.layout(PageRange(0..1)).unwrap();
                let page = &layout.pages[0];
                let middle = page.size.width / 2.0;
                let bottom = |left: bool| page.text.iter().filter(|run| (run.bounds.x < middle) == left)
                    .map(|run| run.bounds.y + run.bounds.height).fold(0.0_f64, |most, y| most.max(f64::from(y)));
                (bottom(true), bottom(false), page.text.iter().map(|run| run.bounds.height).fold(0.0_f64, |most, h| most.max(f64::from(h))))
            };
            // 일반 단 fills the first column and leaves the second empty.
            let (left, right, _) = bottoms(&document);
            assert!(left > 0.0 && right == 0.0, "{format:?}: {left} {right}");
            assert_eq!(document.set_section_column_kind(0, 1), Ok(true), "{format:?}");
            let (left, right, line) = bottoms(&document);
            assert!(right > 0.0 && (left - right).abs() <= line * 2.5, "{format:?}: {left} {right} {line}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let (left, right, line) = bottoms(&reopened);
            assert!(right > 0.0 && (left - right).abs() <= line * 2.5, "{format:?} reopened: {left} {right} {line}");
        }
    }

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
            assert_eq!(reopened.section_column_separator(0), Ok(None));
            assert_eq!(reopened.set_section_column_separator(0, Some((1, 1, 0))), Ok(true), "{format:?}");
            assert_eq!(reopened.set_section_column_separator(0, Some((1, 1, 0))), Ok(false));
            let mut lined = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(lined.section_column_separator(0), Ok(Some((1, 1, 0))), "{format:?}");
            // The line reaches the page Jueony paints, midway between the two columns.
            let ruled = lined.layout(PageRange(0..1)).unwrap();
            let ruled = &ruled.pages[0];
            assert_eq!(ruled.rules.len(), 1, "{format:?}");
            let rule = ruled.rules[0];
            assert!(rule.from.0 == rule.to.0 && rule.to.1 > rule.from.1, "{format:?} {rule:?}");
            assert!((rule.from.0 - ruled.size.width / 2.0).abs() < ruled.size.width * 0.05, "{format:?} {rule:?}");
            assert_eq!((rule.color, rule.dash), ([0, 0, 0], 0));
            assert_eq!(lined.section_columns(0), Ok((2, PageLength(1200))));
            // A dashed, thick, red line is kept as chosen; a line kind the engine does not draw is refused.
            assert_eq!(lined.set_section_column_separator(0, Some((2, 10, 0xFF))), Ok(true), "{format:?}");
            let dashed = open_document(&lined.encode(format).unwrap()).unwrap();
            assert_eq!(dashed.section_column_separator(0), Ok(Some((2, 10, 0xFF))), "{format:?}");
            assert_eq!(lined.set_section_column_separator(0, Some((6, 1, 0))), Err(PageSetupError::InvalidGeometry));
            // 단 방향: filled from the right, kept through a save, and back again.
            assert_eq!(lined.section_column_direction(0), Ok(0));
            assert_eq!(lined.set_section_column_direction(0, 1), Ok(true), "{format:?}");
            let turned = open_document(&lined.encode(format).unwrap()).unwrap();
            assert_eq!(turned.section_column_direction(0), Ok(1), "{format:?}");
            assert_eq!(lined.set_section_column_direction(0, 2), Ok(true), "{format:?}");
            assert_eq!(lined.set_section_column_direction(0, 3), Err(PageSetupError::InvalidGeometry));
            assert_eq!(lined.set_section_column_direction(0, 0), Ok(true));
            // 배분 단 and 평행 단 are kept, and the other column settings leave them alone.
            assert_eq!(lined.section_column_kind(0), Ok(0));
            assert_eq!(lined.set_section_column_kind(0, 1), Ok(true), "{format:?}");
            assert_eq!(lined.set_section_column_direction(0, 1), Ok(true), "{format:?}");
            let level = open_document(&lined.encode(format).unwrap()).unwrap();
            assert_eq!(level.section_column_kind(0), Ok(1), "{format:?}");
            assert_eq!(level.section_column_direction(0), Ok(1), "{format:?}");
            assert_eq!(lined.set_section_column_kind(0, 2), Ok(true), "{format:?}");
            assert_eq!(lined.set_section_column_kind(0, 3), Err(PageSetupError::InvalidGeometry));
            assert_eq!(lined.set_section_column_kind(0, 0), Ok(true));
            assert_eq!(lined.set_section_column_direction(0, 0), Ok(true));
            // 단별 너비: a narrow first column, kept through a save and by the other settings.
            let equal = lined.section_column_widths(0).unwrap();
            assert_eq!(equal.len(), 2);
            assert_eq!(equal[0].0, equal[1].0);
            assert_eq!(equal[0].1, PageLength(1200));
            let body = equal[0].0.0 * 2 + 1200;
            let narrow = body / 3;
            let wanted = [(PageLength(narrow), PageLength(1200)), (PageLength(body - narrow - 1200), PageLength(0))];
            assert_eq!(lined.set_section_column_widths(0, &wanted[..1]), Err(PageSetupError::InvalidGeometry));
            assert_eq!(lined.set_section_column_widths(0, &[(PageLength(body), PageLength(1200)), (PageLength(body), PageLength(0))]), Err(PageSetupError::InvalidGeometry));
            assert_eq!(lined.set_section_column_widths(0, &wanted), Ok(true), "{format:?}");
            assert_eq!(lined.set_section_column_widths(0, &wanted), Ok(false));
            let near = |have: Vec<(PageLength, PageLength)>| have.iter().zip(&wanted)
                .all(|(have, want)| have.0.0.abs_diff(want.0.0) <= 40 && have.1.0.abs_diff(want.1.0) <= 40);
            assert!(near(lined.section_column_widths(0).unwrap()), "{format:?}");
            assert_eq!(lined.set_section_column_separator(0, Some((1, 1, 0))), Ok(true), "{format:?}");
            assert_eq!(lined.set_section_column_kind(0, 1), Ok(true), "{format:?}");
            let uneven = open_document(&lined.encode(format).unwrap()).unwrap();
            assert!(near(uneven.section_column_widths(0).unwrap()), "{format:?} {:?}", uneven.section_column_widths(0));
            assert_eq!(uneven.section_columns(0).unwrap().0, 2);
            let layout = uneven.layout(PageRange(0..1)).unwrap();
            let page = &layout.pages[0];
            let setup = uneven.section_page_setup(0).unwrap();
            let second = setup.margins.left.0 + setup.margins.gutter.0 + narrow + 1200;
            let second = f64::from(second) / f64::from(setup.oriented_size().0.0) * f64::from(page.size.width);
            assert!(
                page.text.iter().any(|run| (f64::from(run.bounds.x) - second).abs() < f64::from(page.size.width) * 0.02),
                "{format:?}: a line starts where the narrow first column ends, near {second}",
            );
            assert_eq!(lined.set_section_column_kind(0, 0), Ok(true));
            // 단 너비 동일하게 again with the same count and gap.
            assert_eq!(lined.set_section_columns(0, 2, PageLength(1200)), Ok(true), "{format:?}");
            assert_eq!(lined.section_column_widths(0), Ok(equal.clone()));
            assert_eq!(lined.set_section_column_separator(0, None), Ok(true));
            assert_eq!(lined.section_column_separator(1), Ok(None));
            assert_eq!(lined.set_section_column_separator(1, Some((1, 1, 0))), Err(PageSetupError::InvalidGeometry));
            assert_eq!(reopened.set_section_column_separator(0, None), Ok(true));
            assert_eq!(reopened.set_section_columns(0, 1, PageLength(0)), Ok(true));
            let reopened = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_columns(0), Ok((1, PageLength(0))));
        }
    }
}
