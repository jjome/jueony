use ::rhwp::model::{
    control::Control,
    document::Section,
    raw_provenance::{record_digest, section_model_digest},
    table::{Cell, Table, TablePageBreak},
};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::{body_paragraph, body_table, has_unmapped_annotations, intersect_rects, page_rect, EngineDocument};
use crate::{AppliedTableRowInsertion, EditDocumentError, Rect, TableAddress, TableStructureError};

pub(super) mod span_grid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RepeatedEmptyRow {
    FirstTitle,
    LastTitle,
    FirstBody,
}

impl EngineDocument {
    fn exact_vertical_reverse_heights(&self, address: TableAddress, row: u16, table: &Table) -> Option<[u32; 3]> {
        use ::rhwp::model::{paragraph::ColumnBreakType, style::HeadType};
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return None };
        let [merged, upper, blank, lower] = table.cells.as_slice() else { return None };
        let [paragraph] = blank.paragraphs.as_slice() else { return None };
        let heights = [upper.height, blank.height, lower.height];
        if !matches!(self.opened_format, Some(crate::DocumentFormat::Hwp | crate::DocumentFormat::Hwpx))
            || row != 1 || (table.row_count, table.col_count) != (3, 2)
            || table.row_sizes != [2, 1, 1] || !table.zones.is_empty() || table.caption.is_some()
            || !lays_out_unbroken_on_one_page(table) || table.cell_spacing != 0
            || table.common.locked || table.common.size_protect || table.common.treat_as_char
            || table.common.horizontal_offset != 0 || table.common.vertical_offset != 0
            || section.paragraphs.iter().enumerate().any(|(index, p)| index != address.anchor.paragraph
                && (!p.text.is_empty() || !p.controls.is_empty() || has_unmapped_annotations(p)))
            || !document.bin_data_content.is_empty() || !document.doc_info.bin_data_list.is_empty()
            || table.cells.iter().zip([(0, 0, 3), (0, 1, 1), (1, 1, 1), (2, 1, 1)]).any(|(cell, expected)| {
                (cell.row, cell.col, cell.row_span) != expected || cell.col_span != 1
                    || cell.cell_protect() || cell.editable_in_form() || cell.is_header
                    || cell.field_name.is_some() || cell.text_direction != 0 || cell.line_wrap != 0
                    || cell.paragraphs.is_empty() || cell.paragraphs.iter().any(|p|
                        !p.controls.is_empty() || has_unmapped_annotations(p) || p.text.chars().any(char::is_control))
            })
            || heights.contains(&0) || blank.height != lower.height
            || upper.width == 0 || merged.width == 0 || upper.width != blank.width || upper.width != lower.width
            || upper.width.checked_add(merged.width) != Some(table.common.width)
            || heights.into_iter().try_fold(0_u32, u32::checked_add) != Some(merged.height)
            || merged.height != table.common.height || table.get_raw_row_heights() != heights
            || !paragraph.text.is_empty() || paragraph.char_count > 1 || paragraph.control_mask != 0
            || !paragraph.ctrl_data_records.is_empty() || !paragraph.tab_extended.is_empty()
            || paragraph.numbering_restart.is_some() || paragraph.layout_only_fill_lines != 0
            || paragraph.line_segs.len() > 1 || paragraph.line_segs.iter().any(|line| line.text_start != 0)
            || paragraph.column_type != ColumnBreakType::None || paragraph.page_break_synthesized
            || !document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
                .is_some_and(|shape| shape.head_type == HeadType::None)
        {
            return None;
        }
        exact_vertical_frame(&self.core, address, &heights).ok()?;
        Some(heights)
    }

    // Only the covered second row of this exact two-row shape is supported.
    fn exact_vertical_delete(&self, address: TableAddress, index: u16, table: &Table) -> Result<bool, EditDocumentError> {
        if !matches!(self.opened_format, Some(crate::DocumentFormat::Hwpx | crate::DocumentFormat::Hwp)) || index != 1
            || self.core.page_count() != 1 || table.row_count != 2 || table.col_count != 2
            || (self.opened_format == Some(crate::DocumentFormat::Hwp)
                && (self.core.document().sections.len() != 1
                    || self.core.document().sections[0].paragraphs.iter().enumerate().any(|(index, paragraph)| {
                        index != address.anchor.paragraph
                            && (!paragraph.text.is_empty() || !paragraph.controls.is_empty())
                    })
                    || !self.core.document().bin_data_content.is_empty()
                    || !self.core.document().doc_info.bin_data_list.is_empty()
                    || table.common.horizontal_offset != 0 || table.common.vertical_offset != 0))
            || table.cells.len() != 3 || !table.zones.is_empty()
            || self.core.document().sections.iter().flat_map(|section| &section.paragraphs)
                .flat_map(|paragraph| &paragraph.controls)
                .filter(|control| matches!(control, Control::Table(_))).count() != 1
        {
            return Ok(false);
        }
        let [merged, upper, lower] = table.cells.as_slice() else { return Ok(false) };
        let coordinates = [(0, 0), (0, 1), (1, 1)];
        if (merged.row, merged.col, merged.row_span, merged.col_span) != (0, 0, 2, 1)
            || (upper.row, upper.col, upper.row_span, upper.col_span) != (0, 1, 1, 1)
            || (lower.row, lower.col, lower.row_span, lower.col_span) != (1, 1, 1, 1)
            || upper.width != lower.width || upper.height == 0 || lower.height == 0
            || upper.height.checked_add(lower.height) != Some(merged.height)
            || merged.height != table.common.height
            || table.get_raw_row_heights() != [upper.height, lower.height]
            || table.cells.iter().any(|cell| cell.editable_in_form() || cell.cell_protect()
                || cell.field_name.is_some() || cell.is_header || cell.text_direction != 0
                || cell.line_wrap != 0 || cell.paragraphs.is_empty()
                || cell.paragraphs.iter().any(|paragraph| !paragraph.controls.is_empty()
                    || has_unmapped_annotations(paragraph) || paragraph.text.chars().any(char::is_control)))
            || table.row_sizes != [2, 1]
        {
            return Ok(false);
        }
        let mut after = table.clone();
        if after.delete_row(index).is_err() || !supports_simple_table(&after)
            || after.common.height != upper.height || after.cells[0].height != upper.height
        {
            return Ok(false);
        }
        complete_grid_on_one_page(&self.core, address, 2, 2, &coordinates)
    }

    fn deletable_table_strip(
        &self, address: TableAddress, index: u16, by_row: bool,
    ) -> Result<&Table, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let count = if by_row { table.row_count } else { table.col_count };
        if count <= 1 || index >= count {
            return Err(InvalidRange);
        }
        let section = &self.core.document().sections[address.anchor.section];
        let repeated_row = by_row && if index == 0 {
            table.repeat_header && self.table_pagination(address).is_ok_and(|options| {
                (2..table.row_count).contains(&options.header_rows)
            }) && supports_repeated_flat_grid(table) && self.core.page_count() == 1
                && self.core.document().sections.iter().flat_map(|section| &section.paragraphs)
                    .flat_map(|paragraph| &paragraph.controls)
                    .filter(|control| matches!(control, Control::Table(_))).take(2).count() == 1
        } else {
            index + 1 < table.row_count && self.is_repeated_first_body_row(address, index, table)
        };
        if !simple_table_anchor(&self.core, address)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || !(if supports_simple_table(table) || repeated_row {
                complete_table_on_one_page(&self.core, address, table.row_count, table.col_count)?
            } else {
                by_row && (self.exact_vertical_delete(address, index, table)?
                    || self.exact_vertical_reverse_heights(address, index, table).is_some())
            })
        {
            return Err(UnsupportedContent);
        }
        Ok(table)
    }

    pub(crate) fn can_delete_table_strip(&self, address: TableAddress, index: u16, by_row: bool) -> bool {
        (!by_row && (self.can_reverse_disjoint_hwp_column(address, index)
            || self.can_reverse_disjoint_hwpx_column(address, index)))
            || self.deletable_table_strip(address, index, by_row).is_ok()
    }

    pub(crate) fn delete_table_strip(
        &mut self, address: TableAddress, index: u16, by_row: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        if !by_row && self.can_reverse_disjoint_hwp_column(address, index) {
            return self.edit_disjoint_hwp_column(address, false);
        }
        if !by_row && self.can_reverse_disjoint_hwpx_column(address, index) {
            return self.reverse_disjoint_hwpx_column(address);
        }
        self.delete_table_strip_checked(address, index, by_row, None)
    }

    pub(crate) fn delete_repeated_first_body_row(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        if self.core.page_count() == 2 {
            return self.delete_repeated_empty_row(address, index, RepeatedEmptyRow::FirstBody);
        }
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        if self.core.page_count() != 1 || (table.row_count, table.col_count) != (4, 2)
            || index >= table.row_count - 1 || !self.is_repeated_first_body_row(address, index, table)
            || table.cells.iter().any(|cell| cell.editable_in_form()
                || (cell.row == index && cell.paragraphs.len() != 1))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        self.delete_table_strip_checked(address, index, true, Some((0, 1)))
    }

    pub(crate) fn delete_empty_first_title_row(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        if self.core.page_count() == 2 {
            return self.delete_repeated_empty_row(address, index, RepeatedEmptyRow::FirstTitle);
        }
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if index != 0 || self.core.page_count() != 1 || (table.row_count, table.col_count) != (4, 2)
            || !table.repeat_header || !supports_repeated_flat_grid(table)
            || !self.table_pagination(address).is_ok_and(|options| options.header_rows == 2)
            || table.cells.iter().any(Cell::editable_in_form)
        {
            return Err(UnsupportedContent);
        }
        if table.cells[..2].iter().any(|cell| cell.row != 0 || !self.is_empty_title_cell(cell)) {
            return Err(UnsupportedContent);
        }
        self.delete_table_strip_checked(address, index, true, Some((0, 1)))
    }

    pub(crate) fn delete_empty_last_title_row(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        self.delete_repeated_empty_row(address, index, RepeatedEmptyRow::LastTitle)
    }

    fn delete_repeated_empty_row(
        &mut self, address: TableAddress, index: u16, kind: RepeatedEmptyRow,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let format = self.opened_format.ok_or(UnsupportedContent)?;
        let document = self.core.document();
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let headings = self.table_pagination(address).map_err(|_| UnsupportedContent)?.header_rows;
        let two_pages = self.core.page_count() == 2 && table.col_count == 2
            && (headings == 2 || (kind == RepeatedEmptyRow::FirstTitle && headings == 3));
        let body_span = if kind == RepeatedEmptyRow::FirstBody && two_pages {
            later_body_span(table, headings)
        } else { None };
        if headings < 2 || headings >= table.row_count
            || (!two_pages && self.core.page_count() != 1) || document.sections.len() != 1
            || !simple_table_anchor(&self.core, address)
            || (body_span.is_none() && !supports_repeated_flat_grid(table))
            || table.cells.iter().any(|cell| cell.editable_in_form() || cell.is_header != (cell.row < headings))
        {
            return Err(UnsupportedContent);
        }
        let headings_after = match kind {
            RepeatedEmptyRow::FirstTitle => {
                if !two_pages || index != 0 || exact_two_page_insert_height(table).is_none() {
                    return Err(UnsupportedContent);
                }
                headings - 1
            }
            RepeatedEmptyRow::LastTitle => {
                if index != headings - 1 {
                    return Err(UnsupportedContent);
                }
                headings - 1
            }
            RepeatedEmptyRow::FirstBody => {
                if !two_pages || index != headings || table.row_count - headings < 2
                    || exact_two_page_insert_height(table).is_none()
                {
                    return Err(UnsupportedContent);
                }
                headings
            }
        };
        let columns = table.col_count;
        let first = usize::from(index) * usize::from(columns);
        let through = first + usize::from(columns);
        if !table.cells[first..through].iter().all(|cell| self.is_empty_title_cell(cell)) {
            return Err(UnsupportedContent);
        }
        let heights = table.get_raw_row_heights();
        let raw_height = heights.iter().copied().map(u64::from).sum::<u64>();
        let outer_height = u64::from(table.common.height);
        // Allow exact proportional stretch only. Rounding and assigning a
        // remainder to a different row could change the surviving bands.
        if raw_height == 0 || heights.iter().any(|&height| u64::from(height) * outer_height % raw_height != 0) {
            return Err(UnsupportedContent);
        }
        let removed_height = u64::from(heights[usize::from(index)]) * outer_height / raw_height;
        let new_height = u32::try_from(outer_height - removed_height).map_err(|_| UnsupportedContent)?;
        let rows = table.row_count - 1;
        let (before, two_page_before) = if two_pages {
            // The first fragment includes the first body row, and the
            // projection rejects any row split across the page boundary.
            (None, Some(two_page_title_cells(&self.core, address, table.row_count, headings, body_span)?))
        } else {
            (Some(flat_title_bands(&self.core, address, table.row_count, columns)?), None)
        };
        let mut expected = table.clone();
        expected.delete_row(index).map_err(|_| EditFailed)?;
        let shifted_span = body_span.map(|row| row - 1);
        if expected.row_count != rows || expected.col_count != columns || expected.common.height != new_height
            || expected.get_raw_row_heights().into_iter().ne(heights.into_iter().enumerate()
                .filter_map(|(row, height)| (row != usize::from(index)).then_some(height)))
            || table_metadata(&expected) != table_metadata(table)
            || expected.cells.len() != table.cells.len() - usize::from(columns)
            || (shifted_span.is_some() && later_body_span(&expected, headings_after) != shifted_span)
        {
            return Err(UnsupportedContent);
        }
        for (old, new) in table.cells[..first].iter().chain(&table.cells[through..]).zip(&expected.cells) {
            let mut shifted = old.clone();
            if shifted.row > index { shifted.row -= 1; }
            if record_digest(&shifted) != record_digest(new) {
                return Err(UnsupportedContent);
            }
        }
        self.apply_table_geometry(address, expected, |_| false, |core| {
            let anchor = address.anchor;
            core.delete_table_row_native(anchor.section, anchor.paragraph, address.control, index)
                .map_err(|_| EditFailed)?;
            if let Some(previous) = &two_page_before {
                let after = two_page_title_cells(core, address, rows, headings_after, shifted_span)?;
                for (row, band) in after.iter().enumerate() {
                    let old = &previous[row + usize::from(row >= usize::from(index))];
                    for column in 0..2 {
                        if (band[column].width - old[column].width).abs() >= 0.02
                            || (band[column].height - old[column].height).abs() >= 0.02
                            || (shifted_span == Some(row as u16) && (band[column].x - old[column].x).abs() >= 0.02) {
                            return Err(UnsupportedContent);
                        }
                    }
                }
                return verify_two_page_title_reopen(core, address, format, rows, headings_after, None, shifted_span);
            }
            if core.page_count() != 1 {
                return Err(UnsupportedContent);
            }
            let after = flat_title_bands(core, address, rows, columns)?;
            verify_removed_title_bands(before.as_ref().ok_or(EditFailed)?, &after, first..through)?;
            match format {
                crate::DocumentFormat::Hwp => {
                    let saved = reopen_hwp_table_geometry(core, address, None)?;
                    verify_split_page(core, &saved)
                }
                crate::DocumentFormat::Hwpx => verify_hwpx_table_geometry(core, &[address], None),
            }
        })?;
        Ok((rows, columns))
    }

    fn is_empty_title_cell(&self, cell: &Cell) -> bool {
        use ::rhwp::model::{paragraph::ColumnBreakType, style::HeadType};
        let [paragraph] = cell.paragraphs.as_slice() else { return false };
        paragraph.text.is_empty() && paragraph.char_count <= 1 && paragraph.control_mask == 0
            && paragraph.ctrl_data_records.is_empty() && paragraph.tab_extended.is_empty()
            && paragraph.numbering_restart.is_none() && !paragraph.page_break_synthesized
            && paragraph.column_type == ColumnBreakType::None && paragraph.layout_only_fill_lines == 0
            && paragraph.line_segs.len() <= 1 && paragraph.line_segs.iter().all(|line| line.text_start == 0)
            && self.core.document().doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
                .is_some_and(|shape| shape.head_type == HeadType::None)
    }


    pub(crate) fn delete_empty_table_row(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        self.delete_empty_table_strip(address, index, true)
    }

    pub(crate) fn delete_empty_table_column(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        if self.can_reverse_disjoint_hwp_column(address, index) {
            return self.edit_disjoint_hwp_column(address, false);
        }
        self.delete_empty_table_strip(address, index, false)
    }

    fn delete_empty_table_strip(
        &mut self, address: TableAddress, index: u16, by_row: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        use ::rhwp::model::{paragraph::ColumnBreakType, style::HeadType};
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if !supports_simple_table(table) {
            return Err(UnsupportedContent);
        }
        let count = if by_row { table.row_count } else { table.col_count };
        if index >= count.saturating_sub(1) {
            return Err(InvalidRange);
        }
        let shapes = &self.core.document().doc_info.para_shapes;
        if table.cells.iter().filter(|cell| (if by_row { cell.row } else { cell.col }) == index).any(|cell| {
            cell.editable_in_form() || cell.paragraphs.iter().any(|paragraph| {
                !paragraph.text.is_empty() || paragraph.char_count > 1
                    || !paragraph.ctrl_data_records.is_empty() || !paragraph.tab_extended.is_empty()
                    || paragraph.numbering_restart.is_some()
                    || paragraph.column_type != ColumnBreakType::None
                    || !shapes.get(usize::from(paragraph.para_shape_id))
                        .is_some_and(|shape| shape.head_type == HeadType::None)
            })
        }) {
            return Err(UnsupportedContent);
        }
        let page = simple_grid_page(&self.core, address, table.row_count, table.col_count)?
            .ok_or(UnsupportedContent)?;
        self.delete_table_strip_checked(address, index, by_row, Some((page, self.core.page_count())))
    }

    fn delete_table_strip_checked(
        &mut self, address: TableAddress, index: u16, by_row: bool, expected_page: Option<(u32, u32)>,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::EditFailed;
        let table = self.deletable_table_strip(address, index, by_row)?;
        let first_repeated_heading = table.repeat_header && by_row && index == 0;
        let mut expected = table.clone();
        if by_row { expected.delete_row(index) } else { expected.delete_column(index) }
            .map_err(|_| EditFailed)?;
        let (rows, columns) = (expected.row_count, expected.col_count);
        if by_row && table.row_count == 3 && table.cells.iter().any(|cell| cell.row_span > 1) {
            let [upper, _, lower] = self.exact_vertical_reverse_heights(address, index, table)
                .ok_or(EditDocumentError::UnsupportedContent)?;
            let heights = [upper, lower];
            let before = exact_vertical_frame(&self.core, address, &[upper, lower, lower])?;
            let mut merged = table.cells[0].clone();
            merged.row_span = 2;
            merged.height = upper + lower;
            let mut shifted = table.cells[3].clone();
            shifted.row = 1;
            if (rows, columns) != (2, 2) || expected.row_sizes != [2, 1]
                || expected.common.height != merged.height || expected.get_raw_row_heights() != heights
                || table_metadata(&expected) != table_metadata(table) || expected.cells.len() != 3
                || expected.cells.iter().zip([&merged, &table.cells[1], &shifted])
                    .any(|(actual, wanted)| record_digest(actual) != record_digest(wanted))
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let hwp = self.opened_format == Some(crate::DocumentFormat::Hwp);
            self.apply_table_geometry(address, expected, |_| false, |core| {
                core.delete_table_row_native(address.anchor.section, address.anchor.paragraph, address.control, index)
                    .map_err(|_| EditFailed)?;
                if !same_table_origin_and_width(before, exact_vertical_frame(core, address, &heights)?) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                if hwp {
                    verify_vertical_insert_hwp(core, address, &heights)
                } else {
                    verify_hwpx_table_geometry(core, &[address], None)
                }
            })?;
            return Ok((rows, columns));
        }
        self.apply_table_geometry(address, expected, |_| false, |core| {
            let (section, paragraph) = (address.anchor.section, address.anchor.paragraph);
            if by_row {
                core.delete_table_row_native(section, paragraph, address.control, index)
            } else {
                core.delete_table_column_native(section, paragraph, address.control, index)
            }.map_err(|_| EditFailed)?;
            let page = simple_grid_page(core, address, rows, columns)?.ok_or(EditFailed)?;
            if (first_repeated_heading && core.page_count() != 1)
                || expected_page.is_some_and(|expected| expected != (page, core.page_count()))
            {
                return Err(EditFailed);
            }
            Ok(())
        })?;
        Ok((rows, columns))
    }

    /// Whether 표 붙이기 can join the table at `front` with the one at `rear`: the joined
    /// table's height, or an error.
    pub(crate) fn check_table_join(&self, front: TableAddress, rear: TableAddress) -> Result<u32, EditDocumentError> {
        match self.check_one_page_table_join(front, rear) {
            Err(EditDocumentError::UnsupportedContent | EditDocumentError::InvalidRange) => self.check_row_table_join(front, rear),
            other => other,
        }
    }

    fn check_one_page_table_join(&self, front: TableAddress, rear: TableAddress) -> Result<u32, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let anchor = front.anchor;
        if rear.anchor.section != anchor.section || anchor.paragraph.checked_add(2) != Some(rear.anchor.paragraph)
            || rear.control != 0
        {
            return Err(InvalidRange);
        }
        let first = body_table(&self.core, front).ok_or(InvalidRange)?;
        let second = body_table(&self.core, rear).ok_or(InvalidRange)?;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let before = copy_section_model(section);
        let gap = &section.paragraphs[anchor.paragraph + 1];
        let rear_host = &section.paragraphs[rear.anchor.paragraph];
        let height = first.common.height.checked_add(second.common.height)
            .filter(|&height| height <= i32::MAX as u32 / 2).ok_or(UnsupportedContent)?;

        let mut metadata = second.clone();
        metadata.common.instance_id = first.common.instance_id;
        if let (Some(rear_id), Some(front_id)) =
            (metadata.raw_ctrl_data.get_mut(32..36), first.raw_ctrl_data.get(32..36))
        {
            rear_id.copy_from_slice(front_id);
        }
        let hwp = self.opened_format == Some(crate::DocumentFormat::Hwp);
        if (!hwp && self.opened_format != Some(crate::DocumentFormat::Hwpx))
            || (hwp && [gap, rear_host].iter().any(|paragraph| {
                paragraph.column_type != ::rhwp::model::paragraph::ColumnBreakType::None || paragraph.raw_break_type != 0
            }))
            || document.sections.len() != 1 || self.core.page_count() != 1
            || !document.bin_data_content.is_empty() || !document.doc_info.bin_data_list.is_empty()
            || !raw_section_can_rebuild(section, &before) || !simple_table_anchor(&self.core, front)
            || !gap.text.is_empty() || !gap.controls.is_empty() || has_unmapped_annotations(gap)
            || !rear_host.text.is_empty() || rear_host.controls.len() != 1 || has_unmapped_annotations(rear_host)
            || gap.para_shape_id != rear_host.para_shape_id || gap.style_id != rear_host.style_id
            || section.paragraphs.iter().enumerate().any(|(index, paragraph)| {
                index != anchor.paragraph && index != rear.anchor.paragraph && !paragraph.controls.is_empty()
            })
            || first.common.instance_id == second.common.instance_id
            || first.common.horizontal_offset != 0 || first.common.vertical_offset != 0
            || ![first, second].iter().all(|table| (table.row_count, table.col_count) == (1, 2)
                && supports_simple_table(table) && table.get_raw_row_heights() == [table.common.height]
                && table.cells.iter().all(|cell| !cell.editable_in_form()))
            || first.get_column_widths() != second.get_column_widths()
            || table_metadata(first) != table_metadata(&metadata)
        {
            return Err(UnsupportedContent);
        }
        let page = self.core.build_page_render_tree(0).map_err(|_| EditFailed)?;
        let left = complete_table_fragment(&page.root, front, 1, 2).map_err(|_| UnsupportedContent)?.ok_or(UnsupportedContent)?;
        let right = complete_table_fragment(&page.root, rear, 1, 2).map_err(|_| UnsupportedContent)?.ok_or(UnsupportedContent)?;
        let (left, right) = (page_rect(left.bbox), page_rect(right.bbox));
        if (left.x - right.x).abs() > 0.02 || (left.width - right.width).abs() > 0.02
            || left.y + left.height > right.y + 0.02
        {
            return Err(UnsupportedContent);
        }

        Ok(height)
    }

    pub(crate) fn join_table_with_next(&mut self, front: TableAddress, rear: TableAddress) -> Result<(), EditDocumentError> {
        use EditDocumentError::EditFailed;
        let height = match self.check_one_page_table_join(front, rear) {
            Err(EditDocumentError::UnsupportedContent | EditDocumentError::InvalidRange) => return self.join_row_tables(front, rear),
            other => other?,
        };
        let verify_hwp = self.opened_format == Some(crate::DocumentFormat::Hwp);
        let anchor = front.anchor;
        let first = body_table(&self.core, front).ok_or(EditFailed)?;
        let second = body_table(&self.core, rear).ok_or(EditFailed)?;
        let document = self.core.document();
        let before = copy_section_model(&document.sections[anchor.section]);
        let original_metadata = table_metadata(first);
        let mut cells = first.cells.clone();
        cells.extend(second.cells.iter().cloned().map(|mut cell| { cell.row = 1; cell }));
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            core.merge_table_with_next_native(anchor.section, anchor.paragraph, front.control).map_err(|_| EditFailed)?;
            let model = core.document();
            let section = &model.sections[anchor.section];
            let table = body_table(core, front).ok_or(EditFailed)?;
            if model.sections.len() != 1 || document_resource_state(model) != resources
                || record_digest(&section.section_def) != record_digest(&before.section_def)
                || section.paragraphs.len() + 2 != before.paragraphs.len()
                || (table.row_count, table.col_count, table.common.height) != (2, 2, height)
                || !supports_simple_table(table) || table_metadata(table) != original_metadata
                || record_digest(&table.cells) != record_digest(&cells)
                || core.page_count() != 1 || !complete_table_on_one_page(core, front, 2, 2)?
            {
                return Err(EditFailed);
            }
            for (index, actual) in section.paragraphs.iter().enumerate() {
                let mut actual = actual.clone();
                let mut original = before.paragraphs[index + if index > anchor.paragraph { 2 } else { 0 }].clone();
                if index == anchor.paragraph {
                    actual.controls.remove(front.control);
                    original.controls.remove(front.control);
                    original.line_segs.clone_from(&actual.line_segs);
                } else {
                    for (old, new) in original.line_segs.iter_mut().zip(&actual.line_segs) {
                        old.vertical_pos = new.vertical_pos;
                    }
                }
                actual.source_line_seg_vertical_pos.clone_from(&original.source_line_seg_vertical_pos);
                if record_digest(&actual) != record_digest(&original) {
                    return Err(EditFailed);
                }
            }
            if verify_hwp {
                verify_joined_hwp(core, front, &cells, original_metadata, height)?;
            }
            Ok(())
        })
    }

    /// 표 붙이기 of two plain tables (no merged cells, title rows, captions or form cells) of the
    /// same columns, next to each other (as Hangul's 표 나누기 leaves them) or one empty paragraph
    /// apart (as Jueony's leaves them), whatever their rows and pages: Hangul 2024
    /// (12-16) joined two 30-row tables from the top of A4 into one 60-row table cut after row
    /// 50, stored 64100 tall (its rows on the first page). The joined height, or an error.
    fn check_row_table_join(&self, front: TableAddress, rear: TableAddress) -> Result<u32, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let anchor = front.anchor;
        let apart = rear.anchor.paragraph.wrapping_sub(anchor.paragraph);
        if rear.anchor.section != anchor.section || !(1..=2).contains(&apart) || rear.control != 0 {
            return Err(InvalidRange);
        }
        let first = body_table(&self.core, front).ok_or(InvalidRange)?;
        let second = body_table(&self.core, rear).ok_or(InvalidRange)?;
        let section = &self.core.document().sections[anchor.section];
        let gaps = &section.paragraphs[anchor.paragraph + 1..rear.anchor.paragraph];
        let rear_host = &section.paragraphs[rear.anchor.paragraph];
        let plain = |table: &Table| supports_simple_table(table) && !table.cells.iter().any(|cell| cell.is_header || cell.editable_in_form() || cell.cell_protect() || cell.field_name.is_some());
        let mut metadata = second.clone();
        metadata.common.instance_id = first.common.instance_id;
        // Hangul's 표 나누기 gives the second table the next z-order (12-16); the joined table keeps the first's.
        metadata.common.z_order = first.common.z_order;
        if let (Some(rear_order), Some(front_order)) = (metadata.raw_ctrl_data.get_mut(20..24), first.raw_ctrl_data.get(20..24)) {
            rear_order.copy_from_slice(front_order);
        }
        metadata.raw_ctrl_seal.clone_from(&first.raw_ctrl_seal);
        // Hangul marks the second table of its 표 나누기 in the record's high bits (0x06000000, 12-16).
        if (metadata.raw_table_record_attr ^ first.raw_table_record_attr) & 0x00FF_FFFF == 0 {
            metadata.raw_table_record_attr = first.raw_table_record_attr;
        }
        if let (Some(rear_id), Some(front_id)) = (metadata.raw_ctrl_data.get_mut(32..36), first.raw_ctrl_data.get(32..36)) {
            rear_id.copy_from_slice(front_id);
        }
        let rows = u32::from(first.row_count) + u32::from(second.row_count);
        if !matches!(self.opened_format, None | Some(crate::DocumentFormat::Hwp) | Some(crate::DocumentFormat::Hwpx))
            || !raw_section_can_rebuild(section, &copy_section_model(section)) || !simple_table_anchor(&self.core, front)
            || gaps.iter().any(|gap| !gap.text.is_empty() || !gap.controls.is_empty() || has_unmapped_annotations(gap))
            || !rear_host.text.is_empty() || rear_host.controls.len() != 1 || has_unmapped_annotations(rear_host)
            || gaps.iter().chain([rear_host]).any(|paragraph| {
                paragraph.column_type != ::rhwp::model::paragraph::ColumnBreakType::None || paragraph.raw_break_type != 0
            })
            || first.common.instance_id == second.common.instance_id
            || first.common.horizontal_offset != 0 || first.common.vertical_offset != 0
            || !plain(first) || !plain(second) || first.col_count != second.col_count || rows > 4096
            || first.get_column_widths() != second.get_column_widths()
            || table_metadata(first) != table_metadata(&metadata)
        {
            return Err(UnsupportedContent);
        }
        let heights = |table: &Table| table.get_raw_row_heights().into_iter().map(u64::from).sum::<u64>();
        u32::try_from(heights(first) + heights(second)).ok().filter(|&height| height <= i32::MAX as u32 / 2).ok_or(UnsupportedContent)
    }

    fn join_row_tables(&mut self, front: TableAddress, rear: TableAddress) -> Result<(), EditDocumentError> {
        use EditDocumentError::EditFailed;
        self.check_row_table_join(front, rear)?;
        let anchor = front.anchor;
        let removed = rear.anchor.paragraph - anchor.paragraph;
        let first = body_table(&self.core, front).ok_or(EditFailed)?;
        let second = body_table(&self.core, rear).ok_or(EditFailed)?;
        let rows = first.row_count + second.row_count;
        let original_metadata = table_metadata(first);
        let mut cells = first.cells.clone();
        cells.extend(second.cells.iter().cloned().map(|mut cell| { cell.row += first.row_count; cell }));
        let document = self.core.document();
        let before = copy_section_model(&document.sections[anchor.section]);
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            core.merge_table_with_next_native(anchor.section, anchor.paragraph, front.control).map_err(|_| EditFailed)?;
            let model = core.document();
            let section = &model.sections[anchor.section];
            let table = body_table(core, front).ok_or(EditFailed)?;
            if document_resource_state(model) != resources || other_section_state(model, anchor.section) != neighbors
                || record_digest(&section.section_def) != record_digest(&before.section_def)
                || section.paragraphs.len() + removed != before.paragraphs.len()
                || table.row_count != rows || !supports_simple_table(table) || table_metadata(table) != original_metadata
                || table.cells.iter().map(|cell| (cell.row, cell.col)).ne(cells.iter().map(|cell| (cell.row, cell.col)))
                || table.cells.iter().zip(&cells).any(|(have, want)| {
                    record_digest(&have.paragraphs) != record_digest(&want.paragraphs) || have.width != want.width
                })
            {
                return Err(EditFailed);
            }
            for (index, actual) in section.paragraphs.iter().enumerate() {
                if index == anchor.paragraph {
                    continue;
                }
                let mut actual = actual.clone();
                let mut original = before.paragraphs[index + if index > anchor.paragraph { removed } else { 0 }].clone();
                for (old, new) in original.line_segs.iter_mut().zip(&actual.line_segs) {
                    old.vertical_pos = new.vertical_pos;
                }
                actual.source_line_seg_vertical_pos.clone_from(&original.source_line_seg_vertical_pos);
                if record_digest(&actual) != record_digest(&original) {
                    return Err(EditFailed);
                }
            }
            // Hangul stores a joined table running over a page as tall as its first-page rows.
            super::text_to_table::fit_split_table_height(core, front)
        })
    }

    pub(crate) fn split_table_at_row(&mut self, address: TableAddress, row: u16) -> Result<TableAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};

        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if row == 0 || row >= table.row_count {
            return Err(InvalidRange);
        }
        let model = self.core.document();
        let anchor = address.anchor;
        let section = &model.sections[anchor.section];
        let before = copy_section_model(section);
        let heights = table.get_raw_row_heights();
        let hwp = self.opened_format == Some(crate::DocumentFormat::Hwp);
        let merged = supports_horizontal_split_grid(table) && table.cells.len() == 3;
        if (!hwp && self.opened_format != Some(crate::DocumentFormat::Hwpx))
            || (hwp && (!can_preserve_table_header(table) || table.cells.iter().any(|cell| cell.editable_in_form())))
            || (table.row_count, table.col_count) != (2, 2)
            || model.sections.len() != 1 || !model.bin_data_content.is_empty()
            || !model.doc_info.bin_data_list.is_empty()
            || !simple_table_anchor(&self.core, address) || !(supports_simple_table(table) || merged)
            || table.common.horizontal_offset != 0 || table.common.vertical_offset != 0
            || section.paragraphs.iter().enumerate().any(|(index, paragraph)| {
                index != anchor.paragraph && !paragraph.controls.is_empty()
            })
            || heights.iter().map(|&height| u64::from(height)).sum::<u64>() != u64::from(table.common.height)
            || !raw_section_can_rebuild(section, &before)
            || self.core.page_count() != 1
            || !complete_grid_on_one_page(&self.core, address, 2, 2, &split_coordinates(&table.cells, 0))?
        {
            return Err(UnsupportedContent);
        }
        let source = table.clone();
        let resources = document_resource_state(model);
        let rear = TableAddress {
            anchor: crate::BodyParagraph { paragraph: anchor.paragraph + 2, ..anchor },
            control: 0,
        };
        let split = source.cells.partition_point(|cell| cell.row < row);
        let expected = [
            (address, row, &source.cells[..split], 0),
            (rear, source.row_count - row, &source.cells[split..], row),
        ];
        self.atomic_edit(|core| {
            core.split_table_native(anchor.section, anchor.paragraph, address.control, row).map_err(|_| EditFailed)?;
            let model = core.document();
            let after = &model.sections[anchor.section];
            if model.sections.len() != 1 || document_resource_state(model) != resources
                || record_digest(&before.section_def) != record_digest(&after.section_def)
                || after.paragraphs.len() != before.paragraphs.len() + 2
                || core.page_count() != 1
            {
                return Err(EditFailed);
            }
            let gap = &after.paragraphs[anchor.paragraph + 1];
            let rear_host = &after.paragraphs[rear.anchor.paragraph];
            if !gap.text.is_empty() || !gap.controls.is_empty() || has_unmapped_annotations(gap)
                || !rear_host.text.is_empty() || rear_host.controls.len() != 1 || has_unmapped_annotations(rear_host)
            {
                return Err(EditFailed);
            }
            for (index, original) in before.paragraphs.iter().enumerate() {
                let mut original = original.clone();
                let mut actual = after.paragraphs[index + if index > anchor.paragraph { 2 } else { 0 }].clone();
                if index == anchor.paragraph {
                    original.controls.remove(address.control);
                    actual.controls.remove(address.control);
                    original.line_segs.clone_from(&actual.line_segs);
                } else {
                    for (old, new) in original.line_segs.iter_mut().zip(&actual.line_segs) {
                        old.vertical_pos = new.vertical_pos;
                    }
                }
                actual.source_line_seg_vertical_pos.clone_from(&original.source_line_seg_vertical_pos);
                if record_digest(&original) != record_digest(&actual) {
                    return Err(EditFailed);
                }
            }
            for (owner, rows, cells, skipped) in expected {
                let table = body_table(core, owner).ok_or(EditFailed)?;
                let size = usize::from(skipped)..usize::from(skipped + rows);
                let height: u32 = heights[size].iter().sum();
                let mut metadata = table.clone();
                metadata.common.instance_id = source.common.instance_id;
                if let (Some(actual), Some(original)) =
                    (metadata.raw_ctrl_data.get_mut(32..36), source.raw_ctrl_data.get(32..36))
                {
                    actual.copy_from_slice(original);
                }
                if (table.common.instance_id == source.common.instance_id) != (owner == address)
                    || table_metadata(&metadata) != table_metadata(&source)
                    || !(supports_simple_table(table) || (merged && supports_horizontal_split_grid(table)))
                    || (table.row_count, table.col_count) != (rows, source.col_count)
                    || (table.common.width, table.common.height) != (source.common.width, height)
                    || table.cells.len() != cells.len()
                    || table.cells.iter().zip(cells).any(|(actual, original)| {
                        let mut wanted = original.clone();
                        wanted.row -= skipped;
                        record_digest(actual) != record_digest(&wanted)
                    })
                    || !complete_grid_on_one_page(core, owner, rows, source.col_count, &split_coordinates(cells, skipped))?
                {
                    return Err(EditFailed);
                }
            }
            let page = core.build_page_render_tree(0).map_err(|_| EditFailed)?;
            let fragment = |owner, cells: &[Cell], skipped| {
                let mut found = None;
                inspect_table_layout(&page.root, owner, page_rect(page.root.bbox), 1, 2,
                    &split_coordinates(cells, skipped), &mut found).map_err(|_| EditFailed)?;
                found.ok_or(EditFailed)
            };
            let front = fragment(address, &source.cells[..split], 0)?;
            let back = fragment(rear, &source.cells[split..], row)?;
            let (front, back) = (page_rect(front.bbox), page_rect(back.bbox));
            if front.y + front.height > back.y + 0.02 {
                return Err(EditFailed);
            }
            if hwp {
                verify_split_hwp(core, address, rear)?;
            } else if merged {
                verify_horizontal_split_hwpx(core, address, rear)?;
            }
            Ok(rear)
        })
    }

    fn insert_exact_vertical_row(
        &mut self, address: TableAddress, index: u16, table: &Table,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        use TableStructureError::{RecoveryFailed, UnsupportedContent, UpdateFailed};
        let hwp = self.opened_format == Some(crate::DocumentFormat::Hwp);
        if !matches!(self.opened_format, Some(crate::DocumentFormat::Hwp | crate::DocumentFormat::Hwpx))
            || table.common.horizontal_offset != 0 || table.common.vertical_offset != 0
            || table.common.height > i32::MAX as u32 / 2
        {
            return Err(UnsupportedContent);
        }

        let [merged, upper, lower] = table.cells.as_slice() else { return Err(UnsupportedContent) };
        let height = merged.height.checked_add(lower.height)
            .filter(|&height| height <= i32::MAX as u32 / 2)
            .ok_or(UnsupportedContent)?;
        if !self.exact_vertical_delete(address, index, table).map_err(|_| UpdateFailed)? {
            return Err(UnsupportedContent);
        }
        let original_frame = hwp.then(|| exact_vertical_frame(&self.core, address, &[upper.height, lower.height]))
            .transpose().map_err(|_| UnsupportedContent)?;
        let mut expected = table.clone();
        expected.insert_row(1, false).map_err(|_| UnsupportedContent)?;

        let mut spanned = merged.clone();
        spanned.row_span = 3;
        spanned.height = height;
        let mut shifted = lower.clone();
        shifted.row = 2;
        let new = Cell::new_from_template(1, 1, lower.width, lower.height, lower);
        let cells = [spanned, upper.clone(), new, shifted];
        if expected.row_count != 3 || expected.col_count != 2
            || expected.row_sizes != [2, 1, 1] || expected.common.height != height
            || expected.get_raw_row_heights() != [upper.height, lower.height, lower.height]
            || table_metadata(&expected) != table_metadata(table)
            || expected.cells.len() != cells.len()
            || expected.cells.iter().zip(&cells).any(|(actual, wanted)| record_digest(actual) != record_digest(wanted))
        {
            return Err(UnsupportedContent);
        }
        self.apply_table_geometry(address, expected, |_| false, |core| {
            core.insert_table_row_native(address.anchor.section, address.anchor.paragraph, address.control, 1, false)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if !complete_grid_on_one_page(core, address, 3, 2, &[(0, 0), (0, 1), (1, 1), (2, 1)])? {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some(original_frame) = original_frame {
                let frame = exact_vertical_frame(core, address, &[upper.height, lower.height, lower.height])?;
                if !same_table_origin_and_width(original_frame, frame) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                verify_vertical_insert_hwp(core, address, &[upper.height, lower.height, lower.height])?;
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::UnsupportedContent => UnsupportedContent,
            EditDocumentError::RecoveryFailed => RecoveryFailed,
            _ => UpdateFailed,
        })?;
        Ok(AppliedTableRowInsertion { table: address, inserted_row: 1, rows: 3, columns: 2 })
    }

    pub(crate) fn insert_simple_table_row(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        if !supports_simple_table(table) {
            return Err(TableStructureError::UnsupportedContent);
        }
        self.insert_table_row_checked(address, index, true, None, None, false)
    }

    pub(crate) fn insert_repeated_first_body_row(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        let one_page = self.core.page_count() == 1 && (table.row_count, table.col_count) == (4, 2);
        let two_pages = self.core.page_count() == 2 && index == 2
            && matches!(self.opened_format, Some(crate::DocumentFormat::Hwp | crate::DocumentFormat::Hwpx))
            && self.core.document().sections.len() == 1
            && exact_two_page_insert_height(table).is_some()
            && table.cells.iter().all(|cell| !cell.editable_in_form() && cell.is_header == (cell.row < index));
        let later_span = two_pages
            && self.table_pagination(address).is_ok_and(|options| options.header_rows == index)
            && later_body_span(table, index).is_some();
        if !(one_page || two_pages)
            || !(self.is_repeated_first_body_row(address, index, table) || later_span)
        {
            return Err(TableStructureError::UnsupportedContent);
        }
        self.insert_table_row_checked(address, index, true, None, two_pages.then_some(index), false)
    }

    pub(crate) fn insert_first_repeated_title_row(
        &mut self, address: TableAddress,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.insert_repeated_title_row(address, 0, 2, false)
    }

    pub(crate) fn insert_last_repeated_title_row(
        &mut self, address: TableAddress,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        let headings = self.table_pagination(address)?.header_rows;
        if headings == 0 {
            return Err(TableStructureError::UnsupportedContent);
        }
        self.insert_repeated_title_row(address, headings, headings, false)
    }

    pub(crate) fn insert_before_last_repeated_title_row(
        &mut self, address: TableAddress, row: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        let headings = self.table_pagination(address)?.header_rows;
        if headings < 2 || row != headings - 1 { return Err(TableStructureError::UnsupportedContent); }
        let merged_last = row == 1 && self.core.page_count() == 1 && (table.row_count, table.col_count) == (4, 2)
            && supports_single_merged_title(table, row);
        if !(self.is_repeated_first_body_row(address, headings, table) || merged_last) {
            return Err(TableStructureError::UnsupportedContent);
        }
        self.insert_repeated_title_row(address, row, headings, merged_last)
    }

    fn insert_repeated_title_row(
        &mut self, address: TableAddress, index: u16, headings: u16, merged_last: bool,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        let two_pages = self.core.page_count() == 2 && matches!((index, headings), (1, 1) | (0..=2, 2))
            && self.is_repeated_first_body_row(address, headings, table)
            && exact_two_page_insert_height(table).is_some();
        if !matches!(self.opened_format, Some(crate::DocumentFormat::Hwp | crate::DocumentFormat::Hwpx))
            || (index == 0 && !two_pages && (table.row_count, table.col_count) != (4, 2))
            || (!two_pages && self.core.page_count() != 1)
            || self.core.document().sections.len() != 1
            || headings >= table.row_count
            || !(self.is_repeated_first_body_row(address, headings, table)
                || (index != 0 && supports_earlier_heading_spans(table, headings)) || merged_last)
            || table.cells.iter().any(Cell::editable_in_form)
            || table.cells.iter().any(|cell| cell.is_header != (cell.row < headings))
            || (!two_pages && table.get_raw_row_heights().into_iter().try_fold(0_u32, u32::checked_add) != Some(table.common.height))
        {
            return Err(TableStructureError::UnsupportedContent);
        }
        self.insert_table_row_checked(address, index, true, Some(headings), two_pages.then_some(headings), merged_last)
    }

    pub(crate) fn insert_table_row(
        &mut self,
        address: TableAddress,
        index: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.insert_table_row_checked(address, index, false, None, None, false)
    }

    fn insert_table_row_checked(
        &mut self,
        address: TableAddress,
        index: u16,
        preserve_page: bool,
        old_title_rows: Option<u16>,
        two_page_heading_rows: Option<u16>,
        merged_last: bool,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        let document = self.core.document();
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        if index > table.row_count {
            return Err(TableStructureError::InvalidRowIndex);
        }
        let rows = table.row_count.checked_add(1).ok_or(TableStructureError::UnsupportedContent)?;
        let columns = table.col_count;
        let inserted_title = old_title_rows.is_some();
        if !simple_table_anchor(&self.core, address) {
            return Err(TableStructureError::UnsupportedContent);
        }
        let repeated_boundary = self.is_repeated_first_body_row(address, index, table);
        let body_span = if !inserted_title && two_page_heading_rows == Some(index) {
            later_body_span(table, index)
        } else { None };
        if !supports_simple_table(table) && !repeated_boundary && !inserted_title && body_span.is_none() {
            let table = table.clone();
            return self.insert_exact_vertical_row(address, index, &table);
        }
        let heading_span = inserted_title && index != 0 && supports_earlier_heading_spans(table, index);
        let grid_page = |core: &DocumentCore, table: &Table| {
            if heading_span || merged_last {
                let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
                complete_grid_page(core, address, table.row_count, columns, &coordinates)
            } else {
                simple_grid_page(core, address, table.row_count, columns)
            }
        };
        let page_count = self.core.page_count();
        let two_page_before = if let Some(headings) = two_page_heading_rows {
            let expected_height = exact_two_page_insert_height(table).ok_or(TableStructureError::UnsupportedContent)?;
            let bands = two_page_title_cells(&self.core, address, table.row_count, headings, body_span)
                .map_err(|_| TableStructureError::UnsupportedContent)?;
            Some((expected_height, headings + u16::from(inserted_title), bands))
        } else { None };
        // A plain table running over pages takes rows too: Hangul 2024 (12-16) added 20 rows to a
        // 40-row table, cut after row 50. Its layout is checked below instead of one page's grid.
        let may_run_over = !preserve_page && old_title_rows.is_none() && two_page_heading_rows.is_none()
            && !heading_span && !merged_last && body_span.is_none()
            && table.cells.iter().all(|cell| cell.row_span == 1 && cell.col_span == 1);
        let page = if two_page_before.is_some() { 0 } else {
            grid_page(&self.core, table).map_err(|_| TableStructureError::UpdateFailed)?
                .or_else(|| (may_run_over && super::text_to_table::laid_out_over_pages(&self.core, address)).then_some(0))
                .ok_or(TableStructureError::UnsupportedContent)?
        };

        let section_index = address.anchor.section;
        let section = &document.sections[section_index];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(TableStructureError::UnsupportedContent);
        }
        let old_table = take_table(&mut expected, address).ok_or(TableStructureError::TableNotFound)?;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);

        // A merged last title cannot supply two independent cell templates.
        // Inserting below the preceding flat title reaches the same boundary.
        let template = if merged_last { index - 1 } else { index.min(old_table.row_count - 1) };
        let below = merged_last || index == old_table.row_count;
        let format = self.opened_format;
        let title_layout = old_title_rows.filter(|_| two_page_before.is_none()).map(|headings| {
            title_bands(&self.core, address, &old_table).map(|bands| (headings + 1, bands))
        }).transpose().map_err(|_| TableStructureError::UnsupportedContent)?;
        let split = old_table.cells.partition_point(|cell| cell.row < index);
        self.atomic_edit(|core| {
            core.insert_table_row_native(section_index, address.anchor.paragraph, address.control, template, below)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if old_title_rows == Some(index) {
                // Native insertion at the title/body boundary creates a body row.
                // Promote only the new band while still inside the atomic edit.
                core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
                let mark = (split..split + usize::from(columns)).try_for_each(|cell| {
                    core.set_cell_properties_native(section_index, address.anchor.paragraph, address.control,
                        cell, r#"{"isHeader":true}"#).map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
                });
                let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
                mark.and(end)?;
            }
            let document = core.document();
            let updated = document.sections.get(section_index).ok_or(EditDocumentError::EditFailed)?;
            let mut updated = copy_section_model(updated);
            let table = take_table(&mut updated, address).ok_or(EditDocumentError::EditFailed)?;
            if !matches_inserted_row(&old_table, &table, index, template, inserted_title, heading_span, body_span, merged_last)
                || section_model_digest(&updated) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some((height, headings, before)) = &two_page_before {
                if table.common.height != *height || table.common.width != old_table.common.width
                    || table.cells.iter().any(|cell| cell.is_header != (cell.row < *headings))
                {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                let shifted_span = body_span.map(|row| row + 1);
                let after = two_page_title_cells(core, address, rows, *headings, shifted_span)?;
                for (row, band) in after.iter().enumerate() {
                    let source_row = row - usize::from(row > usize::from(index));
                    let old = &before[source_row];
                    if band.iter().zip(old).any(|(new, old)| {
                        (new.width - old.width).abs() >= 0.02 || (new.height - old.height).abs() >= 0.02
                            || (shifted_span == Some(row as u16) && (new.x - old.x).abs() >= 0.02)
                    }) {
                        return Err(EditDocumentError::UnsupportedContent);
                    }
                }
                return verify_two_page_title_reopen(
                    core, address, format.ok_or(EditDocumentError::UnsupportedContent)?, rows, *headings, Some(index), shifted_span,
                );
            }
            let new_page = grid_page(core, &table)?
                .or_else(|| (may_run_over && super::text_to_table::laid_out_over_pages(core, address)).then_some(0))
                .ok_or(EditDocumentError::EditFailed)?;
            if preserve_page && (new_page != page || core.page_count() != page_count) {
                return Err(EditDocumentError::EditFailed);
            }
            if let Some((headings, (before, old_bands))) = &title_layout {
                if table.cells.iter().any(|cell| cell.is_header != (cell.row < *headings)) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                let (after, new_bands) = title_bands(core, address, &table)?;
                let template_start = if merged_last { 0 } else { split };
                let added = old_bands[template_start];
                let same = |a: f64, b: f64| (a - b).abs() < 0.02;
                if !same_table_origin_and_width(*before, after)
                    || !same(after.height, before.height + added.height)
                    || old_bands[..split].iter().zip(&new_bands[..split]).any(|(old, new)| {
                        !same(old.x, new.x) || !same(old.y, new.y)
                            || !same(old.width, new.width) || !same(old.height, new.height)
                    })
                    || old_bands[template_start..template_start + usize::from(columns)].iter()
                        .zip(&new_bands[split..split + usize::from(columns)]).any(|(old, new)| {
                        let y = if merged_last { old_bands[split].y } else { old.y };
                        !same(old.x, new.x) || !same(y, new.y)
                            || !same(old.width, new.width) || !same(old.height, new.height)
                    })
                    || old_bands[split..].iter().zip(&new_bands[split + usize::from(columns)..]).any(|(old, new)| {
                        !same(old.x, new.x) || !same(old.width, new.width) || !same(old.height, new.height)
                            || !same(old.y + added.height, new.y)
                    })
                {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                if format == Some(crate::DocumentFormat::Hwp) {
                    let saved = reopen_hwp_table_geometry(core, address, Some(index))?;
                    verify_split_page(core, &saved)?;
                } else {
                    verify_hwpx_table_geometry(core, &[address], Some(index))?;
                }
            }
            if !preserve_page && title_layout.is_none() {
                // Hangul 2024 (12-16) stores a table a row has carried over a page as tall as its
                // rows on the first page: 64100 for 40 rows and 20 more from the top of A4.
                super::text_to_table::fit_split_table_height(core, address)?;
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => TableStructureError::RecoveryFailed,
            _ => TableStructureError::UpdateFailed,
        })?;
        Ok(AppliedTableRowInsertion { table: address, inserted_row: index, rows, columns })
    }

    fn is_repeated_first_body_row(&self, address: TableAddress, index: u16, table: &Table) -> bool {
        table.repeat_header && index > 0 && index < table.row_count
            && self.table_pagination(address).is_ok_and(|options| options.header_rows == index)
            && supports_repeated_flat_grid(table)
    }
}

fn exact_two_page_insert_height(table: &Table) -> Option<u32> {
    if table.col_count != 2 || !(2..128).contains(&table.row_count) { return None; }
    let heights = table.get_raw_row_heights();
    let height = *heights.first()?;
    let rows = u32::from(table.row_count);
    if height == 0 || heights.iter().any(|&other| other != height)
        || table.common.height < height.checked_mul(rows)? || table.common.height % rows != 0
    {
        return None;
    }
    table.common.height.checked_add(table.common.height / rows)
}

fn two_page_title_cells(
    core: &DocumentCore, address: TableAddress, rows: u16, headings: u16, body_span: Option<u16>,
) -> Result<Vec<[Rect; 2]>, EditDocumentError> {
    use EditDocumentError::UnsupportedContent;
    use serde_json::json;

    fn tables<'a>(node: &'a RenderNode, found: &mut Vec<&'a RenderNode>) {
        if matches!(node.node_type, RenderNodeType::Table(_)) { found.push(node); }
        for child in &node.children { tables(child, found); }
    }
    let [section] = core.document().sections.as_slice() else { return Err(UnsupportedContent) };
    if address.anchor.section != 0 || core.page_count() != 2 || rows > 128
        || section.paragraphs.iter().flat_map(|p| &p.controls).filter(|c| matches!(c, Control::Table(_))).count() != 1
    {
        return Err(UnsupportedContent);
    }
    let mut source = vec![[None; 2]; usize::from(rows)];
    let mut boundary = 0;
    for page in 0..2 {
        let dump = core.dump_page_items_json(Some(page));
        let [layout] = dump.as_array().ok_or(UnsupportedContent)?.as_slice() else { return Err(UnsupportedContent) };
        if layout["section"] != 0 || layout["pageIndex"] != page { return Err(UnsupportedContent); }
        let items = layout["columns"].as_array().ok_or(UnsupportedContent)?.iter()
            .filter_map(|column| column["items"].as_array()).flatten();
        let mut partial = items.filter(|item| item["kind"] == "partialTable");
        let item = partial.next().ok_or(UnsupportedContent)?;
        let start = item["startRow"].as_u64().and_then(|n| u16::try_from(n).ok()).ok_or(UnsupportedContent)?;
        let end = item["endRow"].as_u64().and_then(|n| u16::try_from(n).ok()).ok_or(UnsupportedContent)?;
        if partial.next().is_some() || item["paraIndex"] != json!(address.anchor.paragraph)
            || item["controlIndex"] != json!(address.control) || item["isEndnote"] != false
            || item["isContinuation"] != (page == 1)
            || !item["startCut"].as_array().is_some_and(Vec::is_empty)
            || !item["endCut"].as_array().is_some_and(Vec::is_empty)
            || start != boundary || start >= end || end > rows || (page == 0 && end <= headings)
        {
            return Err(UnsupportedContent);
        }
        boundary = end;
        let tree = core.build_page_render_tree(page).map_err(|_| UnsupportedContent)?;
        let mut found = Vec::new();
        tables(&tree.root, &mut found);
        let [node] = found.as_slice() else { return Err(UnsupportedContent) };
        let RenderNodeType::Table(owner) = &node.node_type else { return Err(UnsupportedContent) };
        if (owner.section_index, owner.para_index, owner.control_index) != (Some(0), Some(address.anchor.paragraph), Some(address.control))
            || owner.cell_context.is_some() { return Err(UnsupportedContent); }
        let mut seen = std::collections::BTreeSet::new();
        let mut placed: Vec<Rect> = Vec::new();
        for child in &node.children {
            let RenderNodeType::TableCell(cell) = &child.node_type else { continue };
            let repeated = page == 1 && cell.row < headings;
            let rect = page_rect(child.bbox);
            let merged = body_span == Some(cell.row);
            if cell.row >= rows || cell.col >= 2 || cell.row_span != 1
                || cell.col_span != (if merged { 2 } else { 1 })
                || (merged && (page != 1 || cell.col != 0 || repeated))
                || cell.page_fragment || cell.model_cell_index != Some(u32::from(cell.row) * 2 + u32::from(cell.col))
                || !seen.insert((cell.row, cell.col)) || (!repeated && !(start..end).contains(&cell.row))
                || ![rect.x, rect.y, rect.width, rect.height].into_iter().all(f64::is_finite)
                || rect.width <= 0.0 || rect.height <= 0.0
                || placed.iter().any(|old| {
                    rect.x.max(old.x) + 0.01 < (rect.x + rect.width).min(old.x + old.width)
                        && rect.y.max(old.y) + 0.01 < (rect.y + rect.height).min(old.y + old.height)
                })
            {
                return Err(UnsupportedContent);
            }
            placed.push(rect);
            if !repeated { source[usize::from(cell.row)][usize::from(cell.col)] = Some(rect); }
            if merged {
                seen.insert((cell.row, 1));
                source[usize::from(cell.row)][1] = Some(rect);
            }
        }
        // The continuation starts in the body. Only the canonical heading rows
        // may be drawn before that start, including the blank heading cells.
        if !((start..end).chain(0..if page == 1 { headings } else { 0 }))
            .all(|row| (0..2).all(|column| seen.contains(&(row, column)))) {
            return Err(UnsupportedContent);
        }
    }
    if boundary != rows { return Err(UnsupportedContent); }
    source.into_iter().map(|[left, right]| Ok([left.ok_or(UnsupportedContent)?, right.ok_or(UnsupportedContent)?])).collect()
}

fn verify_two_page_title_reopen(
    core: &DocumentCore, address: TableAddress, format: crate::DocumentFormat, rows: u16, headings: u16,
    inserted_title_row: Option<u16>, body_span: Option<u16>,
) -> Result<(), EditDocumentError> {
    use EditDocumentError::EditFailed;
    let reopened = match format {
        crate::DocumentFormat::Hwp => reopen_hwp_table_geometry(core, address, inserted_title_row)?,
        crate::DocumentFormat::Hwpx => {
            let output = core.export_hwpx_native_with_report().map_err(|_| EditFailed)?;
            if !output.content_loss().is_empty() { return Err(EditFailed); }
            EngineDocument::open(&output.into_bytes()).map_err(|_| EditFailed)?
        }
    };
    let live = body_table(core, address).ok_or(EditFailed)?;
    let saved = body_table(&reopened.core, address).ok_or(EditFailed)?;
    if (saved.row_count, saved.col_count, saved.common.height, saved.common.width)
        != (rows, 2, live.common.height, live.common.width)
        || saved.get_raw_row_heights() != live.get_raw_row_heights()
        || (format == crate::DocumentFormat::Hwpx && table_metadata(live) != table_metadata(saved))
        || !saved.repeat_header || saved.cells.iter().any(|cell| cell.is_header != (cell.row < headings))
        || document_resource_state(core.document()) != document_resource_state(reopened.core.document())
    {
        return Err(EditFailed);
    }
    if live.cells.len() != saved.cells.len() { return Err(EditFailed); }
    for (before, after) in live.cells.iter().zip(&saved.cells) {
        if format == crate::DocumentFormat::Hwp && inserted_title_row == Some(before.row) {
            // The HWP section comparison already verifies the regenerated list counts.
            continue;
        }
        let mut expected = before.clone();
        if format == crate::DocumentFormat::Hwpx {
            if inserted_title_row == Some(expected.row) {
                let [old] = expected.paragraphs.as_mut_slice() else { return Err(EditFailed) };
                let [new] = after.paragraphs.as_slice() else { return Err(EditFailed) };
                if !old.text.is_empty() || !new.text.is_empty() || new.char_count_msb { return Err(EditFailed); }
                old.char_count_msb = false;
            }
            for (old, new) in expected.paragraphs.iter_mut().zip(&after.paragraphs) {
                // Same moved-paragraph XML ID allowance as the one-page readback.
                if old.raw_header_extra.len() == 10 && new.raw_header_extra.len() == 10 {
                    old.raw_header_extra[6..].copy_from_slice(&new.raw_header_extra[6..]);
                }
            }
        }
        if record_digest(&expected) != record_digest(after) { return Err(EditFailed); }
    }
    two_page_title_cells(&reopened.core, address, rows, headings, body_span)?;
    for page in 0..2 {
        let left = core.build_page_render_tree(page).map_err(|_| EditFailed)?;
        let right = reopened.core.build_page_render_tree(page).map_err(|_| EditFailed)?;
        if record_digest(&left.root) != record_digest(&right.root) { return Err(EditFailed); }
    }
    Ok(())
}

fn flat_title_bands(core: &DocumentCore, address: TableAddress, rows: u16, columns: u16) -> Result<(Rect, Vec<Rect>), EditDocumentError> {
    let tree = core.build_page_render_tree(0).map_err(|_| EditDocumentError::EditFailed)?;
    let fragment = complete_table_fragment(&tree.root, address, rows, columns)
        .ok().flatten().ok_or(EditDocumentError::UnsupportedContent)?;
    let bands = fragment.children.iter().filter_map(|node| match node.node_type {
        RenderNodeType::TableCell(_) => Some(page_rect(node.bbox)),
        _ => None,
    }).collect();
    Ok((page_rect(fragment.bbox), bands))
}

fn title_bands(core: &DocumentCore, address: TableAddress, table: &Table) -> Result<(Rect, Vec<Rect>), EditDocumentError> {
    if table.cells.iter().all(|cell| cell.col_span == 1 && cell.row_span == 1) {
        return flat_title_bands(core, address, table.row_count, table.col_count);
    }
    let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
    let tree = core.build_page_render_tree(0).map_err(|_| EditDocumentError::EditFailed)?;
    let mut fragment = None;
    inspect_table_layout(&tree.root, address, page_rect(tree.root.bbox),
        table.row_count, table.col_count, &coordinates, &mut fragment)
        .map_err(|_| EditDocumentError::UnsupportedContent)?;
    let fragment = fragment.ok_or(EditDocumentError::UnsupportedContent)?;
    let bands = fragment.children.iter().filter_map(|node| match &node.node_type {
        RenderNodeType::TableCell(cell) => Some((cell, page_rect(node.bbox))),
        _ => None,
    }).zip(&table.cells).map(|((shown, bounds), stored)| {
        if (shown.row_span, shown.col_span) != (stored.row_span, stored.col_span) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(bounds)
    }).collect::<Result<_, _>>()?;
    Ok((page_rect(fragment.bbox), bands))
}

fn verify_removed_title_bands(
    before: &(Rect, Vec<Rect>), after: &(Rect, Vec<Rect>), removed: std::ops::Range<usize>,
) -> Result<(), EditDocumentError> {
    use EditDocumentError::UnsupportedContent;
    let same = |a: f64, b: f64| (a - b).abs() < 0.02;
    let (outer_before, cells_before) = before;
    let (outer_after, cells_after) = after;
    let band = cells_before.get(removed.clone()).ok_or(UnsupportedContent)?;
    let removed_height = band.first().ok_or(UnsupportedContent)?.height;
    if removed_height <= 0.0 || band.iter().any(|cell| !same(cell.height, removed_height))
        || !same_table_origin_and_width(*outer_before, *outer_after)
        || !same(outer_before.height - removed_height, outer_after.height)
        || cells_before.len() - removed.len() != cells_after.len()
    {
        return Err(UnsupportedContent);
    }
    for (index, new) in cells_after.iter().enumerate() {
        let shifted = index >= removed.start;
        let old = cells_before[index + if shifted { removed.len() } else { 0 }];
        let y = if shifted { old.y - removed_height } else { old.y };
        if !same(old.x, new.x) || !same(y, new.y) || !same(old.width, new.width) || !same(old.height, new.height) {
            return Err(UnsupportedContent);
        }
    }
    Ok(())
}


pub(super) fn simple_table_anchor(core: &DocumentCore, address: TableAddress) -> bool {
    body_paragraph(core, address.anchor).is_some_and(|anchor| {
        anchor.text.is_empty() && !has_unmapped_annotations(anchor)
            && anchor.controls.iter().enumerate().all(|(index, control)| {
                index == address.control || matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))
            })
    })
}

