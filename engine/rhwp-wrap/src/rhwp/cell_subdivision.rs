use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::DocumentCore;

use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild};
use super::table_rows::{complete_grid_on_one_page, simple_table_anchor, supports_simple_table, take_table};
use super::{body_table, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, TableAddress, supports_body_cell_subdivision_dimensions};

// Pinned subdivision_grid.rs caps row_count * col_count, including covered positions.
const MAX_SUBDIVISION_GRID_POSITIONS: u64 = 200;

impl EngineDocument {
    pub(crate) fn subdivide_body_cell(
        &mut self, address: TableAddress, row: u16, column: u16, rows: u16, columns: u16,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let hwp = self.opened_format == Some(DocumentFormat::Hwp);
        let expanded_grid = rows >= 4 || columns >= 4;
        let hwpx_expanded_grid = !hwp && expanded_grid;
        if !supports_body_cell_subdivision_dimensions(rows, columns) {
            return Err(UnsupportedContent);
        }
        let source = body_table(&self.core, address).ok_or(InvalidRange)?;
        // The engine budgets grid positions, including those covered by a span.
        if (u64::from(source.row_count) + u64::from(rows) - 1)
            * (u64::from(source.col_count) + u64::from(columns) - 1) > MAX_SUBDIVISION_GRID_POSITIONS
        {
            return Err(UnsupportedContent);
        }
        let document = self.core.document();
        let section = &document.sections[address.anchor.section];
        let table_count = section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
            .filter(|control| matches!(control, super::Control::Table(_))).count();
        if (!hwp && self.opened_format != Some(DocumentFormat::Hwpx))
            || document.sections.len() != 1
            || self.core.page_count() != 1 || section.section_def.text_direction != 0
            || (if hwp { !(1..=2).contains(&table_count) } else { table_count != 1 })
            || section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
                .any(|control| matches!(control, super::Control::ColumnDef(columns) if columns.column_count > 1))
            || !simple_table_anchor(&self.core, address) || !supports_simple_table(source)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(UnsupportedContent);
        }
        let hwp_proof = if hwp {
            Some(HwpSubdivisionProof::capture(&self.core, address, row, column)?)
        } else {
            None
        };
        let index = source.cell_index_at(row, column).ok_or(InvalidRange)?;
        let cell = &source.cells[index];
        if (cell.row, cell.col) != (row, column) || cell.paragraphs.len() != 1
            || ((hwp || hwpx_expanded_grid) && rows > 1 && cell.vertical_align != ::rhwp::model::table::VerticalAlign::Top)
            || ((expanded_grid || (hwp && rows > 1 && columns > 1))
                && (cell.width % u32::from(columns) != 0 || cell.height % u32::from(rows) != 0))
            || (hwp && !cell.raw_list_extra.is_empty() && !(cell.raw_list_extra.len() == 13
                && cell.raw_list_extra[..4] == cell.width.to_le_bytes()
                && cell.raw_list_extra[4..].iter().all(|&byte| byte == 0)))
            || i64::from(cell.width / u32::from(columns)) < 200.max(i64::from(cell.padding.left) + i64::from(cell.padding.right) + 1)
            // Horizontal HWP subdivision leaves the row track unchanged. Its stored minimum can exclude
            // the text height, which is checked against the visible cell below.
            || ((!hwp || rows > 1) && i64::from(cell.height / u32::from(rows))
                < 200.max(i64::from(cell.padding.top) + i64::from(cell.padding.bottom) + 1))
        {
            return Err(UnsupportedContent);
        }
        let bounded_grid = expanded_grid || matches!((rows, columns), (2, 3) | (3, 2 | 3));
        let hwpx_layout = hwpx_expanded_grid.then(|| subdivision_layout(&self.core, address, row, column, (0, 0))).transpose()?;
        let retained = (hwp || rows == 3 || bounded_grid).then_some((row, column, cell.paragraphs[0].text.as_str()));
        let before_frame = subdivision_frame(&self.core, address, source, retained, hwp || bounded_grid)?;
        let before = source.clone();
        let mut expected = copy_section_model(section);
        take_table(&mut expected, address).ok_or(InvalidRange)?;
        let resources = document_resource_state(document);
        let retained = retained.map(|(row, column, _)| (row, column, before.cells[index].paragraphs[0].text.as_str()));
        self.atomic_edit(|core| {
            core.split_cell_on_grid_native(address.anchor.section, address.anchor.paragraph, address.control,
                row, column, rows, columns, false).map_err(|_| UnsupportedContent)?;
            let document = core.document();
            let after = body_table(core, address).ok_or(EditFailed)?;
            if document_resource_state(document) != resources || core.page_count() != 1
                || subdivision_frame(core, address, after, retained, hwp || bounded_grid)? != before_frame
                || !matches_division(&before, after, index, rows, columns, hwp)
            {
                return Err(UnsupportedContent);
            }
            let mut actual = copy_section_model(&document.sections[address.anchor.section]);
            take_table(&mut actual, address).ok_or(EditFailed)?;
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.hwpx_axis_shift = after.hwpx_axis_shift;
                before.layout_only_fill_lines = after.layout_only_fill_lines;
            }
            if section_model_digest(&expected) != section_model_digest(&actual) {
                return Err(EditFailed);
            }
            if let Some(proof) = &hwp_proof {
                proof.verify(core, address, row, column, (rows - 1, columns - 1))?;
            }
            if let Some(before) = &hwpx_layout {
                verify_hwpx_expanded_grid(core, address, row, column, (rows, columns), before)?;
            }
            Ok(())
        })
    }
}

