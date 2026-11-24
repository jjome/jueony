use ::rhwp::model::{
    raw_provenance::{record_digest, section_model_digest},
    table::TablePageBreak as EnginePageBreak,
};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::{simple_table_anchor, supports_simple_table, take_table};
use super::{body_table, EngineDocument};
use crate::{EditDocumentError, TableAddress, TablePageBreak, TablePagination, TableStructureError};

impl EngineDocument {
    pub(crate) fn table_pagination(&self, address: TableAddress) -> Result<TablePagination, TableStructureError> {
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        let header_rows = table.cells.iter().filter(|cell| cell.is_header)
            .map(|cell| cell.row.saturating_add(1)).max().unwrap_or(0);
        if table.cells.iter().any(|cell| cell.is_header != (cell.row < header_rows)) {
            return Err(TableStructureError::UnsupportedContent);
        }
        let page_break = match table.page_break {
            EnginePageBreak::None => TablePageBreak::None,
            EnginePageBreak::CellBreak => TablePageBreak::Cell,
            EnginePageBreak::RowBreak => TablePageBreak::Row,
        };
        Ok(TablePagination { page_break, header_rows, repeat_header: table.repeat_header })
    }

    pub(crate) fn set_table_pagination(
        &mut self, address: TableAddress, options: TablePagination,
    ) -> Result<(), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent, UpdateFailed};

        let table = body_table(&self.core, address).ok_or(TableNotFound)?;
        if !simple_table_anchor(&self.core, address) || options.header_rows > table.row_count
            || (options.repeat_header && (options.header_rows == 0 || options.header_rows == table.row_count))
        {
            return Err(UnsupportedContent);
        }

        // Check flat-table support independently of existing pagination flags.
        let mut expected_table = table.clone();
        expected_table.page_break = EnginePageBreak::None;
        expected_table.repeat_header = false;
        for cell in &mut expected_table.cells {
            cell.set_header(false);
        }
        if !supports_simple_table(&expected_table) {
            return Err(UnsupportedContent);
        }
        let (page_break, flag) = match options.page_break {
            TablePageBreak::None => (EnginePageBreak::None, 0),
            TablePageBreak::Cell => (EnginePageBreak::CellBreak, 1),
            TablePageBreak::Row => (EnginePageBreak::RowBreak, 2),
        };
        expected_table.page_break = page_break;
        expected_table.repeat_header = options.repeat_header;
        let mut changes = Vec::new();
        for (index, (old, new)) in table.cells.iter().zip(&mut expected_table.cells).enumerate() {
            let header = new.row < options.header_rows;
            new.set_header(header);
            if old.is_header != header {
                changes.push((index, header));
            }
        }
        if changes.is_empty() && table.page_break == page_break && table.repeat_header == options.repeat_header {
            return Ok(());
        }

        let section_index = address.anchor.section;
        let paragraph = address.anchor.paragraph;
        let control = address.control;
        let common_attr = table.common.attr;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(UnsupportedContent);
        }
        take_table(&mut expected_section, address).ok_or(TableNotFound)?;
        let expected_section = section_model_digest(&expected_section);
        let expected_table = record_digest(&expected_table);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let table_properties = format!(r#"{{"pageBreak":{flag},"repeatHeader":{}}}"#, options.repeat_header);

        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for (index, header) in changes {
                    let cell_properties = format!(r#"{{"isHeader":{header}}}"#);
                    core.set_cell_properties_native(section_index, paragraph, control, index, &cell_properties)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                core.set_table_properties_native(section_index, paragraph, control, &table_properties)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                // The native setter synchronizes these two fields even for
                // pagination-only edits. HWPX can load them independently.
                let target = core.document_mut().sections.get_mut(section_index)
                    .and_then(|section| section.paragraphs.get_mut(paragraph))
                    .and_then(|host| host.controls.get_mut(control));
                let Some(super::Control::Table(table)) = target else {
                    return Err(EditDocumentError::EditFailed);
                };
                table.common.attr = common_attr;
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end)?;

            let document = core.document();
            let mut section = copy_section_model(&document.sections[section_index]);
            let table = take_table(&mut section, address).ok_or(EditDocumentError::EditFailed)?;
            if record_digest(&table) != expected_table
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => TableStructureError::RecoveryFailed,
            _ => UpdateFailed,
        })
    }
}
