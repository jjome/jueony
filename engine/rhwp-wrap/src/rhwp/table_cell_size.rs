use super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::table_rows::{complete_grid_on_one_page, simple_table_anchor, stores_first_part_height, supports_simple_table_grid};
use super::{body_table, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, PageLength, TableAddress};
use ::rhwp::model::{page::PageAreas, table::Table};

const MIN_SIZE: u32 = 200;

fn equalize_track_sizes(selected: &mut [u32]) {
    let total: u32 = selected.iter().sum();
    let count = selected.len() as u32;
    for (index, size) in selected.iter_mut().enumerate() {
        *size = total / count + u32::from((index as u32) < total % count);
    }
}

impl EngineDocument {
    fn equalizable_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        let table = self.simple_geometry_table(address)?;
        match self.opened_format {
            Some(DocumentFormat::Hwpx) => {}
            Some(DocumentFormat::Hwp) if table.row_count == 2 && table.col_count == 2 => {}
            _ => return Err(EditDocumentError::UnsupportedContent),
        }
        let section = &self.core.document().sections[address.anchor.section];
        let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        if !raw_section_can_rebuild(section, &copy_section_model(section))
            || !complete_grid_on_one_page(&self.core, address, table.row_count, table.col_count, &coordinates)?
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(table)
    }

    fn equal_column_plan(
        &self, address: TableAddress, rows: u16, first: u16, last: u16,
    ) -> Result<Vec<u32>, EditDocumentError> {
        use EditDocumentError::InvalidRange;
        let table = self.equalizable_table(address)?;
        if rows != table.row_count || first >= last || last >= table.col_count {
            return Err(InvalidRange);
        }
        let mut widths = table.get_column_widths();
        equalize_track_sizes(&mut widths[usize::from(first)..=usize::from(last)]);
        for cell in &table.cells {
            if !(first..=last).contains(&cell.col) {
                continue;
            }
            let padding = if cell.apply_inner_margin { &cell.padding } else { &table.padding };
            let horizontal = i32::from(padding.left) + i32::from(padding.right);
            let width = widths[usize::from(cell.col)];
            if width < MIN_SIZE || padding.left < 0 || padding.right < 0 || i64::from(width) <= i64::from(horizontal) {
                return Err(InvalidRange);
            }
        }
        Ok(widths)
    }

    fn equal_row_plan(
        &self, address: TableAddress, columns: u16, first: u16, last: u16,
    ) -> Result<Vec<u32>, EditDocumentError> {
        use EditDocumentError::InvalidRange;
        let table = self.equalizable_table(address)?;
        if columns != table.col_count || first >= last || last >= table.row_count {
            return Err(InvalidRange);
        }
        let mut heights = table.get_raw_row_heights();
        equalize_track_sizes(&mut heights[usize::from(first)..=usize::from(last)]);
        for cell in table.cells.iter().filter(|cell| (first..=last).contains(&cell.row)) {
            let padding = cell.effective_padding(&table.padding);
            let vertical = i32::from(padding.top) + i32::from(padding.bottom);
            let height = heights[usize::from(cell.row)];
            if height < MIN_SIZE || padding.top < 0 || padding.bottom < 0 || i64::from(height) <= i64::from(vertical) {
                return Err(InvalidRange);
            }
        }
        Ok(heights)
    }

    pub(crate) fn equal_rows_pending(
        &self, address: TableAddress, columns: u16, first: u16, last: u16,
    ) -> Result<bool, EditDocumentError> {
        let heights = self.equal_row_plan(address, columns, first, last)?;
        Ok(self.equalizable_table(address)?.get_raw_row_heights() != heights)
    }

    pub(crate) fn equalize_rows(
        &mut self, address: TableAddress, columns: u16, first: u16, last: u16,
    ) -> Result<(), EditDocumentError> {
        let heights = self.equal_row_plan(address, columns, first, last)?;
        self.apply_equal_sizes(address, |cell| (cell.width, heights[usize::from(cell.row)]), |core| {
            let plan = core.get_table_content_height_plan_native(address.anchor.section, address.anchor.paragraph, address.control)
                .map_err(|_| EditDocumentError::UnsupportedContent)?;
            let plan: serde_json::Value = serde_json::from_str(&plan).map_err(|_| EditDocumentError::EditFailed)?;
            let measured = plan["rowHeightsHu"].as_array().ok_or(EditDocumentError::EditFailed)?;
            if measured.len() != heights.len() || (usize::from(first)..=usize::from(last)).any(|row| {
                measured[row].as_u64().is_none_or(|minimum| minimum > u64::from(heights[row]))
            }) {
                return Err(EditDocumentError::InvalidRange);
            }
            Ok(())
        })
    }

    pub(crate) fn equal_columns_pending(
        &self, address: TableAddress, rows: u16, first: u16, last: u16,
    ) -> Result<bool, EditDocumentError> {
        let widths = self.equal_column_plan(address, rows, first, last)?;
        Ok(self.equalizable_table(address)?.get_column_widths() != widths)
    }

    pub(crate) fn equalize_columns(
        &mut self, address: TableAddress, rows: u16, first: u16, last: u16,
    ) -> Result<(), EditDocumentError> {
        let widths = self.equal_column_plan(address, rows, first, last)?;
        let hwp = self.opened_format == Some(DocumentFormat::Hwp);
        let original = hwp.then(|| super::cell_bold::cell_grid_bounds(&self.core, address)).transpose()?;
        self.apply_equal_sizes(address, |cell| (widths[usize::from(cell.col)], cell.height), |core| {
            let Some(original) = original else { return Ok(()) };
            use EditDocumentError::{EditFailed, UnsupportedContent};
            let changed = super::cell_bold::cell_grid_bounds(core, address)?;
            // Column changes may move the interior vertical border but must
            // preserve the outside box and both rendered row tracks.
            // Summing different column tracks can change the last bits of
            // an otherwise identical extent in DIPs. Keep this allowance far
            // below one HWPUNIT, and keep the round-trip proof exact.
            let same = |a: f64, b: f64| (a - b).abs() <= 1e-9;
            let (Some(old), Some(new)) = (original.first(), changed.first()) else {
                return Err(UnsupportedContent);
            };
            if !same(old.x, new.x) || !same(old.width, new.width)
                || original.len() != changed.len()
                || !original.iter().zip(&changed).all(|(a, b)| same(a.y, b.y) && same(a.height, b.height))
            {
                return Err(UnsupportedContent);
            }
            verify_hwp_column_text_fits(core, address)?;
            let encoded = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| EditFailed)?;
            if !encoded.content_loss().is_empty() {
                return Err(UnsupportedContent);
            }
            let reopened = EngineDocument::open(&encoded.into_bytes()).map_err(|_| EditFailed)?;
            let current = body_table(core, address).ok_or(EditFailed)?;
            let restored = reopened.equalizable_table(address)?;
            if restored.get_column_widths() != widths
                || restored.get_raw_row_heights() != current.get_raw_row_heights()
                || super::table_cell_padding::hwp_layout(core, address, current, true)?
                    != super::table_cell_padding::hwp_layout(&reopened.core, address, restored, true)?
            {
                return Err(UnsupportedContent);
            }
            Ok(())
        })
    }

    fn apply_equal_sizes(
        &mut self, address: TableAddress,
        size: impl Fn(&::rhwp::model::table::Cell) -> (u32, u32),
        verify: impl FnOnce(&::rhwp::DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<(), EditDocumentError> {
        let mut expected = self.equalizable_table(address)?.clone();
        let remeasure = self.opened_format == Some(DocumentFormat::Hwp);
        let mut changed = vec![false; expected.cells.len()];
        let mut updates = Vec::new();
        for (index, cell) in expected.cells.iter_mut().enumerate() {
            let (width, height) = size(cell);
            let width_delta = i64::from(width) - i64::from(cell.width);
            let height_delta = i64::from(height) - i64::from(cell.height);
            if width_delta != 0 || height_delta != 0 {
                updates.push(serde_json::json!({ "cellIdx": index, "widthDelta": width_delta, "heightDelta": height_delta }));
                (cell.width, cell.height) = (width, height);
                changed[index] = width_delta != 0;
            }
        }
        if updates.is_empty() {
            return Ok(());
        }
        let (rows, columns) = (expected.row_count, expected.col_count);
        let coordinates: Vec<_> = expected.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        let updates = serde_json::Value::Array(updates).to_string();
        self.apply_table_geometry(address, expected, |index| changed[index], |core| {
            core.resize_table_cells_by_cell_path_native(
                address.anchor.section, address.anchor.paragraph, &[(address.control, 0, 0)], &updates,
            ).map_err(|_| EditDocumentError::EditFailed)?;
            if remeasure {
                core.remeasure_resized_table_native(address.anchor.section, address.anchor.paragraph, address.control)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if !complete_grid_on_one_page(core, address, rows, columns, &coordinates)? {
                return Err(EditDocumentError::EditFailed);
            }
            verify(core)
        })
    }

    fn resizable_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        if !simple_table_anchor(&self.core, address) || !supports_simple_table_grid(table) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(table)
    }

    pub(crate) fn table_cell_size(
        &self, address: TableAddress, (row, column): (u16, u16),
    ) -> Result<(PageLength, PageLength), EditDocumentError> {
        let table = self.resizable_table(address)?;
        let index = table.cell_index_at(row, column).ok_or(EditDocumentError::InvalidRange)?;
        let cell = &table.cells[index];
        Ok((PageLength(cell.width), PageLength(cell.height)))
    }

    pub(crate) fn set_table_cell_size(
        &mut self, address: TableAddress, coordinate: (u16, u16),
        size: (PageLength, PageLength),
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};

        let old = self.table_cell_size(address, coordinate)?;
        if old == size {
            return Ok(());
        }
        let (row, column) = coordinate;
        let table = self.resizable_table(address)?;
        let other_width = table.common.width.saturating_sub(old.0.0);
        let first_part = stores_first_part_height(table);
        let other_height = if first_part {
            table.get_raw_row_heights().iter().sum::<u32>().saturating_sub(old.1.0)
        } else {
            table.common.height.saturating_sub(old.1.0)
        };
        let limit = i32::MAX as u32 / 2;
        let section = &self.core.document().sections[address.anchor.section];
        let body = PageAreas::from_page_def(&section.section_def.page_def).body_area;
        let max_width = (body.width() as u32).min(limit).saturating_sub(other_width);
        let max_height = (body.height() as u32).min(limit.saturating_sub(other_height));
        if (old.0 != size.0 && !(MIN_SIZE..=max_width).contains(&size.0.0))
            || (old.1 != size.1 && !(MIN_SIZE..=max_height).contains(&size.1.0))
        {
            return Err(InvalidRange);
        }
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let width_delta = size.0.0 as i32 - old.0.0 as i32;
        let height_delta = size.1.0 as i32 - old.1.0 as i32;
        let mut expected = Vec::with_capacity(table.cells.len());
        let mut updates = Vec::new();
        for (index, cell) in table.cells.iter().enumerate() {
            let dw = if cell.col == column { width_delta } else { 0 };
            let dh = if cell.row == row { height_delta } else { 0 };
            expected.push((
                cell.width.checked_add_signed(dw).ok_or(InvalidRange)?,
                cell.height.checked_add_signed(dh).ok_or(InvalidRange)?,
            ));
            if dw != 0 || dh != 0 {
                updates.push(serde_json::json!({ "cellIdx": index, "widthDelta": dw, "heightDelta": dh }));
            }
        }
        let updates = serde_json::Value::Array(updates).to_string();
        self.atomic_edit(|core| {
            core.resize_table_cells_by_cell_path_native(
                address.anchor.section, address.anchor.paragraph, &[(address.control, 0, 0)], &updates,
            ).map_err(|_| EditDocumentError::EditFailed)?;
            let updated = body_table(core, address).ok_or(EditDocumentError::EditFailed)?;
            if !updated.cells.iter().map(|cell| (cell.width, cell.height)).eq(expected) {
                return Err(EditDocumentError::EditFailed);
            }
            if first_part {
                // It goes on storing the height of its rows on the first page, as Hangul does.
                super::text_to_table::fit_split_table_height(core, address)?;
            }
            Ok(())
        })
    }
}

