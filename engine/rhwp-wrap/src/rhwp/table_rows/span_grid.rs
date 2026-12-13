//! Row edits for one-page body tables whose merged cells tile the grid exactly.
//!
//! Every column and row has a stored size witnessed by a cell that does not
//! span that axis, the sizes add up to the table frame, and the rendered cells
//! sit on those tracks. Each edit therefore has one independently computed
//! result. The native result, the layout and the same-format readback must all
//! match it, otherwise the document is restored.

use ::rhwp::model::control::Control;
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::model::table::{Cell, Table, TablePageBreak};
use ::rhwp::DocumentCore;

use super::super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::super::{body_table, has_unmapped_annotations, EngineDocument};
use super::{
    can_preserve_table_header, reopen_hwp_table_geometry, same_table_origin_and_width, simple_table_anchor,
    table_metadata, title_bands, verify_hwpx_table_geometry, verify_split_page,
};
use crate::{DocumentFormat, EditDocumentError, PageRange, Rect, SpanGridEdit, TableAddress};

/// Per-axis limits keep the readback bounded for large official forms.
pub(in crate::rhwp) const MAX_ROWS: usize = 128;
pub(in crate::rhwp) const MAX_COLUMNS: usize = 64;

/// Stored column widths and row heights in HWP units, and the number of repeated title rows.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::rhwp) struct GridTracks {
    pub(in crate::rhwp) widths: Vec<u32>,
    pub(in crate::rhwp) heights: Vec<u32>,
    /// Leading repeated title rows. Zero for a table without repeated titles.
    pub(in crate::rhwp) headings: u16,
}

fn track_sum(values: &[u32]) -> u64 {
    values.iter().map(|&value| u64::from(value)).sum()
}

/// The repeated title rows of a row-break table. Every title cell is marked, no body cell is,
/// and no merged cell crosses the boundary. At least one body row remains.
fn repeated_headings(table: &Table) -> Option<u16> {
    if !table.repeat_header {
        return (table.page_break == TablePageBreak::None && table.cells.iter().all(|cell| !cell.is_header)).then_some(0);
    }
    if table.page_break != TablePageBreak::RowBreak {
        return None;
    }
    // Hangul's Ctrl+N,T table repeats title rows but has none (12-13): nothing repeats.
    if table.cells.iter().all(|cell| !cell.is_header) {
        return Some(0);
    }
    let headings = (0..table.row_count)
        .take_while(|&row| table.cells.iter().filter(|cell| cell.row == row).all(|cell| cell.is_header))
        .count() as u16;
    (headings > 0 && headings < table.row_count && table.cells.iter().all(|cell| {
        cell.is_header == (cell.row < headings) && (cell.row >= headings || cell.row + cell.row_span <= headings)
    })).then_some(headings)
}

fn plain_cell(cell: &Cell) -> bool {
    !cell.cell_protect() && !cell.editable_in_form() && cell.field_name.is_none()
        && cell.text_direction == 0 && cell.line_wrap == 0 && !cell.paragraphs.is_empty()
        && cell.paragraphs.iter().all(|paragraph| {
            paragraph.controls.is_empty() && !has_unmapped_annotations(paragraph)
                && !paragraph.text.chars().any(char::is_control)
        })
}

/// Reads the track sizes of a complete rectangular tiling of plain cells.
/// `None` means that a size is ambiguous or that the table is outside this contract.
pub(in crate::rhwp) fn grid_tracks(table: &Table, require_span: bool) -> Option<GridTracks> {
    stored_tracks(table, require_span, true)
}

