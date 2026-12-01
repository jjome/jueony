//! Column edits for one-page body tables whose merged cells tile the grid exactly.
//!
//! HWP keeps its raw table header and is checked by a same-format reopen. HWPX must keep
//! the XML paragraph ID of every surviving cell paragraph. New blank cells get fresh IDs
//! after every ID already used, and saving goes through the ID-preserving table writer.

use std::collections::HashSet;
use std::sync::Arc;

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::ColumnBreakType;
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::DocumentCore;

use super::super::preservation::{
    copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
};
use super::super::table_rows::span_grid::{
    grid_tracks, rendered_grid_frame, verify_grid_save, GridTracks, MAX_COLUMNS,
};
use super::super::table_rows::{simple_table_anchor, take_table};
use super::super::{body_table, EngineDocument};
use super::{
    hwpx_paragraph_id, layout_state_for_owners, reseal_hwp_width, same_rect, supports_bound_hwpx_aux,
    supports_converted_hwpx_aux, table_metadata, HwpxColumnIds, LayoutState,
};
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

/// The XML paragraph IDs of every body paragraph and of every paragraph of the one direct table.
/// `None` when an ID is missing or repeated, or when the section holds another control.
pub(super) fn current_table_ids(core: &DocumentCore) -> Option<(Vec<u32>, Vec<(u16, u16, usize, u32)>)> {
    let [section] = core.document().sections.as_slice() else { return None };
    let body: Vec<u32> = section.paragraphs.iter().map(hwpx_paragraph_id).collect::<Option<_>>()?;
    let mut used = HashSet::new();
    if !body.iter().all(|id| used.insert(*id)) {
        return None;
    }
    let mut table = None;
    for control in section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
        match control {
            Control::SectionDef(_) | Control::ColumnDef(_) => {}
            Control::Table(found) if table.is_none() => table = Some(found),
            _ => return None,
        }
    }
    let mut cells = Vec::new();
    for cell in &table?.cells {
        for (index, paragraph) in cell.paragraphs.iter().enumerate() {
            let id = hwpx_paragraph_id(paragraph).filter(|id| used.insert(*id))?;
            cells.push((cell.row, cell.col, index, id));
        }
    }
    Some((body, cells))
}

/// Saves the HWPX model with every current body and table paragraph ID.
pub(super) fn encode_table_ids(core: &DocumentCore) -> Result<Vec<u8>, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    if !supports_bound_hwpx_aux(core) {
        return Err(UnsupportedContent);
    }
    let (body, cells) = current_table_ids(core).ok_or(UnsupportedContent)?;
    let output = ::rhwp::serializer::hwpx::serialize_hwpx_with_bound_table_cell_ids(core.document(), &body, &cells)
        .map_err(|_| EditFailed)?;
    if !output.content_loss().is_empty() {
        return Err(EditFailed);
    }
    Ok(output.into_bytes())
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


/// The independently computed result of one column edit.
struct ColumnPlan {
    before: Table,
    tracks: GridTracks,
    wanted: GridTracks,
    expected: Table,
    selected: u16,
    right: bool,
}

/// The merged owners whose width the column edit changes. The native edit lays their
/// paragraphs out again at the new width, so only their line records may differ from the model plan.
fn widened_owners(before: &Table, index: u16, insert: bool) -> Vec<(u16, u16)> {
    before.cells.iter().filter(|cell| {
        let end = cell.col + cell.col_span;
        if insert { cell.col < index && end > index } else { cell.col_span > 1 && cell.col <= index && end > index }
    }).map(|cell| (cell.row, cell.col)).collect()
}

/// Copies the line records of the re-laid-out owners from the edited table into the expected one.
/// Every other paragraph field must still match the independently computed result.
fn copy_reflowed_lines(expected: &mut Table, actual: &Table, owners: &[(u16, u16)]) -> Result<(), EditDocumentError> {
    for &(row, column) in owners {
        let (Some(wanted), Some(found)) = (expected.cell_index_at(row, column), actual.cell_index_at(row, column)) else {
            return Err(EditDocumentError::EditFailed);
        };
        let found = &actual.cells[found];
        let wanted = &mut expected.cells[wanted];
        if (wanted.row, wanted.col) != (row, column) || (found.row, found.col) != (row, column)
            || wanted.paragraphs.len() != found.paragraphs.len()
        {
            return Err(EditDocumentError::EditFailed);
        }
        for (before, after) in wanted.paragraphs.iter_mut().zip(&found.paragraphs) {
            before.line_segs.clone_from(&after.line_segs);
            before.source_line_seg_vertical_pos.clone_from(&after.source_line_seg_vertical_pos);
        }
    }
    Ok(())
}

