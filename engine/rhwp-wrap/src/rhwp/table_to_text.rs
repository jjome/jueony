//! 표를 문자열로. Hangul 2024 (private COM instance, 12-13) writes each row of the table as one
//! paragraph in the table's place, its cells joined by the chosen 분리 방법 (탭, 쉼표, one 빈칸
//! or 기타 문자열, written as they are even when a cell holds the same character), and leaves the
//! caret at the end of the last row. The rows take their cells' style and shapes, not the shapes
//! of the paragraph that held the table: a row paragraph takes its first cell's style and
//! paragraph shape, every character keeps its shape and a delimiter takes the shape of the end of
//! the cell before it; a cell's later paragraphs start paragraphs of their own (12-14).
use ::rhwp::model::paragraph::CharShapeRef;

use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild, resource_state};
use super::table_rows::{complete_grid_on_one_page, simple_table_anchor, supports_simple_table};
use super::{body_paragraph, body_table, require_body_text, ColumnBreakType, Control, EngineDocument};
use crate::{AppliedEdit, EditDocumentError, TableAddress, TableDelimiter, TextPosition};
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};

/// One paragraph 표를 문자열로 writes: its text, its style and paragraph shape, and its character
/// shape runs (character index, shape).
struct Line {
    text: String,
    para_shape: u16,
    style: u8,
    runs: Vec<(usize, u32)>,
}

impl Line {
    fn new(paragraph: &::rhwp::model::paragraph::Paragraph) -> Self {
        Line { text: String::new(), para_shape: paragraph.para_shape_id, style: paragraph.style_id, runs: Vec::new() }
    }

    /// Appends `text` in character shape `shape`.
    fn push(&mut self, text: &str, shape: u32) {
        if text.is_empty() {
            return;
        }
        if self.runs.last().is_none_or(|run| run.1 != shape) {
            self.runs.push((self.text.chars().count(), shape));
        }
        self.text.push_str(text);
    }
}

/// The character shape of a paragraph's character `index` (or of its end).
fn shape_at(paragraph: &::rhwp::model::paragraph::Paragraph, index: usize) -> u32 {
    let position = paragraph.char_offsets.get(index).copied().unwrap_or(u32::MAX);
    paragraph.char_shapes.iter().take_while(|shape| shape.start_pos <= position).last()
        .or(paragraph.char_shapes.first()).map_or(0, |shape| shape.char_shape_id)
}

impl EngineDocument {
    pub(super) fn convert_table_to_text(&mut self, address: TableAddress, delimiter: &TableDelimiter) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let anchor = address.anchor;
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let joiner = delimiter.joiner().ok_or(UnsupportedContent)?;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let owner = body_paragraph(&self.core, anchor).ok_or(InvalidRange)?;
        if self.core.page_count() != 1 || document.sections.len() != 1 || section.section_def.text_direction != 0
            || !simple_table_anchor(&self.core, address) || address.control + 1 != owner.controls.len()
            || owner.numbering_restart.is_some()
            || owner.ctrl_data_records.get(address.control).is_some_and(Option::is_some)
            || section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
                .any(|control| matches!(control, Control::ColumnDef(columns) if columns.column_count > 1))
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || table.row_count == 0 || table.col_count == 0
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
        // Hangul (12-14) writes each row's cells one after another, a cell's later paragraphs as
        // paragraphs of their own, with the delimiter in the shape of the end of the cell before
        // it; a paragraph takes the style and shapes of the cell paragraph it starts with, and
        // every character keeps its shape.
        let mut rows: Vec<Line> = Vec::new();
        for cells in table.cells.chunks_exact(usize::from(table.col_count)) {
            let lead = cells.first().and_then(|cell| cell.paragraphs.first()).ok_or(UnsupportedContent)?;
            let mut line = Line::new(lead);
            for (column, cell) in cells.iter().enumerate() {
                // HWP's ordinary LIST_HEADER includes the cell width followed by nine zero bytes.
                let ordinary_extension = cell.raw_list_extra.is_empty() ||
                    cell.raw_list_extra.len() == 13 && cell.raw_list_extra[..4] == cell.width.to_le_bytes()
                        && cell.raw_list_extra[4..].iter().all(|byte| *byte == 0);
                if !ordinary_extension || cell.paragraphs.is_empty() {
                    return Err(UnsupportedContent);
                }
                for (index, paragraph) in cell.paragraphs.iter().enumerate() {
                    if paragraph.column_type != ColumnBreakType::None || paragraph.numbering_restart.is_some()
                        || !paragraph.controls.is_empty() || paragraph.char_offsets.len() != paragraph.text.chars().count()
                        || paragraph.text.chars().any(|ch| (ch.is_control() && ch != '\t') || ch == '\u{fffc}')
                    {
                        return Err(UnsupportedContent);
                    }
                    if index > 0 {
                        rows.push(std::mem::replace(&mut line, Line::new(paragraph)));
                    }
                    let mut buffer = [0; 4];
                    for (offset, ch) in paragraph.text.chars().enumerate() {
                        line.push(ch.encode_utf8(&mut buffer), shape_at(paragraph, offset));
                    }
                }
                if column + 1 < cells.len() {
                    let end = cell.paragraphs.last().and_then(|paragraph| paragraph.char_shapes.last());
                    line.push(joiner, end.map_or(0, |shape| shape.char_shape_id));
                }
            }
            rows.push(line);
        }
        if rows.iter().any(|row| row.text.len() > 4096) {
            return Err(UnsupportedContent);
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
            for _ in 1..rows.len() {
                core.split_paragraph_native(anchor.section, anchor.paragraph, 0, None).map_err(|_| EditFailed)?;
            }
            for (index, row) in rows.iter().enumerate() {
                let target = crate::BodyParagraph { paragraph: anchor.paragraph + index, ..anchor };
                if row.text.is_empty() {
                    continue;
                }
                // The row takes its cells' shapes before its text is laid out.
                let paragraph = &mut core.document_mut().sections[anchor.section].paragraphs[target.paragraph];
                paragraph.para_shape_id = row.para_shape;
                paragraph.style_id = row.style;
                paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: row.runs[0].1 }];
                core.insert_text_native(target.section, target.paragraph, 0, &row.text).map_err(|_| EditFailed)?;
                require_body_text(core, target, &row.text)?;
                let count = row.text.chars().count();
                for (position, &(from, shape)) in row.runs.iter().enumerate().skip(1) {
                    let to = row.runs.get(position + 1).map_or(count, |next| next.0);
                    core.set_char_shape_id_native(target.section, target.paragraph, from, to, shape).map_err(|_| EditFailed)?;
                }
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
        let last = rows.last().ok_or(EditFailed)?;
        let caret = TextPosition { paragraph: crate::BodyParagraph { paragraph: anchor.paragraph + rows.len() - 1, ..anchor }, byte: last.text.len() };
        Ok(AppliedEdit { changed: true, affected_from: anchor, insertion_end: Some(caret) })
    }
}