pub(super) fn supports_simple_table(table: &Table) -> bool {
    // Hangul's own tables split at a page edge (셀 단위로 나눔, read as a row break) by default; that only matters
    // once a table runs over a page, which the layout handles the same way.
    matches!(table.page_break, TablePageBreak::None | TablePageBreak::CellBreak | TablePageBreak::RowBreak) && supports_simple_table_grid(table)
}

/// [`supports_simple_table`] for a table that stays on one page: cell merges and splits and
/// section merges are verified only on one page, which their callers check. The table either
/// does not split at a page edge or is Hangul's Ctrl+N,T table (splits at the edge, 제목 줄 자동
/// 반복 with no title cell, which the simple grid already refuses); the engine lays both out
/// alike while they fit on a page (patch `-ug`).
pub(super) fn supports_unbroken_simple_table(table: &Table) -> bool {
    matches!(table.page_break, TablePageBreak::None | TablePageBreak::RowBreak) && supports_simple_table(table)
}

/// Whether a table is laid out as one that does not split while it fits on a page: it does not
/// split, or it is Hangul 2024's Ctrl+N,T table (splits at a page edge, 제목 줄 자동 반복 with no
/// title cell, so nothing repeats; 12-13, patch `-ug`). Callers still prove the table on one page.
pub(super) fn lays_out_unbroken_on_one_page(table: &Table) -> bool {
    match table.page_break {
        TablePageBreak::None => !table.repeat_header,
        TablePageBreak::RowBreak => table.cells.iter().all(|cell| !cell.is_header),
        _ => false,
    }
}

