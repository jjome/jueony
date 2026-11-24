use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild, resource_state};
use super::table_rows::{complete_grid_on_one_page, simple_table_anchor, supports_simple_table};
use super::{body_paragraph, body_table, require_body_text, ColumnBreakType, Control, EngineDocument};
use crate::{AppliedEdit, EditDocumentError, TableAddress, TableDelimiter, TextPosition};
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};

impl EngineDocument {
    pub(super) fn convert_table_to_text(&mut self, address: TableAddress, delimiter: TableDelimiter) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let anchor = address.anchor;
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let owner = body_paragraph(&self.core, anchor).ok_or(InvalidRange)?;
        if self.core.page_count() != 1 || document.sections.len() != 1 || section.section_def.text_direction != 0
            || !simple_table_anchor(&self.core, address) || address.control + 1 != owner.controls.len()
            || owner.numbering_restart.is_some() || owner.para_shape_id != 0 || owner.style_id != 0
            || owner.ctrl_data_records.get(address.control).is_some_and(Option::is_some)
            || section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
                .any(|control| matches!(control, Control::ColumnDef(columns) if columns.column_count > 1))
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || !(1..=32).contains(&table.row_count) || !(2..=32).contains(&table.col_count)
            || !supports_simple_table(table) || !table.common.description.is_empty() || !table.common.raw_extra.is_empty()
            || table.common.prevent_page_break != 0 || table.raw_table_record_extra.iter().any(|byte| *byte != 0)
        {
            return Err(UnsupportedContent);
        }
        let coordinates: Vec<_> = (0..table.row_count)
            .flat_map(|row| (0..table.col_count).map(move |column| (row, column))).collect();
        if !complete_grid_on_one_page(&self.core, address, table.row_count, table.col_count, &coordinates)? {
            return Err(UnsupportedContent);
        }
        let mut rows = Vec::new();
        for cells in table.cells.chunks_exact(usize::from(table.col_count)) {
            let mut values = Vec::new();
            for cell in cells {
                let [paragraph] = cell.paragraphs.as_slice() else { return Err(UnsupportedContent) };
                // HWP's ordinary LIST_HEADER includes the cell width followed by nine zero bytes.
                let ordinary_extension = cell.raw_list_extra.is_empty() ||
                    cell.raw_list_extra.len() == 13 && cell.raw_list_extra[..4] == cell.width.to_le_bytes()
                        && cell.raw_list_extra[4..].iter().all(|byte| *byte == 0);
                if !ordinary_extension
                    || paragraph.column_type != ColumnBreakType::None || paragraph.numbering_restart.is_some()
                    || paragraph.style_id != 0 || paragraph.para_shape_id != 0
                    || paragraph.char_shapes.iter().any(|shape| shape.char_shape_id != 0)
                    || paragraph.text.contains('\u{fffc}')
                    || paragraph.text.contains(delimiter.as_str())
                    || (delimiter.rejects_quotes() && paragraph.text.contains('"'))
                {
                    return Err(UnsupportedContent);
                }
                values.push(paragraph.text.as_str());
            }
            let row = values.join(delimiter.as_str());
            if row.len() > 4096 {
                return Err(UnsupportedContent);
            }
            rows.push(row);
        }
        let paragraph_count = section.paragraphs.len();
        let mut expected = copy_section_model(section);
        let removed_host = expected.paragraphs.remove(anchor.paragraph);
        let resources = document_resource_state(document);
        let original_properties = document.doc_properties.clone();
        self.atomic_edit(|core| {
            core.delete_table_control_native(anchor.section, anchor.paragraph, address.control)
                .map_err(|_| EditFailed)?;
            // This host had no other object using the table/shape control mask bit.
            core.document_mut().sections[anchor.section].paragraphs[anchor.paragraph].control_mask &= !0x800;
            // Split the now-empty host first so every new row inherits the host paragraph style.
            for _ in 1..rows.len() {
                core.split_paragraph_native(anchor.section, anchor.paragraph, 0, None).map_err(|_| EditFailed)?;
            }
            for (index, text) in rows.iter().enumerate() {
                let target = crate::BodyParagraph { paragraph: anchor.paragraph + index, ..anchor };
                core.insert_text_native(target.section, target.paragraph, 0, text).map_err(|_| EditFailed)?;
                require_body_text(core, target, text)?;
            }
            let document = core.document();
            let mut properties = document.doc_properties.clone();
            properties.caret_list_id = original_properties.caret_list_id;
            properties.caret_para_id = original_properties.caret_para_id;
            properties.caret_char_pos = original_properties.caret_char_pos;
            if document.sections[anchor.section].paragraphs.len() != paragraph_count + rows.len() - 1
                || resource_state(document, &document.doc_info, &properties) != resources || core.page_count() != 1
            {
                return Err(EditFailed);
            }
            let mut actual = copy_section_model(&document.sections[anchor.section]);
            let host = &actual.paragraphs[anchor.paragraph];
            if host.controls.len() != address.control
                || record_digest(&host.controls.as_slice()) != record_digest(&&removed_host.controls[..address.control])
                || actual.paragraphs[anchor.paragraph + 1..anchor.paragraph + rows.len()].iter()
                    .any(|paragraph| !paragraph.controls.is_empty())
            {
                return Err(EditFailed);
            }
            actual.paragraphs.drain(anchor.paragraph..anchor.paragraph + rows.len());
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(&actual) {
                return Err(EditFailed);
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: anchor, insertion_end: Some(TextPosition { paragraph: anchor, byte: 0 }) })
    }
}