/// Only the table's width may change. Everything outside it keeps its place.
fn verify_column_layout(
    core: &DocumentCore, address: TableAddress, wanted: &GridTracks, old: &LayoutState, old_frame: Rect,
) -> Result<(), EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    let table = body_table(core, address).ok_or(EditFailed)?;
    let frame = rendered_grid_frame(core, address, table, wanted)?;
    let owners: Vec<(u16, u16)> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
    let layout = layout_state_for_owners(
        core, address, table.row_count, table.col_count, Some(old.table.bounds), Some(&owners),
    )?.ok_or(UnsupportedContent)?;
    if layout.outside != old.outside || layout.table.page != old.table.page
        || !same_rect(Rect { width: frame.width, ..old_frame }, frame)
    {
        return Err(UnsupportedContent);
    }
    Ok(())
}

/// How a column edit outside the ID-preserving HWPX writer is proved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ColumnProof {
    /// An opened HWP file: its raw header is resealed and the reopened table must match the model.
    OpenedHwp,
    /// An unsaved new document, by its HWP save keeping the grid, cells and frame.
    NewDocument,
    /// A converted HWPX file, by its HWPX save keeping the grid, cells and frame. Every save of
    /// such a package numbers its paragraphs again, so there is no paragraph ID to keep.
    ConvertedHwpx,
}

impl EngineDocument {
    /// `None` for a pure HWPX file, which keeps its paragraph IDs through the bound writer.
    fn column_proof(&self) -> Option<ColumnProof> {
        match self.opened_format {
            None => Some(ColumnProof::NewDocument),
            Some(DocumentFormat::Hwp) => Some(ColumnProof::OpenedHwp),
            Some(DocumentFormat::Hwpx) => (supports_converted_hwpx_aux(&self.core)
                && self.bound_hwpx_body_ids.is_none() && self.bound_hwpx_column_ids.is_none())
                .then_some(ColumnProof::ConvertedHwpx),
        }
    }

    /// Inserts a blank column that becomes column `index`. The column count appends a column.
    pub(in crate::rhwp) fn insert_span_grid_column(
        &mut self, address: TableAddress, index: u16,
    ) -> Result<(u16, u16), EditDocumentError> {
        match self.column_proof() {
            Some(proof) => self.edit_span_grid_saved_column(address, index, true, false, proof),
            None => self.edit_span_grid_hwpx_column(address, index, true, false),
        }
    }

    /// Deletes column `column`. With `empty_only`, every removed cell must be blank and the last column is kept.
    pub(in crate::rhwp) fn delete_span_grid_column(
        &mut self, address: TableAddress, column: u16, empty_only: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        match self.column_proof() {
            Some(proof) => self.edit_span_grid_saved_column(address, column, false, empty_only, proof),
            None => self.edit_span_grid_hwpx_column(address, column, false, empty_only),
        }
    }