pub(super) fn supports_simple_table_grid(table: &Table) -> bool {
    if table.row_count == 0 || !(1..=256).contains(&table.col_count)
        // 제목 줄 자동 반복 is on in Hangul's new tables; without a header row it repeats nothing.
        || (table.repeat_header && table.cells.iter().any(|cell| cell.is_header))
        || table.caption.is_some() || !table.zones.is_empty() || table.cell_spacing != 0
        || table.common.treat_as_char || table.common.locked || table.common.size_protect
        || table.cells.len() != usize::from(table.row_count) * usize::from(table.col_count)
        || table.row_sizes.len() != usize::from(table.row_count)
        || !table.row_sizes.iter().all(|&size| size == table.col_count as i16)
        || !can_preserve_table_header(table)
    {
        return false;
    }

    let widths = table.get_column_widths();
    let heights = table.get_raw_row_heights();
    let total_width: u64 = widths.iter().copied().map(u64::from).sum();
    let total_height: u64 = heights.iter().copied().map(u64::from).sum();
    let height = u64::from(table.common.height);
    let limit = i32::MAX as u64;
    if total_width != u64::from(table.common.width) || total_width > limit
        || total_height == 0 || total_height > height || height * 2 > limit
    {
        return false;
    }

    table.cells.iter().enumerate().all(|(index, cell)| {
        let column_count = usize::from(table.col_count);
        let (row, column) = (index / column_count, index % column_count);
        usize::from(cell.row) == row && usize::from(cell.col) == column
            && table.cell_index_at(cell.row, cell.col) == Some(index)
            && cell.row_span == 1 && cell.col_span == 1
            && cell.width != 0 && cell.width == widths[column]
            && cell.height != 0 && cell.height == heights[row]
            && !cell.cell_protect() && cell.field_name.is_none() && !cell.is_header
            && cell.text_direction == 0 && cell.line_wrap == 0 && !cell.paragraphs.is_empty()
            && cell.paragraphs.iter().all(|paragraph| {
                paragraph.controls.is_empty() && !has_unmapped_annotations(paragraph)
                    && !paragraph.text.chars().any(char::is_control)
            })
    })
}

