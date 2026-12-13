//! 문자열을 표로. Hangul 2024 (private COM instance, 12-13) splits each selected paragraph into
//! the cells of one row by the chosen 분리 방법, pads short rows with empty cells, and puts the
//! table in the first selected paragraph with no empty paragraph after it. That paragraph takes
//! 바탕글 (style 0, paraPrIDRef 0, charPrIDRef 0) whatever the text's style; the cells keep each
//! paragraph's own style and shapes. The table is the one 표 만들기 makes (cells of 282, CENTER),
//! saved with `numberingType="TABLE"`, `pageBreak="CELL"`, `repeatHeader="1"`,
//! `flowWithText="1"` and `horzRelTo="COLUMN"`.
use ::rhwp::model::shape::{HorzRelTo, ObjectNumberingType};
use ::rhwp::model::table::Table;
use ::rhwp::model::paragraph::CharShapeRef;

use super::{
    body_paragraph, body_table, editable_paragraph, has_unmapped_annotations, preservation, replace_body_scalars,
    require_body_text, ColumnBreakType, Control, EngineDocument,
};
use crate::{AppliedEdit, BodyParagraph, CellParagraph, CellTextRange, EditDocumentError, TableAddress, TableDelimiter, TextPosition};

/// The most rows and columns 문자열을 표로 makes in Jueony.
const MAX_AXIS: usize = 32;

/// One selected paragraph: its cells, each with the character shape of its text, and the
/// paragraph's style and shape the cells take.
struct Row {
    scalars: usize,
    cells: Vec<(String, u32)>,
    para_shape: u16,
    style: u8,
}

/// The character shape of a paragraph's character `index` (or of its end).
fn shape_at(paragraph: &::rhwp::model::paragraph::Paragraph, index: usize) -> u32 {
    let position = paragraph.char_offsets.get(index).copied().unwrap_or(u32::MAX);
    paragraph.char_shapes.iter().take_while(|shape| shape.start_pos <= position).last()
        .or(paragraph.char_shapes.first()).map_or(0, |shape| shape.char_shape_id)
}

