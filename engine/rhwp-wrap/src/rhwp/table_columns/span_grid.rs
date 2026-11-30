//! Column edits for one-page HWP body tables whose merged cells tile the grid exactly.
//!
//! HWPX is rejected here. Saving a widened merged table must keep the paragraph
//! IDs of the surviving cells, and the pinned ID-preserving writer accepts only
//! the two-row shape handled by `insert_disjoint_hwpx_column`.

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::ColumnBreakType;
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::DocumentCore;

use super::super::preservation::{
    copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
};
use super::super::table_rows::span_grid::{grid_tracks, rendered_grid_frame, GridTracks, MAX_COLUMNS};
use super::super::table_rows::{simple_table_anchor, take_table};
use super::super::{body_table, EngineDocument};
use super::{layout_state_for_owners, reseal_hwp_width, same_rect, table_metadata};
use crate::{DocumentFormat, EditDocumentError, Rect, TableAddress};

fn found_cell(table: &Table, row: u16, column: u16) -> Option<&Cell> {
    table.cell_index_at(row, column).and_then(|index| table.cells.get(index))
}

fn blank_cell(cell: &Cell) -> bool {
    matches!(cell.paragraphs.as_slice(), [paragraph] if paragraph.text.is_empty()
        && paragraph.char_count <= 1 && paragraph.controls.is_empty()
        && paragraph.numbering_restart.is_none() && paragraph.tab_extended.is_empty()
        && paragraph.column_type == ColumnBreakType::None)
}

/// Checks the model result of inserting a blank column at `index`, or of deleting column `index`.
fn matches_span_column(
    before: &Table, after: &Table, index: u16, width: u32, insert: bool, wanted: &GridTracks,
) -> bool {
    let columns = if insert { before.col_count.checked_add(1) } else { before.col_count.checked_sub(1) };
    let total = if insert {
        before.common.width.checked_add(width)
    } else {
        before.common.width.checked_sub(width)
    };
    if Some(after.col_count) != columns || after.row_count != before.row_count
        || Some(after.common.width) != total || after.common.height != before.common.height
        || table_metadata(before) != table_metadata(after)
        || !grid_tracks(after, insert).is_some_and(|tracks| tracks == *wanted)
    {
        return false;
    }
    let mut covered = vec![false; usize::from(before.row_count)];
    let mut survivors = 0_usize;
    for cell in &before.cells {
        let end = cell.col + cell.col_span;
        let mut moved = cell.clone();
        if insert {
            if cell.col >= index {
                moved.col += 1;
            } else if end > index {
                // A horizontal merge across the boundary grows by the new column.
                moved.col_span += 1;
                moved.width += width;
                for row in cell.row..cell.row + cell.row_span {
                    covered[usize::from(row)] = true;
                }
            }
        } else if cell.col == index && cell.col_span == 1 {
            continue;
        } else if cell.col <= index && end > index {
            // A horizontal merge over the column keeps its content and loses one column.
            moved.col_span -= 1;
            moved.width -= width;
        } else if cell.col > index {
            moved.col -= 1;
        }
        survivors += 1;
        if found_cell(after, moved.row, moved.col).is_none_or(|actual| record_digest(actual) != record_digest(&moved)) {
            return false;
        }
    }
    if !insert {
        return after.cells.len() == survivors;
    }
    let blank: Vec<u16> = (0..before.row_count).filter(|&row| !covered[usize::from(row)]).collect();
    if after.cells.len() != before.cells.len() + blank.len() {
        return false;
    }
    blank.into_iter().all(|row| {
        let Some(new) = found_cell(after, row, index) else { return false };
        let height = wanted.heights[usize::from(row)];
        // The blank cell copies its format from an unmerged cell of the same row.
        let mut sources = before.cells.iter().filter(|cell| cell.row == row && cell.row_span == 1).peekable();
        let fallback = if sources.peek().is_none() { before.cells.first() } else { None };
        (new.row, new.col, new.row_span, new.col_span) == (row, index, 1, 1)
            && sources.chain(fallback).any(|source| {
                record_digest(new) == record_digest(&Cell::new_from_template(index, row, width, height, source))
            })
    })
}

impl EngineDocument {
    /// Inserts a blank column that becomes column `index`. The column count appends a column.
    pub(in crate::rhwp) fn insert_span_grid_column(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        self.edit_span_grid_hwp_column(address, index, true, false)
    }