fn can_preserve_table_header(table: &Table) -> bool {
    let raw = table.raw_ctrl_data.as_slice();
    if raw.is_empty() {
        return true;
    }
    // Legacy generated headers omit some zero fields. After a resize the HWP
    // writer can regenerate those fields and any modeled extension bytes.
    if (36..42).contains(&raw.len()) {
        return raw[36..].iter().all(|&byte| byte == 0)
            && table.common.prevent_page_break == 0 && table.common.description.is_empty()
            && table.common.raw_extra.is_empty();
    }
    let extension_start = 42 + table.common.description.encode_utf16().count() * 2;
    raw.get(extension_start..).is_some_and(|tail| tail == table.common.raw_extra)
}

fn split_coordinates(cells: &[Cell], skipped: u16) -> Vec<(u16, u16)> {
    cells.iter().map(|cell| (cell.row - skipped, cell.col)).collect()
}

/// The only non-flat split grid is one whole horizontal row and one flat row.
/// The split half containing just the merged row is verified by the same rules.
fn supports_horizontal_split_grid(table: &Table) -> bool {
    if table.col_count != 2 || !(1..=2).contains(&table.row_count)
        || table.cells.len() != usize::from(table.row_count) * 2 - 1
        || !lays_out_unbroken_on_one_page(table)
        || table.caption.is_some() || !table.zones.is_empty() || table.cell_spacing != 0
        || table.common.treat_as_char || table.common.locked || table.common.size_protect
        || !can_preserve_table_header(table)
    {
        return false;
    }
    let heights = table.get_raw_row_heights();
    let counts: Vec<_> = (0..table.row_count).map(|row| table.cells.iter().filter(|cell| cell.row == row).count() as i16).collect();
    let mut next = (0, 0);
    let mut width = 0u64;
    table.row_sizes == counts
        && heights.iter().copied().map(u64::from).sum::<u64>() == u64::from(table.common.height)
        && table.cells.iter().enumerate().all(|(index, cell)| {
            if (cell.row, cell.col) != next || cell.row_span != 1 || !(1..=2).contains(&cell.col_span)
                || cell.col + cell.col_span > 2 || cell.width == 0
                || heights.get(usize::from(cell.row)) != Some(&cell.height) || cell.height == 0
                || (cell.col..cell.col + cell.col_span).any(|col| table.cell_index_at(cell.row, col) != Some(index))
                || cell.cell_protect() || cell.editable_in_form() || cell.field_name.is_some() || cell.is_header
                || cell.text_direction != 0 || cell.line_wrap != 0 || cell.paragraphs.is_empty()
                || cell.paragraphs.iter().any(|p| !p.controls.is_empty() || has_unmapped_annotations(p)
                    || p.text.chars().any(char::is_control))
            {
                return false;
            }
            width += u64::from(cell.width);
            next.1 += cell.col_span;
            if next.1 == 2 {
                if width != u64::from(table.common.width) {
                    return false;
                }
                next = (next.0 + 1, 0);
                width = 0;
            }
            true
        }) && next == (table.row_count, 0)
}

pub(super) fn take_table(section: &mut Section, address: TableAddress) -> Option<Box<Table>> {
    let target = section.paragraphs.get_mut(address.anchor.paragraph)?.controls.get_mut(address.control)?;
    if let Control::Table(table) = target {
        return Some(std::mem::take(table));
    }
    None
}

fn supports_repeated_flat_grid(table: &Table) -> bool {
    if table.page_break != TablePageBreak::RowBreak || !table.repeat_header {
        return false;
    }
    // Classify the grid independently of pagination without changing the stored table.
    let mut flat = table.clone();
    flat.repeat_header = false;
    for cell in &mut flat.cells {
        cell.set_header(false);
    }
    supports_simple_table_grid(&flat)
}

fn supports_earlier_heading_spans(table: &Table, headings: u16) -> bool {
    let spans: Vec<_> = table.cells.iter().filter(|cell| (cell.row_span, cell.col_span) != (1, 1)).collect();
    if table.col_count != 2 || !(1..=2).contains(&spans.len())
        || spans.windows(2).any(|pair| pair[0].row >= pair[1].row)
        || spans.iter().any(|cell| (cell.col, cell.row_span, cell.col_span) != (0, 1, 2)
            || cell.row.checked_add(1).is_none_or(|row| row >= headings)
            || cell.width != table.common.width || cell.cell_protect() || cell.editable_in_form())
        || table.row_sizes.len() != usize::from(table.row_count)
        || table.row_sizes.iter().enumerate().any(|(row, &count)| {
            count != if spans.iter().any(|cell| row == usize::from(cell.row)) { 1 } else { 2 }
        })
    {
        return false;
    }
    let mut flat = table.clone();
    for cell in spans {
        if flat.split_cell(cell.row, cell.col).is_err() {
            return false;
        }
    }
    supports_repeated_flat_grid(&flat)
}

fn supports_single_merged_title(table: &Table, row: u16) -> bool {
    let mut spans = table.cells.iter().filter(|cell| (cell.row_span, cell.col_span) != (1, 1));
    let Some(span) = spans.next() else { return false };
    span.row == row && span.paragraphs.len() == 1 && spans.next().is_none()
        && row.checked_add(2).is_some_and(|end| supports_earlier_heading_spans(table, end))
}

fn later_body_span(table: &Table, boundary: u16) -> Option<u16> {
    let mut spans = table.cells.iter().filter(|cell| (cell.row_span, cell.col_span) != (1, 1));
    let span = spans.next()?;
    if spans.next().is_some() || table.col_count != 2 || span.row <= boundary
        || span.row.checked_add(1) != Some(table.row_count)
        || (span.col, span.row_span, span.col_span) != (0, 1, 2)
        || span.width != table.common.width || span.is_header || span.cell_protect() || span.editable_in_form()
        || span.field_name.is_some() || span.text_direction != 0 || span.line_wrap != 0
        || span.paragraphs.is_empty() || span.paragraphs.iter().any(|paragraph| {
            !paragraph.controls.is_empty() || has_unmapped_annotations(paragraph)
                || paragraph.text.chars().any(char::is_control)
        })
        || (0..2).any(|column| table.cell_index_at(span.row, column) != Some(table.cells.len() - 1))
        || table.row_sizes.len() != usize::from(table.row_count)
        || table.row_sizes.iter().enumerate().any(|(row, &count)| count != if row == usize::from(span.row) { 1 } else { 2 })
    {
        return None;
    }
    // Reuse the existing flat-grid restrictions on a temporary model. Only
    // the last band may differ, so earlier canonical model indices stay fixed.
    let mut flat = table.clone();
    flat.split_cell(span.row, 0).ok()?;
    supports_repeated_flat_grid(&flat).then_some(span.row)
}

