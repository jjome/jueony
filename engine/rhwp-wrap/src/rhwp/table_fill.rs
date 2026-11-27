use ::rhwp::DocumentCore;

use super::{has_unmapped_annotations, resolve_cell_paragraph, EngineDocument, ResolvedCellParagraph};
use crate::{CellParagraph, EditDocumentError, TableAddress};

impl EngineDocument {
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
