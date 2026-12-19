//! 표 안에 표 만들기 (Ctrl+N,T in a cell): a new table inside a body table's cell, placed as
//! Hangul 2024 places one. Hangul splits the cell paragraph at the caret and gives the table a
//! paragraph of its own between the two halves; in an empty paragraph the table comes first and
//! an empty paragraph follows it. The new table spans the cell's text width less its outer
//! margins, in equal columns.
use ::rhwp::document_core::{TableColumnWidths, TableCreationOptions};
use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{HorzRelTo, ObjectNumberingType};
use ::rhwp::model::style::ParaShape;
use ::rhwp::model::table::{Table, TablePageBreak};

use super::{body_table, unmerged_cell, EngineDocument};
use crate::{CellParagraph, CellTextPosition, DocumentFormat, EditDocumentError, NestedTableAddress};

/// The largest nested table this makes, as the nested table edits accept.
const MAX_ROWS: u16 = 50;
const MAX_COLUMNS: u16 = 20;

/// Rows, columns and the cell paragraph texts around the nested table at `address`.
fn nested_shape(document: &EngineDocument, parent: CellParagraph) -> Option<(u16, u16, Vec<String>, Vec<u32>)> {
    let table = body_table(&document.core, parent.table)?;
    let (_, cell) = unmerged_cell(table, parent.row, parent.column).ok()?;
    let host = cell.paragraphs.get(parent.paragraph)?;
    let [Control::Table(nested)] = host.controls.as_slice() else { return None };
    let texts = cell.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
    let widths = nested.cells.iter().filter(|cell| cell.row == 0).map(|cell| cell.width).collect();
    Some((nested.row_count, nested.col_count, texts, widths))
}

/// The line width Hangul 2024 stores for a cell paragraph without margins or indent: the cell's
/// text width (cell width less its inner margins) rounded down to a multiple of 4 HWPUNIT
/// (measured: 20977 → 19956, 6463 → 5440, 13984 → 12964, 4132 → 3112).
fn hangul_line_width(cell_width: i64, left: i16, right: i16) -> Option<i32> {
    let width = cell_width - i64::from(left) - i64::from(right);
    i32::try_from(width - width.rem_euclid(4)).ok().filter(|width| *width > 0)
}

/// Gives every line of `paragraph` the width Hangul stores, when its paragraph shape has no
/// margins or indent (the width then is the same for every line).
fn store_hangul_width(paragraph: &mut Paragraph, width: Option<i32>, shapes: &[ParaShape]) {
    let plain = shapes.get(usize::from(paragraph.para_shape_id))
        .is_some_and(|shape| shape.margin_left == 0 && shape.margin_right == 0 && shape.indent == 0);
    if let (true, Some(width)) = (plain, width) {
        for line in &mut paragraph.line_segs {
            line.segment_width = width;
        }
    }
}