/// The tracks every stored cell agrees on. With `exact_height`, the rows must also add up to
/// the table height. Without it, the table height may hold more than the rows, as a table made
/// by the editor does.
fn stored_tracks(table: &Table, require_span: bool, exact_height: bool) -> Option<GridTracks> {
    let (rows, columns) = (usize::from(table.row_count), usize::from(table.col_count));
    let headings = repeated_headings(table)?;
    if !(1..=MAX_ROWS).contains(&rows) || !(1..=MAX_COLUMNS).contains(&columns)
        || table.caption.is_some() || !table.zones.is_empty() || table.cell_spacing != 0
        || table.common.treat_as_char || table.common.locked || table.common.size_protect
        || table.common.horizontal_offset != 0 || table.common.vertical_offset != 0
        || !can_preserve_table_header(table) || table.row_sizes.len() != rows
        || (require_span && table.cells.iter().all(|cell| (cell.row_span, cell.col_span) == (1, 1)))
    {
        return None;
    }
    let mut widths = vec![0_u32; columns];
    let mut heights = vec![0_u32; rows];
    for cell in &table.cells {
        if cell.col_span == 1 {
            let width = widths.get_mut(usize::from(cell.col))?;
            if cell.width == 0 || (*width != 0 && *width != cell.width) {
                return None;
            }
            *width = cell.width;
        }
        if cell.row_span == 1 {
            let height = heights.get_mut(usize::from(cell.row))?;
            if cell.height == 0 || (*height != 0 && *height != cell.height) {
                return None;
            }
            *height = cell.height;
        }
    }
    let limit = i32::MAX as u64;
    if widths.contains(&0) || heights.contains(&0)
        || track_sum(&widths) != u64::from(table.common.width) || track_sum(&widths) > limit
        || (exact_height && track_sum(&heights) != u64::from(table.common.height))
        || track_sum(&heights) * 2 > limit
    {
        return None;
    }

    let mut covered = 0_usize;
    let mut previous: Option<(u16, u16)> = None;
    for (index, cell) in table.cells.iter().enumerate() {
        let (row, column) = (usize::from(cell.row), usize::from(cell.col));
        let (row_end, column_end) = (row + usize::from(cell.row_span), column + usize::from(cell.col_span));
        if cell.row_span == 0 || cell.col_span == 0 || row_end > rows || column_end > columns
            || previous.is_some_and(|before| before >= (cell.row, cell.col))
            || u64::from(cell.width) != track_sum(&widths[column..column_end])
            || u64::from(cell.height) != track_sum(&heights[row..row_end])
            || !plain_cell(cell)
            || (row..row_end).any(|row| (column..column_end).any(|column| {
                table.cell_index_at(row as u16, column as u16) != Some(index)
            }))
        {
            return None;
        }
        previous = Some((cell.row, cell.col));
        covered += (row_end - row) * (column_end - column);
    }
    let anchored = |row: usize| table.cells.iter().filter(|cell| usize::from(cell.row) == row).count();
    if covered != rows * columns
        || table.row_sizes.iter().enumerate().any(|(row, &size)| usize::try_from(size).ok() != Some(anchored(row)))
    {
        return None;
    }
    Some(GridTracks { widths, heights, headings })
}

/// Requires every rendered cell to sit exactly on the stored tracks and returns the table frame.
pub(in crate::rhwp) fn rendered_grid_frame(
    core: &DocumentCore, address: TableAddress, table: &Table, tracks: &GridTracks,
) -> Result<Rect, EditDocumentError> {
    use EditDocumentError::UnsupportedContent;
    if core.page_count() != 1 {
        return Err(UnsupportedContent);
    }
    let (frame, bands) = title_bands(core, address, table)?;
    // Render coordinates are in DIPs and table sizes are in 1/7200-inch units.
    let dip = |units: u64| units as f64 * (96.0 / 7200.0);
    let same = |actual: f64, expected: f64| (actual - expected).abs() < 0.02;
    let origin = bands.first().copied().ok_or(UnsupportedContent)?;
    if bands.len() != table.cells.len() || !same(origin.y, frame.y)
        || !same(frame.height, dip(track_sum(&tracks.heights)))
    {
        return Err(UnsupportedContent);
    }
    for (cell, bounds) in table.cells.iter().zip(&bands) {
        let (row, column) = (usize::from(cell.row), usize::from(cell.col));
        let (row_end, column_end) = (row + usize::from(cell.row_span), column + usize::from(cell.col_span));
        if row_end > tracks.heights.len() || column_end > tracks.widths.len()
            || !same(bounds.x, origin.x + dip(track_sum(&tracks.widths[..column])))
            || !same(bounds.y, origin.y + dip(track_sum(&tracks.heights[..row])))
            || !same(bounds.width, dip(track_sum(&tracks.widths[column..column_end])))
            || !same(bounds.height, dip(track_sum(&tracks.heights[row..row_end])))
        {
            return Err(UnsupportedContent);
        }
    }
    Ok(frame)
}

// The pinned CommonObjAttr header stores the height after the width as a little-endian DWORD.
const RAW_HEIGHT: std::ops::Range<usize> = 16..20;

