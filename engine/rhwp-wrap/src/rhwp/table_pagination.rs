use ::rhwp::model::{
    raw_provenance::{record_digest, section_model_digest},
    table::TablePageBreak as EnginePageBreak,
};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::{simple_table_anchor, supports_simple_table, take_table};
use super::{body_table, page_rect, EngineDocument, RenderNode, RenderNodeType};
use crate::{EditDocumentError, TableAddress, TablePageBreak, TablePagination, TableStructureError};

impl EngineDocument {
    pub(crate) fn verify_table_title_layout(
        &self, address: TableAddress, origin_page: u32,
    ) -> Result<(), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(TableNotFound)?;
        let mut options = self.table_pagination(address)?;
        // 제목 줄 자동 반복 with no title row (Hangul 2024's new table, 12-13) repeats nothing.
        options.repeat_header &= options.header_rows > 0;
        let rows = usize::from(table.row_count);
        let columns = usize::from(table.col_count);
        if rows == 0 || columns == 0 || rows * columns > 200
            || table.cells.len() != rows * columns || !simple_table_anchor(&self.core, address)
            || (options.repeat_header && options.page_break != TablePageBreak::Row)
        {
            return Err(UnsupportedContent);
        }
        let heading_count = usize::from(options.header_rows) * columns;
        if heading_count > table.cells.len() || (options.repeat_header && (heading_count == 0 || heading_count == table.cells.len())) {
            return Err(UnsupportedContent);
        }
        let mut seen = vec![false; table.cells.len()];
        for index in origin_page..self.core.page_count() {
            let tree = self.core.build_page_render_tree(index).map_err(|_| UnsupportedContent)?;
            let page = page_rect(tree.root.bbox);
            let mut fragments = Vec::new();
            collect_direct_table_nodes(&tree.root, address, &mut fragments);
            if fragments.is_empty() { break; }
            for fragment in fragments {
                let mut headings = vec![false; heading_count];
                let mut body = false;
                for node in &fragment.children {
                    let RenderNodeType::TableCell(cell) = &node.node_type else { continue };
                    if !node.visible || node.editor_only { continue; }
                    let model_index = usize::from(cell.row) * columns + usize::from(cell.col);
                    if usize::from(cell.col) >= columns || model_index >= seen.len()
                        || cell.row_span != 1 || cell.col_span != 1
                        || cell.model_cell_index.is_some_and(|index| index as usize != model_index)
                    {
                        return Err(UnsupportedContent);
                    }
                    let Some(source) = table.cells.get(model_index) else { return Err(UnsupportedContent) };
                    if source.row != cell.row || source.col != cell.col || source.cell_protect() {
                        return Err(UnsupportedContent);
                    }
                    seen[model_index] = true;
                    if model_index >= heading_count {
                        body = true;
                    } else if options.repeat_header {
                        let rect = page_rect(node.bbox);
                        const TOLERANCE: f64 = 0.2;
                        if cell.page_fragment || !(rect.width > 0.0 && rect.height > 0.0
                            && rect.x >= page.x - TOLERANCE && rect.y >= page.y - TOLERANCE
                            && rect.x + rect.width <= page.x + page.width + TOLERANCE
                            && rect.y + rect.height <= page.y + page.height + TOLERANCE)
                        {
                            return Err(UnsupportedContent);
                        }
                        headings[model_index] = true;
                    }
                }
                if options.repeat_header && (!body || headings.contains(&false)) {
                    return Err(UnsupportedContent);
                }
            }
        }
        if seen.contains(&false) { return Err(UnsupportedContent); }
        Ok(())
    }

    pub(crate) fn table_pagination(&self, address: TableAddress) -> Result<TablePagination, TableStructureError> {
        let table = body_table(&self.core, address).ok_or(TableStructureError::TableNotFound)?;
        let header_rows = table.cells.iter().filter(|cell| cell.is_header)
            .map(|cell| cell.row.saturating_add(1)).max().unwrap_or(0);
        if table.cells.iter().any(|cell| cell.is_header != (cell.row < header_rows)) {
            return Err(TableStructureError::UnsupportedContent);
        }
        let page_break = match table.page_break {
            EnginePageBreak::None => TablePageBreak::None,
            EnginePageBreak::CellBreak => TablePageBreak::Cell,
            EnginePageBreak::RowBreak => TablePageBreak::Row,
        };
        Ok(TablePagination { page_break, header_rows, repeat_header: table.repeat_header })
    }

    pub(crate) fn set_table_pagination(
        &mut self, address: TableAddress, options: TablePagination,
    ) -> Result<(), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent, UpdateFailed};

        let table = body_table(&self.core, address).ok_or(TableNotFound)?;
        // 제목 줄 자동 반복 may stay on with no title row, as Hangul 2024 makes new tables (12-13):
        // it then repeats nothing. With every row a title nothing would be left to repeat it over.
        if !simple_table_anchor(&self.core, address) || options.header_rows > table.row_count
            || (options.repeat_header && options.header_rows == table.row_count)
        {
            return Err(UnsupportedContent);
        }

        // Check flat-table support independently of existing pagination flags.
        let mut expected_table = table.clone();
        expected_table.page_break = EnginePageBreak::None;
        expected_table.repeat_header = false;
        for cell in &mut expected_table.cells {
            cell.set_header(false);
        }
        if !supports_simple_table(&expected_table) {
            return Err(UnsupportedContent);
        }
        let (page_break, flag) = match options.page_break {
            TablePageBreak::None => (EnginePageBreak::None, 0),
            TablePageBreak::Cell => (EnginePageBreak::CellBreak, 1),
            TablePageBreak::Row => (EnginePageBreak::RowBreak, 2),
        };
        expected_table.page_break = page_break;
        expected_table.repeat_header = options.repeat_header;
        let mut changes = Vec::new();
        for (index, (old, new)) in table.cells.iter().zip(&mut expected_table.cells).enumerate() {
            let header = new.row < options.header_rows;
            new.set_header(header);
            if old.is_header != header {
                changes.push((index, header));
            }
        }
        if changes.is_empty() && table.page_break == page_break && table.repeat_header == options.repeat_header {
            return Ok(());
        }

        let section_index = address.anchor.section;
        let paragraph = address.anchor.paragraph;
        let control = address.control;
        let common_attr = table.common.attr;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(UnsupportedContent);
        }
        take_table(&mut expected_section, address).ok_or(TableNotFound)?;
        let expected_section = section_model_digest(&expected_section);
        let expected_table = record_digest(&expected_table);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let table_properties = format!(r#"{{"pageBreak":{flag},"repeatHeader":{}}}"#, options.repeat_header);

        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for (index, header) in changes {
                    let cell_properties = format!(r#"{{"isHeader":{header}}}"#);
                    core.set_cell_properties_native(section_index, paragraph, control, index, &cell_properties)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
                core.set_table_properties_native(section_index, paragraph, control, &table_properties)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                // The native setter synchronizes these two fields even for
                // pagination-only edits. HWPX can load them independently.
                let target = core.document_mut().sections.get_mut(section_index)
                    .and_then(|section| section.paragraphs.get_mut(paragraph))
                    .and_then(|host| host.controls.get_mut(control));
                let Some(super::Control::Table(table)) = target else {
                    return Err(EditDocumentError::EditFailed);
                };
                table.common.attr = common_attr;
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end)?;

            let document = core.document();
            let mut section = copy_section_model(&document.sections[section_index]);
            let table = take_table(&mut section, address).ok_or(EditDocumentError::EditFailed)?;
            if record_digest(&table) != expected_table
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => TableStructureError::RecoveryFailed,
            _ => UpdateFailed,
        })
    }
}

pub(super) fn collect_direct_table_nodes<'a>(node: &'a RenderNode, address: TableAddress, matches: &mut Vec<&'a RenderNode>) {
    if !node.visible || node.editor_only { return; }
    if let RenderNodeType::Table(table) = &node.node_type {
        if table.cell_context.is_none() && table.section_index == Some(address.anchor.section)
            && table.para_index == Some(address.anchor.paragraph) && table.control_index == Some(address.control)
        {
            matches.push(node);
        }
        return;
    }
    for child in &node.children {
        collect_direct_table_nodes(child, address, matches);
    }
}