    fn span_column_plan(
        &self, address: TableAddress, index: u16, insert: bool, empty_only: bool,
    ) -> Result<ColumnPlan, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let before = body_table(&self.core, address).ok_or(InvalidRange)?.clone();
        let [section] = self.core.document().sections.as_slice() else { return Err(UnsupportedContent) };
        if address.anchor.section != 0 || self.core.page_count() != 1
            || !simple_table_anchor(&self.core, address)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(UnsupportedContent);
        }
        let tracks = grid_tracks(&before, true).ok_or(UnsupportedContent)?;
        let columns = before.col_count;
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
        let mut widths = tracks.widths.clone();
        if insert {
            widths.insert(usize::from(index), width);
        } else {
            widths.remove(usize::from(index));
        }
        let wanted = GridTracks { widths, heights: tracks.heights.clone(), headings: tracks.headings };
        let mut expected = before.clone();
        if insert {
            expected.insert_column(selected, right)
        } else {
            expected.delete_column(index)
        }.map_err(|_| UnsupportedContent)?;
        if !matches_span_column(&before, &expected, index, width, insert, &wanted)
            || expected.common.width > i32::MAX as u32
        {
            return Err(UnsupportedContent);
        }
        Ok(ColumnPlan { before, tracks, wanted, expected, selected, right })
    }

    fn old_column_layout(&self, address: TableAddress, plan: &ColumnPlan) -> Result<(LayoutState, Rect), EditDocumentError> {
        let owners: Vec<(u16, u16)> = plan.before.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        let layout = layout_state_for_owners(
            &self.core, address, plan.before.row_count, plan.before.col_count, None, Some(&owners),
        )?.ok_or(EditDocumentError::UnsupportedContent)?;
        let frame = rendered_grid_frame(&self.core, address, &plan.before, &plan.tracks)?;
        Ok((layout, frame))
    }

    /// A column edit proved by a save and reopen in the document's own format.
    fn edit_span_grid_saved_column(
        &mut self, address: TableAddress, index: u16, insert: bool, empty_only: bool, proof: ColumnProof,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::EditFailed;
        let plan = self.span_column_plan(address, index, insert, empty_only)?;
        let anchor = address.anchor;
        let (old_layout, old_frame) = self.old_column_layout(address, &plan)?;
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
        let ColumnPlan { before, wanted, mut expected, selected, right, .. } = plan;
        let (rows, columns) = (expected.row_count, expected.col_count);
        let new_width = expected.common.width;
        let widened = widened_owners(&before, index, insert);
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
            // An HWPX table has no raw HWP header to follow the new width.
            if proof != ColumnProof::ConvertedHwpx && !reseal_hwp_width(table, &before, new_width) {
                return Err(EditFailed);
            }
            copy_reflowed_lines(&mut expected, table, &widened)?;
            let expected_digest = record_digest(&expected);
            if record_digest(table) != expected_digest || outside_table(core)? != preserved {
                return Err(EditFailed);
            }
            verify_column_layout(core, address, &wanted, &old_layout, old_frame)?;
            let saved_format = match proof {
                ColumnProof::OpenedHwp => None,
                ColumnProof::NewDocument => Some(DocumentFormat::Hwp),
                ColumnProof::ConvertedHwpx => Some(DocumentFormat::Hwpx),
            };
            if let Some(format) = saved_format {
                // The model is not the one a save reads back: an unsaved model, or a converted
                // package whose paragraphs are numbered again. The save must keep the grid,
                // every cell and the drawn frame, and the column layout.
                let table = body_table(core, address).ok_or(EditFailed)?;
                let frame = rendered_grid_frame(core, address, table, &wanted)?;
                let saved = verify_grid_save(core, address, format, &wanted, frame)?;
                return verify_column_layout(&saved.core, address, &wanted, &old_layout, old_frame);
            }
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
            verify_column_layout(&reopened.core, address, &wanted, &old_layout, old_frame)
        })?;
        Ok((rows, columns))
    }

    /// HWPX keeps every surviving cell paragraph ID and gives new blank cells fresh IDs.
    /// A converted file with an HWP5 origin marker or another unbound package part is refused.
    fn edit_span_grid_hwpx_column(
        &mut self, address: TableAddress, index: u16, insert: bool, empty_only: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        if self.opened_format != Some(DocumentFormat::Hwpx) || self.bound_hwpx_body_ids.is_some()
            || !supports_bound_hwpx_aux(&self.core)
            || self.bound_hwpx_column_ids.as_ref().is_some_and(|ids| !ids.derived)
        {
            return Err(UnsupportedContent);
        }
        let plan = self.span_column_plan(address, index, insert, empty_only)?;
        let (body, cells) = current_table_ids(&self.core).ok_or(UnsupportedContent)?;
        let anchor = address.anchor;
        let (old_layout, old_frame) = self.old_column_layout(address, &plan)?;

        // New cells are exactly the cells anchored in the inserted column.
        let mut next = body.iter().copied().chain(cells.iter().map(|entry| entry.3)).max()
            .ok_or(UnsupportedContent)?;
        let mut fresh = Vec::new();
        if insert {
            for cell in plan.expected.cells.iter().filter(|cell| cell.col == index) {
                next = next.checked_add(1).ok_or(UnsupportedContent)?;
                fresh.push((cell.row, next));
            }
        }
        let stamp = |table: &mut Table| -> Result<(), EditDocumentError> {
            for &(row, id) in &fresh {
                let position = table.cell_index_at(row, index).ok_or(EditFailed)?;
                let cell = &mut table.cells[position];
                if (cell.row, cell.col, cell.row_span, cell.col_span) != (row, index, 1, 1) {
                    return Err(EditFailed);
                }
                let [paragraph] = cell.paragraphs.as_mut_slice() else { return Err(EditFailed) };
                // The cell template sets the HWP5 list-end bit. HWPX paragraphs do not carry it.
                paragraph.char_count_msb = false;
                paragraph.raw_header_extra = [0; 6].into_iter().chain(id.to_le_bytes()).collect();
            }
            Ok(())
        };
        let model = self.core.document();
        let mut expected_section = copy_section_model(&model.sections[anchor.section]);
        let Control::Table(table) = &mut expected_section.paragraphs[anchor.paragraph].controls[address.control]
            else { return Err(UnsupportedContent) };
        if insert {
            table.insert_column(plan.selected, plan.right)
        } else {
            table.delete_column(index)
        }.map_err(|_| UnsupportedContent)?;
        stamp(table)?;
        let resources = document_resource_state(model);
        let derived = Arc::new(HwpxColumnIds { body: Vec::new(), cells: Vec::new(), derived: true });
        let (rows, columns) = (plan.expected.row_count, plan.expected.col_count);
        let widened = widened_owners(&plan.before, index, insert);
        let ColumnPlan { selected, right, wanted, .. } = plan;
        self.atomic_edit(|core| {
            if insert {
                core.insert_table_column_native(anchor.section, anchor.paragraph, address.control, selected, right)
            } else {
                core.delete_table_column_native(anchor.section, anchor.paragraph, address.control, index)
            }.map_err(|_| EditFailed)?;
            let section = &mut core.document_mut().sections[anchor.section];
            let Control::Table(table) = &mut section.paragraphs[anchor.paragraph].controls[address.control]
                else { return Err(EditFailed) };
            stamp(table)?;
            let Control::Table(planned) = &mut expected_section.paragraphs[anchor.paragraph].controls[address.control]
                else { return Err(EditFailed) };
            copy_reflowed_lines(planned, table, &widened)?;
            let expected_digest = section_model_digest(&expected_section);
            let verify = |core: &DocumentCore| {
                if section_model_digest(&core.document().sections[anchor.section]) != expected_digest
                    || document_resource_state(core.document()) != resources
                {
                    return Err(EditFailed);
                }
                verify_column_layout(core, address, &wanted, &old_layout, old_frame)
            };
            verify(core)?;
            let reopened = EngineDocument::open(&encode_table_ids(core)?).map_err(|_| EditFailed)?;
            verify(&reopened.core)
        })?;
        self.bound_hwpx_column_ids = Some(derived);
        Ok((rows, columns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::model::document::HWP5_ORIGIN_HWPX_MARKER_PATH;
    use crate::{BodyParagraph, CellParagraph, NewDocument, PageRange, SpanGridEdit};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    /// 3×3: the first row is one title cell and the first column of rows 1–2 is one vertical merge.
    /// The columns are narrow so one more column still fits inside the body; a full-width table
    /// would leave the page, which the edit correctly refuses.
    fn fixture() -> EngineDocument {
        use ::rhwp::document_core::{TableColumnWidths, TableCreationOptions};
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        let options = TableCreationOptions {
            column_widths: Some(TableColumnWidths::Absolute(vec![6_000, 7_000, 8_000])),
            ..TableCreationOptions::default()
        };
        sample.core.create_table_with_options_native(0, 0, 0, 3, 3, &options).unwrap();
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

    /// The fixture as a pure XML HWPX package, like a file written by Hangul.
    /// `encode(Hwpx)` of a document made from the blank HWP template adds the HWP5 origin
    /// marker instead, and the ID-preserving writer refuses such converted packages.
    fn pure_hwpx() -> Vec<u8> {
        ::rhwp::serializer::hwpx::serialize_hwpx(fixture().core.document()).unwrap()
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

    /// Every paragraph ID of the opened HWPX table, by its text.
    fn ids_by_text(document: &EngineDocument, address: TableAddress) -> Vec<(String, u32)> {
        let table = body_table(&document.core, address).unwrap();
        let mut ids: Vec<_> = table.cells.iter().flat_map(|cell| &cell.paragraphs)
            .map(|paragraph| (paragraph.text.clone(), hwpx_paragraph_id(paragraph).unwrap())).collect();
        ids.sort();
        ids
    }

    #[test]
    fn n007_span_grid_hwpx_column_keeps_surviving_paragraph_ids_and_reverses() {
        let format = DocumentFormat::Hwpx;
        let mut document = EngineDocument::open(&pure_hwpx()).unwrap();
        assert!(document.core.document().hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_none());
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        let original = document.encode(format).unwrap();
        let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        let before_ids = ids_by_text(&document, address);
        let highest = before_ids.iter().map(|(_, id)| *id).max().unwrap();
        let undo = document.checkpoint().unwrap();

        assert_eq!(document.edit_span_grid(address, SpanGridEdit::InsertColumn { index: 2 }), Ok((3, 4)));
        let inserted = document.encode(format).unwrap();
        let reopened = EngineDocument::open(&inserted).unwrap();
        let after_ids = ids_by_text(&reopened, address);
        // Surviving paragraphs keep their IDs. The two new blank cells take fresh, distinct IDs.
        let kept: Vec<_> = after_ids.iter().filter(|(text, _)| !text.is_empty()).cloned().collect();
        assert_eq!(kept, before_ids.iter().filter(|(text, _)| !text.is_empty()).cloned().collect::<Vec<_>>());
        let mut fresh: Vec<_> = after_ids.iter().filter(|(text, id)| text.is_empty() && *id > highest).map(|(_, id)| *id).collect();
        fresh.dedup();
        assert_eq!(fresh.len(), 2, "{after_ids:?}");
        let title = body_table(&reopened.core, address).unwrap();
        let title = &title.cells[title.cell_index_at(0, 0).unwrap()];
        assert_eq!((title.col_span, title.paragraphs[0].text.as_str()), (4, "제목🙂"));
        for (row, column, expected) in [(1, 1, "가"), (1, 2, ""), (1, 3, "나"), (2, 1, "다"), (2, 2, ""), (2, 3, "라")] {
            assert_eq!(text(&reopened, address, row, column), expected, "{row},{column}");
        }
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages, document.layout(PageRange(0..1)).unwrap().pages);
        // A second same-format save keeps the same bytes.
        assert_eq!(document.encode(format).unwrap(), inserted);

        assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteColumn { column: 1, empty_only: true }),
            Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteColumn { column: 2, empty_only: true }), Ok((3, 3)));
        let reversed = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
        assert_eq!(ids_by_text(&reversed, address), before_ids);
        assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0), before_page);
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
    }

    #[test]
    fn n007_span_grid_hwpx_column_refuses_an_unbound_package_part() {
        let format = DocumentFormat::Hwpx;
        let mut unknown = EngineDocument::open(&pure_hwpx()).unwrap();
        unknown.core.document_mut().hwpx_aux_entries.push(("META-INF/unknown.xml".into(), b"<x/>".to_vec()));
        // A converted package is refused as well when another part could refer to a paragraph.
        let mut converted = EngineDocument::open(&fixture().encode(format).unwrap()).unwrap();
        assert!(converted.core.document().hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_some());
        converted.core.document_mut().hwpx_aux_entries.push(("Scripts/references.xml".into(), b"<x/>".to_vec()));
        for mut document in [unknown, converted] {
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let before = document.encode(format).unwrap();
            for edit in [SpanGridEdit::InsertColumn { index: 2 }, SpanGridEdit::DeleteColumn { column: 2, empty_only: false }] {
                assert_eq!(document.edit_span_grid(address, edit), Err(EditDocumentError::UnsupportedContent));
            }
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn n007_span_grid_converted_hwpx_column_is_proved_by_its_own_save() {
        let format = DocumentFormat::Hwpx;
        // A document made from the blank HWP template and saved as HWPX carries the HWP5 origin marker.
        let mut document = EngineDocument::open(&fixture().encode(format).unwrap()).unwrap();
        assert!(document.core.document().hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_some());
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        let original = document.encode(format).unwrap();
        let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.edit_span_grid(address, SpanGridEdit::InsertColumn { index: 2 }), Ok((3, 4)));
        // Its paragraphs are numbered again by every save, so no ID binding is kept.
        assert!(document.bound_hwpx_column_ids.is_none());
        let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
        assert!(reopened.core.document().hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH).is_some());
        let title = body_table(&reopened.core, address).unwrap();
        let title = &title.cells[title.cell_index_at(0, 0).unwrap()];
        assert_eq!((title.col_span, title.paragraphs[0].text.as_str()), (4, "제목🙂"));
        for (row, column, expected) in [(1, 1, "가"), (1, 2, ""), (1, 3, "나"), (2, 1, "다"), (2, 2, ""), (2, 3, "라")] {
            assert_eq!(text(&reopened, address, row, column), expected, "{row},{column}");
        }
        let shown = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages[0].table_cells, shown.table_cells);
        assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteColumn { column: 1, empty_only: true }),
            Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteColumn { column: 2, empty_only: true }), Ok((3, 3)));
        assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0), before_page);
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
    }
}