/// A table made by the editor stores only the cell padding as each row height and keeps the
/// rest of every drawn row in the table height, which the renderer gives back to the rows.
/// It is drawn on a clear grid, but its stored rows do not say which. The returned copy stores
/// every drawn row height in its cells and their exact sum as the table height.
/// `None` when the stored rows are already the drawn rows, when the table has no merged cell,
/// or when the drawn rows are not one clear grid. Stored cells that disagree about a row are
/// ambiguous, and a table without extra frame height is not such a table; both stay refused.
pub(in crate::rhwp) fn settled_rows(core: &DocumentCore, address: TableAddress) -> Option<Table> {
    let table = body_table(core, address)?;
    let stored = stored_tracks(table, true, false)?;
    if core.page_count() != 1 || u64::from(table.common.height) <= track_sum(&stored.heights) {
        return None;
    }
    // G098: a table the editor creates stores each row without its one text line, and its frame
    // keeps exactly that line, 1000 units a row (the engine's creation rule). Resizing a row moves
    // the frame by the same amount, so the reserve stays. Only that frame is settled. A frame
    // taller than its rows by any other amount leaves the row heights unknown, and the
    // renderer's choice of row is not taken as the answer.
    const CREATED_LINE_HEIGHT: u64 = 1000;
    let reserve = u64::from(table.common.height) - track_sum(&stored.heights);
    if reserve != CREATED_LINE_HEIGHT * u64::from(table.row_count) {
        return None;
    }
    let (_, bands) = title_bands(core, address, table).ok()?;
    if bands.len() != table.cells.len() {
        return None;
    }
    // Render coordinates are DIPs, 96 per inch, and table sizes are HWP units, 7200 per inch.
    let units_per_dip = 7200.0 / 96.0;
    let mut heights = vec![None; usize::from(table.row_count)];
    for (cell, bounds) in table.cells.iter().zip(&bands) {
        if cell.row_span != 1 {
            continue;
        }
        let units = bounds.height * units_per_dip;
        let whole = units.round();
        // A row drawn by its content can end between two units. The unit below leaves the
        // content in charge, so the row is drawn exactly as before.
        let stored = if (units - whole).abs() < 1e-6 { whole } else { units.floor() };
        if !(1.0..=f64::from(i32::MAX)).contains(&stored) {
            return None;
        }
        let stored = stored as u32;
        let slot = heights.get_mut(usize::from(cell.row))?;
        if slot.is_some_and(|height| height != stored) {
            return None;
        }
        *slot = Some(stored);
    }
    let heights: Vec<u32> = heights.into_iter().collect::<Option<_>>()?;
    let total = heights.iter().try_fold(0_u32, |sum, height| sum.checked_add(*height))?;
    // An HWP header that still matches its sealed frame is resealed with the new height.
    let sealed = table.raw_ctrl_seal.is_some();
    if (sealed && table.raw_ctrl_seal != Some(record_digest(&table.common)))
        || table.raw_ctrl_data.get(RAW_HEIGHT).is_some_and(|bytes| bytes != table.common.height.to_le_bytes())
    {
        return None;
    }
    let mut settled = table.clone();
    for cell in &mut settled.cells {
        let rows = usize::from(cell.row)..usize::from(cell.row) + usize::from(cell.row_span);
        cell.height = heights.get(rows)?.iter().sum();
    }
    settled.common.height = total;
    if let Some(bytes) = settled.raw_ctrl_data.get_mut(RAW_HEIGHT) {
        bytes.copy_from_slice(&total.to_le_bytes());
    }
    if sealed {
        settled.raw_ctrl_seal = Some(record_digest(&settled.common));
    }
    grid_tracks(&settled, true).is_some_and(|tracks| tracks.heights == heights).then_some(settled)
}

/// The tracks a merged table is drawn on: its stored tracks, or those of its settled rows.
/// Fills only write text, so they read a new table through its drawn rows and leave its sizes alone.
pub(in crate::rhwp) fn drawn_grid_tracks(core: &DocumentCore, address: TableAddress) -> Option<GridTracks> {
    let table = body_table(core, address)?;
    if let Some(tracks) = grid_tracks(table, true) {
        if rendered_grid_frame(core, address, table, &tracks).is_ok() {
            return Some(tracks);
        }
    }
    let settled = settled_rows(core, address)?;
    let tracks = grid_tracks(&settled, true)?;
    rendered_grid_frame(core, address, &settled, &tracks).ok()?;
    Some(tracks)
}

fn found_cell(table: &Table, row: u16, column: u16) -> Option<&Cell> {
    table.cell_index_at(row, column).and_then(|index| table.cells.get(index))
}

/// Checks the model result of inserting one blank row at `index` without trusting the edit itself.
fn matches_inserted_span_row(before: &Table, after: &Table, index: u16, added: u32, wanted: &GridTracks) -> bool {
    if after.row_count != before.row_count + 1 || after.col_count != before.col_count
        || after.common.width != before.common.width
        || before.common.height.checked_add(added) != Some(after.common.height)
        || table_metadata(before) != table_metadata(after)
        || !grid_tracks(after, true).is_some_and(|tracks| tracks == *wanted)
    {
        return false;
    }
    let mut covered = vec![false; usize::from(before.col_count)];
    for cell in &before.cells {
        let mut moved = cell.clone();
        if cell.row >= index {
            moved.row += 1;
        } else if cell.row + cell.row_span > index {
            // A vertical merge across the boundary grows by the new row.
            moved.row_span += 1;
            moved.height += added;
            for column in cell.col..cell.col + cell.col_span {
                covered[usize::from(column)] = true;
            }
        }
        if found_cell(after, moved.row, moved.col).is_none_or(|actual| record_digest(actual) != record_digest(&moved)) {
            return false;
        }
    }
    let blank: Vec<u16> = (0..before.col_count).filter(|&column| !covered[usize::from(column)]).collect();
    if after.cells.len() != before.cells.len() + blank.len() {
        return false;
    }
    blank.into_iter().all(|column| {
        let Some(new) = found_cell(after, index, column) else { return false };
        let width = wanted.widths[usize::from(column)];
        // The blank cell copies its format from an unmerged cell of the same column.
        let mut sources = before.cells.iter().filter(|cell| cell.col == column && cell.col_span == 1).peekable();
        let fallback = if sources.peek().is_none() { before.cells.first() } else { None };
        (new.row, new.col, new.row_span, new.col_span) == (index, column, 1, 1)
            && sources.chain(fallback).any(|source| {
                record_digest(new) == record_digest(&Cell::new_from_template(column, index, width, added, source))
            })
    })
}

