use super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::table_rows::{simple_table_anchor, supports_simple_table_grid};
use super::{body_table, EngineDocument};
use crate::{EditDocumentError, PageLength, TableAddress};
use ::rhwp::model::{page::PageAreas, table::Table};

const MIN_SIZE: u32 = 200;

impl EngineDocument {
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
        let other_width = table.common.width - old.0.0;
        let other_height = table.common.height - old.1.0;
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
            Ok(())
        })
    }
}