/// Places the new table at `paragraphs[host]` as Hangul 2024 places its own table in a cell: it
/// moves with the text and is placed from the cell's column (a table placed from its paragraph,
/// as the engine makes body tables, Hangul draws over the cell's other text), numbered as a
/// table, split at a page edge cell by cell (`pageBreak="CELL"`) with 제목 줄 자동 반복 on (the
/// engine's table creation already gives its cells' lines the width Hangul stores, patch `-ue`).
/// The cell's line positions follow one another as
/// Hangul stores them: the table's line takes its height and outer margins and no width, the
/// next line starts below it. The other paragraphs `touched` get the width Hangul stores for a
/// line `text_width` wide.
fn place_in_cell(paragraphs: &mut [Paragraph], host: usize, touched: &[usize], text_width: Option<i32>, shapes: &[ParaShape]) {
    let mut extent = None;
    if let Some(Control::Table(table)) = paragraphs.get_mut(host).and_then(|paragraph| paragraph.controls.first_mut()) {
        table.common.flow_with_text = true;
        table.common.horz_rel_to = HorzRelTo::Column;
        table.common.numbering_type = ObjectNumberingType::Table;
        // HWP keeps these in the control's attribute bits (the numbering category is bits
        // 26-28, 2 for a table); the stored control record of the engine's body table would
        // otherwise be written as it was.
        table.common.attr = (table.common.attr & !(0x07 << 26)) | (2 << 26);
        table.raw_ctrl_data.clear();
        // HWPX "CELL" is the engine's row break (HWP table attribute bits 0-1 = 2, bit 2 the
        // repeat); with no title cell the repeat repeats nothing.
        table.page_break = TablePageBreak::RowBreak;
        table.repeat_header = true;
        table.raw_table_record_attr = (table.raw_table_record_attr & !0x07) | 0x06;
        extent = Some(i32::from(table.outer_margin_top) + table.common.height as i32 + i32::from(table.outer_margin_bottom));
    }
    let Some(extent) = extent else { return };
    for &index in touched {
        if let Some(paragraph) = paragraphs.get_mut(index) {
            store_hangul_width(paragraph, text_width, shapes);
        }
    }
    let mut position = 0;
    for (index, paragraph) in paragraphs.iter_mut().enumerate() {
        let Some(first) = paragraph.line_segs.first().map(|line| line.vertical_pos) else { continue };
        for line in &mut paragraph.line_segs {
            line.vertical_pos = line.vertical_pos - first + position;
        }
        let Some(last) = paragraph.line_segs.last_mut() else { continue };
        if index == host {
            last.segment_width = 0;
            position = last.vertical_pos + extent;
        } else {
            position = last.vertical_pos + last.line_height + last.line_spacing;
        }
    }
}

/// Hangul stores a table's height as its rows need it: each row as tall as its tallest cell's
/// lines plus the cell's inner margins (at least the cell's own height). A cell holding a new
/// table needs more, so the table grows to it. Tables with cells spanning rows keep their height.
pub(super) fn grow_to_content(table: &mut Table) {
    if table.cells.iter().any(|cell| cell.row_span != 1) {
        return;
    }
    let mut rows = vec![0i64; usize::from(table.row_count)];
    for cell in &table.cells {
        let Some(row) = rows.get_mut(usize::from(cell.row)) else { return };
        let padding = if cell.apply_inner_margin { cell.padding } else { table.padding };
        let lines = cell.paragraphs.last().and_then(|paragraph| paragraph.line_segs.last())
            .map_or(0, |line| i64::from(line.vertical_pos) + i64::from(line.line_height));
        let needed = (lines + i64::from(padding.top) + i64::from(padding.bottom)).max(i64::from(cell.height));
        *row = (*row).max(needed);
    }
    let Ok(height) = u32::try_from(rows.iter().sum::<i64>()) else { return };
    if height > table.common.height {
        table.common.height = height;
        if table.raw_ctrl_data.len() >= 20 {
            table.raw_ctrl_data[16..20].copy_from_slice(&height.to_le_bytes());
        }
    }
}

/// The width text has in the paragraph's holder: a cell's or text box's inner width.
fn holder_width(holder: &Control, cell: usize) -> Option<(i64, Option<i32>)> {
    match holder {
        Control::Table(table) => {
            let cell = table.cells.get(cell)?;
            let padding = if cell.apply_inner_margin { cell.padding } else { table.padding };
            let inner = i64::from(cell.width) - i64::from(padding.left) - i64::from(padding.right);
            Some((inner, hangul_line_width(i64::from(cell.width), padding.left, padding.right)))
        }
        Control::Shape(shape) => {
            let drawing = shape.drawing()?;
            let text_box = drawing.text_box.as_ref()?;
            let width = if drawing.shape_attr.current_width > 0 { drawing.shape_attr.current_width } else { shape.common().width };
            let inner = i64::from(width) - i64::from(text_box.margin_left) - i64::from(text_box.margin_right);
            Some((inner, i32::try_from(inner - inner.rem_euclid(4)).ok()))
        }
        _ => None,
    }
}