/// Stores `height` as the height of the table at `address` again.
fn keep_stored_height(core: &mut super::DocumentCore, address: TableAddress, height: u32) -> Result<(), EditDocumentError> {
    let host = core.document_mut().sections.get_mut(address.anchor.section)
        .and_then(|section| section.paragraphs.get_mut(address.anchor.paragraph)).ok_or(EditDocumentError::EditFailed)?;
    let Some(::rhwp::model::control::Control::Table(table)) = host.controls.get_mut(address.control) else { return Err(EditDocumentError::EditFailed) };
    table.common.height = height;
    if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
        bytes.copy_from_slice(&height.to_le_bytes());
    }
    Ok(())
}

/// `sizes` scaled to add up to `total`, each in proportion, the rounding left on the last.
fn scale_tracks(sizes: &[u32], total: u32) -> Option<Vec<u32>> {
    let old: u64 = sizes.iter().map(|&size| u64::from(size)).sum();
    if old == 0 {
        return None;
    }
    let mut scaled: Vec<u32> = sizes.iter()
        .map(|&size| u32::try_from(u64::from(size) * u64::from(total) / old).ok())
        .collect::<Option<_>>()?;
    let given: u32 = scaled.iter().sum();
    *scaled.last_mut()? += total.checked_sub(given)?;
    scaled.iter().all(|&size| size >= MIN_SIZE).then_some(scaled)
}