fn subdivision_frame(
    core: &DocumentCore, address: TableAddress, table: &Table,
    retained: Option<(u16, u16, &str)>, check_width: bool,
) -> Result<(i64, i64, i64, i64), EditDocumentError> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
    if !complete_grid_on_one_page(core, address, table.row_count, table.col_count, &coordinates)? {
        return Err(EditDocumentError::UnsupportedContent);
    }
    fn find(node: &RenderNode, address: TableAddress) -> Option<&RenderNode> {
        if matches!(&node.node_type, RenderNodeType::Table(table) if table.cell_context.is_none()
            && table.section_index == Some(address.anchor.section)
            && table.para_index == Some(address.anchor.paragraph) && table.control_index == Some(address.control))
        {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, address))
    }
    let tree = core.build_page_render_tree(0).map_err(|_| EditDocumentError::EditFailed)?;
    let table = find(&tree.root, address).ok_or(EditDocumentError::UnsupportedContent)?;
    if let Some((row, column, text)) = retained {
        let cell = table.children.iter().find(|node| matches!(&node.node_type,
            RenderNodeType::TableCell(cell) if (cell.row, cell.col) == (row, column)))
            .ok_or(EditDocumentError::UnsupportedContent)?;
        let mut visible_text = String::new();
        fn text_within_cell(node: &RenderNode, cell: &RenderNode, check_width: bool, text: &mut String) -> bool {
            if !node.visible || node.editor_only {
                return true;
            }
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if !run.text.is_empty() {
                    let bounds = node.bbox;
                    let cell = cell.bbox;
                    if !(bounds.y >= cell.y - 0.01 && bounds.y + bounds.height <= cell.y + cell.height + 0.01
                        && (!check_width || (bounds.x >= cell.x - 0.01 && bounds.x + bounds.width <= cell.x + cell.width + 0.01)))
                    {
                        return false;
                    }
                    text.push_str(&run.text);
                }
            }
            node.children.iter().all(|child| text_within_cell(child, cell, check_width, text))
        }
        if !text_within_cell(cell, cell, check_width, &mut visible_text) || visible_text != text {
            return Err(EditDocumentError::UnsupportedContent);
        }
    }
    let unit = |value: f64| (value * 75.0).round() as i64;
    let bounds = table.bbox;
    Ok((unit(bounds.x), unit(bounds.y), unit(bounds.width), unit(bounds.height)))
}

