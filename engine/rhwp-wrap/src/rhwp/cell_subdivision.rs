use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::DocumentCore;

use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild};
use super::table_rows::{complete_grid_on_one_page, simple_table_anchor, supports_simple_table, take_table};
use super::{body_table, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, TableAddress};

impl EngineDocument {
    pub(crate) fn subdivide_body_cell(
        &mut self, address: TableAddress, row: u16, column: u16, rows: u16, columns: u16,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if !matches!((rows, columns), (1, 2 | 3) | (2 | 3, 1..=3)) {
            return Err(UnsupportedContent);
        }
        let source = body_table(&self.core, address).ok_or(InvalidRange)?;
        let document = self.core.document();
        let section = &document.sections[address.anchor.section];
        let table_count = section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
            .filter(|control| matches!(control, super::Control::Table(_))).count();
        if self.opened_format != Some(DocumentFormat::Hwpx) || document.sections.len() != 1
            || self.core.page_count() != 1 || section.section_def.text_direction != 0
            || table_count != 1 || section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
                .any(|control| matches!(control, super::Control::ColumnDef(columns) if columns.column_count > 1))
            || !simple_table_anchor(&self.core, address) || !supports_simple_table(source)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(UnsupportedContent);
        }
        let index = source.cell_index_at(row, column).ok_or(InvalidRange)?;
        let cell = &source.cells[index];
        if (cell.row, cell.col) != (row, column) || cell.paragraphs.len() != 1
            || i64::from(cell.width / u32::from(columns)) < 200.max(i64::from(cell.padding.left) + i64::from(cell.padding.right) + 1)
            || i64::from(cell.height / u32::from(rows)) < 200.max(i64::from(cell.padding.top) + i64::from(cell.padding.bottom) + 1)
        {
            return Err(UnsupportedContent);
        }
        let bounded_grid = matches!((rows, columns), (2, 3) | (3, 2 | 3));
        let retained = (rows == 3 || bounded_grid).then_some((row, column, cell.paragraphs[0].text.as_str()));
        let before_frame = subdivision_frame(&self.core, address, source, retained, bounded_grid)?;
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
                || subdivision_frame(core, address, after, retained, bounded_grid)? != before_frame
                || !matches_division(&before, after, index, rows, columns)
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

fn matches_division(before: &Table, after: &Table, index: usize, rows: u16, columns: u16) -> bool {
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
