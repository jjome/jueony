use ::rhwp::model::{
    document::Section,
    raw_provenance::{record_digest, section_model_digest},
    table::Table,
};
use ::rhwp::DocumentCore;

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::{complete_grid_on_one_page, simple_table_anchor, supports_simple_table, take_table};
use super::{body_table, EngineDocument};
use crate::{EditDocumentError, TableAddress, TableStructureError};

impl EngineDocument {
    pub(crate) fn can_edit_table_span(
        &self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> bool {
        self.table_span_plan(address, start, end).is_ok()
    }

    pub(crate) fn edit_table_span(
        &mut self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> Result<(), TableStructureError> {
        let (mut expected_table, reflow_end, expected_section) = self.table_span_plan(address, start, end)?;
        let expected_section = section_model_digest(&expected_section);
        let document = self.core.document();
        let section_index = address.anchor.section;
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let (row, col) = start;
        self.atomic_edit(|core| {
            let paragraph = address.anchor.paragraph;
            let control = address.control;
            match end {
                Some((last_row, last_col)) => core.merge_table_cells_native(
                    section_index, paragraph, control, row, col, last_row, last_col,
                ),
                None => core.split_table_cell_native(section_index, paragraph, control, row, col),
            }.map_err(|_| EditDocumentError::EditFailed)?;

            let document = core.document();
            let mut section = copy_section_model(&document.sections[section_index]);
            let mut table = take_table(&mut section, address).ok_or(EditDocumentError::EditFailed)?;
            if !complete_grid(core, address, &table)? {
                return Err(EditDocumentError::EditFailed);
            }
            clear_reflow_state(&mut expected_table, start, reflow_end);
            clear_reflow_state(&mut table, start, reflow_end);
            if record_digest(&table) != record_digest(&expected_table)
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => TableStructureError::RecoveryFailed,
            _ => TableStructureError::UpdateFailed,
        })
    }

    fn table_span_plan(
        &self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> Result<(Table, (u16, u16), Section), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent, UpdateFailed};

        let table = body_table(&self.core, address).ok_or(TableNotFound)?;
        if !simple_table_anchor(&self.core, address) {
            return Err(UnsupportedContent);
        }

        let (row, col) = start;
        let mut expected_table = table.clone();
        let reflow_end = if let Some((last_row, last_col)) = end {
            if !supports_simple_table(table) || start == (last_row, last_col)
                || row > last_row || col > last_col
                || last_row >= table.row_count || last_col >= table.col_count
            {
                return Err(UnsupportedContent);
            }
            expected_table.merge_cells(row, col, last_row, last_col).map_err(|_| UnsupportedContent)?;
            start
        } else {
            let cell = table.cell_index_at(row, col).and_then(|index| table.cells.get(index))
                .filter(|cell| (cell.row, cell.col) == start && !cell.cell_protect())
                .ok_or(UnsupportedContent)?;
            let row_end = row.checked_add(cell.row_span).ok_or(UnsupportedContent)?;
            let col_end = col.checked_add(cell.col_span).ok_or(UnsupportedContent)?;
            // The engine can fall back to equal division. Require surviving cells
            // to establish the original sizes on every axis that is subdivided.
            if (cell.row_span > 1 && !(row..row_end).all(|row| {
                table.cells.iter().any(|cell| cell.row == row && cell.row_span == 1)
            })) || (cell.col_span > 1 && !(col..col_end).all(|col| {
                table.cells.iter().any(|cell| cell.col == col && cell.col_span == 1)
            })) {
                return Err(UnsupportedContent);
            }
            expected_table.split_cell(row, col).map_err(|_| UnsupportedContent)?;
            if !supports_simple_table(&expected_table)
                || expected_table.get_column_widths()[usize::from(col)..usize::from(col_end)]
                    .iter().copied().map(u64::from).sum::<u64>() != u64::from(cell.width)
                || expected_table.get_raw_row_heights()[usize::from(row)..usize::from(row_end)]
                    .iter().copied().map(u64::from).sum::<u64>() != u64::from(cell.height)
            {
                return Err(UnsupportedContent);
            }
            (row_end - 1, col_end - 1)
        };

        if !complete_grid(&self.core, address, table).map_err(|_| UpdateFailed)? {
            return Err(UnsupportedContent);
        }

        let document = self.core.document();
        let section_index = address.anchor.section;
        let section = &document.sections[section_index];
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(UnsupportedContent);
        }
        take_table(&mut expected_section, address).ok_or(TableNotFound)?;
        Ok((expected_table, reflow_end, expected_section))
    }
}

pub(super) fn clear_reflow_state(table: &mut Table, (row, col): (u16, u16), (last_row, last_col): (u16, u16)) {
    // Resized and new cells can regenerate line placement. Their text and formatting must still match.
    for cell in &mut table.cells {
        if (row..=last_row).contains(&cell.row) && (col..=last_col).contains(&cell.col) {
            for paragraph in &mut cell.paragraphs {
                paragraph.line_segs.clear();
                paragraph.layout_space_metrics.clear();
                paragraph.cell_vpos_reset = None;
            }
        }
    }
}

fn complete_grid(core: &DocumentCore, address: TableAddress, table: &Table) -> Result<bool, EditDocumentError> {
    let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
    complete_grid_on_one_page(core, address, table.row_count, table.col_count, &coordinates)
}