fn matches_division(before: &Table, after: &Table, index: usize, rows: u16, columns: u16, hwp: bool) -> bool {
    let source = &before.cells[index];
    if (after.row_count, after.col_count) != (before.row_count + rows - 1, before.col_count + columns - 1)
        || after.cells.len() != before.cells.len() + usize::from(rows * columns) - 1
    {
        return false;
    }
    let at = |row, column| after.cell_index_at(row, column).and_then(|index| after.cells.get(index));
    for cell in &before.cells {
        if std::ptr::eq(cell, source) {
            continue;
        }
        let mut expected = cell.clone();
        expected.row += if cell.row > source.row { rows - 1 } else { 0 };
        expected.col += if cell.col > source.col { columns - 1 } else { 0 };
        expected.row_span += if cell.row == source.row { rows - 1 } else { 0 };
        expected.col_span += if cell.col == source.col { columns - 1 } else { 0 };
        if !at(expected.row, expected.col).is_some_and(|actual| record_digest(actual) == record_digest(&expected)) {
            return false;
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let width = source.width / u32::from(columns) + if column == 0 { source.width % u32::from(columns) } else { 0 };
            let height = source.height / u32::from(rows) + if row == 0 { source.height % u32::from(rows) } else { 0 };
            let Some(actual) = at(source.row + row, source.col + column) else { return false };
            let mut expected = if (row, column) == (0, 0) { source.clone() }
                else { Cell::new_from_template(source.col + column, source.row + row, width, height, source) };
            // HWP LIST_HEADER keeps a cached width in its standard zero-tailed extension.
            if hwp && expected.raw_list_extra.get(..4) == Some(source.width.to_le_bytes().as_slice()) {
                expected.raw_list_extra[..4].copy_from_slice(&width.to_le_bytes());
            }
            (expected.width, expected.height) = (width, height);
            if expected.paragraphs.len() != actual.paragraphs.len() { return false; }
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if record_digest(&expected) != record_digest(actual) { return false; }
        }
    }
    let mut expected = before.clone();
    expected.cells.clone_from(&after.cells);
    expected.row_count = after.row_count;
    expected.col_count = after.col_count;
    expected.row_sizes = (0..expected.row_count)
        .map(|row| expected.cells.iter().filter(|cell| cell.row == row).count() as i16).collect();
    expected.rebuild_grid();
    record_digest(&expected) == record_digest(after)
}

type RawRecord = (u16, u16, Vec<u8>);
type VisibleBox = [i64; 4];

#[derive(Default)]
struct SubdivisionLayout {
    target_cells: Vec<VisibleBox>,
    tables: Vec<VisibleBox>,
    cells: Vec<(u16, u16, VisibleBox)>,
    text: Vec<(String, VisibleBox, Option<u32>, Option<u16>)>,
}

struct HwpSubdivisionProof {
    table_ordinal: usize,
    untouched: Vec<RawRecord>,
    caret: (u32, u32, u32),
    layout: SubdivisionLayout,
}

impl HwpSubdivisionProof {
    fn capture(core: &DocumentCore, address: TableAddress, row: u16, column: u16) -> Result<Self, EditDocumentError> {
        use super::Control;
        use EditDocumentError::UnsupportedContent;
        let section = &core.document().sections[address.anchor.section];
        let mut tables = Vec::new();
        for (paragraph, host) in section.paragraphs.iter().enumerate() {
            for (control, model) in host.controls.iter().enumerate() {
                if let Control::Table(table) = model {
                    let owner = TableAddress { anchor: crate::BodyParagraph { paragraph, ..address.anchor }, control };
                    if !supports_simple_table(table) || !simple_table_anchor(core, owner)
                        || !complete_grid_on_one_page(core, owner, table.row_count, table.col_count,
                            &table.cells.iter().map(|cell| (cell.row, cell.col)).collect::<Vec<_>>())?
                    {
                        return Err(UnsupportedContent);
                    }
                    tables.push(owner);
                }
            }
        }
        let table_ordinal = tables.iter().position(|&owner| owner == address).ok_or(UnsupportedContent)?;
        Ok(Self {
            table_ordinal,
            untouched: hwp_records_outside_table(section, table_ordinal)?,
            caret: hwp_caret(core),
            layout: subdivision_layout(core, address, row, column, (0, 0))?,
        })
    }

    fn verify(&self, core: &DocumentCore, address: TableAddress, row: u16, column: u16, inserted: (u16, u16)) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let output = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| EditFailed)?;
        let actual = subdivision_layout(core, address, row, column, inserted)?;
        if !output.content_loss().is_empty() || hwp_caret(core) != self.caret
            || self.layout.tables != actual.tables || self.layout.cells != actual.cells || self.layout.text != actual.text
        {
            return Err(UnsupportedContent);
        }
        if (inserted.0 > 0 && inserted.1 > 0) || inserted.0 >= 3 || inserted.1 >= 3 {
            let [original] = self.layout.target_cells.as_slice() else { return Err(UnsupportedContent) };
            if !grid_covers(*original, &actual.target_cells, usize::from(inserted.0) + 1, usize::from(inserted.1) + 1) {
                return Err(UnsupportedContent);
            }
        } else if inserted.0 > 0 {
            let [[left, top, right, bottom]] = self.layout.target_cells.as_slice() else { return Err(UnsupportedContent) };
            // Compare rounded edges, not independently rounded heights. The stored
            // odd unit and layout rounding can put the shared edge one unit off center.
            if actual.target_cells.len() != usize::from(inserted.0) + 1 {
                return Err(UnsupportedContent);
            }
            let mut edge = *top;
            let (mut shortest, mut tallest) = (i64::MAX, 0);
            for [x, y, right_edge, next] in actual.target_cells {
                if x != *left || right_edge != *right || y != edge || next <= y {
                    return Err(UnsupportedContent);
                }
                let height = next - y;
                shortest = shortest.min(height);
                tallest = tallest.max(height);
                edge = next;
            }
            if edge != *bottom || tallest - shortest > 2 {
                return Err(UnsupportedContent);
            }
        }
        let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| EditFailed)?;
        let section = &saved.core.document().sections[address.anchor.section];
        if saved.opened_format != Some(DocumentFormat::Hwp) || saved.core.page_count() != 1
            || hwp_caret(&saved.core) != self.caret
            || hwp_records_outside_table(section, self.table_ordinal)? != self.untouched
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || section_model_digest(section) != section_model_digest(&core.document().sections[address.anchor.section])
            || document_resource_state(saved.core.document()) != document_resource_state(core.document())
        {
            return Err(UnsupportedContent);
        }
        super::table_rows::verify_split_page(core, &saved)
    }
}