impl EngineDocument {
    /// The same in any cell (merged, or of a table in a cell, at any depth) and in a text box,
    /// whatever else its paragraph holds. Returns the paragraph of the holder that holds the new
    /// table, which is its only control.
    pub(crate) fn insert_table_in_story(
        &mut self, place: &super::character_conversion::Place, byte: usize, rows: u16, columns: u16,
    ) -> Result<usize, EditDocumentError> {
        use super::character_conversion::{place_paragraph, Place};
        use EditDocumentError::{EditFailed, InvalidRange, InvalidTableSize, ParagraphNotFound, UnsupportedContent};
        if !(1..=MAX_ROWS).contains(&rows) || !(1..=MAX_COLUMNS).contains(&columns) {
            return Err(InvalidTableSize);
        }
        let Place::Story { anchor, path } = place else { return Err(UnsupportedContent) };
        let (&(control, cell, index), outer) = path.split_last().ok_or(InvalidRange)?;
        let holder_at = match outer.split_last() {
            Some(_) => Place::Story { anchor: *anchor, path: outer.to_vec() },
            None => Place::Body(*anchor),
        };
        let target = place_paragraph(&self.core, place).ok_or(ParagraphNotFound)?;
        let offset = super::story_object::logical_offset(target, byte).ok_or(InvalidRange)?;
        let (empty, scalar) = (target.text.is_empty() && target.controls.is_empty(), target.text[..byte].chars().count());
        let shape = target.char_shape_id_at(scalar.saturating_sub(1));
        let holder = place_paragraph(&self.core, &holder_at).and_then(|host| host.controls.get(control)).ok_or(ParagraphNotFound)?;
        if matches!(holder, Control::Table(table) if table.common.locked || table.cells.get(cell).is_some_and(|cell| cell.cell_protect())) {
            return Err(UnsupportedContent);
        }
        let (inner, text_width) = holder_width(holder, cell).ok_or(UnsupportedContent)?;
        // Hangul: the text width less the new table's outer margins (283 each side).
        let column = u32::try_from(inner - 2 * 283).ok().filter(|width| *width >= u32::from(columns) * 600)
            .ok_or(UnsupportedContent)? / u32::from(columns);
        let section = anchor.section;
        self.atomic_edit(|core| {
            // The engine makes tables only in the body: one is made in a paragraph added at the end
            // of the section, and what was added goes away again.
            let body = &core.document().sections.get(section).ok_or(ParagraphNotFound)?.paragraphs;
            let (count, last_lines) = (body.len(), body[body.len() - 1].line_segs.clone());
            core.insert_paragraph_native(section, count).map_err(|_| EditFailed)?;
            {
                let added = &mut core.document_mut().sections[section].paragraphs[count];
                (added.para_shape_id, added.style_id) = (0, 0);
                added.set_single_char_shape(0);
            }
            let options = TableCreationOptions {
                column_widths: Some(TableColumnWidths::Absolute(vec![column; usize::from(columns)])),
                ..TableCreationOptions::default()
            };
            let reply = core.create_table_with_options_native(section, count, 0, rows, columns, &options).map_err(|_| UnsupportedContent)?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let made = reply["paraIdx"].as_u64().and_then(|index| usize::try_from(index).ok()).ok_or(EditFailed)?;
            let mut host = core.document().sections[section].paragraphs.get(made).cloned().ok_or(EditFailed)?;
            if made < count || !matches!(host.controls.as_slice(), [Control::Table(_)]) {
                return Err(EditFailed);
            }
            while core.document().sections[section].paragraphs.len() > count {
                let last = core.document().sections[section].paragraphs.len() - 1;
                core.delete_paragraph_native(section, last).map_err(|_| EditFailed)?;
            }
            core.document_mut().sections[section].paragraphs[count - 1].line_segs = last_lines;
            let shapes = core.document().doc_info.para_shapes.clone();
            let steps: Vec<_> = outer.to_vec();
            let control = core.inner_paragraph_mut_native(section, anchor.paragraph, &steps)
                .and_then(|host| host.controls.get_mut(control)).ok_or(EditFailed)?;
            let paragraphs = match &mut *control {
                Control::Table(table) => &mut table.cells.get_mut(cell).ok_or(EditFailed)?.paragraphs,
                Control::Shape(shape) => {
                    &mut shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()).ok_or(EditFailed)?.paragraphs
                }
                _ => return Err(EditFailed),
            };
            let source = paragraphs.get_mut(index).ok_or(EditFailed)?;
            host.para_shape_id = source.para_shape_id;
            host.style_id = source.style_id;
            if let (Some(first), Some(id)) = (host.char_shapes.first_mut(), shape) {
                first.char_shape_id = id;
            }
            let (at, touched) = if empty {
                let rest = source.clone();
                paragraphs.splice(index..=index, [host, rest]);
                (index, vec![index + 1])
            } else {
                source.align_ctrl_data_records();
                let rest = source.split_at(offset);
                paragraphs.splice(index + 1..index + 1, [host, rest]);
                (index + 1, vec![index, index + 2])
            };
            place_in_cell(paragraphs, at, &touched, text_width, &shapes);
            if let Control::Table(table) = control {
                grow_to_content(table);
            }
            for row in touched {
                let mut steps = path.clone();
                if let Some(last) = steps.last_mut() {
                    last.2 = row;
                }
                super::text_format::relayout_story(core, &Place::Story { anchor: *anchor, path: steps }, true)?;
            }
            Ok(at)
        })
    }

    /// Puts a `rows` × `columns` table in the cell paragraph of `at`, split at its caret. Returns
    /// where the new table is. It must survive HWP and HWPX saves, or nothing changes.
    pub(crate) fn insert_table_in_cell(
        &mut self, at: CellTextPosition, rows: u16, columns: u16,
    ) -> Result<NestedTableAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, InvalidTableSize, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        if !(1..=MAX_ROWS).contains(&rows) || !(1..=MAX_COLUMNS).contains(&columns) {
            return Err(InvalidTableSize);
        }
        let parent = at.paragraph;
        let anchor = parent.table.anchor;
        let (cell_index, offset, inner_width, text_width, before, after) = {
            let table = body_table(&self.core, parent.table).ok_or(ParagraphNotFound)?;
            if table.common.locked {
                return Err(UnsupportedContent);
            }
            let (index, cell) = unmerged_cell(table, parent.row, parent.column)?;
            if cell.cell_protect() || cell.field_name.is_some() {
                return Err(UnsupportedContent);
            }
            let paragraph = cell.paragraphs.get(parent.paragraph).ok_or(ParagraphNotFound)?;
            if !paragraph.controls.is_empty() || !paragraph.field_ranges.is_empty() {
                return Err(UnsupportedContent);
            }
            let before = paragraph.text.get(..at.byte).ok_or(InvalidRange)?;
            let padding = if cell.apply_inner_margin { cell.padding } else { table.padding };
            // Hangul: the cell's text width less the new table's outer margins (283 each side).
            let inner = i64::from(cell.width) - i64::from(padding.left) - i64::from(padding.right) - 2 * 283;
            let text_width = hangul_line_width(i64::from(cell.width), padding.left, padding.right);
            (index, before.chars().count(), inner, text_width, before.to_owned(), paragraph.text[at.byte..].to_owned())
        };
        let column = u32::try_from(inner_width).ok().filter(|width| *width >= u32::from(columns) * 600)
            .ok_or(UnsupportedContent)? / u32::from(columns);
        let widths = vec![column; usize::from(columns)];

        // The engine makes tables only in the body: make one in a copy of this document, after
        // the outer table's paragraph, and take it with any border it added.
        let mut scratch = Self::open(&self.encode(DocumentFormat::Hwpx).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
        scratch.core.set_document(self.core.document().clone());
        let options = TableCreationOptions {
            column_widths: Some(TableColumnWidths::Absolute(widths.clone())),
            ..TableCreationOptions::default()
        };
        let reply = scratch.core.create_table_with_options_native(anchor.section, anchor.paragraph, 0, rows, columns, &options)
            .map_err(|_| UnsupportedContent)?;
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
        let host_index = reply["paraIdx"].as_u64().and_then(|index| usize::try_from(index).ok()).ok_or(EditFailed)?;
        let made = scratch.core.document();
        let mut host = made.sections.get(anchor.section).and_then(|section| section.paragraphs.get(host_index)).cloned().ok_or(EditFailed)?;
        if !matches!(host.controls.as_slice(), [Control::Table(_)]) {
            return Err(EditFailed);
        }
        let mut staged = self.core.document().clone();
        let borders = &made.doc_info.border_fills;
        if borders.len() != staged.doc_info.border_fills.len() {
            if borders.len() != staged.doc_info.border_fills.len() + 1 {
                return Err(EditFailed);
            }
            staged.doc_info.border_fills.push(borders[borders.len() - 1].clone());
            staged.doc_info.raw_stream = None;
        }
        let section = staged.sections.get_mut(anchor.section).ok_or(EditFailed)?;
        let Some(Control::Table(outer)) = section.paragraphs.get_mut(anchor.paragraph).and_then(|p| p.controls.get_mut(parent.table.control)) else {
            return Err(EditFailed);
        };
        let cell = outer.cells.get_mut(cell_index).ok_or(EditFailed)?;
        let source = cell.paragraphs.get_mut(parent.paragraph).ok_or(EditFailed)?;
        // The table's paragraph takes the cell paragraph's shapes, as Hangul's does; the new
        // table's own cells keep 바탕글 and its shapes, as the engine makes them (Hangul 2024 does
        // not pass the caret paragraph's shapes into a new table's cells, measured 12-13).
        host.para_shape_id = source.para_shape_id;
        host.style_id = source.style_id;
        if let (Some(shape), Some(id)) = (host.char_shapes.first_mut(), source.char_shape_id_at(offset)) {
            shape.char_shape_id = id;
        }
        // Hangul stores the cell's text width for the paragraphs around the table (the empty one
        // after it, or the two halves), where the engine's new table cell had its own width.
        let (table_paragraph, touched) = if source.text.is_empty() {
            let empty = source.clone();
            cell.paragraphs.splice(parent.paragraph..=parent.paragraph, [host, empty]);
            (parent.paragraph, vec![parent.paragraph + 1])
        } else {
            let rest = source.split_at(offset);
            cell.paragraphs.splice(parent.paragraph + 1..parent.paragraph + 1, [host, rest]);
            (parent.paragraph + 1, vec![parent.paragraph, parent.paragraph + 2])
        };
        place_in_cell(&mut cell.paragraphs, table_paragraph, &touched, text_width, &staged.doc_info.para_shapes);
        grow_to_content(outer);
        section.raw_stream = None;

        let address = NestedTableAddress { parent: CellParagraph { paragraph: table_paragraph, ..parent }, control: 0 };
        let mut texts = Vec::new();
        {
            let table = body_table(&self.core, parent.table).ok_or(EditFailed)?;
            let (_, cell) = unmerged_cell(table, parent.row, parent.column).map_err(|_| EditFailed)?;
            for (index, paragraph) in cell.paragraphs.iter().enumerate() {
                if index == parent.paragraph {
                    if before.is_empty() && after.is_empty() {
                        texts.extend([String::new(), String::new()]);
                    } else {
                        texts.extend([before.clone(), String::new(), after.clone()]);
                    }
                } else {
                    texts.push(paragraph.text.clone());
                }
            }
        }
        let expected = (rows, columns, texts, widths);
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<NestedTableAddress, EditDocumentError> {
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let shape = nested_shape(candidate, address.parent).ok_or(EditFailed)?;
                (shape == expected && candidate.nested_tables_in_cell(address.parent).is_ok_and(|found| found == [address]))
                    .then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(address)
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyParagraph, CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_table_goes_into_a_cell_as_hanguls() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(41954)).unwrap().table;
        let cell = |column, paragraph| CellParagraph { table, row: 0, column, paragraph };
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..0 }, "12").unwrap();

        // An empty cell: the table, then an empty paragraph (Hangul 2024, measured).
        let nested = doc.insert_table_in_cell(CellTextPosition { paragraph: cell(0, 0), byte: 0 }, 1, 3).unwrap();
        assert_eq!(nested.parent, cell(0, 0));
        assert_eq!(doc.cell_paragraph_text(cell(0, 1)), Ok(""));
        // Text: split at the caret, the table between the halves.
        let between = doc.insert_table_in_cell(CellTextPosition { paragraph: cell(1, 0), byte: 1 }, 2, 2).unwrap();
        assert_eq!(between.parent, cell(1, 1));
        assert_eq!(doc.cell_paragraph_text(cell(1, 0)), Ok("1"));
        assert_eq!(doc.cell_paragraph_text(cell(1, 2)), Ok("2"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.nested_tables_in_cell(cell(0, 0)).unwrap(), [nested], "{format:?}");
            assert_eq!(reopened.nested_tables_in_cell(cell(1, 1)).unwrap(), [between], "{format:?}");
            assert_eq!(reopened.cell_paragraph_text(cell(1, 2)), Ok("2"), "{format:?}");
        }
        // The new table spans the cell's text width less its outer margins, in equal columns:
        // Hangul made 3 × 6463 in a 20977-wide cell.
        let widths = super::nested_shape(&doc.inner, nested.parent).unwrap().3;
        assert_eq!(widths, [6463; 3]);
        assert!(doc.insert_table_in_cell(CellTextPosition { paragraph: cell(1, 0), byte: 0 }, 0, 2).is_err());
    }

    /// Each nested table's page split, title-row repeat, title cells and cell line widths, and
    /// the line widths of every paragraph of the outer table's cells.
    fn nested_settings(doc: &crate::Document) -> Vec<String> {
        use ::rhwp::model::control::Control;
        let mut found = Vec::new();
        for paragraph in &doc.inner.core.document().sections[0].paragraphs {
            for control in &paragraph.controls {
                let Control::Table(outer) = control else { continue };
                for cell in &outer.cells {
                    let widths: Vec<Vec<i32>> = cell.paragraphs.iter()
                        .map(|p| p.line_segs.iter().map(|line| line.segment_width).collect()).collect();
                    found.push(format!("({},{}) lines {widths:?}", cell.row, cell.col));
                    for owner in &cell.paragraphs {
                        let [Control::Table(table)] = owner.controls.as_slice() else { continue };
                        let inner: Vec<Vec<i32>> = table.cells.iter()
                            .map(|c| c.paragraphs.iter().flat_map(|p| p.line_segs.iter().map(|line| line.segment_width)).collect()).collect();
                        found.push(format!(
                            "({},{}) table {:?} repeat={} headers={} lines {inner:?}", cell.row, cell.col,
                            table.page_break, table.repeat_header, table.cells.iter().filter(|c| c.is_header).count(),
                        ));
                    }
                }
            }
        }
        found
    }

    /// Hangul 2024 (measured through COM, 표 만들기 in a cell of a 1×2 table 41954 wide) makes its
    /// table in a cell with `pageBreak="CELL"` and `repeatHeader="1"` and no title cell, and stores
    /// the cell's text width rounded down to 4 for the lines around it: 19956 for the empty
    /// paragraph after a 1×3 table and for "1" and "2" around a 2×2 table in 20977-wide cells,
    /// 5440 in the 1×3 table's 6463-wide cells. Jueony stores the same in HWP and HWPX.
    #[test]
    fn a_table_in_a_cell_takes_hanguls_page_split_title_rows_and_line_widths() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(41954)).unwrap().table;
        let cell = |column, paragraph| CellParagraph { table, row: 0, column, paragraph };
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..0 }, "12").unwrap();
        doc.insert_table_in_cell(CellTextPosition { paragraph: cell(0, 0), byte: 0 }, 1, 3).unwrap();
        doc.insert_table_in_cell(CellTextPosition { paragraph: cell(1, 0), byte: 1 }, 2, 2).unwrap();
        // The 2×2 table's columns are (20977 − 1020 − 566) / 2 = 9695 wide: lines of 8672.
        let expected = [
            "(0,0) lines [[0], [19956]]",
            "(0,0) table RowBreak repeat=true headers=0 lines [[5440], [5440], [5440]]",
            "(0,1) lines [[19956], [0], [19956]]",
            "(0,1) table RowBreak repeat=true headers=0 lines [[8672], [8672], [8672], [8672]]",
        ];
        assert_eq!(nested_settings(&doc), expected);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = doc.encode(format).unwrap();
            assert_eq!(nested_settings(&open_document(&bytes).unwrap()), expected, "{format:?}");
        }
        let hwpx = doc.encode(DocumentFormat::Hwpx).unwrap();
        let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&hwpx).unwrap().read_file("Contents/section0.xml").unwrap();
        // The body table is made so too since 12-13 (patch `-ug` lays it out over pages as Hangul does).
        assert_eq!(section.matches(r#"pageBreak="CELL" repeatHeader="1""#).count(), 3, "the body table and the two tables in cells");
        assert_eq!(section.matches(r#"horzsize="19956""#).count(), 3);
    }

    /// Page split and title-row repeat do not change how a table in a cell is drawn on one page,
    /// and the edits made inside such a table work on Hangul's settings: typing in every cell,
    /// a copy fill along the 1×3 table, and merging and splitting the 2×2 table's first row.
    #[test]
    fn hanguls_settings_keep_tables_in_cells_drawn_and_editable() {
        use ::rhwp::model::control::Control;
        use ::rhwp::model::table::TablePageBreak;
        let mut doc = nested_document();
        let saved = doc.encode(DocumentFormat::Hwpx).unwrap();
        let drawn = open_document(&saved).unwrap().layout(crate::PageRange(0..1)).unwrap();
        let mut plain = open_document(&saved).unwrap();
        let mut staged = plain.inner.core.document().clone();
        let mut cleared = 0;
        for paragraph in &mut staged.sections[0].paragraphs {
            for control in &mut paragraph.controls {
                let Control::Table(outer) = control else { continue };
                for owner in outer.cells.iter_mut().flat_map(|cell| cell.paragraphs.iter_mut()) {
                    if let [Control::Table(table)] = owner.controls.as_mut_slice() {
                        table.page_break = TablePageBreak::None;
                        table.repeat_header = false;
                        cleared += 1;
                    }
                }
            }
        }
        assert_eq!(cleared, 2);
        staged.sections[0].raw_stream = None;
        plain.inner.core.set_document(staged);
        assert_eq!(plain.layout(crate::PageRange(0..1)).unwrap(), drawn, "the same page without Hangul's settings");

        let addresses: Vec<_> = doc.nested_cell_sources().map(|(address, _)| address).collect();
        let fill = crate::NestedTableFill::Copies;
        assert_eq!(doc.preview_nested_table_fill(&addresses[0], (0, 2), fill).unwrap(), ["n1", "n1"]);
        assert_eq!(doc.fill_nested_table(&addresses[0], (0, 2), fill), Ok(2));
        let outer = doc.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        let table = doc.nested_tables_in_cell(CellParagraph { table: outer, row: 0, column: 1, paragraph: 1 }).unwrap()[0];
        doc.merge_nested_table_cells(table, 0, 0, 1).unwrap();
        doc.split_nested_table_cell(table, 0, 0).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            let texts: Vec<String> = reopened.nested_cell_sources().map(|(_, text)| text.to_owned()).collect();
            assert_eq!(texts[..3], ["n1", "n1", "n1"], "{format:?}");
            let settings = nested_settings(&reopened);
            assert_eq!(settings.iter().filter(|line| line.contains("table RowBreak repeat=true headers=0")).count(), 2, "{format:?}: {settings:#?}");
        }
    }

    /// The document `a_table_goes_into_a_cell_as_hanguls` makes, with text typed into every
    /// nested cell (n1, n2, …): what Hangul 2024 was given to open and save again.
    fn nested_document() -> crate::Document {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 1, 2, PageLength(41954)).unwrap().table;
        let cell = |column, paragraph| CellParagraph { table, row: 0, column, paragraph };
        doc.replace_cell_text(CellTextRange { paragraph: cell(1, 0), bytes: 0..0 }, "12").unwrap();
        doc.insert_table_in_cell(CellTextPosition { paragraph: cell(0, 0), byte: 0 }, 1, 3).unwrap();
        doc.insert_table_in_cell(CellTextPosition { paragraph: cell(1, 0), byte: 1 }, 2, 2).unwrap();
        let addresses: Vec<_> = doc.nested_cell_sources().map(|(address, _)| address).collect();
        assert_eq!(addresses.len(), 7);
        for (index, address) in addresses.iter().enumerate() {
            doc.type_nested_cell_text(address, 0..0, &format!("n{}", index + 1)).unwrap();
        }
        doc
    }

    /// The outer table's cell paragraphs: their text, or the nested table they hold with what
    /// Hangul keeps of it.
    fn nested_summary(doc: &crate::Document) -> Vec<String> {
        use ::rhwp::model::control::Control;
        let mut found = Vec::new();
        for paragraph in &doc.inner.core.document().sections[0].paragraphs {
            for control in &paragraph.controls {
                let Control::Table(outer) = control else { continue };
                found.push(format!("outer {}x{}", outer.common.width, outer.common.height));
                for cell in &outer.cells {
                    for owner in &cell.paragraphs {
                        let [Control::Table(table)] = owner.controls.as_slice() else {
                            found.push(format!("({},{}) {:?}", cell.row, cell.col, owner.text));
                            continue;
                        };
                        let cells: Vec<String> = table.cells.iter().map(|inner| {
                            let texts: Vec<&str> = inner.paragraphs.iter().map(|p| p.text.as_str()).collect();
                            format!("{},{} {}x{} {}", inner.row, inner.col, inner.width, inner.height, texts.join("/"))
                        }).collect();
                        found.push(format!(
                            "({},{}) table {}x{} {:?} flow={} tac={} wrap={:?} size={}x{} margins={},{},{},{} cells={cells:?}",
                            cell.row, cell.col, table.row_count, table.col_count, table.common.horz_rel_to,
                            table.common.flow_with_text, table.common.treat_as_char, table.common.text_wrap,
                            table.common.width, table.common.height, table.outer_margin_left, table.outer_margin_right,
                            table.outer_margin_top, table.outer_margin_bottom,
                        ));
                    }
                }
            }
        }
        found
    }

    /// Hangul 2024 opened Jueony's HWP and HWPX of [`nested_document`] (Hwp.exe on the command
    /// line) and saved each again as HWP and HWPX. Every cell paragraph and nested table came
    /// back as Jueony wrote it, now placed in its cell as Hangul places its own nested tables.
    #[test]
    fn hangul_saves_jueonys_nested_tables_back_unchanged() {
        let doc = nested_document();
        let ours = nested_summary(&doc);
        assert_eq!(ours.iter().filter(|line| line.contains("Column flow=true")).count(), 2, "{ours:#?}");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            assert_eq!(nested_summary(&open_document(&doc.encode(format).unwrap()).unwrap()), ours, "{format:?}");
        }
        let resaved: [(&str, &[u8]); 4] = [
            ("HWP as HWP", include_bytes!("../../tests/fixtures/hangul-resaved-nested-hwp.hwp")),
            ("HWP as HWPX", include_bytes!("../../tests/fixtures/hangul-resaved-nested-hwp.hwpx")),
            ("HWPX as HWP", include_bytes!("../../tests/fixtures/hangul-resaved-nested-hwpx.hwp")),
            ("HWPX as HWPX", include_bytes!("../../tests/fixtures/hangul-resaved-nested-hwpx.hwpx")),
        ];
        for (name, bytes) in resaved {
            assert_eq!(nested_summary(&open_document(bytes).unwrap()), ours, "{name}");
        }
    }

    /// Writes [`nested_document`] as `jueony-nested.hwp` and `.hwpx` into the folder named by
    /// JUEONY_NESTED_OUT, for Hangul to open and save again.
    #[test]
    #[ignore]
    fn write_nested_tables_for_hangul() {
        let Ok(folder) = std::env::var("JUEONY_NESTED_OUT") else { return };
        let doc = nested_document();
        for (format, name) in [(DocumentFormat::Hwp, "jueony-nested.hwp"), (DocumentFormat::Hwpx, "jueony-nested.hwpx")] {
            std::fs::write(std::path::Path::new(&folder).join(name), doc.encode(format).unwrap()).unwrap();
        }
    }
}