impl EngineDocument {
    pub(super) fn convert_tabular_text(
        &mut self, start: TextPosition, end: TextPosition, delimiter: &TableDelimiter, keep: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let first = start.paragraph;
        let last = end.paragraph;
        if start.byte != 0 || first.section != last.section || first.paragraph > last.paragraph
            || end.byte == 0 && first == last
            || last.paragraph - first.paragraph >= MAX_AXIS || self.core.page_count() != 1
            || matches!(delimiter, TableDelimiter::Text(text) if !crate::usable_delimiter_text(text))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if editable_paragraph(&self.core, last)?.text.len() != end.byte {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        let section = &document.sections[first.section];
        if document.sections.len() != 1 || section.section_def.text_direction != 0
            || !preservation::raw_section_can_rebuild(section, &preservation::copy_section_model(section))
            || !preservation::doc_info_can_rebuild(document)
            || section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
                .any(|control| matches!(control, Control::ColumnDef(columns) if columns.column_count > 1))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let (normal_para, normal_char) = document.new_cell_shapes();
        let mut rows = Vec::new();
        for paragraph in first.paragraph..=last.paragraph {
            let source = editable_paragraph(&self.core, BodyParagraph { paragraph, ..first })?;
            let scalars = source.text.chars().count();
            if has_unmapped_annotations(source) || source.text.len() > 4096
                || source.text.chars().any(|ch| (ch.is_control() && ch != '\t') || ch == '\u{fffc}')
                || source.char_offsets.len() != scalars
                || source.numbering_restart.is_some()
                || (paragraph != first.paragraph && (!source.controls.is_empty()
                    || source.column_type != ColumnBreakType::None || source.raw_break_type != 0))
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let ranges = delimiter.split_cells(&source.text, keep);
            if ranges.len() > MAX_AXIS {
                return Err(EditDocumentError::InvalidTableSize);
            }
            let mut cells = Vec::new();
            for range in ranges {
                // Each cell takes the character shape of its text (Hangul: "가나" plain and "다라"
                // bold became a plain and a bold cell). Jueony gives a cell one shape.
                let from = source.text[..range.start].chars().count();
                let count = source.text[range.clone()].chars().count();
                let shape = shape_at(source, from);
                if (from..from + count).any(|index| shape_at(source, index) != shape) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                cells.push((source.text[range].to_owned(), shape));
            }
            rows.push(Row { scalars, cells, para_shape: source.para_shape_id, style: source.style_id });
        }
        let row_count = rows.len() as u16;
        let column_count = rows.iter().map(|row| row.cells.len()).max().ok_or(EditDocumentError::InvalidTableSize)? as u16;
        let paragraph_count = section.paragraphs.len();
        self.atomic_edit(|core| {
            for (offset, row) in rows.iter().enumerate() {
                let target = BodyParagraph { paragraph: first.paragraph + offset, ..first };
                replace_body_scalars(core, target, 0..row.scalars, "")?;
                require_body_text(core, target, "")?;
            }
            for _ in 1..row_count {
                core.merge_paragraph_native(first.section, first.paragraph + 1).map_err(|_| EditDocumentError::EditFailed)?;
            }
            core.create_table_native(first.section, first.paragraph, 0, row_count, column_count)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let paragraph = body_paragraph(core, first).ok_or(EditDocumentError::EditFailed)?;
            let control = paragraph.controls.iter().position(|control| matches!(control, Control::Table(_)))
                .ok_or(EditDocumentError::EditFailed)?;
            let table = TableAddress { anchor: first, control };
            let created = body_table(core, table).ok_or(EditDocumentError::EditFailed)?;
            // Native table insertion leaves a new empty paragraph below the table.
            if (created.row_count, created.col_count) != (row_count, column_count)
                || core.document().sections[first.section].paragraphs.len() != paragraph_count + 2 - rows.len()
            {
                return Err(EditDocumentError::EditFailed);
            }
            {
                let paragraphs = &mut core.document_mut().sections[first.section].paragraphs;
                // The table's paragraph and the empty one about to join it take 바탕글.
                for paragraph in &mut paragraphs[first.paragraph..=first.paragraph + 1] {
                    paragraph.para_shape_id = normal_para;
                    paragraph.style_id = 0;
                    for shape in &mut paragraph.char_shapes {
                        shape.char_shape_id = normal_char;
                    }
                }
                let Some(Control::Table(made)) = paragraphs[first.paragraph].controls.get_mut(control) else {
                    return Err(EditDocumentError::EditFailed);
                };
                like_hanguls_text_table(made);
                // 표 만들기 gives new cells 바탕글's shapes; 문자열을 표로 keeps each paragraph's own.
                for (index, cell) in made.cells.iter_mut().enumerate() {
                    let row = &rows[index / usize::from(column_count)];
                    let Some((_, char_shape)) = row.cells.get(index % usize::from(column_count)) else { continue };
                    for paragraph in &mut cell.paragraphs {
                        paragraph.para_shape_id = row.para_shape;
                        paragraph.style_id = row.style;
                        for shape in &mut paragraph.char_shapes {
                            shape.char_shape_id = *char_shape;
                        }
                    }
                }
            }
            // Hangul adds no paragraph after the table: the next paragraph follows it directly.
            core.merge_paragraph_native(first.section, first.paragraph + 1).map_err(|_| EditDocumentError::EditFailed)?;
            if let Some(host) = core.document_mut().sections[first.section].paragraphs.get_mut(first.paragraph) {
                host.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: normal_char }];
            }
            for (row_index, row) in rows.iter().enumerate() {
                for (column, (value, _)) in row.cells.iter().enumerate() {
                    let cell = CellParagraph { table, row: row_index as u16, column: column as u16, paragraph: 0 };
                    let range = CellTextRange { paragraph: cell, bytes: 0..0 };
                    if value.is_empty() {
                        // An empty cell is laid out again in its row's shapes, as typing would.
                        Self::replace_cell_text_in(core, range, " ")?;
                        Self::replace_cell_text_in(core, CellTextRange { paragraph: cell, bytes: 0..1 }, "")?;
                    } else {
                        Self::replace_cell_text_in(core, range, value)?;
                    }
                }
            }
            if core.document().sections[first.section].paragraphs.len() != paragraph_count + 1 - rows.len()
                || core.page_count() != 1
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(start) })
    }
}

/// The object attributes Hangul 2024 saves on a table 문자열을 표로 made: numbered as a table,
/// placed from the column, kept in the page, and split at the page edge repeating title rows.
fn like_hanguls_text_table(table: &mut Table) {
    super::table_creation::split_at_page_edge_like_hangul(table);
    table.common.numbering_type = ObjectNumberingType::Table;
    table.common.horz_rel_to = HorzRelTo::Column;
    table.common.flow_with_text = true;
    // HWP object attributes: bits 8-9 horizontal base (2 = column), bit 13 keep in page, bits
    // 26-28 numbering kind (2 = table). The HWP writer reuses the control's stored first four bytes.
    let attr = (table.common.attr & !(0x03 << 8) & !(0x07 << 26)) | (2 << 8) | (1 << 13) | (2 << 26);
    table.common.attr = attr;
    table.attr = attr;
    if let Some(flags) = table.raw_ctrl_data.get_mut(0..4) {
        flags.copy_from_slice(&attr.to_le_bytes());
    }
}