fn verify_hwpx_expanded_grid(
    core: &DocumentCore, address: TableAddress, row: u16, column: u16, (rows, columns): (u16, u16), before: &SubdivisionLayout,
) -> Result<(), EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    let [original] = before.target_cells.as_slice() else { return Err(UnsupportedContent) };
    let actual = subdivision_layout(core, address, row, column, (rows - 1, columns - 1))?;
    if before.tables != actual.tables || before.cells != actual.cells || before.text != actual.text
        || !grid_covers(*original, &actual.target_cells, usize::from(rows), usize::from(columns))
    {
        return Err(UnsupportedContent);
    }
    let output = core.export_hwpx_native_with_report().map_err(|_| EditFailed)?;
    if !output.content_loss().is_empty() {
        return Err(UnsupportedContent);
    }
    let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| EditFailed)?;
    let live = body_table(core, address).ok_or(EditFailed)?;
    let reopened = body_table(&saved.core, address).ok_or(EditFailed)?;
    if saved.opened_format != Some(DocumentFormat::Hwpx) || saved.core.page_count() != 1
        || (live.row_count, live.col_count) != (reopened.row_count, reopened.col_count)
        || live.get_raw_row_heights() != reopened.get_raw_row_heights()
        || live.cells.len() != reopened.cells.len()
        || live.cells.iter().zip(&reopened.cells).any(|(a, b)|
            (a.row, a.col, a.row_span, a.col_span, a.width, a.height)
                != (b.row, b.col, b.row_span, b.col_span, b.width, b.height)
            || !a.paragraphs.iter().map(|p| &p.text).eq(b.paragraphs.iter().map(|p| &p.text)))
    {
        return Err(UnsupportedContent);
    }
    super::table_rows::verify_split_page(core, &saved)
}

fn grid_covers([left, top, right, bottom]: VisibleBox, cells: &[VisibleBox], rows: usize, columns: usize) -> bool {
    if cells.len() != rows * columns {
        return false;
    }
    let first_row = &cells[..columns];
    let mut y = top;
    let (mut shortest, mut tallest) = (i64::MAX, 0);
    for row in cells.chunks_exact(columns) {
        let mut x = left;
        let end = row[0][3];
        if end <= y {
            return false;
        }
        let (mut narrowest, mut widest) = (i64::MAX, 0);
        for (&[start, cell_top, next, cell_bottom], reference) in row.iter().zip(first_row) {
            if start != x || next <= x || cell_top != y || cell_bottom != end
                || (start, next) != (reference[0], reference[2])
            {
                return false;
            }
            narrowest = narrowest.min(next - x);
            widest = widest.max(next - x);
            x = next;
        }
        if x != right || widest - narrowest > 2 {
            return false;
        }
        shortest = shortest.min(end - y);
        tallest = tallest.max(end - y);
        y = end;
    }
    y == bottom && tallest - shortest <= 2
}

fn hwp_caret(core: &DocumentCore) -> (u32, u32, u32) {
    let p = &core.document().doc_properties;
    (p.caret_list_id, p.caret_para_id, p.caret_char_pos)
}