/// Checks the model result of deleting row `index`.
fn matches_deleted_span_row(before: &Table, after: &Table, index: u16, removed: u32, wanted: &GridTracks) -> bool {
    if after.row_count + 1 != before.row_count || after.col_count != before.col_count
        || after.common.width != before.common.width
        || before.common.height.checked_sub(removed) != Some(after.common.height)
        || table_metadata(before) != table_metadata(after)
        || !grid_tracks(after, false).is_some_and(|tracks| tracks == *wanted)
    {
        return false;
    }
    let mut survivors = 0_usize;
    for cell in &before.cells {
        if cell.row == index && cell.row_span == 1 {
            continue;
        }
        let mut kept = cell.clone();
        if cell.row <= index && cell.row + cell.row_span > index {
            // A vertical merge over the row keeps its content and loses one row.
            kept.row_span -= 1;
            kept.height -= removed;
        } else if cell.row > index {
            kept.row -= 1;
        }
        survivors += 1;
        if found_cell(after, kept.row, kept.col).is_none_or(|actual| record_digest(actual) != record_digest(&kept)) {
            return false;
        }
    }
    after.cells.len() == survivors
}

/// Some models are not the one a save reads back: a new document that was never saved, or a
/// converted HWPX package whose paragraphs every save numbers again. A model comparison with
/// the reopened save cannot prove their edits. The save in `format` must instead keep the
/// edited grid, every cell's span and text, and the drawn table frame. Returns the reopened save.
pub(in crate::rhwp) fn verify_grid_save(
    core: &DocumentCore, address: TableAddress, format: DocumentFormat, tracks: &GridTracks, frame: Rect,
) -> Result<EngineDocument, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    fn cells(table: &Table) -> Vec<((u16, u16, u16, u16), Vec<&str>)> {
        table.cells.iter().map(|cell| {
            ((cell.row, cell.col, cell.row_span, cell.col_span), cell.paragraphs.iter().map(|p| p.text.as_str()).collect())
        }).collect()
    }
    let live = body_table(core, address).ok_or(EditFailed)?;
    let output = match format {
        DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
        DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
    }.map_err(|_| EditFailed)?;
    if !output.content_loss().is_empty() {
        return Err(UnsupportedContent);
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| EditFailed)?;
    let table = body_table(&saved.core, address).ok_or(EditFailed)?;
    if saved.core.page_count() != 1 || cells(table) != cells(live)
        || grid_tracks(table, false).as_ref() != Some(tracks)
        || rendered_grid_frame(&saved.core, address, table, tracks)? != frame
    {
        return Err(UnsupportedContent);
    }
    Ok(saved)
}

/// `format` is the opened file's format. `None` is a new document, proved by its HWP save.
fn verify_row_edit(
    core: &DocumentCore, address: TableAddress, format: Option<DocumentFormat>, table: &Table, tracks: &GridTracks,
    old_frame: Rect, inserted_row: Option<u16>,
) -> Result<(), EditDocumentError> {
    use EditDocumentError::UnsupportedContent;
    let frame = rendered_grid_frame(core, address, table, tracks)?;
    if !same_table_origin_and_width(old_frame, frame) {
        return Err(UnsupportedContent);
    }
    let Some(format) = format else {
        return verify_grid_save(core, address, DocumentFormat::Hwp, tracks, frame).map(|_| ());
    };
    match format {
        DocumentFormat::Hwp => {
            let saved = reopen_hwp_table_geometry(core, address, inserted_row)?;
            let reopened = body_table(&saved.core, address).ok_or(UnsupportedContent)?;
            if rendered_grid_frame(&saved.core, address, reopened, tracks)? != frame {
                return Err(UnsupportedContent);
            }
            verify_split_page(core, &saved)
        }
        DocumentFormat::Hwpx => verify_hwpx_table_geometry(core, &[address], inserted_row),
    }
}