fn matches_inserted_row(
    before: &Table, after: &Table, index: u16, template: u16, inserted_title: bool,
    heading_span: bool, body_span: Option<u16>, merged_last: bool,
) -> bool {
    let supported = if merged_last {
        supports_single_merged_title(after, index + 1)
    } else if heading_span {
        supports_earlier_heading_spans(after, index + 1)
    } else if let Some(row) = body_span {
        later_body_span(after, index) == Some(row + 1)
    } else if before.repeat_header {
        supports_repeated_flat_grid(after)
    } else {
        supports_simple_table(after)
    };
    if after.row_count != before.row_count + 1 || after.col_count != before.col_count
        || !supported || table_metadata(before) != table_metadata(after)
    {
        return false;
    }

    let heights = before.get_raw_row_heights();
    let source_height = heights[usize::from(template)];
    let raw_height: u64 = heights.iter().copied().map(u64::from).sum();
    if after.common.height <= before.common.height
        || (u64::from(before.common.height) == raw_height && after.common.height != before.common.height + source_height)
    {
        return false;
    }
    for cell in &before.cells {
        let mut expected = cell.clone();
        expected.row += u16::from(cell.row >= index);
        let actual = after.cell_index_at(expected.row, expected.col).map(|cell| &after.cells[cell]);
        if actual.is_none_or(|cell| record_digest(cell) != record_digest(&expected)) {
            return false;
        }
    }
    (0..before.col_count).all(|col| {
        let Some(source) = before.cell_index_at(template, col).and_then(|cell| before.cells.get(cell)) else { return false; };
        let mut expected = Cell::new_from_template(col, index, source.width, source_height, source);
        if inserted_title {
            expected.set_header(true);
        }
        after.cell_index_at(index, col).is_some_and(|cell| {
            after.cells[cell].is_header == inserted_title && record_digest(&after.cells[cell]) == record_digest(&expected)
        })
    })
}

fn verify_joined_hwp(
    core: &DocumentCore, front: TableAddress, cells: &[::rhwp::model::table::Cell],
    metadata: [u8; 32], height: u32,
) -> Result<(), EditDocumentError> {
    use ::rhwp::parser::{record::Record, tags};

    let failed = EditDocumentError::EditFailed;
    let output = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| failed)?;
    if !output.content_loss().is_empty() {
        return Err(failed);
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| failed)?;
    let model = saved.core.document();
    let section = model.sections.get(front.anchor.section).ok_or(failed)?;
    let original = &core.document().sections[front.anchor.section];
    let table = body_table(&saved.core, front).ok_or(failed)?;
    let raw = section.raw_stream.as_deref().ok_or(failed)?;
    let records = Record::read_all(raw).map_err(|_| failed)?;
    if !raw_section_can_rebuild(section, &copy_section_model(section))
        || records.iter().filter(|record| record.tag_id == tags::HWPTAG_TABLE).count() != 1
        || (table.row_count, table.col_count, table.common.height) != (2, 2, height)
        || table_metadata(table) != metadata || record_digest(&table.cells) != record_digest(&cells)
        || ::rhwp::model::raw_provenance::section_model_digest(section)
            != ::rhwp::model::raw_provenance::section_model_digest(original)
        || document_resource_state(model) != document_resource_state(core.document())
        || saved.core.page_count() != 1 || !complete_table_on_one_page(&saved.core, front, 2, 2)?
    {
        return Err(failed);
    }
    Ok(())
}

fn same_table_origin_and_width(before: Rect, after: Rect) -> bool {
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    same(before.x, after.x) && same(before.y, after.y) && same(before.width, after.width)
}

fn exact_vertical_frame(core: &DocumentCore, address: TableAddress, heights: &[u32]) -> Result<Rect, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    if core.page_count() != 1 {
        return Err(UnsupportedContent);
    }
    let rows = u16::try_from(heights.len()).map_err(|_| UnsupportedContent)?;
    let coordinates: Vec<_> = std::iter::once((0, 0)).chain((0..rows).map(|row| (row, 1))).collect();
    let tree = core.build_page_render_tree(0).map_err(|_| EditFailed)?;
    let mut found = None;
    inspect_table_layout(&tree.root, address, page_rect(tree.root.bbox), rows, 2, &coordinates, &mut found)
        .map_err(|_| UnsupportedContent)?;
    let fragment = found.ok_or(UnsupportedContent)?;
    let frame = page_rect(fragment.bbox);
    let dip = |units: u32| f64::from(units) * (96.0 / 7200.0);
    let same = |actual: f64, expected: f64| (actual - expected).abs() < 0.02;
    let total = heights.iter().sum::<u32>();
    if !same(frame.height, dip(total)) {
        return Err(UnsupportedContent);
    }
    for node in &fragment.children {
        let RenderNodeType::TableCell(cell) = &node.node_type else { continue };
        let rect = page_rect(node.bbox);
        let row = usize::from(cell.row);
        let height = if cell.col == 0 { total } else { heights[row] };
        let span = if cell.col == 0 { rows } else { 1 };
        if cell.row_span != span || cell.col_span != 1 || !same(rect.height, dip(height))
            || !same(rect.y, frame.y + dip(heights[..row].iter().sum()))
        {
            return Err(UnsupportedContent);
        }
    }
    Ok(frame)
}

fn verify_vertical_insert_hwp(core: &DocumentCore, address: TableAddress, heights: &[u32]) -> Result<(), EditDocumentError> {
    let saved = reopen_hwp_table_geometry(core, address, None)?;
    if exact_vertical_frame(core, address, heights)? != exact_vertical_frame(&saved.core, address, heights)? {
        return Err(EditDocumentError::UnsupportedContent);
    }
    verify_split_page(core, &saved)
}

fn reopen_hwp_table_geometry(core: &DocumentCore, address: TableAddress, inserted_title_row: Option<u16>) -> Result<EngineDocument, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    let output = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| EditFailed)?;
    if !output.content_loss().is_empty() {
        return Err(UnsupportedContent);
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| EditFailed)?;
    let model = saved.core.document();
    let [section] = model.sections.as_slice() else { return Err(UnsupportedContent); };
    let mut expected = copy_section_model(&core.document().sections[address.anchor.section]);
    let Control::Table(live) = &mut expected.paragraphs[address.anchor.paragraph].controls[address.control] else {
        return Err(EditFailed);
    };
    let reopened = body_table(&saved.core, address).ok_or(EditFailed)?;
    complete_hwp_table_header(live, reopened);
    if let Some(row) = inserted_title_row {
        for (expected, actual) in live.cells.iter_mut().zip(&reopened.cells).filter(|(cell, _)| cell.row == row) {
            let [before] = expected.paragraphs.as_mut_slice() else { return Err(UnsupportedContent) };
            let [after] = actual.paragraphs.as_slice() else { return Err(UnsupportedContent) };
            if !before.text.is_empty() || !after.text.is_empty() {
                return Err(UnsupportedContent);
            }
            // The HWP writer regenerates the paragraph's three list counts.
            // Only normalize those bytes in the new blank cell comparison.
            let counts = [after.char_shapes.len(), after.range_tags.len(), after.line_segs.len()];
            let header = before.raw_header_extra.get_mut(..6).ok_or(UnsupportedContent)?;
            let actual = after.raw_header_extra.get(..6).ok_or(UnsupportedContent)?;
            for ((chunk, saved), count) in header.chunks_exact_mut(2).zip(actual.chunks_exact(2)).zip(counts) {
                let count = u16::try_from(count).map_err(|_| UnsupportedContent)?.to_le_bytes();
                if saved != count { return Err(UnsupportedContent); }
                chunk.copy_from_slice(&count);
            }
        }
    }
    if section_model_digest(&expected) != section_model_digest(section)
        || !raw_section_can_rebuild(section, &copy_section_model(section))
        || document_resource_state(core.document()) != document_resource_state(model)
    {
        return Err(UnsupportedContent);
    }
    Ok(saved)
}

fn complete_hwp_table_header(comparison: &mut Table, reopened: &Table) {
    // The serializer can append four zero fields to the legacy short
    // header. This only adjusts the detached comparison model.
    if comparison.raw_ctrl_data.len() == 38 && reopened.raw_ctrl_data.len() == 42
        && reopened.raw_ctrl_data.starts_with(&comparison.raw_ctrl_data)
        && reopened.raw_ctrl_data[38..] == [0; 4]
    {
        comparison.raw_ctrl_data.resize(42, 0);
    }
}

fn verify_split_hwp(core: &DocumentCore, front: TableAddress, rear: TableAddress) -> Result<(), EditDocumentError> {
    use ::rhwp::parser::{record::Record, tags};

    let failed = EditDocumentError::EditFailed;
    let live = core.document();
    let output = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| failed)?;
    if !output.content_loss().is_empty() {
        return Err(failed);
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| failed)?;
    let model = saved.core.document();
    let [section] = model.sections.as_slice() else { return Err(failed) };
    let raw = section.raw_stream.as_deref().ok_or(failed)?;
    let records = Record::read_all(raw).map_err(|_| failed)?;
    if document_resource_state(model) != document_resource_state(live)
        || !raw_section_can_rebuild(section, &copy_section_model(section))
        || records.iter().filter(|record| record.tag_id == tags::HWPTAG_TABLE).count() != 2
        || saved.core.page_count() != 1
    {
        return Err(failed);
    }

    // Compare the full section model. The HWP writer completes only the known
    // short headers here and omits the new empty separator's transient line.
    // The comparison copy never changes the live model or the serialized file.
    let mut expected = copy_section_model(&live.sections[front.anchor.section]);
    for address in [front, rear] {
        let Control::Table(table) = &mut expected.paragraphs[address.anchor.paragraph].controls[address.control]
            else { return Err(failed) };
        let reopened = body_table(&saved.core, address).ok_or(failed)?;
        complete_hwp_table_header(table, reopened);
    }
    let separator = &mut expected.paragraphs[front.anchor.paragraph + 1];
    if separator.line_segs.len() != 1 || separator.raw_header_extra != [1, 0, 0, 0, 1, 0, 0, 0, 0, 0] {
        return Err(failed);
    }
    separator.line_segs.clear();
    separator.raw_header_extra[4] = 0;
    let host = &expected.paragraphs[rear.anchor.paragraph];
    if host.raw_header_extra != [1, 0, 0, 0, 1, 0, 0, 0, 0, 0] {
        return Err(failed);
    }
    for index in [front.anchor.paragraph + 1, rear.anchor.paragraph] {
        expected.paragraphs[index].raw_header_extra.resize(12, 0);
    }
    if ::rhwp::model::raw_provenance::section_model_digest(section)
        != ::rhwp::model::raw_provenance::section_model_digest(&expected)
    {
        return Err(failed);
    }

    verify_split_page(core, &saved)
}

fn verify_horizontal_split_hwpx(core: &DocumentCore, front: TableAddress, rear: TableAddress)
    -> Result<(), EditDocumentError>
{
    verify_hwpx_table_geometry(core, &[front, rear], None)
}

fn verify_hwpx_table_geometry(core: &DocumentCore, addresses: &[TableAddress], inserted_title_row: Option<u16>)
    -> Result<(), EditDocumentError>
{
    let failed = EditDocumentError::EditFailed;
    let output = core.export_hwpx_native_with_report().map_err(|_| failed)?;
    if !output.content_loss().is_empty() {
        return Err(failed);
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| failed)?;
    if saved.core.page_count() != 1 || document_resource_state(saved.core.document()) != document_resource_state(core.document()) {
        return Err(failed);
    }
    for &address in addresses {
        let live = body_table(core, address).ok_or(failed)?;
        let reopened = body_table(&saved.core, address).ok_or(failed)?;
        if (live.row_count, live.col_count, live.common.width, live.common.height)
            != (reopened.row_count, reopened.col_count, reopened.common.width, reopened.common.height)
            || table_metadata(live) != table_metadata(reopened)
            || live.cells.len() != reopened.cells.len()
        {
            return Err(failed);
        }
        for (expected, actual) in live.cells.iter().zip(&reopened.cells) {
            let mut expected = expected.clone();
            if inserted_title_row == Some(expected.row) {
                let [before] = expected.paragraphs.as_mut_slice() else { return Err(failed) };
                let [after] = actual.paragraphs.as_slice() else { return Err(failed) };
                if !before.text.is_empty() || !after.text.is_empty() || after.char_count_msb {
                    return Err(failed);
                }
                // HWPX has no serialized HWP list-termination bit.
                before.char_count_msb = false;
            }
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                if before.raw_header_extra.len() == 10 && after.raw_header_extra.len() == 10 {
                    // HWPX gives moved paragraphs new document-local XML IDs.
                    before.raw_header_extra[6..].copy_from_slice(&after.raw_header_extra[6..]);
                }
            }
            if record_digest(&expected) != record_digest(actual) {
                return Err(failed);
            }
        }
    }
    verify_split_page(core, &saved)
}

pub(super) fn verify_split_page(core: &DocumentCore, saved: &EngineDocument) -> Result<(), EditDocumentError> {
    let failed = EditDocumentError::EditFailed;
    let reopened = saved.project_page(0, true).map_err(|_| failed)?;
    let tree = core.build_page_render_tree(0).map_err(|_| failed)?;
    let mut projected = reopened.clone();
    projected.size = page_rect(tree.root.bbox);
    projected.text.clear();
    projected.tables.clear();
    projected.table_cells.clear();
    projected.merged_cells.clear();
    projected.cell_backgrounds.clear();
    projected.paragraph_backgrounds.clear();
    projected.paragraph_borders.clear();
    let mut picture_budget = 0;
    let size = projected.size;
    super::collect_preview(&tree.root, core, &mut projected, Some(size), true, &mut picture_budget);
    if projected != reopened {
        return Err(failed);
    }
    Ok(())
}

fn table_metadata(table: &Table) -> [u8; 32] {
    let mut metadata = table.clone();
    metadata.cells.clear();
    metadata.cell_grid.clear();
    metadata.row_count = 0;
    metadata.row_sizes.clear();
    metadata.common.height = 0;
    // The pinned CommonObjAttr header stores height as a little-endian DWORD.
    if let Some(height) = metadata.raw_ctrl_data.get_mut(16..20) {
        height.fill(0);
    }
    record_digest(&metadata)
}

fn complete_table_on_one_page(
    core: &DocumentCore,
    address: TableAddress,
    rows: u16,
    columns: u16,
) -> Result<bool, EditDocumentError> {
    Ok(simple_grid_page(core, address, rows, columns)?.is_some())
}

pub(super) fn simple_grid_page(
    core: &DocumentCore, address: TableAddress, rows: u16, columns: u16,
) -> Result<Option<u32>, EditDocumentError> {
    let coordinates: Vec<_> = (0..rows).flat_map(|row| (0..columns).map(move |col| (row, col))).collect();
    complete_grid_page(core, address, rows, columns, &coordinates)
}

pub(super) fn complete_grid_on_one_page(
    core: &DocumentCore, address: TableAddress, rows: u16, columns: u16, coordinates: &[(u16, u16)],
) -> Result<bool, EditDocumentError> {
    Ok(complete_grid_page(core, address, rows, columns, coordinates)?.is_some())
}

pub(super) fn complete_grid_page(
    core: &DocumentCore, address: TableAddress, rows: u16, columns: u16, coordinates: &[(u16, u16)],
) -> Result<Option<u32>, EditDocumentError> {
    let mut found = None;
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let mut fragment = None;
        let result = inspect_table_layout(&tree.root, address, page_rect(tree.root.bbox), rows, columns, coordinates, &mut fragment);
        match result.map(|()| fragment) {
            Ok(None) => (),
            Ok(Some(_)) if found.is_none() => found = Some(page),
            _ => return Ok(None),
        }
    }
    Ok(found)
}

/// A visible direct table must have all requested cells in one fragment and within its page/body clip.
pub(super) fn complete_table_fragment(
    root: &RenderNode, address: TableAddress, rows: u16, columns: u16,
) -> Result<Option<&RenderNode>, ()> {
    let mut found = None;
    let coordinates: Vec<_> = (0..rows).flat_map(|row| (0..columns).map(move |col| (row, col))).collect();
    inspect_table_layout(root, address, page_rect(root.bbox), rows, columns, &coordinates, &mut found)?;
    Ok(found)
}

pub(super) fn inspect_table_layout<'a>(
    node: &'a RenderNode, address: TableAddress, mut clip: Rect, rows: u16, columns: u16,
    coordinates: &[(u16, u16)],
    found: &mut Option<&'a RenderNode>,
) -> Result<(), ()> {
    if !node.visible || node.editor_only {
        return Ok(());
    }
    match &node.node_type {
        RenderNodeType::Table(table) => {
            if table.section_index == Some(address.anchor.section)
                && table.para_index == Some(address.anchor.paragraph)
                && table.control_index == Some(address.control) && table.cell_context.is_none()
            {
                let mut cells = node.children.iter().filter_map(|child| match &child.node_type {
                    RenderNodeType::TableCell(cell) => Some((cell, child)),
                    _ => None,
                });
                let complete = table.row_count == rows && table.col_count == columns
                    && contained(page_rect(node.bbox), clip)
                    && coordinates.iter().all(|&(row, col)| {
                        cells.next().is_some_and(|(cell, child)| {
                            cell.row == row && cell.col == col && !cell.page_fragment
                                && child.visible && !child.editor_only && contained(page_rect(child.bbox), clip)
                        })
                    }) && cells.next().is_none();
                if !complete || found.is_some() {
                    return Err(());
                }
                *found = Some(node);
            }
            return Ok(());
        }
        RenderNodeType::Body { clip_rect } => {
            let body = intersect_rects(clip, page_rect(node.bbox));
            let Some(bounds) = body.and_then(|body| {
                clip_rect.map_or(Some(body), |clip| intersect_rects(body, page_rect(clip)))
            }) else { return Ok(()) };
            clip = bounds;
        }
        RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage
        | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_) => return Ok(()),
        _ => {}
    }
    for child in &node.children {
        inspect_table_layout(child, address, clip, rows, columns, coordinates, found)?;
    }
    Ok(())
}