fn hwp_records_outside_table(
    section: &::rhwp::model::document::Section, ordinal: usize,
) -> Result<Vec<RawRecord>, EditDocumentError> {
    use ::rhwp::parser::{record::Record, tags::{HWPTAG_CTRL_HEADER, HWPTAG_TABLE}};
    use EditDocumentError::UnsupportedContent;
    let records = Record::read_all(section.raw_stream.as_deref().ok_or(UnsupportedContent)?)
        .map_err(|_| UnsupportedContent)?;
    let (table, record) = records.iter().enumerate().filter(|(_, record)| record.tag_id == HWPTAG_TABLE)
        .nth(ordinal).ok_or(UnsupportedContent)?;
    let start = (0..table).rev().find(|&i| records[i].level < record.level).ok_or(UnsupportedContent)?;
    let header = &records[start];
    if header.tag_id != HWPTAG_CTRL_HEADER {
        return Err(UnsupportedContent);
    }
    let end = (table + 1..records.len()).find(|&i| records[i].level <= header.level).unwrap_or(records.len());
    // Keep the control header itself as well as every record outside this table.
    Ok(records.into_iter().enumerate().filter(|(i, _)| *i <= start || *i >= end)
        .map(|(_, rec)| (rec.tag_id, rec.level, rec.data)).collect())
}