    /// Deletes column `column`. With `empty_only`, every removed cell must be blank and the last column is kept.
    pub(in crate::rhwp) fn delete_span_grid_column(
        &mut self, address: TableAddress, column: u16, empty_only: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        self.edit_span_grid_hwp_column(address, column, false, empty_only)
    }

    fn edit_span_grid_hwp_column(
        &mut self, address: TableAddress, index: u16, insert: bool, empty_only: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let before = body_table(&self.core, address).ok_or(InvalidRange)?.clone();
        let anchor = address.anchor;
        let model = self.core.document();
        let [section] = model.sections.as_slice() else { return Err(UnsupportedContent) };
        if self.opened_format != Some(DocumentFormat::Hwp) || anchor.section != 0 || self.core.page_count() != 1
            || !simple_table_anchor(&self.core, address)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(UnsupportedContent);
        }
        let tracks = grid_tracks(&before, true).ok_or(UnsupportedContent)?;
        let (rows, columns) = (before.row_count, before.col_count);
        if index > columns || (!insert && (index >= columns || (empty_only && index + 1 >= columns))) {
            return Err(InvalidRange);
        }
        if (insert && usize::from(columns) >= MAX_COLUMNS) || (!insert && columns < 2)
            || (empty_only && before.cells.iter().any(|cell| {
                cell.col == index && cell.col_span == 1 && !blank_cell(cell)
            }))
        {
            return Err(UnsupportedContent);
        }
        // The native insertion copies the displaced column's width, or the last column's when appending.
        let selected = if insert { index.min(columns - 1) } else { index };
        let right = index == columns;
        let width = tracks.widths[usize::from(selected)];
        let new_width = if insert {
            before.common.width.checked_add(width).filter(|width| *width <= i32::MAX as u32)
        } else {
            before.common.width.checked_sub(width)
        }.ok_or(UnsupportedContent)?;
        let mut widths = tracks.widths.clone();
        if insert {
            widths.insert(usize::from(index), width);
        } else {
            widths.remove(usize::from(index));
        }
        let wanted = GridTracks { widths, heights: tracks.heights.clone() };
        let mut expected = before.clone();
        if insert {
            expected.insert_column(selected, right)
        } else {
            expected.delete_column(index)
        }.map_err(|_| UnsupportedContent)?;
        if !matches_span_column(&before, &expected, index, width, insert, &wanted) {
            return Err(UnsupportedContent);
        }