fn contained(inner: Rect, bounds: Rect) -> bool {
    // One HWPUNIT at 96 DPI, rounded up to 0.02 DIP.
    let tolerance = 0.02;
    inner.width > 0.0 && inner.height > 0.0
        && inner.x >= bounds.x - tolerance && inner.y >= bounds.y - tolerance
        && inner.x + inner.width <= bounds.x + bounds.width + tolerance
        && inner.y + inner.height <= bounds.y + bounds.height + tolerance
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellParagraph, DocumentFormat, FontSlant, FontWeight, NewDocument, PageRange, PageLength};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn create_table(document: &mut EngineDocument) -> TableAddress {
        document.core.create_table_native(0, 0, 0, 2, 2).unwrap();
        document.tables_in_paragraph(FIRST).unwrap()[0]
    }

    #[test]
    fn n008_horizontal_merge_round_trip() {
        let bytes = include_bytes!("../../../../apps/editor-native/tests/fixtures/a048-exact-split.hwpx");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for row in 0..=1 {
                let mut fixture = EngineDocument::open(bytes).unwrap();
                let address = fixture.tables_in_paragraph(FIRST).unwrap()[0];
                fixture.core.merge_table_cells_native(0, 0, address.control, row, 0, row, 1).unwrap();
                let mut document = EngineDocument::open(&fixture.encode(format).unwrap()).unwrap();
                let address = document.tables_in_paragraph(FIRST).unwrap()[0];
                let before = document.encode(format).unwrap();
                let resources = document_resource_state(document.core.document());
                let source = body_table(&document.core, address).unwrap().clone();
                let checkpoint = document.checkpoint().unwrap();
                let rear = document.split_table_at_row(address, 1)
                    .unwrap_or_else(|error| panic!("{format:?} merged row {row}: {error:?}"));
                let layout = document.layout(PageRange(0..1)).unwrap();
                let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), layout);
                assert!(document_resource_state(reopened.core.document()) == resources);
                let table = body_table(&reopened.core, if row == 0 { address } else { rear }).unwrap();
                let cell = &table.cells[0];
                let expected = source.cells.iter().find(|cell| cell.col_span == 2).unwrap();
                assert_eq!((cell.row, cell.col, cell.row_span, cell.col_span), (0, 0, 1, 2));
                assert_eq!((cell.width, cell.height), (expected.width, expected.height));
                assert_eq!(cell.paragraphs.iter().map(|p| &p.text).collect::<Vec<_>>(),
                    expected.paragraphs.iter().map(|p| &p.text).collect::<Vec<_>>());
                assert!(reopened.check_table_join(address, rear).is_err());
                document.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(document.encode(format).unwrap(), before);
            }
        }
    }

    fn probe_hwp_join_boundary(bytes: &[u8], front: TableAddress, rear: TableAddress) {
        use ::rhwp::model::{paragraph::{ColumnBreakType, Paragraph}, shape::{Caption, CaptionDirection}};
        use ::rhwp::parser::{record::Record, tags};

        let format = DocumentFormat::Hwp;
        let caption = "뒤 표 캡션";
        for case in ["plain", "rear caption", "different widths", "page break", "merged", "protected"] {
            let mut source = EngineDocument::open(bytes).unwrap();
            if case != "plain" {
                let section = &mut source.core.document_mut().sections[0];
                section.raw_stream = None;
                let host = &mut section.paragraphs[rear.anchor.paragraph];
                let Control::Table(table) = &mut host.controls[rear.control] else { panic!() };
                match case {
                    "rear caption" => {
                        let mut paragraph = Paragraph::new_empty();
                        paragraph.text = caption.into();
                        paragraph.char_count = caption.encode_utf16().count() as u32 + 1;
                        table.caption = Some(Caption {
                            direction: CaptionDirection::Bottom, width: table.common.width,
                            max_width: table.common.width, paragraphs: vec![paragraph],
                            ..Caption::default()
                        });
                    }
                    "different widths" => {
                        table.cells[0].width -= 600;
                        table.cells[1].width += 600;
                    }
                    "page break" => host.column_type = ColumnBreakType::Page,
                    "merged" => table.merge_cells(0, 0, 0, 1).unwrap(),
                    "protected" => table.cells[0].set_cell_protect(true),
                    _ => unreachable!(),
                }
            }
            let input = source.encode(format).unwrap();
            let mut pair = EngineDocument::open(&input).unwrap();
            let raw_section = &pair.core.document().sections[0];
            let rebuilt = ::rhwp::serializer::body_text::serialize_section(&copy_section_model(raw_section));
            let original = raw_section.raw_stream.as_deref().unwrap();
            let original_records = Record::read_all(original).unwrap();
            let rebuilt_records = Record::read_all(&rebuilt).unwrap();
            let first_difference = original_records.iter().zip(&rebuilt_records).position(|(left, right)| {
                left.tag_id != right.tag_id || left.level != right.level || left.data != right.data
            });
            println!("{case}: raw body equal={} bytes={}/{} records={}/{} first difference={first_difference:?}",
                original == rebuilt, original.len(), rebuilt.len(), original_records.len(), rebuilt_records.len());
            if let Some(index) = first_difference {
                let (left, right) = (&original_records[index], &rebuilt_records[index]);
                println!("{case}: first changed record tag={}/{} level={}/{} data={:02x?}/{:02x?}",
                    left.tag_id, right.tag_id, left.level, right.level, left.data, right.data);
            }
            let before = pair.encode(format).unwrap();
            let pages = if case == "page break" { 2 } else { 1 };
            let layout = pair.layout(PageRange(0..pages)).unwrap();
            assert_eq!(layout.total_pages, pages, "{case}");
            let left = body_table(&pair.core, front).unwrap().clone();
            let right = body_table(&pair.core, rear).unwrap().clone();
            if case == "rear caption" {
                assert_eq!(right.caption.as_ref().unwrap().paragraphs[0].text, caption);
            }
            if case != "merged" {
                assert_eq!(left.get_column_widths() != right.get_column_widths(), case == "different widths");
            }
            let guard = pair.check_table_join(front, rear);
            let mut guarded = EngineDocument::open(&input).unwrap();
            let undo = guarded.checkpoint().unwrap();
            let apply = guarded.join_table_with_next(front, rear);
            println!("{case}: HWP public guard={guard:?} apply={apply:?}");
            if case == "plain" {
                assert!(guard.is_ok());
                assert_eq!(apply, Ok(()));
                guarded.restore_checkpoint(&undo).unwrap();
                assert_eq!(guarded.encode(format).unwrap(), before);
            } else {
                assert_eq!(guard, Err(EditDocumentError::UnsupportedContent));
                assert_eq!(apply, Err(EditDocumentError::UnsupportedContent));
                assert_eq!(guarded.encode(format).unwrap(), before);
            }
            assert_eq!(pair.layout(PageRange(0..pages)).unwrap(), layout);
            assert_eq!(pair.encode(format).unwrap(), before);

            if matches!(case, "merged" | "protected") { continue; }
            let native = pair.core.merge_table_with_next_native(0, front.anchor.paragraph, front.control);
            if case == "rear caption" {
                assert!(native.is_err());
                assert_eq!(pair.encode(format).unwrap(), before);
                println!("{case}: native engine refused before writing");
                continue;
            }
            native.unwrap();
            let saved = EngineDocument::open(&pair.encode(format).unwrap()).unwrap();
            let section = &saved.core.document().sections[0];
            let records = Record::read_all(section.raw_stream.as_deref().unwrap()).unwrap();
            assert_eq!(records.iter().filter(|record| record.tag_id == tags::HWPTAG_TABLE).count(), 1);
            let joined = body_table(&saved.core, front).unwrap();
            assert_eq!((joined.row_count, joined.col_count, joined.common.instance_id),
                (2, 2, left.common.instance_id));
            assert_eq!(section.paragraphs.last().unwrap().text, "인접 본문");
            let mut expected = left.cells;
            expected.extend(right.cells.into_iter().map(|mut cell| { cell.row = 1; cell }));
            assert_eq!(joined.cells.len(), expected.len());
            for (actual, old) in joined.cells.iter().zip(&expected) {
                assert_eq!((actual.row, actual.col, actual.width, actual.height),
                    (old.row, old.col, old.width, old.height), "{case}");
                assert_eq!(actual.paragraphs[0].text, old.paragraphs[0].text, "{case}");
                assert_eq!(record_digest(actual), record_digest(old), "{case}");
            }
            let saved_layout = saved.layout(PageRange(0..1)).unwrap();
            assert_eq!(saved_layout.total_pages, 1, "{case}");
            assert_eq!(saved_layout.pages[0].tables.len(), 1, "{case}");
            println!("{case}: native HWP reopen total pages {pages} -> 1, four cell models retained");
        }
    }

    #[test]
    fn a048_split_and_a049_compatible_join_round_trip() {
        let mut fixture = EngineDocument::create(NewDocument::default()).unwrap();
        let address = create_table(&mut fixture);
        for (cell, text) in ["앞🙂", "상단", "뒤🦀", "하단"].into_iter().enumerate() {
            fixture.core.insert_text_in_cell_native(0, 0, address.control, cell, 0, 0, text).unwrap();
        }

        {
            let section = &mut fixture.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
            table.common.height = table.get_raw_row_heights().iter().sum();
            if let Some(height) = table.raw_ctrl_data.get_mut(16..20) {
                height.copy_from_slice(&table.common.height.to_le_bytes());
            }
        }
        let end = fixture.core.document().sections[0].paragraphs.len() - 1;
        fixture.core.insert_text_native(0, end, 0, "인접 본문").unwrap();

        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let mut document = EngineDocument::open(&fixture.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let original = document.encode(format).unwrap();
            let source = body_table(&document.core, address).unwrap().clone();
            let undo = document.checkpoint().unwrap();
            assert!(document.core.split_table_native(0, 0, address.control, 0).is_err());
            for row in [0, 2] {
                assert_eq!(document.split_table_at_row(address, row), Err(EditDocumentError::InvalidRange));
            }
            assert_eq!(document.encode(format).unwrap(), original);
            assert_eq!(document.split_table_at_row(address, 1).unwrap_or_else(|error| panic!("{format:?}: {error:?}")).anchor.paragraph, 2);
            let live_layout = document.layout(PageRange(0..1)).unwrap();
            let edited = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&edited).unwrap();
            if format == DocumentFormat::Hwp {
                assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), live_layout);
            }
            let gap = body_paragraph(&reopened.core, BodyParagraph { section: 0, paragraph: 1 }).unwrap();
            assert!(gap.text.is_empty() && gap.controls.is_empty());
            let mut ids = Vec::new();
            for (row, paragraph) in [0, 2].into_iter().enumerate() {
                let address = reopened.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).unwrap()[0];
                let table = body_table(&reopened.core, address).unwrap();
                assert_eq!((table.row_count, table.col_count), (1, 2));
                assert_eq!(table.common.width, source.common.width);
                assert_eq!(table.common.height, source.get_raw_row_heights()[row]);
                ids.push(table.common.instance_id);
                for (column, cell) in table.cells.iter().enumerate() {
                    let mut original_cell = source.cells[row * 2 + column].clone();
                    original_cell.row = 0;
                    assert_eq!((cell.width, cell.height), (original_cell.width, original_cell.height));
                    assert_eq!((cell.row, cell.col, cell.row_span, cell.col_span), (0, column as u16, 1, 1));
                    assert_eq!(cell.paragraphs[0].text, original_cell.paragraphs[0].text);
                    if format == DocumentFormat::Hwpx && row == 1 {
                        let old = &mut original_cell.paragraphs[0].raw_header_extra;
                        let saved = &cell.paragraphs[0].raw_header_extra;
                        assert_eq!(old.get(..6), saved.get(..6));
                        assert_eq!((old.len(), saved.len()), (10, 10));
                        println!("HWPX rear cell {column}: paragraph id bytes {:?} -> {:?}", &old[6..], &saved[6..]);
                        old[6..].copy_from_slice(&saved[6..]);
                    }
                    assert_eq!(record_digest(cell), record_digest(&original_cell));
                }
            }
            assert_eq!(ids[0], source.common.instance_id);
            assert_ne!(ids[1], ids[0]);
            let paragraphs = &reopened.core.document().sections[0].paragraphs;
            assert_eq!(paragraphs.last().unwrap().text, "인접 본문");
            let layout = reopened.layout(PageRange(0..1)).unwrap();
            assert_eq!(layout.total_pages, 1);
            let page = &layout.pages[0];
            assert_eq!(page.tables.len(), 2);
            assert!(page.tables[0].y + page.tables[0].height <= page.tables[1].y);
            let mut pair = EngineDocument::open(&edited).unwrap();
            let front = pair.tables_in_paragraph(FIRST).unwrap()[0];
            let rear = pair.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 2 }).unwrap()[0];
            let split_bytes = pair.encode(format).unwrap();
            if format == DocumentFormat::Hwpx {
                let mut occupied = EngineDocument::open(&edited).unwrap();
                occupied.core.insert_text_native(0, 1, 0, "구분 내용").unwrap();
                let occupied_bytes = occupied.encode(format).unwrap();
                assert_eq!(occupied.join_table_with_next(front, rear), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(occupied.encode(format).unwrap(), occupied_bytes);
                let pair_undo = pair.checkpoint().unwrap();
                assert_eq!(pair.join_table_with_next(front, front), Err(EditDocumentError::InvalidRange));
                assert_eq!(pair.encode(format).unwrap(), split_bytes);
                pair.join_table_with_next(front, rear).unwrap();
                let joined = pair.encode(format).unwrap();
                let reopened = EngineDocument::open(&joined).unwrap();
                let table = body_table(&reopened.core, front).unwrap();
                assert_eq!((table.row_count, table.col_count, table.common.height), (2, 2, source.common.height));
                assert_eq!(table.cells[2].paragraphs[0].text, "뒤🦀");
                assert_eq!(reopened.core.document().sections[0].paragraphs.last().unwrap().text, "인접 본문");
                assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages[0].tables.len(), 1);
                pair.restore_checkpoint(&pair_undo).unwrap();
                assert_eq!(pair.encode(format).unwrap(), split_bytes);
            } else {
                probe_hwp_join_boundary(&split_bytes, front, rear);
            }
            let redo = document.checkpoint().unwrap();
            document.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
            document.restore_checkpoint(&redo).unwrap();
            assert_eq!(document.encode(format).unwrap(), edited);
        }
    }

    #[test]
    fn a048_split_refuses_caption_spans_and_page_boundary() {
        use ::rhwp::model::{paragraph::{ColumnBreakType, Paragraph}, shape::{Caption, CaptionDirection}};
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for case in ["caption", "vertical span", "page break"] {
                let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
                let address = create_table(&mut sample);
                let trailing = sample.core.document().sections[0].paragraphs.len() - 1;
                sample.core.insert_text_native(0, trailing, 0, "뒤 본문").unwrap();
                if case == "vertical span" {
                    sample.core.merge_table_cells_native(0, 0, address.control, 0, 0, 1, 0).unwrap();
                }
                let section = &mut sample.core.document_mut().sections[0];
                if case == "page break" {
                    section.paragraphs[trailing].column_type = ColumnBreakType::Page;
                }
                let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
                table.common.height = table.get_raw_row_heights().iter().sum();
                if let Some(height) = table.raw_ctrl_data.get_mut(16..20) {
                    height.copy_from_slice(&table.common.height.to_le_bytes());
                }
                if case == "caption" {
                    let mut paragraph = Paragraph::new_empty();
                    paragraph.text = "캡션".into();
                    paragraph.char_count = 3;
                    table.caption = Some(Caption {
                        direction: CaptionDirection::Bottom, width: table.common.width,
                        max_width: table.common.width, paragraphs: vec![paragraph],
                        ..Caption::default()
                    });
                }
                let bytes = sample.encode(format).unwrap();
                let mut opened = EngineDocument::open(&bytes).unwrap();
                let before = opened.encode(format).unwrap();
                let pages = if case == "page break" { 2 } else { 1 };
                let layout = opened.layout(PageRange(0..pages)).unwrap();
                assert_eq!(layout.total_pages, pages);
                if pages == 2 {
                    assert_eq!(layout.pages[0].tables.len(), 1);
                    assert!(layout.pages[1].text.iter().any(|run| run.text == "뒤 본문"));
                }
                let table = body_table(&opened.core, address).unwrap();
                assert_eq!(table.caption.as_ref().map(|caption| caption.paragraphs[0].text.as_str()),
                    (case == "caption").then_some("캡션"));
                assert_eq!(table.cells.iter().any(|cell| cell.row_span == 2), case == "vertical span");
                assert_eq!(opened.split_table_at_row(address, 1), Err(EditDocumentError::UnsupportedContent),
                    "{format:?} {case}");
                assert_eq!(opened.encode(format).unwrap(), before);
                assert_eq!(opened.layout(PageRange(0..pages)).unwrap(), layout);
            }
        }
    }

    #[test]
    fn exact_vertical_delete_preserves_heights_and_checkpoints() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            check_exact_vertical_delete(format);
        }
    }

    fn vertical_fixture() -> EngineDocument {
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        let address = create_table(&mut sample);
        sample.core.merge_table_cells_native(0, 0, address.control, 0, 0, 1, 0).unwrap();
        for (cell, text) in ["병합🙂", "위🦀", "아래🗑"].into_iter().enumerate() {
            sample.core.insert_text_in_cell_native(0, 0, address.control, cell, 0, 0, text).unwrap();
        }
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        table.common.height = 4800;
        if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
            bytes.copy_from_slice(&4800_u32.to_le_bytes());
        }
        for cell in &mut table.cells {
            cell.height = if cell.row_span == 2 { 4800 } else if cell.row == 0 { 2000 } else { 2800 };
        }
        sample
    }

    fn check_exact_vertical_delete(format: DocumentFormat) {
        let sample = vertical_fixture();
        let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        let before = body_table(&document.core, address).unwrap().clone();
        println!("before: height={} rows={:?} cells={:?}", before.common.height, before.get_raw_row_heights(),
            before.cells.iter().map(|c| (c.row,c.col,c.row_span,c.height)).collect::<Vec<_>>());
        assert_eq!(before.get_raw_row_heights(), [2000, 2800]);
        assert_eq!(before.common.height, 4800);
        let original = document.encode(format).unwrap();
        if format == DocumentFormat::Hwp {
            let section = &mut document.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
            table.common.vertical_offset = 1;
            let displaced = document.encode(format).unwrap();
            assert_eq!(document.delete_table_strip(address, 1, true), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), displaced);
            document = EngineDocument::open(&original).unwrap();
        }
        let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.delete_table_strip(address, 0, true), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), original);
        assert!(document.can_delete_table_strip(address, 1, true));
        assert_eq!(document.delete_table_strip(address, 1, true), Ok((1, 2)));
        let bytes = document.encode(format).unwrap();
        let reopened = EngineDocument::open(&bytes).unwrap();
        let reopened_address = reopened.tables_in_paragraph(FIRST).unwrap()[0];
        let table = body_table(&reopened.core, reopened_address).unwrap();
        println!("after: height={} rows={:?} cells={:?}", table.common.height, table.get_raw_row_heights(),
            table.cells.iter().map(|c| (c.row,c.col,c.row_span,c.height)).collect::<Vec<_>>());
        assert_eq!(table.common.height, 2000);
        assert_eq!(table.get_raw_row_heights(), [2000]);
        assert!(table.cells.iter().all(|c| c.row_span == 1 && c.height == 2000));
        let edited_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        let saved_page = reopened.layout(PageRange(0..1)).unwrap().pages.remove(0);
        assert_eq!(saved_page, edited_page);
        let (original_bounds, saved_bounds) = (before_page.tables[0], saved_page.tables[0]);
        println!("{format:?}: original frame {original_bounds:?}, saved frame {saved_bounds:?}");
        assert_eq!((original_bounds.x, original_bounds.y, original_bounds.width),
                   (saved_bounds.x, saved_bounds.y, saved_bounds.width));
        assert!((original_bounds.height - 64.0).abs() < 0.02);
        assert!((saved_bounds.height - 2000.0 * 96.0 / 7200.0).abs() < 0.02);
        assert_eq!(saved_page.table_cells.len(), 2);
        for (column, expected) in ["병합🙂", "위🦀"].into_iter().enumerate() {
            let owner = CellParagraph { table: reopened_address, row: 0, column: column as u16, paragraph: 0 };
            assert_eq!(reopened.cell_paragraph_text(owner).unwrap(), expected);
        }
        let redo = document.checkpoint().unwrap();
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
        document.restore_checkpoint(&redo).unwrap();
        assert_eq!(document.encode(format).unwrap(), bytes);
    }

    #[test]
    fn exact_vertical_insert_round_trips_both_formats_and_restores_one_checkpoint() {
        let sample = vertical_fixture();
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let initial = document.encode(format).unwrap();
            let before = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
            let undo = document.checkpoint().unwrap();
            for edge in [0, 2] {
                assert_eq!(document.insert_table_row(address, edge), Err(TableStructureError::UnsupportedContent));
            }
            assert_eq!(document.encode(format).unwrap(), initial);
            let applied = document.insert_table_row(address, 1).unwrap();
            assert_eq!((applied.inserted_row, applied.rows, applied.columns), (1, 3, 2));
            let bytes = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&bytes).unwrap();
            let table = body_table(&reopened.core, address).unwrap();
            assert_eq!(table.common.height, 7600);
            assert_eq!(table.cells[0].row_span, 3);
            assert_eq!(table.cells[0].height, 7600);
            assert_eq!(table.get_raw_row_heights(), [2000, 2800, 2800]);
            assert_eq!(table.cells[0].paragraphs[0].text, "병합🙂");
            for (row, column, expected) in [(0, 1, "위🦀"), (1, 1, ""), (2, 1, "아래🗑")] {
                assert_eq!(reopened.cell_paragraph_text(CellParagraph {
                    table: address, row, column, paragraph: 0,
                }).unwrap(), expected);
            }
            let saved = reopened.layout(PageRange(0..1)).unwrap().pages.remove(0);
            assert_eq!(saved, document.layout(PageRange(0..1)).unwrap().pages.remove(0));
            let (before, after) = (before.tables[0], saved.tables[0]);
            assert_eq!((before.x, before.y, before.width), (after.x, after.y, after.width));
            assert!((after.height - 7600.0 * 96.0 / 7200.0).abs() < 0.02);
            let mut reverse = reopened;
            let reverse_undo = reverse.checkpoint().unwrap();
            let reverse_bytes = reverse.encode(format).unwrap();
            assert!(!reverse.can_delete_table_strip(address, 0, true));
            assert!(!reverse.can_delete_table_strip(address, 2, true));
            for case in ["protected", "occupied", "hidden-break", "wrong-height"] {
                let mut refused = EngineDocument::open(&reverse_bytes).unwrap();
                let section = &mut refused.core.document_mut().sections[0];
                let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
                match case {
                    "protected" => table.cells[3].set_cell_protect(true),
                    "occupied" => table.cells[2].paragraphs[0].text = "유지".into(),
                    "hidden-break" => table.cells[2].paragraphs[0].column_type =
                        ::rhwp::model::paragraph::ColumnBreakType::Page,
                    "wrong-height" => table.cells[2].height += 1,
                    _ => unreachable!(),
                }
                let table = body_table(&refused.core, address).unwrap();
                assert!(refused.exact_vertical_reverse_heights(address, 1, table).is_none(), "{format:?}/{case}");
                let before = refused.encode(format).unwrap();
                assert_eq!(refused.delete_table_strip(address, 1, true), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(refused.encode(format).unwrap(), before, "{format:?}/{case}");
            }
            assert!(reverse.can_delete_table_strip(address, 1, true), "{format:?}");
            assert_eq!(reverse.delete_empty_table_row(address, 1), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(reverse.delete_table_strip(address, 1, true), Ok((2, 2)), "{format:?}");
            let restored_bytes = reverse.encode(format).unwrap();
            let restored = EngineDocument::open(&restored_bytes).unwrap();
            let restored_table = body_table(&restored.core, address).unwrap();
            assert_eq!(restored_table.get_raw_row_heights(), [2000, 2800]);
            assert_eq!(restored_table.cells[0].row_span, 2);
            assert_eq!(restored_table.cells[0].height, 4800);
            assert_eq!(restored_table.cells[0].paragraphs[0].text, "병합🙂");
            let lower = CellParagraph { table: address, row: 1, column: 1, paragraph: 0 };
            assert_eq!(restored.cell_paragraph_text(lower).unwrap(), "아래🗑");
            assert_eq!(restored.layout(PageRange(0..1)).unwrap().pages,
                reverse.layout(PageRange(0..1)).unwrap().pages);
            let reverse_redo = reverse.checkpoint().unwrap();
            reverse.restore_checkpoint(&reverse_undo).unwrap();
            assert_eq!(reverse.encode(format).unwrap(), reverse_bytes);
            reverse.restore_checkpoint(&reverse_redo).unwrap();
            assert_eq!(reverse.encode(format).unwrap(), restored_bytes);
            println!("{format:?}: reverse restored rows [2000, 2800], merged height 4800");
            assert_eq!(document.insert_table_row(address, 1), Err(TableStructureError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), bytes);
            let redo = document.checkpoint().unwrap();
            document.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), initial);
            document.restore_checkpoint(&redo).unwrap();
            assert_eq!(document.encode(format).unwrap(), bytes);

        }
    }

    #[test]
    fn exact_vertical_insert_hwp_rejects_protection_and_unproven_rendered_height() {
        for protected in [false, true] {
            let mut sample = vertical_fixture();
            let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
            if protected {
                sample.core.set_cell_properties_native(0, 0, address.control, 2, r#"{"cellProtect":true}"#).unwrap();
            } else {
                sample.core.insert_text_in_cell_native(0, 0, address.control, 2, 0, 0, &"가나다라마바사 ".repeat(29)).unwrap();
            }
            let format = DocumentFormat::Hwp;
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            if !protected {
                let table = body_table(&document.core, address).unwrap();
                assert_eq!(table.get_raw_row_heights(), [2000, 2800]);
                assert!(exact_vertical_frame(&document.core, address, &[2000, 2800]).is_err());
            }
            let before = document.encode(format).unwrap();
            assert_eq!(document.insert_table_row(address, 1), Err(TableStructureError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn exact_vertical_insert_rejects_nested_controls_and_oversized_tables() {
        for oversized in [false, true] {
            let mut sample = vertical_fixture();
            let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
            let section = &mut sample.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
            if oversized {
                table.cells[2].height = i32::MAX as u32 / 2;
                table.cells[0].height = table.cells[1].height + table.cells[2].height;
                table.common.height = table.cells[0].height;
            } else {
                let nested = table.clone();
                table.cells[2].paragraphs[0].controls.push(Control::Table(nested));
            }
            let format = DocumentFormat::Hwpx;
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let original = document.encode(format).unwrap();
            assert_eq!(document.insert_table_row(address, 1), Err(TableStructureError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    /// G098: a row inserted inside the verified vertical merge and its reverse deletion cross the
    /// merge, whose height follows the independent rows. The expectation is read from the unmerged
    /// column, never from the merged cell. Both formats reopen with one undo and redo.
    #[test]
    fn g098_crossing_row_edits_follow_the_independent_row_heights_in_both_formats() {
        let sample = vertical_fixture();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let original = document.encode(format).unwrap();
            let before = document.layout(PageRange(0..1)).unwrap();
            assert_eq!(before.total_pages, 1);
            let check = |document: &EngineDocument, rows: u16, texts: &[&str]| {
                let table = body_table(&document.core, address).unwrap();
                let right: Vec<u32> = (0..rows).map(|row| table.cells[table.cell_index_at(row, 1).unwrap()].height).collect();
                // The bottom covered position of the merge resolves to its owner at the top left.
                let merged = &table.cells[table.cell_index_at(rows - 1, 0).unwrap()];
                assert_eq!((merged.row, merged.col, merged.row_span, merged.col_span), (0, 0, rows, 1), "{format:?}");
                assert_eq!(merged.height, right.iter().sum::<u32>(), "{format:?}: merged height");
                assert_eq!(table.common.height, merged.height, "{format:?}: table height");
                assert_eq!(table.get_raw_row_heights(), right, "{format:?}: row heights");
                assert_eq!(merged.paragraphs[0].text, "병합🙂", "{format:?}");
                for (row, expected) in texts.iter().enumerate() {
                    let cell = CellParagraph { table: address, row: row as u16, column: 1, paragraph: 0 };
                    assert_eq!(document.cell_paragraph_text(cell).unwrap(), *expected, "{format:?} row {row}");
                }
                let layout = document.layout(PageRange(0..1)).unwrap();
                assert_eq!(layout.total_pages, 1, "{format:?}: the table stays on one page");
                let (old, new) = (before.pages[0].tables[0], layout.pages[0].tables[0]);
                assert_eq!((old.x, old.y, old.width), (new.x, new.y, new.width), "{format:?}: frame origin and width");
                assert!((new.height - f64::from(table.common.height) * 96.0 / 7200.0).abs() < 0.02, "{format:?}");
            };
            let undo = document.checkpoint().unwrap();
            let applied = document.insert_table_row(address, 1)
                .unwrap_or_else(|error| panic!("{format:?}: insert inside the merge: {error:?}"));
            assert_eq!((applied.inserted_row, applied.rows, applied.columns), (1, 3, 2), "{format:?}");
            let inserted = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&inserted).unwrap();
            check(&reopened, 3, &["위🦀", "", "아래🗑"]);
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages, document.layout(PageRange(0..1)).unwrap().pages);

            // The reverse deletion shrinks the merge by the deleted row.
            let mut reverse = reopened;
            assert_eq!(reverse.delete_table_strip(address, 1, true), Ok((2, 2)), "{format:?}");
            let restored = EngineDocument::open(&reverse.encode(format).unwrap()).unwrap();
            check(&restored, 2, &["위🦀", "아래🗑"]);
            assert_eq!(body_table(&restored.core, address).unwrap().get_raw_row_heights(), [2000, 2800]);

            let redo = document.checkpoint().unwrap();
            document.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), original, "{format:?}: undo");
            document.restore_checkpoint(&redo).unwrap();
            assert_eq!(document.encode(format).unwrap(), inserted, "{format:?}: redo");
        }
    }

    /// G098: an unknown height is never guessed. When the stored merge differs from the rows it
    /// spans, the crossing insertion and the reverse deletion are both refused and nothing changes.
    #[test]
    fn g098_unknown_merged_height_is_refused_and_keeps_the_source_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut sample = vertical_fixture();
            let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
            {
                let section = &mut sample.core.document_mut().sections[0];
                let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
                table.cells.iter_mut().find(|cell| cell.row_span == 2).unwrap().height += 1;
            }
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let table = body_table(&document.core, address).unwrap();
            let merged = table.cells.iter().find(|cell| cell.row_span == 2).unwrap().height;
            assert_ne!(merged, table.get_raw_row_heights().iter().sum::<u32>(), "{format:?}: the merge is not the row sum");
            let before = document.encode(format).unwrap();
            let layout = document.layout(PageRange(0..1)).unwrap();
            assert!(document.insert_table_row(address, 1).is_err(), "{format:?}: insertion");
            assert!(document.delete_table_strip(address, 1, true).is_err(), "{format:?}: deletion");
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
            assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout, "{format:?}");
        }
    }

    /// G098: real stored rows (2000 and 2800, with the merge equal to their sum) under a frame
    /// 100 units taller do not say which row the renderer stretches. The drawn rows are not
    /// settled into the stored rows, and neither the crossing row edit nor the merged grid
    /// edit changes the file. A table the editor creates keeps exactly one 1000-unit line a row
    /// in its frame, also after its rows are resized, and still settles.
    #[test]
    fn g098_taller_frame_over_real_rows_is_not_settled_and_keeps_the_source_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut sample = vertical_fixture();
            let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
            {
                let section = &mut sample.core.document_mut().sections[0];
                let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
                table.common.height = 4900;
                if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
                    bytes.copy_from_slice(&4900_u32.to_le_bytes());
                }
            }
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let table = body_table(&document.core, address).unwrap();
            assert_eq!((table.common.height, table.get_raw_row_heights()), (4900, vec![2000, 2800]), "{format:?}");
            assert!(span_grid::settled_rows(&document.core, address).is_none(), "{format:?}: not settled");
            let before = document.encode(format).unwrap();
            let layout = document.layout(PageRange(0..1)).unwrap();
            assert!(document.insert_table_row(address, 1).is_err(), "{format:?}: crossing insertion");
            assert!(document.edit_span_grid(address, crate::SpanGridEdit::InsertRow { index: 1 }).is_err(),
                "{format:?}: merged grid insertion");
            assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
            assert_eq!(document.layout(PageRange(0..1)).unwrap(), layout, "{format:?}");

            // New merged tables settle, as made and with their rows resized by the editor first.
            for resized in [false, true] {
                let mut created = EngineDocument::create(NewDocument::default()).unwrap();
                let fresh = create_table(&mut created);
                if resized {
                    for (row, height) in [(0, 2400), (1, 2600)] {
                        let (width, _) = created.table_cell_size(fresh, (row, 0)).unwrap();
                        created.set_table_cell_size(fresh, (row, 0), (width, PageLength(height))).unwrap();
                    }
                }
                created.core.merge_table_cells_native(0, 0, fresh.control, 0, 0, 1, 0).unwrap();
                let reopened = EngineDocument::open(&created.encode(format).unwrap()).unwrap();
                let fresh = reopened.tables_in_paragraph(FIRST).unwrap()[0];
                assert!(span_grid::settled_rows(&reopened.core, fresh).is_some(),
                    "{format:?}: a new table settles (rows resized: {resized})");
            }
        }
    }

    #[test]
    fn row_insertion_preserves_direct_styles_and_native_preferred_sizes_after_each_file_reopen() {
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        let table = create_table(&mut sample);
        sample.core.insert_text_in_cell_native(0, 0, table.control, 2, 0, 0, "서식🙂").unwrap();
        sample.core.apply_char_format_in_cell_native(0, 0, table.control, 2, 0, 0, 3,
            r#"{"bold":true,"italic":true,"fontSize":1500}"#).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let table = document.tables_in_paragraph(FIRST).unwrap()[0];
            let original = body_table(&document.core, table).unwrap();
            let expected_height = original.common.height + original.common.height / 2;
            let expected_width = original.common.width;
            let prior_cell = &original.cells[2];
            let (cell_width, cell_height) = (prior_cell.width, prior_cell.height);
            let affected = document.insert_table_row(table, 1).unwrap();
            assert_eq!(affected.rows, 3);

            let document = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let table = document.tables_in_paragraph(FIRST).unwrap()[0];
            let model = body_table(&document.core, table).unwrap();
            assert_eq!(model.common.width, expected_width);
            assert_eq!(model.common.height, expected_height);
            for index in [2, 4] {
                assert_eq!((model.cells[index].width, model.cells[index].height), (cell_width, cell_height));
            }
            let address = CellParagraph { table, row: 2, column: 0, paragraph: 0 };
            assert_eq!(document.cell_paragraph_text(address).unwrap(), "서식🙂");
            let layout = document.layout(PageRange(0..1)).unwrap();
            let styles: Vec<_> = layout.pages[0].text.iter().filter(|run| {
                run.text.chars().any(|ch| "서식🙂".contains(ch))
            }).collect();
            assert_eq!(styles.iter().map(|run| run.text.as_str()).collect::<String>(), "서식🙂");
            assert!(styles.iter().all(|run| run.font_weight == FontWeight::Bold
                && run.font_slant == FontSlant::Italic && run.font_size == 20.0));
        }
    }

    #[test]
    fn overflowing_row_rolls_back_after_native_insertion() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let mut setup = document.section_page_setup(0).unwrap();
        setup.margins.bottom = PageLength(setup.paper_height.0 - setup.margins.top.0
            - setup.margins.header.0 - setup.margins.footer.0 - 3_400);
        document.set_section_page_setup(0, setup).unwrap();
        let table = create_table(&mut document);
        assert!(complete_table_on_one_page(&document.core, table, 2, 2).unwrap());
        let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
        let before = formats.map(|format| document.encode(format).unwrap());
        assert_eq!(document.insert_table_row(table, 1), Err(TableStructureError::UpdateFailed));
        assert!(complete_table_on_one_page(&document.core, table, 2, 2).unwrap());
        assert_eq!(formats.map(|format| document.encode(format).unwrap()), before);
    }

    #[test]
    fn span_row_boundary_rejection_preserves_both_encodings() {
        for (last_row, last_col) in [(0, 1), (1, 0)] {
            let mut model = EngineDocument::create(NewDocument::default()).unwrap();
            let address = create_table(&mut model);
            model.core.merge_table_cells_native(0, 0, address.control, 0, 0, last_row, last_col).unwrap();
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut document = EngineDocument::open(&model.encode(format).unwrap()).unwrap();
                let address = document.tables_in_paragraph(FIRST).unwrap()[0];
                let before = document.encode(format).unwrap();
                let table = body_table(&document.core, address).unwrap();
                let independent: Vec<_> = (0..2).map(|row| table.cells.iter()
                    .find(|cell| cell.row == row && cell.row_span == 1).unwrap().height).collect();
                assert!(independent.iter().all(|height| *height > 0));
                assert!(!document.can_delete_table_strip(address, 1, true));
                assert_eq!(document.delete_table_strip(address, 1, true), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(document.insert_table_row(address, 1), Err(TableStructureError::UnsupportedContent));
                let missing = TableAddress { control: usize::MAX, ..address };
                assert_eq!(document.delete_table_strip(missing, 1, true), Err(EditDocumentError::InvalidRange));
                assert_eq!(document.encode(format).unwrap(), before);
            }
        }
    }

    #[test]
    fn trailing_title_delete_keeps_distinct_heights_and_rejects_protection() {
        let heights = [2600, 2700, 2800, 2900, 3000];
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.create_table_native(0, 0, 0, 5, 2).unwrap();
        let address = seed.tables_in_paragraph(FIRST).unwrap()[0];
        let section = &mut seed.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        table.repeat_header = true;
        table.page_break = TablePageBreak::RowBreak;
        table.common.height = heights.iter().sum();
        if let Some(raw) = table.raw_ctrl_data.get_mut(16..20) {
            raw.copy_from_slice(&table.common.height.to_le_bytes());
        }
        for cell in &mut table.cells {
            cell.set_header(cell.row < 3);
            cell.height = heights[usize::from(cell.row)];
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let original = seed.encode(format).unwrap();
            let mut document = EngineDocument::open(&original).unwrap();
            assert_eq!(document.delete_empty_last_title_row(address, 2), Ok((4, 2)), "{format:?}");
            let saved = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let table = body_table(&saved.core, address).unwrap();
            assert_eq!(table.get_raw_row_heights(), [2600, 2700, 2900, 3000]);
            assert_eq!(table.common.height, 11200);
            assert_eq!(saved.table_pagination(address).unwrap().header_rows, 2);

            let mut protected = EngineDocument::open(&original).unwrap();
            for cell in [4, 0] {
                protected.core.set_cell_properties_native(0, 0, address.control, cell, r#"{"cellProtect":true}"#).unwrap();
                let before = protected.encode(format).unwrap();
                assert_eq!(protected.delete_empty_last_title_row(address, 2), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(protected.encode(format).unwrap(), before);
                protected.core.set_cell_properties_native(0, 0, address.control, cell, r#"{"cellProtect":false}"#).unwrap();
            }
            println!("{format:?}: three headings with distinct heights, protected target and survivor");
        }
    }

    #[test]
    fn leading_title_insertion_round_trips_and_preserves_survivors() {
        title_insertion_round_trips(false);
    }

    #[test]
    fn trailing_title_insertion_round_trips_and_preserves_survivors() {
        title_insertion_round_trips(true);
    }

    #[test]
    fn trailing_title_insertion_three_headings_and_columns() {
        check_trailing_title_grid(3, 3, &[2600, 2700, 2800, 2900, 3000]);
    }

    #[test]
    fn trailing_title_insertion_one_heading_and_one_body_row() {
        check_trailing_title_grid(1, 1, &[2600, 3100]);
    }

    fn check_trailing_title_grid(headings: u16, columns: u16, heights: &[u32]) {
        let rows = u16::try_from(heights.len()).unwrap();
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        sample.core.create_table_native(0, 0, 0, rows, columns).unwrap();
        let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
        for index in 0..usize::from(rows) * usize::from(columns) {
            sample.core.insert_text_in_cell_native(0, 0, address.control, index, 0, 0,
                &format!("셀{index}")).unwrap();
        }
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        table.common.height = heights.iter().sum();
        if let Some(raw) = table.raw_ctrl_data.get_mut(16..20) {
            raw.copy_from_slice(&table.common.height.to_le_bytes());
        }
        table.repeat_header = true;
        table.page_break = TablePageBreak::RowBreak;
        for cell in &mut table.cells {
            cell.set_header(cell.row < headings);
            cell.height = heights[usize::from(cell.row)];
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            assert_eq!(doc.insert_first_repeated_title_row(address), Err(TableStructureError::UnsupportedContent));
            assert_eq!(doc.insert_repeated_first_body_row(address, headings), Err(TableStructureError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            let receipt = doc.insert_last_repeated_title_row(address).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!((receipt.inserted_row, receipt.rows, receipt.columns), (headings, rows + 1, columns));
            let edited = doc.encode(format).unwrap();
            let reopened = EngineDocument::open(&edited).unwrap();
            assert_eq!(reopened.table_pagination(address).unwrap().header_rows, headings + 1);
            let table = body_table(&reopened.core, address).unwrap();
            let mut expected_heights = heights.to_vec();
            let first_body = usize::from(headings);
            expected_heights.insert(first_body, heights[first_body]);
            assert_eq!(table.get_raw_row_heights(), expected_heights);
            for (index, cell) in table.cells.iter().enumerate() {
                assert_eq!(cell.is_header, cell.row <= headings);
                let expected = if cell.row == headings { String::new() } else {
                    format!("셀{}", index - if cell.row > headings { usize::from(columns) } else { 0 })
                };
                assert_eq!(cell.paragraphs[0].text, expected);
            }
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), doc.layout(PageRange(0..1)).unwrap());
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
            doc.core.set_cell_properties_native(0, 0, address.control, 0, r#"{"cellProtect":true}"#).unwrap();
            let protected = doc.encode(format).unwrap();
            assert_eq!(doc.insert_last_repeated_title_row(address), Err(TableStructureError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), protected);
        }
    }

    #[test]
    fn trailing_title_insertion_preserves_one_earlier_horizontal_span() {
        check_earlier_horizontal_spans(2, &[2600, 2700, 2800, 2900], &[0], true);
        check_earlier_horizontal_spans(2, &[2600, 2700, 2800, 2900], &[1], false);
    }

    #[test]
    fn trailing_title_insertion_preserves_two_earlier_horizontal_spans() {
        let heights = [2600, 2700, 2800, 2900, 3000];
        check_earlier_horizontal_spans(3, &heights, &[0, 1], true);
        check_earlier_horizontal_spans(3, &heights, &[0, 2], false);
    }

    fn check_earlier_horizontal_spans(headings: u16, heights: &[u32], merged_rows: &[u16], accepted: bool) {
        let rows = u16::try_from(heights.len()).unwrap();
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        sample.core.create_table_native(0, 0, 0, rows, 2).unwrap();
        let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
        for index in 0..usize::from(rows) * 2 {
            sample.core.insert_text_in_cell_native(0, 0, address.control, index, 0, 0,
                &format!("셀{index}")).unwrap();
        }
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        for &row in merged_rows {
            table.merge_cells(row, 0, row, 1).unwrap();
        }
        table.common.height = heights.iter().sum();
        if let Some(raw) = table.raw_ctrl_data.get_mut(16..20) {
            raw.copy_from_slice(&table.common.height.to_le_bytes());
        }
        table.repeat_header = true;
        table.page_break = TablePageBreak::RowBreak;
        for cell in &mut table.cells {
            cell.set_header(cell.row < headings);
            cell.height = heights[usize::from(cell.row)];
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let old = body_table(&doc.core, address).unwrap().clone();
            let result = doc.insert_last_repeated_title_row(address);
            if !accepted {
                assert_eq!(result, Err(TableStructureError::UnsupportedContent));
                assert_eq!(doc.encode(format).unwrap(), before);
                continue;
            }
            let receipt = result.unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!((receipt.inserted_row, receipt.rows, receipt.columns), (headings, rows + 1, 2));
            let encoded = doc.encode(format).unwrap();
            let redo = doc.checkpoint().unwrap();
            let reopened = EngineDocument::open(&encoded).unwrap();
            assert_eq!(reopened.table_pagination(address).unwrap().header_rows, headings + 1);
            let model = body_table(&reopened.core, address).unwrap();
            let counts: Vec<_> = (0..=rows).map(|row| if merged_rows.contains(&row) { 1 } else { 2 }).collect();
            assert_eq!(model.row_sizes, counts);
            let mut expected_heights = heights.to_vec();
            expected_heights.insert(usize::from(headings), heights[usize::from(headings)]);
            assert_eq!(model.get_raw_row_heights(), expected_heights);
            for &row in merged_rows {
                let merged = &model.cells[model.cell_index_at(row, 0).unwrap()];
                assert_eq!((merged.row_span, merged.col_span, merged.width), (1, 2, old.common.width));
            }
            for prior in old.cells {
                let shifted = prior.row + u16::from(prior.row >= headings);
                let actual = &model.cells[model.cell_index_at(shifted, prior.col).unwrap()];
                assert_eq!((actual.row, actual.col, actual.width, actual.height),
                    (shifted, prior.col, prior.width, prior.height));
                assert!(actual.paragraphs.iter().map(|p| p.text.as_str())
                    .eq(prior.paragraphs.iter().map(|p| p.text.as_str())));
            }
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap(), doc.layout(PageRange(0..1)).unwrap());
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
            doc.restore_checkpoint(&redo).unwrap();
            assert_eq!(doc.encode(format).unwrap(), encoded);
        }
    }

    fn title_insertion_round_trips(trailing: bool) {
        let insert = if trailing { EngineDocument::insert_last_repeated_title_row }
            else { EngineDocument::insert_first_repeated_title_row };
        let index = if trailing { 2 } else { 0 };
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        sample.core.create_table_native(0, 0, 0, 4, 2).unwrap();
        let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
        for (index, text) in ["첫 제목🙂", "가", "둘째 제목", "나", "첫 본문", "다", "둘째 본문", "라"].into_iter().enumerate() {
            sample.core.insert_text_in_cell_native(0, 0, address.control, index, 0, 0, text).unwrap();
        }
        sample.core.apply_char_format_in_cell_native(0, 0, address.control, 0, 0, 0, 4,
            r#"{"bold":true,"fontSize":1300}"#).unwrap();
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        table.repeat_header = true;
        table.page_break = TablePageBreak::RowBreak;
        let heights = [2600, 2700, 2800, 2900];
        table.common.height = heights.iter().sum();
        if let Some(raw) = table.raw_ctrl_data.get_mut(16..20) {
            raw.copy_from_slice(&table.common.height.to_le_bytes());
        }
        for cell in &mut table.cells {
            cell.set_header(cell.row < 2);
            cell.height = heights[usize::from(cell.row)];
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let original = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            assert_eq!(document.table_pagination(address).unwrap().header_rows, 2);
            assert_eq!(document.insert_table_row(address, 0), Err(TableStructureError::UnsupportedContent));
            let applied = insert(&mut document, address)
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!((applied.inserted_row, applied.rows, applied.columns), (index, 5, 2));
            let edited = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&edited).unwrap();
            assert_eq!(reopened.table_pagination(address).unwrap().header_rows, 3);
            let table = body_table(&reopened.core, address).unwrap();
            assert_eq!(table.get_raw_row_heights(), if trailing { [2600, 2700, 2800, 2800, 2900] } else { [2600, 2600, 2700, 2800, 2900] });
            assert_eq!(table.cells.iter().map(|cell| cell.is_header).collect::<Vec<_>>(),
                [true, true, true, true, true, true, false, false, false, false]);
            assert_eq!(table.cells.iter().map(|cell| cell.paragraphs[0].text.as_str()).collect::<Vec<_>>(),
                if trailing { ["첫 제목🙂", "가", "둘째 제목", "나", "", "", "첫 본문", "다", "둘째 본문", "라"] }
                else { ["", "", "첫 제목🙂", "가", "둘째 제목", "나", "첫 본문", "다", "둘째 본문", "라"] });
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages, document.layout(PageRange(0..1)).unwrap().pages);
            let redo = document.checkpoint().unwrap();
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
            document.restore_checkpoint(&redo).unwrap();
            assert_eq!(document.encode(format).unwrap(), edited);

            let mut protected = EngineDocument::open(&original).unwrap();
            protected.core.set_cell_properties_native(0, 0, address.control, 2, r#"{"cellProtect":true}"#).unwrap();
            let before = protected.encode(format).unwrap();
            assert_eq!(insert(&mut protected, address), Err(TableStructureError::UnsupportedContent));
            assert_eq!(protected.encode(format).unwrap(), before);
            println!("{format:?}: blank title at row {index}; three titles, two body rows, and checkpoints preserved");
        }
    }

    #[test]
    fn repeated_heading_row_edits_reject_merged_grids() {
        for (start, end, span) in [((1, 0), (2, 0), (2, 1)), ((0, 0), (0, 1), (1, 2))] {
            let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
            sample.core.create_table_native(0, 0, 0, 4, 2).unwrap();
            let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
            sample.core.merge_table_cells_native(0, 0, address.control, start.0, start.1, end.0, end.1).unwrap();
            let Control::Table(table) = &mut sample.core.document_mut().sections[0].paragraphs[0].controls[address.control]
            else { panic!("fixture must contain the direct table") };
            table.repeat_header = true;
            table.page_break = TablePageBreak::RowBreak;
            for cell in &mut table.cells {
                cell.set_header(cell.row < 2);
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
                let before = document.encode(format).unwrap();
                assert_eq!(document.table_pagination(address).unwrap().header_rows, 2);
                let table = body_table(&document.core, address).unwrap();
                assert_eq!(table.row_count, 4);
                assert!(table.cells.iter().any(|cell| (cell.row, cell.col) == start
                    && (cell.row_span, cell.col_span) == span));
                assert_eq!(document.insert_table_row(address, 2), Err(TableStructureError::UnsupportedContent));
                assert_eq!(document.delete_table_strip(address, 2, true), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(document.delete_table_strip(address, 0, true), Err(EditDocumentError::UnsupportedContent));
                assert!(document.encode(format).unwrap() == before, "{format:?}");
            }
        }
    }

    #[test]
    fn merged_and_protected_grid_writes_are_rejected() {
        for merged in [false, true] {
            let mut document = EngineDocument::create(NewDocument::default()).unwrap();
            let table = create_table(&mut document);
            if merged {
                document.core.merge_table_cells_native(0, 0, table.control, 0, 0, 0, 1).unwrap();
            } else {
                document.core.set_cell_properties_native(0, 0, table.control, 2, r#"{"cellProtect":true}"#).unwrap();
            }
            let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
            let before = formats.map(|format| document.encode(format).unwrap());
            assert_eq!(document.insert_simple_table_row(table, 1), Err(TableStructureError::UnsupportedContent));
            assert_eq!(document.insert_table_row(table, 1), Err(TableStructureError::UnsupportedContent));
            assert_eq!(formats.map(|format| document.encode(format).unwrap()), before);
        }
    }

    fn split_like_hangul(document: &mut EngineDocument) {
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        let section = &mut document.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!("table") };
        super::super::table_creation::split_at_page_edge_like_hangul(table);
    }

    /// Hangul 2024's Ctrl+N,T table splits at a page edge with 제목 줄 자동 반복 and no title cell
    /// (12-13). A row put into its verified vertical merge and the reverse deletion give the same
    /// table and page as the table set not to split, and keep both settings, in both formats.
    #[test]
    fn exact_vertical_row_edits_take_a_table_split_like_hanguls() {
        let plain = vertical_fixture();
        let mut hangul = vertical_fixture();
        split_like_hangul(&mut hangul);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let run = |sample: &EngineDocument, label: &str| {
                let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
                let address = document.tables_in_paragraph(FIRST).unwrap()[0];
                let inserted = document.insert_table_row(address, 1)
                    .unwrap_or_else(|error| panic!("{label} {format:?} insert: {error:?}"));
                let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
                let grown = body_table(&reopened.core, address).unwrap().clone();
                let grown_page = reopened.layout(PageRange(0..1)).unwrap();
                let mut reverse = reopened;
                assert_eq!(reverse.delete_table_strip(address, 1, true), Ok((2, 2)), "{label} {format:?} delete");
                let restored = EngineDocument::open(&reverse.encode(format).unwrap()).unwrap();
                let shrunk = body_table(&restored.core, address).unwrap().clone();
                (inserted, grown, grown_page, shrunk, restored.layout(PageRange(0..1)).unwrap())
            };
            let (inserted, grown, grown_page, shrunk, shrunk_page) = run(&hangul, "Hangul");
            let (plain_inserted, plain_grown, plain_grown_page, plain_shrunk, plain_shrunk_page) = run(&plain, "unbroken");
            assert_eq!(inserted, plain_inserted, "{format:?}");
            assert_eq!(grown_page, plain_grown_page, "{format:?}");
            assert_eq!(shrunk_page, plain_shrunk_page, "{format:?}");
            for (table, plain_table) in [(&grown, &plain_grown), (&shrunk, &plain_shrunk)] {
                assert_eq!(table.get_raw_row_heights(), plain_table.get_raw_row_heights(), "{format:?}");
                assert_eq!(table.cells.iter().map(|cell| (cell.row, cell.col, cell.row_span, cell.height)).collect::<Vec<_>>(),
                    plain_table.cells.iter().map(|cell| (cell.row, cell.col, cell.row_span, cell.height)).collect::<Vec<_>>(), "{format:?}");
                assert_eq!((table.page_break, table.repeat_header), (TablePageBreak::RowBreak, true), "{format:?}");
            }
            assert_eq!(grown.get_raw_row_heights(), [2000, 2800, 2800], "{format:?}");
        }
    }

    /// The page of a split result with everything from `from` down moved up by `shift`.
    fn raised(page: &crate::Page, from: f64, shift: f64) -> crate::Page {
        let mut page = page.clone();
        let lift = |rect: &mut Rect| if rect.y >= from { rect.y -= shift };
        page.tables.iter_mut().for_each(lift);
        page.table_cells.iter_mut().chain(&mut page.merged_cells).for_each(|cell| lift(&mut cell.bounds));
        for run in &mut page.text {
            if run.bounds.y >= from {
                run.bounds.y -= shift;
                run.baseline_y -= shift;
            }
        }
        page
    }

    /// 표 나누기 of a two-column table with a horizontally merged row, in Hangul 2024's Ctrl+N,T
    /// table (splits at a page edge, 제목 줄 자동 반복, no title cell; 12-13), splits as the same
    /// table set not to split and both halves keep both settings, in both formats. The engine
    /// opens the rear half's top outer margin (283) for a table that splits at a page edge and
    /// not for one that does not, as it already did for the plain split (row 9 here), so the
    /// rear half stands 283 lower; everything else is the same. (Jueony's own new tables store
    /// only cell padding as row heights, which 표 나누기 refuses either way.)
    #[test]
    fn horizontal_merge_split_takes_a_table_split_like_hanguls() {
        let bytes = include_bytes!("../../../../apps/editor-native/tests/fixtures/a048-exact-split.hwpx");
        let margin = 283.0 / 75.0;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for row in [0, 1, 9] {
                let run = |hangul: bool| {
                    let mut fixture = EngineDocument::open(bytes).unwrap();
                    let address = fixture.tables_in_paragraph(FIRST).unwrap()[0];
                    if row != 9 {
                        fixture.core.merge_table_cells_native(0, 0, address.control, row, 0, row, 1).unwrap();
                    }
                    fixture.core.document_mut().sections[0].raw_stream = None;
                    if hangul {
                        split_like_hangul(&mut fixture);
                    }
                    let mut document = EngineDocument::open(&fixture.encode(format).unwrap()).unwrap();
                    let address = document.tables_in_paragraph(FIRST).unwrap()[0];
                    let rear = document.split_table_at_row(address, 1)
                        .unwrap_or_else(|error| panic!("{format:?} merged row {row} Hangul {hangul}: {error:?}"));
                    let live = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
                    let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
                    let saved = reopened.layout(PageRange(0..1)).unwrap().pages.remove(0);
                    assert_eq!(saved, live, "{format:?} merged row {row} Hangul {hangul}");
                    let settings: Vec<_> = [address, rear].into_iter().map(|owner| {
                        let table = body_table(&reopened.core, owner).unwrap();
                        (table.page_break, table.repeat_header, table.cells.len())
                    }).collect();
                    (saved, settings)
                };
                let label = format!("{format:?} merged row {row}");
                let (page, settings) = run(true);
                let (plain_page, plain_settings) = run(false);
                let [front, back] = page.tables.as_slice() else { panic!("{label}: {:?}", page.tables) };
                assert_eq!(*front, plain_page.tables[0], "{label}");
                assert!((back.y - plain_page.tables[1].y - margin).abs() < 0.01, "{label}: {back:?} {:?}", plain_page.tables[1]);
                assert_eq!(raised(&page, back.y - 0.01, margin), plain_page, "{label}");
                assert_eq!(settings.iter().map(|setting| (setting.0, setting.1)).collect::<Vec<_>>(),
                    [(TablePageBreak::RowBreak, true); 2], "{label}");
                assert_eq!(plain_settings.iter().map(|setting| (setting.0, setting.1)).collect::<Vec<_>>(),
                    [(TablePageBreak::None, false); 2], "{label}");
                assert_eq!(settings.iter().map(|setting| setting.2).collect::<Vec<_>>(),
                    plain_settings.iter().map(|setting| setting.2).collect::<Vec<_>>(), "{label}");
            }
        }
    }
}


#[cfg(test)]
mod hangul_default_tables {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TableAddress, TextPosition};
    use rhwp::model::control::Control;
    use rhwp::model::table::TablePageBreak;

    fn table_address(document: &crate::Document) -> TableAddress {
        let section = &document.inner.core.document().sections[0];
        section.paragraphs.iter().enumerate().find_map(|(paragraph, owner)| {
            owner.controls.iter().position(|control| matches!(control, Control::Table(_)))
                .map(|control| TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
        }).expect("a table")
    }

    #[test]
    fn rows_go_into_a_table_made_with_hanguls_defaults_and_keep_them() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 }, rows: 3, columns: 3 }).unwrap();
        let address = table_address(&document);
        // Hangul's 표 만들기 splits a table at a page edge and repeats its title row by default.
        {
            let section = &mut document.inner.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[address.anchor.paragraph].controls[address.control] else { unreachable!() };
            table.page_break = TablePageBreak::RowBreak;
            table.repeat_header = true;
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&document.encode(format).unwrap()).unwrap();
            let address = table_address(&copy);
            copy.insert_table_row(address, 1).unwrap();
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            let address = table_address(&reopened);
            let table = super::body_table(&reopened.inner.core, address).unwrap();
            assert_eq!(table.row_count, 4, "{format:?}");
            assert!(table.repeat_header, "{format:?}");
            assert_ne!(table.page_break, TablePageBreak::None, "{format:?}");
        }
    }
}