fn subdivision_layout(
    core: &DocumentCore, address: TableAddress, row: u16, column: u16, inserted: (u16, u16),
) -> Result<SubdivisionLayout, EditDocumentError> {
    use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
    fn visit(node: &RenderNode, address: TableAddress, row: u16, column: u16, inserted: (u16, u16),
        target: bool, out: &mut SubdivisionLayout) {
        if !node.visible || node.editor_only { return; }
        let b = node.bbox;
        let bounds = [b.x, b.y, b.width, b.height].map(|v| (v * 75.0).round() as i64);
        let mut target = target;
        match &node.node_type {
            RenderNodeType::Table(table) => {
                out.tables.push(bounds);
                target = table.section_index == Some(address.anchor.section)
                    && table.para_index == Some(address.anchor.paragraph) && table.control_index == Some(address.control);
            }
            RenderNodeType::TableCell(cell) if target => {
                let (row_end, column_end) = (row + inserted.0, column + inserted.1);
                if (row..=row_end).contains(&cell.row) && (column..=column_end).contains(&cell.col) {
                    out.target_cells.push([b.x, b.y, b.x + b.width, b.y + b.height].map(|v| (v * 75.0).round() as i64));
                } else {
                    let before_row = if cell.row > row_end { cell.row - inserted.0 } else { cell.row };
                    let before_column = if cell.col > column_end { cell.col - inserted.1 } else { cell.col };
                    out.cells.push((before_row, before_column, bounds));
                }
            }
            RenderNodeType::TextRun(run) if !run.text.is_empty() => {
                out.text.push((run.text.clone(), bounds, run.char_shape_id, run.para_shape_id));
            }
            _ => {}
        }
        for child in &node.children { visit(child, address, row, column, inserted, target, out); }
    }
    let tree = core.build_page_render_tree(0).map_err(|_| EditDocumentError::EditFailed)?;
    let mut result = SubdivisionLayout::default();
    visit(&tree.root, address, row, column, inserted, false, &mut result);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellParagraph, CellTextRange, NewDocument, PageLength, PageRange, TextPosition};

    #[test]
    fn vertical_thirds_keep_neighbor_cells_and_round_trip_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            subdivision_keeps_neighbor_cells_and_round_trips(3, 1, format);
        }
    }

    #[test]
    fn rectangular_halves_hwp_keeps_neighbor_cells_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(2, 2, DocumentFormat::Hwp);
    }

    #[test]
    fn rectangular_thirds_hwp_keeps_neighbor_cells_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(2, 3, DocumentFormat::Hwp);
    }

    #[test]
    fn vertical_rectangular_thirds_hwp_keeps_neighbor_cells_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(3, 2, DocumentFormat::Hwp);
    }

    #[test]
    fn new_four_track_dimensions_round_trip_in_both_formats() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for (rows, columns) in [(1, 4), (2, 4), (4, 1), (4, 3), (3, 4), (4, 4)] {
                println!("checking {format:?} {rows}x{columns}");
                subdivision_keeps_neighbor_cells_and_round_trips(rows, columns, format);
                for (width, height) in [(19202, 12000), (19200, 12001)] {
                    if (width == 19202 && columns == 1) || (height == 12001 && rows == 1) {
                        continue;
                    }
                    let (mut doc, address) = subdivision_seed(width, height, format);
                    let before = doc.encode(format).unwrap();
                    let layout = doc.layout(PageRange(0..1)).unwrap();
                    assert_eq!(doc.subdivide_body_cell(address, 0, 0, rows, columns), Err(EditDocumentError::UnsupportedContent));
                    assert_eq!(doc.encode(format).unwrap(), before);
                    assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
                }
            }
        }
    }

    #[test]
    fn five_to_eight_tracks_preserve_both_formats_under_existing_proofs() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for (rows, columns) in (1..=8).flat_map(|rows| (1..=8).map(move |columns| (rows, columns)))
                .filter(|&(rows, columns)| rows >= 5 || columns >= 5)
            {
                println!("extended grid {format:?} {rows}x{columns}");
                subdivision_keeps_neighbor_cells_and_round_trips(rows, columns, format);
            }
            for (width, height) in [(24002, 12000), (24000, 12001), (12000, 12000)] {
                let (mut doc, address) = subdivision_seed(width, height, format);
                let bytes = doc.encode(format).unwrap();
                let layout = doc.layout(PageRange(0..1)).unwrap();
                assert_eq!(doc.subdivide_body_cell(address, 0, 0, 5, 5),
                    Err(EditDocumentError::UnsupportedContent), "{format:?}, {width}x{height}");
                assert_eq!(doc.encode(format).unwrap(), bytes);
                assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
            }
        }
    }

    #[test]
    fn subdivision_rejects_over_budget_and_outside_axes_without_changes() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = crate::new_document(NewDocument::default()).unwrap();
            let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
            // 10×14 fits the source budget, but 8×1 at (0,0) would yield 17×14 = 238 positions.
            let address = seed.insert_table_with_width(at, 10, 14, PageLength(35000)).unwrap().table;
            let mut doc = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let layout = doc.layout(PageRange(0..1)).unwrap();
            let table = body_table(&doc.inner.core, address).unwrap();
            assert_eq!((table.row_count, table.col_count), (10, 14));
            for (rows, columns) in [(8, 1), (9, 1), (1, 9), (0, 2), (1, 1)] {
                assert_eq!(doc.subdivide_body_cell(address, 0, 0, rows, columns), Err(EditDocumentError::UnsupportedContent));
                assert_eq!(doc.encode(format).unwrap(), before);
                assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
            }
        }
    }

    #[test]
    fn hwp_four_by_two_preserves_grid_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(4, 2, DocumentFormat::Hwp);
    }

    #[test]
    fn hwpx_four_by_two_preserves_grid_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(4, 2, DocumentFormat::Hwpx);
    }

    #[test]
    fn four_by_two_rejects_uneven_tracks_in_both_formats() {
        for (format, width, height) in [
            (DocumentFormat::Hwp, 18002, 12000),
            (DocumentFormat::Hwp, 18000, 12001),
            (DocumentFormat::Hwpx, 18002, 12000),
            (DocumentFormat::Hwpx, 18000, 12001),
        ] {
            let (mut doc, address) = subdivision_seed(width, height, format);
            let before = doc.encode(format).unwrap();
            let layout = doc.layout(PageRange(0..1)).unwrap();
            assert_eq!(doc.subdivide_body_cell(address, 0, 0, 4, 2), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
        }
    }

    #[test]
    fn square_thirds_hwp_keeps_neighbor_cells_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(3, 3, DocumentFormat::Hwp);
    }

    #[test]
    fn square_thirds_hwp_rejects_uneven_tracks_without_changes() {
        for (width, height, remainder) in [(18002, 9000, (1, 0)), (18000, 9001, (0, 1))] {
            let format = DocumentFormat::Hwp;
            let (mut doc, address) = subdivision_seed(width, height, format);
            let cell = &body_table(&doc.inner.core, address).unwrap().cells[0];
            assert_eq!((cell.width % 3, cell.height % 3), remainder);
            let before = doc.encode(format).unwrap();
            let layout = doc.layout(PageRange(0..1)).unwrap();
            assert_eq!(doc.subdivide_body_cell(address, 0, 0, 3, 3), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
        }
    }

    #[test]
    fn vertical_rectangular_thirds_hwp_rejects_uneven_tracks_without_changes() {
        for (width, height) in [(18002, 9000), (18000, 9001)] {
            let format = DocumentFormat::Hwp;
            let (mut doc, address) = subdivision_seed(width, height, format);
            let cell = &body_table(&doc.inner.core, address).unwrap().cells[0];
            assert_ne!((cell.width % 2, cell.height % 3), (0, 0));
            let before = doc.encode(format).unwrap();
            let layout = doc.layout(PageRange(0..1)).unwrap();
            assert_eq!(doc.subdivide_body_cell(address, 0, 0, 3, 2), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
        }
    }

    #[test]
    fn rectangular_halves_hwpx_keeps_neighbor_cells_and_round_trips() {
        subdivision_keeps_neighbor_cells_and_round_trips(2, 2, DocumentFormat::Hwpx);
    }

    fn subdivision_seed(width: u32, height: u32, format: DocumentFormat) -> (crate::Document, TableAddress) {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        let address = seed.insert_table_with_width(at, 2, 2, PageLength(width)).unwrap().table;
        for (row, column, text) in [(0, 0, "한"), (0, 1, "옆"), (1, 0, "아래")] {
            let paragraph = CellParagraph { table: address, row, column, paragraph: 0 };
            seed.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, text).unwrap();
        }
        if height >= 12000 {
            let cell = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
            assert!(seed.set_cell_character_format(cell, crate::CellCharacterFormat::Bold(true)).unwrap());
        }
        let section = &mut seed.inner.core.document_mut().sections[0];
        section.raw_stream = None;
        let super::super::Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
        for cell in &mut table.cells {
            if cell.row == 0 { cell.height = height; }
        }
        table.cells[0].vertical_align = ::rhwp::model::table::VerticalAlign::Top;
        table.common.height = table.get_raw_row_heights().iter().sum();
        if let Some(raw) = table.raw_ctrl_data.get_mut(16..20) {
            raw.copy_from_slice(&table.common.height.to_le_bytes());
        }
        (crate::open_document(&seed.encode(format).unwrap()).unwrap(), address)
    }

    #[test]
    fn rectangular_thirds_hwp_rejects_uneven_tracks_without_changes() {
        for (width, height) in [(18002, 9000), (18000, 9001)] {
            let format = DocumentFormat::Hwp;
            let (mut doc, address) = subdivision_seed(width, height, format);
            let cell = &body_table(&doc.inner.core, address).unwrap().cells[0];
            assert_ne!((cell.width % 3, cell.height % 2), (0, 0));
            let before = doc.encode(format).unwrap();
            let layout = doc.layout(PageRange(0..1)).unwrap();
            assert_eq!(doc.subdivide_body_cell(address, 0, 0, 2, 3), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), layout);
        }
    }

    fn subdivision_keeps_neighbor_cells_and_round_trips(rows: u16, columns: u16, format: DocumentFormat) {
        let extended = rows >= 5 || columns >= 5;
        let expanded = rows >= 4 || columns >= 4;
        let height = if extended { 3000 * u32::from(rows).max(4) } else if expanded { 12000 } else { 9000 };
        let width = if extended { (5000 * u32::from(columns)).max(18000) }
            else if expanded { 19200 } else if columns >= 2 { 18000 } else { 17001 };
        let (mut doc, address) = subdivision_seed(width, height, format);
        let before = doc.encode(format).unwrap();
        let original = doc.layout(PageRange(0..1)).unwrap();
        let model = body_table(&doc.inner.core, address).unwrap();
        let target_width = model.cells[0].width;
        let original_heights = model.get_raw_row_heights();
        let mut neighbor = model.cells[1].clone();
        neighbor.row_span = rows;
        neighbor.col = columns;
        let checkpoint = doc.checkpoint().unwrap();
        if format == DocumentFormat::Hwp {
            for (rows, columns) in [(1, 1), (9, 3), (3, 9)] {
                assert_eq!(doc.subdivide_body_cell(address, 0, 0, rows, columns), Err(EditDocumentError::UnsupportedContent));
            }
            assert_eq!(doc.encode(format).unwrap(), before);
        }
        if format == DocumentFormat::Hwp && rows > 1 {
            let mut short = crate::open_document(&before).unwrap();
            let section = &mut short.inner.core.document_mut().sections[0];
            section.raw_stream = None;
            let super::super::Control::Table(table) = &mut section.paragraphs[0].controls[address.control] else { panic!() };
            for cell in &mut table.cells {
                if cell.row == 0 { cell.height = if rows == 2 { 1800 } else { 1801 }; }
            }
            table.common.height = table.get_raw_row_heights().iter().sum();
            if let Some(raw) = table.raw_ctrl_data.get_mut(16..20) {
                raw.copy_from_slice(&table.common.height.to_le_bytes());
            }
            let input = short.encode(format).unwrap();
            let mut native = crate::open_document(&input).unwrap();
            native.inner.core.split_cell_on_grid_native(0, 0, address.control, 0, 0, rows, columns, false).unwrap();
            let mut guarded = crate::open_document(&input).unwrap();
            let baseline = guarded.encode(format).unwrap();
            let layout = guarded.layout(PageRange(0..1)).unwrap();
            assert_eq!(guarded.subdivide_body_cell(address, 0, 0, rows, columns), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(guarded.encode(format).unwrap(), baseline);
            assert_eq!(guarded.layout(PageRange(0..1)).unwrap(), layout);
        }
        let result = doc.subdivide_body_cell(address, 0, 0, rows, columns);
        result.unwrap_or_else(|error| panic!("{format:?} {rows}x{columns}: {error:?}"));
        let live = body_table(&doc.inner.core, address).unwrap();
        let live_neighbor = &live.cells[live.cell_index_at(0, columns).unwrap()];
        assert_eq!(record_digest(live_neighbor), record_digest(&neighbor), "{format:?}: live neighbor (0,{columns})");
        let after = doc.encode(format).unwrap();
        let saved = crate::open_document(&after).unwrap();
        let table = body_table(&saved.inner.core, address).unwrap();
        assert_eq!((table.row_count, table.col_count), (rows + 1, columns + 1));
        if format == DocumentFormat::Hwp && (expanded || matches!((rows, columns), (2, 3) | (3, 2 | 3))) {
            let mut heights = vec![height / u32::from(rows); usize::from(rows)];
            heights.push(original_heights[1]);
            assert_eq!(table.get_raw_row_heights(), heights);
            let input = crate::open_document(&before).unwrap();
            let section = |doc: &crate::Document| hwp_records_outside_table(&doc.inner.core.document().sections[0], 0).unwrap();
            assert_eq!(section(&saved), section(&input));
        }
        let reopened_neighbor = &table.cells[table.cell_index_at(0, columns).unwrap()];
        // HWPX emits new document-local XML paragraph IDs when cell order changes.
        // Only the four-byte parsed id slot may differ after reopening.
        if format == DocumentFormat::Hwpx && (columns == 2 || expanded) {
            let [old] = neighbor.paragraphs.as_mut_slice() else { panic!("expected one neighbor paragraph"); };
            let [new] = reopened_neighbor.paragraphs.as_slice() else { panic!("expected one reopened neighbor paragraph"); };
            assert_eq!((old.raw_header_extra.len(), new.raw_header_extra.len()), (10, 10));
            let id = |extra: &[u8]| u32::from_le_bytes(extra[6..10].try_into().unwrap());
            let ids = (id(&old.raw_header_extra), id(&new.raw_header_extra));
            assert_eq!(ids, (1, u32::from(columns)), "HWPX fixture's neighbor paragraph sequence");
            println!("Hwpx, neighbor (0,1) -> (0,{columns}), paragraph XML id {} -> {}", ids.0, ids.1);
            old.raw_header_extra[6..10].copy_from_slice(&new.raw_header_extra[6..10]);
        }
        let actual = serde_json::to_value(reopened_neighbor).unwrap();
        let expected = serde_json::to_value(&neighbor).unwrap();
        if let Some((path, before, after)) = first_difference(&expected, &actual, String::new()) {
            panic!("{format:?}, neighbor (0,1) -> (0,{columns}), {path}: before={before}; reopened={after}");
        }
        for row in 0..rows {
            for column in 0..columns {
                let cell = &table.cells[table.cell_index_at(row, column).unwrap()];
                assert_eq!((cell.width, cell.height), (target_width / u32::from(columns), height / u32::from(rows)));
                assert_eq!(cell.paragraphs[0].text, if (row, column) == (0, 0) { "한" } else { "" });
            }
        }
        assert_eq!(saved.layout(PageRange(0..1)).unwrap(), doc.layout(PageRange(0..1)).unwrap());
        let redo = extended.then(|| doc.checkpoint().unwrap());
        doc.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(doc.encode(format).unwrap(), before);
        assert_eq!(doc.layout(PageRange(0..1)).unwrap(), original);
        if let Some(redo) = redo {
            doc.restore_checkpoint(&redo).unwrap();
            assert_eq!(doc.encode(format).unwrap(), after);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), saved.layout(PageRange(0..1)).unwrap());
        }
    }

    fn first_difference<'a>(
        before: &'a serde_json::Value, after: &'a serde_json::Value, path: String,
    ) -> Option<(String, &'a serde_json::Value, &'a serde_json::Value)> {
        use serde_json::Value;
        match (before, after) {
            (Value::Object(before), Value::Object(after)) if before.keys().eq(after.keys()) => before.iter()
                .find_map(|(key, value)| first_difference(value, &after[key], format!("{path}.{key}"))),
            (Value::Array(before), Value::Array(after)) if before.len() == after.len() => before.iter().zip(after)
                .enumerate().find_map(|(index, (a, b))| first_difference(a, b, format!("{path}[{index}]"))),
            _ => (before != after).then_some((path, before, after)),
        }
    }

}