impl EngineDocument {
    fn span_grid_table(&self, address: TableAddress) -> Result<(&Table, GridTracks), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let [section] = self.core.document().sections.as_slice() else { return Err(UnsupportedContent) };
        if address.anchor.section != 0 || self.core.page_count() != 1
            || !simple_table_anchor(&self.core, address)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(UnsupportedContent);
        }
        let tracks = grid_tracks(table, true).ok_or(UnsupportedContent)?;
        Ok((table, tracks))
    }

    /// Runs `edit` after the drawn rows of a new merged table become its stored rows. The two
    /// steps succeed together or the whole document is restored, so a caller records one undo unit.
    pub(in crate::rhwp) fn with_settled_rows<Outcome>(
        &mut self, address: TableAddress, edit: impl FnOnce(&mut Self) -> Result<Outcome, EditDocumentError>,
    ) -> Result<Outcome, EditDocumentError> {
        let Some(settled) = settled_rows(&self.core, address) else { return edit(self) };
        self.prune_checkpoints();
        let snapshot = self.core.save_snapshot_native();
        let bound = self.bound_hwpx_column_ids.clone();
        let result = self.store_settled_rows(address, &settled).and_then(|()| edit(self));
        if result.is_err() {
            self.bound_hwpx_column_ids = bound;
            if self.core.restore_snapshot_native(snapshot).is_err() {
                self.core.discard_snapshot_native(snapshot);
                return Err(EditDocumentError::RecoveryFailed);
            }
        }
        self.core.discard_snapshot_native(snapshot);
        result
    }

    /// Stores the settled rows. The page must be drawn exactly as before.
    fn store_settled_rows(&mut self, address: TableAddress, settled: &Table) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let before = self.layout(PageRange(0..1)).map_err(|_| UnsupportedContent)?;
        let anchor = address.anchor;
        let section = self.core.document_mut().sections.get_mut(anchor.section).ok_or(EditFailed)?;
        section.raw_stream = None;
        let control = section.paragraphs.get_mut(anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control)).ok_or(EditFailed)?;
        let Control::Table(table) = control else { return Err(EditFailed) };
        if table.cells.len() != settled.cells.len() {
            return Err(EditFailed);
        }
        for (cell, height) in table.cells.iter_mut().zip(settled.cells.iter().map(|cell| cell.height)) {
            cell.height = height;
        }
        table.common.height = settled.common.height;
        table.raw_ctrl_data.clone_from(&settled.raw_ctrl_data);
        table.raw_ctrl_seal = settled.raw_ctrl_seal;
        if record_digest(&**table) != record_digest(settled) {
            return Err(EditFailed);
        }
        self.core.remeasure_resized_table_native(anchor.section, anchor.paragraph, address.control)
            .map_err(|_| EditFailed)?;
        if self.layout(PageRange(0..1)).map_err(|_| UnsupportedContent)? != before {
            return Err(UnsupportedContent);
        }
        Ok(())
    }

    pub(crate) fn edit_span_grid(
        &mut self, address: TableAddress, edit: SpanGridEdit,
    ) -> Result<(u16, u16), EditDocumentError> {
        self.with_settled_rows(address, |document| match edit {
            SpanGridEdit::InsertRow { index } => document.insert_span_grid_row(address, index),
            SpanGridEdit::DeleteRow { row, empty_only } => document.delete_span_grid_row(address, row, empty_only),
            SpanGridEdit::InsertColumn { index } => document.insert_span_grid_column(address, index),
            SpanGridEdit::DeleteColumn { column, empty_only } => {
                document.delete_span_grid_column(address, column, empty_only)
            }
        })
    }

    /// Inserts a blank row that becomes row `index`. The row count appends a row.
    /// The new row takes the height of the row it displaces, or of the last row when appending.
    fn insert_span_grid_row(&mut self, address: TableAddress, index: u16) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let format = self.opened_format;
        let (table, tracks) = self.span_grid_table(address)?;
        if index > table.row_count {
            return Err(InvalidRange);
        }
        // Title rows have their own verified insertion. A repeated-title table takes body rows here.
        if usize::from(table.row_count) >= MAX_ROWS || index < tracks.headings {
            return Err(UnsupportedContent);
        }
        let before = table.clone();
        let template = index.min(before.row_count - 1);
        let below = index == before.row_count;
        let added = tracks.heights[usize::from(template)];
        let mut heights = tracks.heights.clone();
        heights.insert(usize::from(index), added);
        let wanted = GridTracks { widths: tracks.widths.clone(), heights, headings: tracks.headings };
        let mut expected = before.clone();
        expected.insert_row(template, below).map_err(|_| UnsupportedContent)?;
        if !matches_inserted_span_row(&before, &expected, index, added, &wanted) {
            return Err(UnsupportedContent);
        }
        let old_frame = rendered_grid_frame(&self.core, address, &before, &tracks)?;
        let (rows, columns) = (expected.row_count, expected.col_count);
        let after = expected.clone();
        self.apply_table_geometry(address, expected, |_| false, |core| {
            let anchor = address.anchor;
            core.insert_table_row_native(anchor.section, anchor.paragraph, address.control, template, below)
                .map_err(|_| EditFailed)?;
            verify_row_edit(core, address, format, &after, &wanted, old_frame, Some(index))
        })?;
        Ok((rows, columns))
    }

    /// Deletes row `index`. Merged cells over the row keep their content and shrink by its height.
    /// With `empty_only`, every removed cell must be blank and the bottom row is kept.
    fn delete_span_grid_row(
        &mut self, address: TableAddress, index: u16, empty_only: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let format = self.opened_format;
        let (table, tracks) = self.span_grid_table(address)?;
        if index >= table.row_count || (empty_only && index + 1 >= table.row_count) {
            return Err(InvalidRange);
        }
        // A repeated-title table keeps its title rows and at least one body row.
        if table.row_count < 2 || index < tracks.headings || table.row_count - tracks.headings < 2
            || (empty_only && table.cells.iter().any(|cell| {
            cell.row == index && cell.row_span == 1 && !self.is_empty_title_cell(cell)
        })) {
            return Err(UnsupportedContent);
        }
        let before = table.clone();
        let removed = tracks.heights[usize::from(index)];
        let mut heights = tracks.heights.clone();
        heights.remove(usize::from(index));
        let wanted = GridTracks { widths: tracks.widths.clone(), heights, headings: tracks.headings };
        let mut expected = before.clone();
        expected.delete_row(index).map_err(|_| UnsupportedContent)?;
        if !matches_deleted_span_row(&before, &expected, index, removed, &wanted) {
            return Err(UnsupportedContent);
        }
        let old_frame = rendered_grid_frame(&self.core, address, &before, &tracks)?;
        let (rows, columns) = (expected.row_count, expected.col_count);
        let after = expected.clone();
        self.apply_table_geometry(address, expected, |_| false, |core| {
            let anchor = address.anchor;
            core.delete_table_row_native(anchor.section, anchor.paragraph, address.control, index)
                .map_err(|_| EditFailed)?;
            verify_row_edit(core, address, format, &after, &wanted, old_frame, None)
        })?;
        Ok((rows, columns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::model::control::Control;
    use crate::{BodyParagraph, CellParagraph, NewDocument, PageRange};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const HEIGHTS: [u32; 3] = [2000, 2400, 2800];

    /// 3×3: the first row is one title cell and the first column of rows 1–2 is one vertical merge.
    fn fixture() -> EngineDocument {
        fixture_with(["제목🙂", "구분", "가", "나", "다", "라"])
    }

    fn fixture_with(texts: [&str; 6]) -> EngineDocument {
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        sample.core.create_table_native(0, 0, 0, 3, 3).unwrap();
        let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
        sample.core.merge_table_cells_native(0, 0, address.control, 0, 0, 0, 2).unwrap();
        sample.core.merge_table_cells_native(0, 0, address.control, 1, 0, 2, 0).unwrap();
        for (cell, text) in texts.into_iter().enumerate().filter(|(_, text)| !text.is_empty()) {
            sample.core.insert_text_in_cell_native(0, 0, address.control, cell, 0, 0, text).unwrap();
        }
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        let owners: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        assert_eq!(owners, [(0, 0), (1, 0), (1, 1), (1, 2), (2, 1), (2, 2)]);
        let total: u32 = HEIGHTS.iter().sum();
        table.common.height = total;
        if let Some(bytes) = table.raw_ctrl_data.get_mut(16..20) {
            bytes.copy_from_slice(&total.to_le_bytes());
        }
        for cell in &mut table.cells {
            let rows = usize::from(cell.row)..usize::from(cell.row + cell.row_span);
            cell.height = HEIGHTS[rows].iter().sum();
        }
        sample
    }

    fn opened(format: DocumentFormat) -> (EngineDocument, TableAddress) {
        let document = EngineDocument::open(&fixture().encode(format).unwrap()).unwrap();
        let address = document.tables_in_paragraph(FIRST).unwrap()[0];
        (document, address)
    }

    fn text(document: &EngineDocument, table: TableAddress, row: u16, column: u16) -> String {
        document.cell_paragraph_text(CellParagraph { table, row, column, paragraph: 0 }).unwrap().to_owned()
    }

    #[test]
    fn n007_span_grid_row_insert_extends_crossing_merge_and_reverses_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (mut document, address) = opened(format);
            let original = document.encode(format).unwrap();
            let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
            let undo = document.checkpoint().unwrap();
            // Between rows 1 and 2: the left vertical merge crosses the new row.
            assert_eq!(document.edit_span_grid(address, SpanGridEdit::InsertRow { index: 2 }), Ok((4, 3)), "{format:?}");
            let inserted = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&inserted).unwrap();
            let table = body_table(&reopened.core, address).unwrap();
            assert_eq!(table.get_raw_row_heights(), [2000, 2400, 2800, 2800], "{format:?}");
            assert_eq!(table.common.height, 10_000);
            let merged = &table.cells[table.cell_index_at(1, 0).unwrap()];
            assert_eq!((merged.row_span, merged.col_span, merged.height), (3, 1, 8000));
            let title = &table.cells[table.cell_index_at(0, 0).unwrap()];
            assert_eq!((title.row_span, title.col_span), (1, 3));
            for (row, column, expected) in [(1, 1, "가"), (1, 2, "나"), (2, 1, ""), (2, 2, ""), (3, 1, "다"), (3, 2, "라")] {
                assert_eq!(text(&reopened, address, row, column), expected, "{format:?} {row},{column}");
            }
            assert_eq!(merged.paragraphs[0].text, "구분");
            assert_eq!(title.paragraphs[0].text, "제목🙂");
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages,
                document.layout(PageRange(0..1)).unwrap().pages, "{format:?}");

            // An occupied row is kept by the Agent-safe deletion, and the blank row reverses the insertion.
            assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteRow { row: 1, empty_only: true }),
                Err(EditDocumentError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), inserted);
            assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteRow { row: 2, empty_only: true }), Ok((3, 3)));
            let restored = document.layout(PageRange(0..1)).unwrap().pages.remove(0);
            assert_eq!(restored, before_page, "{format:?}");
            let redo = document.checkpoint().unwrap();
            document.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
            document.restore_checkpoint(&redo).unwrap();
            assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0), before_page);
        }
    }

    #[test]
    fn n007_span_grid_row_insert_below_horizontal_title_and_append_keep_merges() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for (index, heights) in [(1_u16, [2000, 2400, 2400, 2800]), (3, [2000, 2400, 2800, 2800]), (0, [2000, 2000, 2400, 2800])] {
                let (mut document, address) = opened(format);
                assert_eq!(document.edit_span_grid(address, SpanGridEdit::InsertRow { index }), Ok((4, 3)), "{format:?} {index}");
                let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
                let table = body_table(&reopened.core, address).unwrap();
                assert_eq!(table.get_raw_row_heights(), heights, "{format:?} {index}");
                let spans: Vec<_> = table.cells.iter().filter(|cell| (cell.row_span, cell.col_span) != (1, 1))
                    .map(|cell| (cell.row, cell.col, cell.row_span, cell.col_span)).collect();
                let shift = |row: u16| row + u16::from(row >= index);
                assert_eq!(spans, [(shift(0), 0, 1, 3), (shift(1), 0, 2, 1)], "{format:?} {index}");
                // The new row has one blank cell for every column.
                for column in 0..3 {
                    assert_eq!(text(&reopened, address, index, column), "", "{format:?} {index}/{column}");
                }
                assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages,
                    document.layout(PageRange(0..1)).unwrap().pages, "{format:?} {index}");
            }
        }
    }

    #[test]
    fn n007_span_grid_row_delete_shrinks_merge_and_keeps_its_text() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (mut document, address) = opened(format);
            // Row 1 anchors the vertical merge. Its two ordinary cells are removed with their text.
            assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteRow { row: 1, empty_only: false }), Ok((2, 3)));
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let table = body_table(&reopened.core, address).unwrap();
            assert_eq!(table.get_raw_row_heights(), [2000, 2800], "{format:?}");
            assert_eq!(table.common.height, 4800);
            for (column, expected) in ["구분", "다", "라"].into_iter().enumerate() {
                assert_eq!(text(&reopened, address, 1, column as u16), expected, "{format:?}");
            }
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages,
                document.layout(PageRange(0..1)).unwrap().pages, "{format:?}");
        }
    }

    #[test]
    fn n010_date_grid_fills_unmerged_cells_beside_merges_in_both_formats() {
        use crate::{TableDateFillError, TableDateStep};
        let sample = fixture_with(["제목🙂", "구분", "2024.01.31", "", "2024년 2월 29일", "유지"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let cell = |row, column| CellParagraph { table: address, row, column, paragraph: 0 };
            let original = document.encode(format).unwrap();
            let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);

            // A rectangle that starts in the vertical merge has no unmerged seed.
            assert_eq!(document.fill_table_date_grid(cell(1, 0), (2, 2), TableDateStep::Months(1)),
                Err(TableDateFillError::Edit(EditDocumentError::UnsupportedContent)), "{format:?}");
            assert_eq!(document.encode(format).unwrap(), original);

            let step = TableDateStep::Months(1);
            assert_eq!(document.preview_table_date_grid(cell(1, 1), (2, 2), step).unwrap(),
                ["2024.02.29", "2024년 3월 29일"], "{format:?}");
            let undo = document.checkpoint().unwrap();
            assert_eq!(document.fill_table_date_grid(cell(1, 1), (2, 2), step), Ok(2), "{format:?}");
            let filled = document.encode(format).unwrap();
            let reopened = EngineDocument::open(&filled).unwrap();
            for (row, column, expected) in [(1, 1, "2024.01.31"), (1, 2, "2024.02.29"),
                (2, 1, "2024년 2월 29일"), (2, 2, "2024년 3월 29일")]
            {
                assert_eq!(text(&reopened, address, row, column), expected, "{format:?} {row},{column}");
            }
            let table = body_table(&reopened.core, address).unwrap();
            let spans: Vec<_> = table.cells.iter().filter(|cell| (cell.row_span, cell.col_span) != (1, 1))
                .map(|cell| (cell.row, cell.col, cell.row_span, cell.col_span, cell.paragraphs[0].text.clone())).collect();
            assert_eq!(spans, [(0, 0, 1, 3, "제목🙂".to_owned()), (1, 0, 2, 1, "구분".to_owned())], "{format:?}");
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages,
                document.layout(PageRange(0..1)).unwrap().pages, "{format:?}");
            let redo = document.checkpoint().unwrap();
            document.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
            assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0), before_page);
            document.restore_checkpoint(&redo).unwrap();
            assert_eq!(document.encode(format).unwrap(), filled);
        }
    }

    /// 4×3 with one repeated title row merged across, and a body vertical merge over rows 2–3.
    fn repeated_title_fixture() -> EngineDocument {
        use crate::{TablePageBreak as PageBreak, TablePagination};
        let mut sample = EngineDocument::create(NewDocument::default()).unwrap();
        sample.core.create_table_native(0, 0, 0, 4, 3).unwrap();
        let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
        sample.set_table_pagination(address, TablePagination {
            page_break: PageBreak::Row, header_rows: 1, repeat_header: true,
        }).unwrap();
        sample.core.merge_table_cells_native(0, 0, address.control, 0, 0, 0, 2).unwrap();
        sample.core.merge_table_cells_native(0, 0, address.control, 2, 0, 3, 0).unwrap();
        let texts = ["제목🙂", "가", "나", "다", "구분", "라", "마", "바", "사"];
        for (cell, text) in texts.into_iter().enumerate() {
            sample.core.insert_text_in_cell_native(0, 0, address.control, cell, 0, 0, text).unwrap();
        }
        let heights = [2000_u32, 2200, 2400, 2600];
        let section = &mut sample.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        let owners: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        assert_eq!(owners, [(0, 0), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2), (3, 1), (3, 2)]);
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

    #[test]
    fn n007_span_grid_repeated_title_table_edits_body_rows_only_in_both_formats() {
        let sample = repeated_title_fixture();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let address = document.tables_in_paragraph(FIRST).unwrap()[0];
            let table = body_table(&document.core, address).unwrap();
            assert_eq!(grid_tracks(table, true).map(|tracks| tracks.headings), Some(1), "{format:?}");
            let pagination = document.table_pagination(address).unwrap();
            let original = document.encode(format).unwrap();
            let before_page = document.layout(PageRange(0..1)).unwrap().pages.remove(0);

            // The title row keeps its own verified edits.
            for edit in [SpanGridEdit::InsertRow { index: 0 }, SpanGridEdit::DeleteRow { row: 0, empty_only: false }] {
                assert_eq!(document.edit_span_grid(address, edit), Err(EditDocumentError::UnsupportedContent), "{format:?}");
            }
            assert_eq!(document.encode(format).unwrap(), original);

            // Row 3 lies inside the body vertical merge, which grows by the new row.
            assert_eq!(document.edit_span_grid(address, SpanGridEdit::InsertRow { index: 3 }), Ok((5, 3)), "{format:?}");
            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            let table = body_table(&reopened.core, address).unwrap();
            assert_eq!(table.get_raw_row_heights(), [2000, 2200, 2400, 2600, 2600], "{format:?}");
            let merged = &table.cells[table.cell_index_at(2, 0).unwrap()];
            assert_eq!((merged.row_span, merged.paragraphs[0].text.as_str()), (3, "구분"));
            assert!(table.cells.iter().all(|cell| cell.is_header == (cell.row == 0)), "{format:?}");
            assert_eq!(reopened.table_pagination(address).unwrap(), pagination, "{format:?}");
            for (row, column, expected) in [(3, 1, ""), (3, 2, ""), (4, 1, "바"), (4, 2, "사")] {
                assert_eq!(text(&reopened, address, row, column), expected, "{format:?} {row},{column}");
            }
            assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages,
                document.layout(PageRange(0..1)).unwrap().pages, "{format:?}");

            assert_eq!(document.edit_span_grid(address, SpanGridEdit::DeleteRow { row: 3, empty_only: true }), Ok((4, 3)));
            assert_eq!(document.layout(PageRange(0..1)).unwrap().pages.remove(0), before_page, "{format:?}");
        }
    }

    #[test]
    fn n007_span_grid_rejections_leave_the_document_unchanged() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for case in ["protected", "ambiguous-height", "flat", "range"] {
                let mut sample = fixture();
                let address = sample.tables_in_paragraph(FIRST).unwrap()[0];
                {
                    let section = &mut sample.core.document_mut().sections[0];
                    let Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
                    match case {
                        "protected" => table.cells[2].set_cell_protect(true),
                        "ambiguous-height" => table.cells[3].height += 1,
                        _ => {}
                    }
                }
                if case == "flat" {
                    sample = EngineDocument::create(NewDocument::default()).unwrap();
                    sample.core.create_table_native(0, 0, 0, 3, 3).unwrap();
                }
                let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
                let address = document.tables_in_paragraph(FIRST).unwrap()[0];
                let before = document.encode(format).unwrap();
                let (insert, delete) = if case == "range" {
                    (SpanGridEdit::InsertRow { index: 4 }, SpanGridEdit::DeleteRow { row: 3, empty_only: false })
                } else {
                    (SpanGridEdit::InsertRow { index: 2 }, SpanGridEdit::DeleteRow { row: 2, empty_only: false })
                };
                let wanted = if case == "range" { EditDocumentError::InvalidRange } else { EditDocumentError::UnsupportedContent };
                assert_eq!(document.edit_span_grid(address, insert), Err(wanted), "{format:?}/{case}");
                assert_eq!(document.edit_span_grid(address, delete), Err(wanted), "{format:?}/{case}");
                assert_eq!(document.encode(format).unwrap(), before, "{format:?}/{case}");
            }
        }
    }
}