impl EngineDocument {
    /// 표/셀 속성's 너비 and 높이 for a whole simple table.
    pub(crate) fn table_size(&self, address: TableAddress) -> Result<(PageLength, PageLength), EditDocumentError> {
        let table = self.simple_geometry_table(address)?;
        // The table's own height, as Hangul shows it: rows grow past their stored height to fit text.
        Ok((PageLength(table.common.width), PageLength(table.common.height.max(1))))
    }

    /// Gives a simple table a new 너비 and 높이: every column and row keeps its share. The table
    /// keeps the size through HWP and HWPX saves. False when it already had it.
    pub(crate) fn set_table_size(&mut self, address: TableAddress, size: (PageLength, PageLength)) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let old = self.table_size(address)?;
        if old == size {
            return Ok(false);
        }
        let table = self.simple_geometry_table(address)?;
        let section = &self.core.document().sections[address.anchor.section];
        let body = PageAreas::from_page_def(&section.section_def.page_def).body_area;
        if size.0.0 > body.width() as u32 || size.1.0 > (i32::MAX as u32) / 2 {
            return Err(InvalidRange);
        }
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let width_of = |column: u16| table.cell_index_at(0, column).map(|index| table.cells[index].width);
        let height_of = |row: u16| table.cell_index_at(row, 0).map(|index| table.cells[index].height);
        let widths: Vec<u32> = (0..table.col_count).map(width_of).collect::<Option<_>>().ok_or(UnsupportedContent)?;
        let heights: Vec<u32> = (0..table.row_count).map(height_of).collect::<Option<_>>().ok_or(UnsupportedContent)?;
        let new_widths = scale_tracks(&widths, size.0.0).ok_or(InvalidRange)?;
        // The table runs past its rows by a fixed amount (their spacing); the rows take the rest.
        let rows_now: u32 = heights.iter().sum();
        // A table over pages shows the height of its first part (Hangul 2024, 12-18: 16666 for 20
        // rows of 2282 after 30 lines): its rows keep their heights while that stays, and scale
        // with it otherwise.
        let first_part = stores_first_part_height(table);
        let new_heights = if first_part && size.1 == old.1 {
            heights.clone()
        } else if first_part {
            let rows = u64::from(rows_now) * u64::from(size.1.0) / u64::from(old.1.0.max(1));
            scale_tracks(&heights, u32::try_from(rows).ok().filter(|&rows| rows <= i32::MAX as u32 / 2).ok_or(InvalidRange)?).ok_or(InvalidRange)?
        } else {
            let beyond = old.1.0.saturating_sub(rows_now);
            scale_tracks(&heights, size.1.0.checked_sub(beyond).ok_or(InvalidRange)?).ok_or(InvalidRange)?
        };
        let mut expected = Vec::with_capacity(table.cells.len());
        let mut updates = Vec::new();
        for (index, cell) in table.cells.iter().enumerate() {
            let (width, height) = (new_widths[usize::from(cell.col)], new_heights[usize::from(cell.row)]);
            expected.push((width, height));
            let (dw, dh) = (i64::from(width) - i64::from(cell.width), i64::from(height) - i64::from(cell.height));
            if dw != 0 || dh != 0 {
                updates.push(serde_json::json!({ "cellIdx": index, "widthDelta": dw, "heightDelta": dh }));
            }
        }
        let updates = serde_json::Value::Array(updates).to_string();
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let table = body_table(&candidate.core, address).ok_or(EditFailed)?;
            (table.cells.iter().map(|cell| (cell.width, cell.height)).eq(expected.iter().copied())
                && candidate.table_size(address)?.0 == size.0).then_some(()).ok_or(EditFailed)
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let edited = self.atomic_edit(|core| {
            core.resize_table_cells_by_cell_path_native(
                address.anchor.section, address.anchor.paragraph, &[(address.control, 0, 0)], &updates,
            ).map_err(|_| EditFailed)?;
            if first_part && size.1 == old.1 {
                // The rows stay as they were on the page: so does the first part's height.
                keep_stored_height(core, address, old.1.0)?;
            } else if first_part {
                super::text_to_table::fit_split_table_height(core, address)?;
            }
            Ok(())
        });
        let verified = edited.and_then(|()| check(self)).and_then(|()| {
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        });
        if verified.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        verified.map(|()| true)
    }
}