        let old_frame = rendered_grid_frame(&self.core, address, &before, &tracks)?;
        let owners: Vec<(u16, u16)> = before.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        let next_owners: Vec<(u16, u16)> = expected.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        let next_columns = expected.col_count;
        let old_layout = layout_state_for_owners(&self.core, address, rows, columns, None, Some(&owners))?
            .ok_or(UnsupportedContent)?;
        let outside_table = |core: &DocumentCore| {
            let model = core.document();
            let mut section = copy_section_model(&model.sections[anchor.section]);
            take_table(&mut section, address).ok_or(EditFailed)?;
            Ok::<_, EditDocumentError>((
                section_model_digest(&section), other_section_state(model, anchor.section),
                document_resource_state(model),
            ))
        };
        let preserved = outside_table(&self.core)?;
        let expected_digest = record_digest(&expected);
        self.atomic_edit(|core| {
            if insert {
                core.insert_table_column_native(anchor.section, anchor.paragraph, address.control, selected, right)
            } else {
                core.delete_table_column_native(anchor.section, anchor.paragraph, address.control, index)
            }.map_err(|_| EditFailed)?;
            let section = &mut core.document_mut().sections[anchor.section];
            let Control::Table(table) = &mut section.paragraphs[anchor.paragraph].controls[address.control] else {
                return Err(EditFailed);
            };
            if !reseal_hwp_width(table, &before, new_width) || record_digest(table) != expected_digest
                || outside_table(core)? != preserved
            {
                return Err(EditFailed);
            }
            let check = |core: &DocumentCore| -> Result<(), EditDocumentError> {
                let table = body_table(core, address).ok_or(EditFailed)?;
                let frame = rendered_grid_frame(core, address, table, &wanted)?;
                let layout = layout_state_for_owners(
                    core, address, rows, next_columns, Some(old_layout.table.bounds), Some(&next_owners),
                )?.ok_or(UnsupportedContent)?;
                // Only the table's width may change. Everything outside it keeps its place.
                if layout.outside != old_layout.outside || layout.table.page != old_layout.table.page
                    || !same_rect(Rect { width: frame.width, ..old_frame }, frame)
                {
                    return Err(UnsupportedContent);
                }
                Ok(())
            };
            check(core)?;
            let encoded = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| EditFailed)?;
            if !encoded.content_loss().is_empty() {
                return Err(EditFailed);
            }
            let reopened = EngineDocument::open(&encoded.into_bytes()).map_err(|_| EditFailed)?;
            let saved = body_table(&reopened.core, address).ok_or(EditFailed)?;
            if saved.raw_ctrl_seal != Some(record_digest(&saved.common))
                || saved.raw_ctrl_data != expected.raw_ctrl_data
                || record_digest(saved) != expected_digest || outside_table(&reopened.core)? != preserved
            {
                return Err(EditFailed);
            }
            check(&reopened.core)
        })?;
        Ok((rows, next_columns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellParagraph, NewDocument, PageRange, SpanGridEdit};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    /// 3×3: the first row is one title cell and the first column of rows 1–2 is one vertical merge.
    fn fixture() -> EngineDocument {
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        sample.core.create_table_native(0, 0, 0, 3, 3).unwrap();
        let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
        sample.core.merge_table_cells_native(0, 0, address.control, 0, 0, 0, 2).unwrap();
        sample.core.merge_table_cells_native(0, 0, address.control, 1, 0, 2, 0).unwrap();
        for (cell, text) in ["제목🙂", "구분", "가", "나", "다", "라"].into_iter().enumerate() {
            sample.core.insert_text_in_cell_native(0, 0, address.control, cell, 0, 0, text).unwrap();
        }
        let heights = [2000_u32, 2400, 2800];
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        let total: u32 = heights.iter().sum();
        table.common.height = total;
        if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
            bytes.copy_from_slice(&total.to_le_bytes());
        }
        for cell in &mut table.cells {
            let rows = usize::from(cell.row)..usize::from(cell.row + cell.row_span);
            cell.height = heights[rows].iter().sum();
        }
        sample
    }

    fn text(document: &EngineDocument, table: TableAddress, row: u16, column: u16) -> String {
        document.cell_paragraph_text(CellParagraph { table, row, column, paragraph: 0 }).unwrap().to_owned()
    }

    #[test]
    fn n007_span_grid_hwp_column_insert_extends_title_merge_and_reverses() {
        let format = DocumentFormat::Hwp;
        let mut document = EngineDocument::open(&fixture().encode(format).unwrap()).unwrap();
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        let original = document.encode(format).unwrap();
        let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        let widths = body_table(&document.core, address).unwrap().get_column_widths();
        let undo = document.checkpoint().unwrap();
        // Between columns 1 and 2: the title merge crosses the new column and the vertical merge does not.
        assert_eq!(document.edit_span_grid(address, SpanGridEdit::InsertColumn { index: 2 }), Ok((3, 4)));
        let inserted = document.encode(format).unwrap();
        let reopened = EngineDocument::open(&inserted).unwrap();
        let table = body_table(&reopened.core, address).unwrap();
        assert_eq!(table.get_column_widths(), [widths[0], widths[1], widths[2], widths[2]]);
        let title = &table.cells[table.cell_index_at(0, 0).unwrap()];
        assert_eq!((title.row_span, title.col_span, title.paragraphs[0].text.as_str()), (1, 4, "제목🙂"));
        let merged = &table.cells[table.cell_index_at(1, 0).unwrap()];
        assert_eq!((merged.row_span, merged.col_span, merged.paragraphs[0].text.as_str()), (2, 1, "구분"));
        for (row, column, expected) in [(1, 1, "가"), (1, 2, ""), (1, 3, "나"), (2, 1, "다"), (2, 2, ""), (2, 3, "라")] {
            assert_eq!(text(&reopened, address, row, column), expected, "{row},{column}");
        }
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages, document.layout(PageRange(0..1)).unwrap().pages);

        assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteColumn { column: 1, empty_only: true }),
            Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), inserted);
        assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteColumn { column: 2, empty_only: true }), Ok((3, 3)));
        assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0), before_page);
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
    }

    #[test]
    fn n007_span_grid_column_edits_reject_hwpx_and_keep_its_bytes() {
        let format = DocumentFormat::Hwpx;
        let mut document = EngineDocument::open(&fixture().encode(format).unwrap()).unwrap();
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        let before = document.encode(format).unwrap();
        for edit in [SpanGridEdit::InsertColumn { index: 2 }, SpanGridEdit::DeleteColumn { column: 2, empty_only: false }] {
            assert_eq!(document.edit_span_grid(address, edit), Err(EditDocumentError::UnsupportedContent));
        }
        assert_eq!(document.encode(format).unwrap(), before);
    }
}
