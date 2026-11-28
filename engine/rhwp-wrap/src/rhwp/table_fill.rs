use ::rhwp::{DocumentCore, model::{control::Control, table::TablePageBreak}};

use super::{body_table, has_unmapped_annotations, resolve_cell_paragraph, EngineDocument, ResolvedCellParagraph};
use super::table_rows::{simple_grid_page, simple_table_anchor};
use crate::{CellParagraph, EditDocumentError, TableAddress};

impl EngineDocument {
    pub(super) fn flat_fill_grid_page(&self, address: TableAddress) -> Result<u32, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let table = body_table(&self.core, address).ok_or(UnsupportedContent)?;
        let count = usize::from(table.row_count) * usize::from(table.col_count);
        if !simple_table_anchor(&self.core, address) || count > 200 || table.cells.len() != count
            || table.repeat_header || table.page_break != TablePageBreak::None || table.caption.is_some()
            || !table.zones.is_empty() || table.common.locked || table.common.size_protect || table.common.treat_as_char
            || table.cells.iter().any(|cell| cell.row_span != 1 || cell.col_span != 1 || cell.is_header
                || cell.paragraphs.iter().any(|p| p.controls.iter().any(|c| matches!(c, Control::Table(_)))))
        {
            return Err(UnsupportedContent);
        }
        simple_grid_page(&self.core, address, table.row_count, table.col_count)?.ok_or(UnsupportedContent)
    }

    pub(super) fn apply_table_grid_fill(
        &mut self, address: TableAddress, page: u32, plan: &[(CellParagraph, String)],
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let count = self.core.page_count();
        self.apply_table_fill_checked(address, plan, |core| {
            let table = body_table(core, address).ok_or(UnsupportedContent)?;
            if core.page_count() != count
                || simple_grid_page(core, address, table.row_count, table.col_count)? != Some(page)
            {
                return Err(UnsupportedContent);
            }
            Ok(())
        })
    }

    pub(super) fn apply_table_fill(
        &mut self, table: TableAddress, plan: &[(CellParagraph, String)],
    ) -> Result<usize, EditDocumentError> {
        self.apply_table_fill_checked(table, plan, |_| Ok(()))
    }

    pub(super) fn apply_table_fill_checked(
        &mut self, table: TableAddress, plan: &[(CellParagraph, String)],
        verify: impl FnOnce(&DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<usize, EditDocumentError> {
        let section = table.anchor.section;
        let paragraph = table.anchor.paragraph;
        let control = table.control;
        let mut changed = 0;
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for (target, text) in plan {
                    let cell = resolve_fill_cell(core, *target)?;
                    if cell.paragraph.text == *text {
                        continue;
                    }
                    changed += 1;
                    let index = cell.index;
                    let old_length = cell.paragraph.text.chars().count();
                    if old_length != 0 {
                        core.delete_text_in_cell_native(section, paragraph, control, index, 0, 0, old_length)
                            .map_err(|_| EditDocumentError::EditFailed)?;
                    }
                    core.insert_text_in_cell_native(section, paragraph, control, index, 0, 0, text)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                    let updated = resolve_cell_paragraph(core, *target)?;
                    if updated.index != index || updated.paragraph.text != *text {
                        return Err(EditDocumentError::EditFailed);
                    }
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end.map(|_| ()))?;
            verify(core)
        })?;
        Ok(changed)
    }
}

pub(super) fn resolve_fill_cell(
    core: &DocumentCore, target: CellParagraph,
) -> Result<ResolvedCellParagraph<'_>, EditDocumentError> {
    let cell = resolve_cell_paragraph(core, target)?;
    if cell.cell.cell_protect() || cell.cell.paragraphs.len() != 1
        || cell.cell.field_name.is_some() || cell.cell.text_direction != 0
        || has_unmapped_annotations(cell.paragraph)
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(cell)
}