#[cfg(test)]
mod table_size_tests {
    use crate::{BodyParagraph, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_table_takes_a_new_width_and_height_in_proportion() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 3, PageLength(30000)).unwrap().table;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let (_, height) = copy.inner.table_size(table).unwrap();
            let wanted = (PageLength(24000), PageLength(height.0 * 2));
            assert_eq!(copy.inner.set_table_size(table, wanted), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.inner.table_size(table), Ok(wanted), "{format:?}");
            assert_eq!(copy.inner.set_table_size(table, wanted), Ok(false));
            assert_eq!(copy.inner.set_table_size(table, (PageLength(100), wanted.1)), Err(crate::EditDocumentError::InvalidRange));
        }
    }

    /// Hangul 2024 (12-18, private COM instance) shows a table running over pages in 표/셀 속성 as
    /// tall as it stores it, its first part (64100 for 60 rows from the top, 16666 for 20 rows of
    /// 2282 after 30 lines). Jueony's 표 만들기 with row heights stores the first part too, less
    /// than its rows; the size commands read it and resize the table and its cells, the rows
    /// keeping their heights while the height stays and the table still storing its first part.
    #[test]
    fn a_table_storing_its_first_part_takes_size_edits_like_hanguls() {
        let mut made = new_document(NewDocument::default()).unwrap();
        for number in 1..=30usize {
            let line = format!("Line {number}");
            made.inner.core.insert_text_native(0, number - 1, 0, &line).unwrap();
            made.inner.core.split_paragraph_native(0, number - 1, line.chars().count(), None).unwrap();
        }
        let layout = crate::TableCreationLayout { height: Some(PageLength(20 * 2282)), ..crate::TableCreationLayout::default() };
        let anchor = BodyParagraph { section: 0, paragraph: 30 };
        let table = made.insert_table_with_layout(TextPosition { paragraph: anchor, byte: 0 }, 20, 2, PageLength(41_954), layout).unwrap().table;
        let rows = |document: &crate::Document| {
            let made = super::body_table(&document.inner.core, table).unwrap();
            (0..made.row_count).map(|row| made.cells[made.cell_index_at(row, 0).unwrap()].height).collect::<Vec<_>>()
        };
        let first_part = |document: &crate::Document| super::super::table_rows::stores_first_part_height(super::body_table(&document.inner.core, table).unwrap());
        assert_eq!(rows(&made), vec![2282; 20]);
        assert!(first_part(&made));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&made.encode(format).unwrap()).unwrap();
            let stored = super::body_table(&document.inner.core, table).unwrap().common.height;
            assert!(stored < 20 * 2282, "{format:?}: {stored}");
            assert_eq!(document.inner.table_size(table), Ok((PageLength(41_954), PageLength(stored))), "{format:?}");
            assert_eq!(document.inner.table_cell_size(table, (3, 1)), Ok((PageLength(20_977), PageLength(2282))), "{format:?}");
            assert_eq!(document.inner.set_table_size(table, (PageLength(30_000), PageLength(stored))), Ok(true), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for (state, document) in [("live", &document), ("saved", &reopened)] {
                assert_eq!(document.inner.table_size(table), Ok((PageLength(30_000), PageLength(stored))), "{format:?} {state}");
                assert_eq!(rows(document), vec![2282; 20], "{format:?} {state}");
            }
            document.inner.set_table_cell_size(table, (0, 0), (PageLength(15_000), PageLength(3282))).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            for (state, document) in [("live", &document), ("saved", &reopened)] {
                let mut expected = vec![2282; 20];
                expected[0] = 3282;
                assert_eq!(rows(document), expected, "{format:?} {state}");
                assert!(first_part(document), "{format:?} {state}: it still stores the rows of its first part only");
            }
        }
    }
}

fn verify_hwp_column_text_fits(core: &super::DocumentCore, address: TableAddress) -> Result<(), EditDocumentError> {
    use super::{RenderNode, RenderNodeType, page_rect};
    use EditDocumentError::{EditFailed, UnsupportedContent};

    fn fits(node: &RenderNode, bounds: crate::Rect) -> bool {
        if !node.visible || node.editor_only {
            return true;
        }
        if matches!(&node.node_type, RenderNodeType::TextRun(run) if !run.text.is_empty()) {
            let run = page_rect(node.bbox);
            const ROUNDING: f64 = 0.02; // One HWPUNIT at 96 DPI, rounded up.
            if run.x < bounds.x - ROUNDING || run.x + run.width > bounds.x + bounds.width + ROUNDING
                || run.y < bounds.y - ROUNDING || run.y + run.height > bounds.y + bounds.height + ROUNDING
            {
                return false;
            }
        }
        node.children.iter().all(|child| fits(child, bounds))
    }

    let tree = core.build_page_render_tree(0).map_err(|_| EditFailed)?;
    let table = super::table_rows::complete_table_fragment(&tree.root, address, 2, 2)
        .map_err(|_| UnsupportedContent)?.ok_or(UnsupportedContent)?;
    if table.children.iter().any(|node| matches!(node.node_type, RenderNodeType::TableCell(_))
        && !fits(node, page_rect(node.bbox)))
    {
        return Err(UnsupportedContent);
    }
    Ok(())
}
