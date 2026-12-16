use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use ::rhwp::DocumentCore;
use ::rhwp::model::control::Control;
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::renderer::render_tree::{NodeId, RenderNode, RenderNodeType};

use super::preservation::{
    Digest, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
};
use super::table_rows::{
    complete_table_fragment, inspect_table_layout, simple_table_anchor, supports_simple_table, take_table,
};
use super::{EngineDocument, body_table, has_unmapped_annotations, page_rect};
use crate::{
    AppliedTableColumnInsertion, DocumentFormat, EditDocumentError, Rect, TableAddress, TableColumnInsertionError,
    TableColumnSide,
};

mod span_grid;

// The pinned CommonObjAttr header stores width as a little-endian DWORD.
const RAW_WIDTH: Range<usize> = 12..16;

pub(super) struct HwpxColumnIds {
    body: Vec<u32>,
    cells: Vec<(u16, u16, u32)>,
    /// A merged-table column edit stamped unique IDs on the model. Each save reads them back.
    derived: bool,
}

impl HwpxColumnIds {
    fn matches(&self, body: &[u32], cells: &[(u16, u16, u32)]) -> bool {
        // Derived IDs are the model's own, which the caller has just read.
        self.derived || (self.body == body && self.cells.len() == cells.len()
            && cells.iter().all(|entry| self.cells.contains(entry)))
    }

    pub(super) fn encode(&self, core: &DocumentCore) -> Result<Vec<u8>, EditDocumentError> {
        if self.derived {
            // A later edit can add a paragraph without an XML ID. The ordinary writer then
            // numbers paragraphs like every other HWPX save.
            return span_grid::encode_table_ids(core).or_else(|_| {
                let output = core.export_hwpx_native_with_report().map_err(|_| EditDocumentError::EditFailed)?;
                if !output.content_loss().is_empty() { return Err(EditDocumentError::EditFailed); }
                Ok(output.into_bytes())
            });
        }
        if !supports_bound_hwpx_aux(core) { return Err(EditDocumentError::UnsupportedContent); }
        let output = ::rhwp::serializer::hwpx::serialize_hwpx_with_bound_disjoint_column_ids(
            core.document(), &self.body, &self.cells,
        ).map_err(|_| EditDocumentError::EditFailed)?;
        if !output.content_loss().is_empty() { return Err(EditDocumentError::EditFailed); }
        Ok(output.into_bytes())
    }
}

fn supports_bound_hwpx_aux(core: &DocumentCore) -> bool {
    core.document().hwpx_aux_entries.iter().all(|(path, bytes)| bound_hwpx_aux_entry(path, bytes))
}

/// A converted HWPX package written from an HWP5 document keeps its origin marker, and every
/// save numbers its paragraphs again, so no paragraph ID survives a save to be protected. Any
/// other package part could refer to a paragraph and is refused, as for a pure package.
fn supports_converted_hwpx_aux(core: &DocumentCore) -> bool {
    use ::rhwp::model::document::HWP5_ORIGIN_HWPX_MARKER_PATH;
    let entries = &core.document().hwpx_aux_entries;
    entries.iter().any(|(path, _)| path == HWP5_ORIGIN_HWPX_MARKER_PATH)
        && entries.iter().all(|(path, bytes)| path == HWP5_ORIGIN_HWPX_MARKER_PATH || bound_hwpx_aux_entry(path, bytes))
}

fn bound_hwpx_aux_entry(path: &str, bytes: &[u8]) -> bool {
    match path {
        "version.xml" | "Preview/PrvText.txt" | "Preview/PrvImage.png" => true,
        "settings.xml" => std::str::from_utf8(bytes).ok().is_some_and(|xml| {
            let Some((_, tail)) = xml.split_once("<ha:CaretPosition listIDRef=\"0\" paraIDRef=\"0\" pos=\"") else { return false; };
            let Some(position) = tail.strip_suffix("\"/></ha:HWPApplicationSetting>") else { return false; };
            !position.is_empty() && position.bytes().all(|byte| byte.is_ascii_digit())
                && xml.matches('<').count() == 4
        }),
        "Contents/content.hpf" => std::str::from_utf8(bytes).ok().is_some_and(|xml| {
            let lower = xml.to_ascii_lowercase();
            !lower.contains("paraid") && !lower.contains("paragraphid") && !lower.contains("javascript")
        }),
        _ => false,
    }
}

fn hwpx_paragraph_id(p: &::rhwp::model::paragraph::Paragraph) -> Option<u32> {
    let [0, 0, 0, 0, 0, 0, a, b, c, d] = p.raw_header_extra.as_slice() else { return None; };
    Some(u32::from_le_bytes([*a, *b, *c, *d]))
}

impl EngineDocument {
    pub(crate) fn hwp_disjoint_column_empty_tail(&self, address: TableAddress, columns: u16) -> bool {
        use ::rhwp::model::paragraph::ColumnBreakType;
        let [section] = self.core.document().sections.as_slice() else { return false; };
        self.opened_format == Some(DocumentFormat::Hwp) && self.core.page_count() == 1
            && address.anchor.section == 0 && simple_table_anchor(&self.core, address)
            && body_table(&self.core, address).is_some_and(|table| has_disjoint_column_grid(table, columns))
            && section.paragraphs.iter().skip(address.anchor.paragraph + 1).all(|p| {
                p.text.is_empty() && p.controls.is_empty() && p.control_mask == 0
                    && p.char_count <= 1 && p.raw_break_type == 0 && p.column_type == ColumnBreakType::None
                    && p.numbering_restart.is_none() && p.tab_extended.is_empty() && !has_unmapped_annotations(p)
            })
    }

    pub(crate) fn insert_table_column(
        &mut self,
        address: TableAddress,
        selected: u16,
        side: TableColumnSide,
    ) -> Result<AppliedTableColumnInsertion, TableColumnInsertionError> {
        use TableColumnInsertionError::*;

        let table = body_table(&self.core, address).ok_or(TableNotFound)?;
        if selected >= table.col_count {
            return Err(InvalidColumnIndex);
        }
        if self.opened_format == Some(DocumentFormat::Hwpx)
            && has_disjoint_column_grid(table, 2)
            && matches!((selected, side), (1, TableColumnSide::Left) | (0, TableColumnSide::Right))
        {
            self.insert_disjoint_hwpx_column(address).map_err(|error| match error {
                EditDocumentError::UnsupportedContent => UnsupportedContent,
                EditDocumentError::RecoveryFailed => RecoveryFailed,
                _ => UpdateFailed,
            })?;
            return Ok(AppliedTableColumnInsertion { table: address, inserted_column: 1, rows: 2, columns: 3 });
        }
        if self.opened_format == Some(DocumentFormat::Hwp)
            && has_disjoint_column_grid(table, 2)
            && matches!((selected, side), (1, TableColumnSide::Left) | (0, TableColumnSide::Right))
        {
            self.edit_disjoint_hwp_column(address, true).map_err(|error| match error {
                EditDocumentError::UnsupportedContent => UnsupportedContent,
                EditDocumentError::RecoveryFailed => RecoveryFailed,
                _ => UpdateFailed,
            })?;
            return Ok(AppliedTableColumnInsertion { table: address, inserted_column: 1, rows: 2, columns: 3 });
        }
        if table.col_count >= 256
            || !simple_table_anchor(&self.core, address)
            || !supports_simple_table(table)
        {
            return Err(UnsupportedContent);
        }
        let width = table.get_column_widths()[usize::from(selected)];
        if u64::from(table.common.width) + u64::from(width) > i32::MAX as u64 {
            return Err(UnsupportedContent);
        }
        let (rows, columns) = (table.row_count, table.col_count + 1);
        let right = side == TableColumnSide::Right;
        let index = selected + u16::from(right);
        let before_layout = layout_state(&self.core, address, rows, table.col_count, None)
            .map_err(|_| UpdateFailed)?
            .ok_or(UnsupportedContent)?;

        let document = self.core.document();
        let section_index = address.anchor.section;
        let section = &document.sections[section_index];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(UnsupportedContent);
        }
        let old_table = take_table(&mut expected, address).ok_or(TableNotFound)?;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let mut changed_layout = false;

        self.atomic_edit(|core| {
            core.insert_table_column_native(
                section_index, address.anchor.paragraph, address.control, selected, right,
            ).map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let updated = document.sections.get(section_index).ok_or(EditDocumentError::EditFailed)?;
            let mut updated = copy_section_model(updated);
            let table = take_table(&mut updated, address).ok_or(EditDocumentError::EditFailed)?;
            if !matches_inserted_column(&old_table, &table, index, width)
                || section_model_digest(&updated) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            let after_layout = layout_state(core, address, rows, columns, Some(before_layout.table.bounds))?;
            if !after_layout.is_some_and(|after| {
                before_layout.matches_insertion(&after, index, width, columns)
            }) {
                changed_layout = true;
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => RecoveryFailed,
            _ if changed_layout => WouldChangeLayout,
            _ => UpdateFailed,
        })?;
        Ok(AppliedTableColumnInsertion { table: address, inserted_column: index, rows, columns })
    }

    fn insert_disjoint_hwpx_column(&mut self, address: TableAddress) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let model = self.core.document();
        let [section] = model.sections.as_slice() else { return Err(UnsupportedContent); };
        if self.bound_hwpx_body_ids.is_some()
            || address.anchor.section != 0 || !simple_table_anchor(&self.core, address)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || !supports_bound_hwpx_aux(&self.core)
        {
            return Err(UnsupportedContent);
        }
        let anchor = address.anchor;
        let before = body_table(&self.core, address).ok_or(UnsupportedContent)?.clone();
        let body = section.paragraphs.iter().map(hwpx_paragraph_id).collect::<Option<Vec<_>>>()
            .ok_or(UnsupportedContent)?;
        let mut used = HashSet::new();
        if !body.iter().all(|id| used.insert(*id)) { return Err(UnsupportedContent); }
        let mut cells = Vec::with_capacity(5);
        for cell in &before.cells {
            let [paragraph] = cell.paragraphs.as_slice() else { return Err(UnsupportedContent); };
            let id = hwpx_paragraph_id(paragraph).filter(|id| used.insert(*id)).ok_or(UnsupportedContent)?;
            cells.push((cell.row, cell.col, id));
        }
        // A successful reversal keeps the narrow table bound for future saves.
        if self.bound_hwpx_column_ids.as_ref().is_some_and(|saved| !saved.matches(&body, &cells)) {
            return Err(UnsupportedContent);
        }
        for (_, column, _) in &mut cells {
            if *column == 1 { *column = 2; }
        }
        let max_id = used.into_iter().max().ok_or(UnsupportedContent)?;
        let first = max_id.checked_add(1).ok_or(UnsupportedContent)?;
        let second = first.checked_add(1).ok_or(UnsupportedContent)?;
        cells.extend([(0, 1, first), (1, 1, second)]);
        let ids = Arc::new(HwpxColumnIds { body, cells, derived: false });
        let width = before.get_column_widths()[1];
        before.common.width.checked_add(width).filter(|width| *width <= i32::MAX as u32)
            .ok_or(UnsupportedContent)?;
        let old_layout = disjoint_column_layout(&self.core, address, 2, None)?;
        let mut expected = copy_section_model(section);
        let Control::Table(table) = &mut expected.paragraphs[anchor.paragraph].controls[address.control]
            else { return Err(UnsupportedContent); };
        table.insert_column(1, false).map_err(|_| UnsupportedContent)?;
        let stamp_new_ids = |table: &mut Table| {
            if !has_disjoint_column_grid(table, 3) { return Err(EditFailed); }
            for (row, id) in [(0, first), (1, second)] {
                let index = table.cell_index_at(row, 1).ok_or(EditFailed)?;
                let [paragraph] = table.cells[index].paragraphs.as_mut_slice() else { return Err(EditFailed); };
                // The cell template sets the HWP5 list-end bit. HWPX paragraphs do not carry it.
                paragraph.char_count_msb = false;
                paragraph.raw_header_extra = [0; 6].into_iter().chain(id.to_le_bytes()).collect();
            }
            Ok(())
        };
        stamp_new_ids(table)?;
        let expected_digest = section_model_digest(&expected);
        let resources = document_resource_state(model);
        self.atomic_edit(|core| {
            core.insert_table_column_native(anchor.section, anchor.paragraph, address.control, 1, false)
                .map_err(|_| EditFailed)?;
            let section = &mut core.document_mut().sections[anchor.section];
            let Control::Table(table) = &mut section.paragraphs[anchor.paragraph].controls[address.control]
                else { return Err(EditFailed); };
            stamp_new_ids(table)?;
            let verify = |core: &DocumentCore| {
                if section_model_digest(&core.document().sections[anchor.section]) != expected_digest
                    || document_resource_state(core.document()) != resources
                {
                    return Err(EditFailed);
                }
                let layout = disjoint_column_layout(core, address, 3, Some(old_layout.table.bounds))?;
                if !matches_disjoint_column_layout(&old_layout, &layout, width, true) { return Err(EditFailed); }
                Ok(())
            };
            verify(core)?;
            let reopened = EngineDocument::open(&ids.encode(core)?).map_err(|_| EditFailed)?;
            verify(&reopened.core)
        })?;
        self.bound_hwpx_column_ids = Some(ids);
        Ok(())
    }

    pub(super) fn can_reverse_disjoint_hwpx_column(&self, address: TableAddress, column: u16) -> bool {
        self.opened_format == Some(DocumentFormat::Hwpx) && column == 1
            && address.anchor.section == 0 && self.core.page_count() == 1
            && simple_table_anchor(&self.core, address) && supports_bound_hwpx_aux(&self.core)
            && body_table(&self.core, address).is_some_and(|table| has_disjoint_column_grid(table, 3))
    }

    pub(super) fn reverse_disjoint_hwpx_column(
        &mut self, address: TableAddress,
    ) -> Result<(u16, u16), EditDocumentError> {
        use ::rhwp::model::style::HeadType;
        use EditDocumentError::{EditFailed, UnsupportedContent};
        if !self.can_reverse_disjoint_hwpx_column(address, 1) || self.bound_hwpx_body_ids.is_some() {
            return Err(UnsupportedContent);
        }
        let anchor = address.anchor;
        let model = self.core.document();
        let [section] = model.sections.as_slice() else { return Err(UnsupportedContent); };
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) { return Err(UnsupportedContent); }
        let before = body_table(&self.core, address).ok_or(UnsupportedContent)?;
        let body = section.paragraphs.iter().map(hwpx_paragraph_id).collect::<Option<Vec<_>>>()
            .ok_or(UnsupportedContent)?;
        let mut used = HashSet::new();
        if !body.iter().all(|id| used.insert(*id)) { return Err(UnsupportedContent); }
        let mut cells = Vec::with_capacity(3);
        let mut previous = Vec::with_capacity(5);
        for cell in &before.cells {
            let [paragraph] = cell.paragraphs.as_slice() else { return Err(UnsupportedContent); };
            let id = hwpx_paragraph_id(paragraph).filter(|id| used.insert(*id)).ok_or(UnsupportedContent)?;
            previous.push((cell.row, cell.col, id));
            if cell.col != 1 { cells.push((cell.row, u16::from(cell.col == 2), id)); }
        }
        if self.bound_hwpx_column_ids.as_ref().is_some_and(|saved| !saved.matches(&body, &previous)) {
            return Err(UnsupportedContent);
        }
        for row in 0..2 {
            let empty = &before.cells[before.cell_index_at(row, 1).ok_or(UnsupportedContent)?];
            let original = &before.cells[before.cell_index_at(row, 2).ok_or(UnsupportedContent)?];
            let paragraph = &empty.paragraphs[0];
            if paragraph.para_shape_id != original.paragraphs[0].para_shape_id
                || !model.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
                    .is_some_and(|shape| shape.head_type == HeadType::None)
            {
                return Err(UnsupportedContent);
            }
        }
        let width = before.get_column_widths()[1];
        let old_layout = disjoint_column_layout(&self.core, address, 3, None)?;
        let Control::Table(table) = &mut expected.paragraphs[anchor.paragraph].controls[address.control]
            else { return Err(UnsupportedContent); };
        table.delete_column(1).map_err(|_| UnsupportedContent)?;
        if !has_disjoint_column_grid(table, 2) { return Err(UnsupportedContent); }
        for cell in before.cells.iter().filter(|cell| cell.col != 1) {
            let mut expected_cell = cell.clone();
            expected_cell.col = u16::from(cell.col == 2);
            let index = table.cell_index_at(expected_cell.row, expected_cell.col).ok_or(UnsupportedContent)?;
            if record_digest(&table.cells[index]) != record_digest(&expected_cell) {
                return Err(UnsupportedContent);
            }
        }
        let expected_digest = section_model_digest(&expected);
        let resources = document_resource_state(model);
        let ids = Arc::new(HwpxColumnIds { body, cells, derived: false });
        self.atomic_edit(|core| {
            core.delete_table_column_native(anchor.section, anchor.paragraph, address.control, 1)
                .map_err(|_| EditFailed)?;
            let verify = |core: &DocumentCore| {
                if section_model_digest(&core.document().sections[anchor.section]) != expected_digest
                    || document_resource_state(core.document()) != resources
                {
                    return Err(EditFailed);
                }
                let layout = disjoint_column_layout(core, address, 2, Some(old_layout.table.bounds))?;
                if !matches_disjoint_column_layout(&old_layout, &layout, width, false) { return Err(EditFailed); }
                Ok(())
            };
            verify(core)?;
            let reopened = EngineDocument::open(&ids.encode(core)?).map_err(|_| EditFailed)?;
            verify(&reopened.core)
        })?;
        self.bound_hwpx_column_ids = Some(ids);
        Ok((2, 2))
    }

    pub(super) fn can_reverse_disjoint_hwp_column(&self, address: TableAddress, column: u16) -> bool {
        self.opened_format == Some(DocumentFormat::Hwp) && column == 1
            && simple_table_anchor(&self.core, address)
            && body_table(&self.core, address).is_some_and(|table| has_disjoint_column_grid(table, 3))
    }

    pub(super) fn edit_disjoint_hwp_column(
        &mut self, address: TableAddress, insert: bool,
    ) -> Result<(u16, u16), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let (columns, next_columns) = if insert { (2, 3) } else { (3, 2) };
        let before = body_table(&self.core, address).filter(|table| has_disjoint_column_grid(table, columns))
            .ok_or(UnsupportedContent)?.clone();
        if self.opened_format != Some(DocumentFormat::Hwp) || !simple_table_anchor(&self.core, address) {
            return Err(UnsupportedContent);
        }
        let anchor = address.anchor;
        let model = self.core.document();
        let section = &model.sections[anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let old_layout = disjoint_column_layout(&self.core, address, columns, None)?;
        let outside_table = |core: &DocumentCore| {
            let model = core.document();
            let mut section = copy_section_model(&model.sections[anchor.section]);
            take_table(&mut section, address).ok_or(EditFailed)?;
            Ok((section_model_digest(&section), other_section_state(model, anchor.section), document_resource_state(model)))
        };
        let preserved = outside_table(&self.core)?;
        let width = before.get_column_widths()[1];
        if !insert {
            let shapes = &model.doc_info.para_shapes;
            let heights = before.get_row_heights();
            for row in 0..2 {
                let empty = &before.cells[before.cell_index_at(row, 1).ok_or(UnsupportedContent)?];
                let original = &before.cells[before.cell_index_at(row, 2).ok_or(UnsupportedContent)?];
                let template = Cell::new_from_template(1, row, width, heights[usize::from(row)], original);
                if record_digest(empty) != record_digest(&template)
                    || !shapes.get(usize::from(empty.paragraphs[0].para_shape_id))
                        .is_some_and(|shape| shape.head_type == ::rhwp::model::style::HeadType::None)
                {
                    return Err(UnsupportedContent);
                }
            }
        }
        let new_width = if insert {
            before.common.width.checked_add(width).filter(|width| *width <= i32::MAX as u32)
        } else {
            before.common.width.checked_sub(width)
        }.ok_or(UnsupportedContent)?;
        let mut expected = before.clone();
        if insert {
            expected.insert_column(1, false)
        } else {
            expected.delete_column(1)
        }.map_err(|_| UnsupportedContent)?;
        if !has_disjoint_column_grid(&expected, next_columns) {
            return Err(UnsupportedContent);
        }
        for cell in &before.cells {
            if !insert && cell.col == 1 {
                continue;
            }
            let mut survivor = cell.clone();
            if cell.col != 0 {
                survivor.col = if insert { cell.col + 1 } else { cell.col - 1 };
            }
            let new = expected.cell_index_at(survivor.row, survivor.col)
                .and_then(|index| expected.cells.get(index)).ok_or(UnsupportedContent)?;
            if record_digest(new) != record_digest(&survivor) {
                return Err(UnsupportedContent);
            }
        }
        let expected_digest = record_digest(&expected);
        self.atomic_edit(|core| {
            if insert {
                core.insert_table_column_native(anchor.section, anchor.paragraph, address.control, 1, false)
            } else {
                core.delete_table_column_native(anchor.section, anchor.paragraph, address.control, 1)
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
            let check = |core: &DocumentCore| {
                let layout = disjoint_column_layout(core, address, next_columns, Some(old_layout.table.bounds))?;
                if !matches_disjoint_column_layout(&old_layout, &layout, width, insert) {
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
        Ok((2, next_columns))
    }
}

fn has_disjoint_column_grid(table: &Table, columns: u16) -> bool {
    if table.row_count != 2 || table.col_count != columns
        || table.cells.len() != usize::from(columns * 2 - 1)
        // A table that splits at a page edge with 제목 줄 자동 반복 and no title cell (Hangul
        // 2024's Ctrl+N,T table, 12-13) is edited as one that does not split; the edit proves
        // its layout on one page.
        || !matches!(table.page_break, ::rhwp::model::table::TablePageBreak::None | ::rhwp::model::table::TablePageBreak::RowBreak)
        || table.cells.iter().any(|cell| cell.is_header)
        || table.caption.is_some() || !table.zones.is_empty()
        || table.cell_spacing != 0 || table.common.treat_as_char || table.common.locked || table.common.size_protect
        || table.row_sizes != [columns as i16, columns as i16 - 1]
    {
        return false;
    }
    let left = &table.cells[0];
    let widths = table.get_column_widths();
    if (left.row, left.col, left.row_span, left.col_span) != (0, 0, 2, 1)
        || table.cell_index_at(0, 0) != Some(0) || table.cell_index_at(1, 0) != Some(0)
        || widths.len() != usize::from(columns) || widths.contains(&0) || left.width != widths[0]
        || widths.iter().map(|&width| u64::from(width)).sum::<u64>() != u64::from(table.common.width)
        || table.common.width > i32::MAX as u32
    {
        return false;
    }
    let others = (0..2).flat_map(|row| (1..columns).map(move |col| (row, col)));
    table.cells.iter().skip(1).zip(others).all(|(cell, (row, col))| {
        (cell.row, cell.col, cell.row_span, cell.col_span) == (row, col, 1, 1)
            && table.cell_index_at(row, col).and_then(|index| table.cells.get(index))
                .is_some_and(|owner| std::ptr::eq(cell, owner))
            && cell.width == widths[usize::from(col)]
            && (columns == 2 || col != 1 || cell.width == widths[2]
                && matches!(cell.paragraphs.as_slice(), [paragraph] if paragraph.text.is_empty()
                    && paragraph.char_count <= 1 && paragraph.numbering_restart.is_none()
                    && paragraph.tab_extended.is_empty()
                    && paragraph.column_type == ::rhwp::model::paragraph::ColumnBreakType::None))
    }) && table.cells.iter().all(|cell| {
        !cell.cell_protect() && !cell.editable_in_form() && !cell.is_header && cell.field_name.is_none()
            && cell.text_direction == 0 && cell.line_wrap == 0 && !cell.paragraphs.is_empty()
            && cell.paragraphs.iter().all(|paragraph| paragraph.controls.is_empty()
                && !has_unmapped_annotations(paragraph) && !paragraph.text.chars().any(char::is_control))
    })
}

fn reseal_hwp_width(table: &mut Table, before: &Table, width: u32) -> bool {
    // A table made in this session has no sealed header yet. Its raw header is written as is,
    // so it only has to follow the new width and stays unsealed.
    let sealed = before.raw_ctrl_seal.is_some();
    let old_seal = sealed.then(|| record_digest(&before.common));
    let mut expected_raw = before.raw_ctrl_data.clone();
    let Some(raw_width) = expected_raw.get_mut(RAW_WIDTH) else { return false };
    if raw_width != before.common.width.to_le_bytes()
        || before.raw_ctrl_seal != old_seal || table.raw_ctrl_seal != old_seal
    {
        return false;
    }
    raw_width.copy_from_slice(&width.to_le_bytes());
    let mut expected_common = before.common.clone();
    expected_common.width = width;
    let new_seal = record_digest(&expected_common);
    if table.raw_ctrl_data != expected_raw || record_digest(&table.common) != new_seal {
        return false;
    }
    table.raw_ctrl_seal = sealed.then_some(new_seal);
    true
}

fn matches_inserted_column(before: &Table, after: &Table, index: u16, width: u32) -> bool {
    let recorded_width = after.raw_ctrl_data.get(RAW_WIDTH);
    if after.row_count != before.row_count
        || after.col_count != before.col_count + 1
        || after.common.width != before.common.width + width
        || !supports_simple_table(after)
        || (!after.raw_ctrl_data.is_empty() && recorded_width != Some(&after.common.width.to_le_bytes()))
        || table_metadata(before) != table_metadata(after)
    {
        return false;
    }
    for cell in &before.cells {
        let mut expected = cell.clone();
        expected.col += u16::from(cell.col >= index);
        let actual = after.cell_index_at(expected.row, expected.col).map(|cell| &after.cells[cell]);
        if actual.is_none_or(|cell| record_digest(cell) != record_digest(&expected)) {
            return false;
        }
    }
    // The native operation prefers the old cell to the right of the insertion,
    // and uses the old last cell for an append. New width comes from the selected column.
    let template_column = index.min(before.col_count - 1);
    (0..before.row_count).all(|row| {
        let template_index = usize::from(row) * usize::from(before.col_count) + usize::from(template_column);
        let template = &before.cells[template_index];
        let expected = Cell::new_from_template(index, row, width, template.height, template);
        after.cell_index_at(row, index).is_some_and(|cell| record_digest(&after.cells[cell]) == record_digest(&expected))
    })
}

fn table_metadata(table: &Table) -> Digest {
    let mut metadata = table.clone();
    metadata.cells.clear();
    metadata.cell_grid.clear();
    metadata.col_count = 0;
    metadata.row_sizes.clear();
    metadata.common.width = 0;
    if let Some(width) = metadata.raw_ctrl_data.get_mut(RAW_WIDTH) {
        width.fill(0);
    }
    record_digest(&metadata)
}

struct TablePlacement {
    page: u32,
    bounds: Rect,
    cells: Vec<Rect>,
}

struct LayoutState {
    table: TablePlacement,
    outside: Vec<Digest>,
}

impl LayoutState {
    fn matches_insertion(&self, after: &Self, index: u16, width: u32, columns: u16) -> bool {
        // Render coordinates are in DIPs and table widths are in 1/7200-inch units.
        let width = f64::from(width) / 75.0;
        let wanted = Rect { width: self.table.bounds.width + width, ..self.table.bounds };
        if self.outside != after.outside
            || self.table.page != after.table.page
            || !same_rect(wanted, after.table.bounds)
        {
            return false;
        }
        let index = usize::from(index);
        let before_rows = self.table.cells.chunks_exact(usize::from(columns - 1));
        let after_rows = after.table.cells.chunks_exact(usize::from(columns));
        before_rows.zip(after_rows)
            .all(|(before, after)| {
                let next = before.get(index).map_or_else(|| {
                    let last = before[before.len() - 1];
                    Rect { x: last.x + last.width, ..last }
                }, |&cell| cell);
                if !same_rect(Rect { width, ..next }, after[index]) {
                    return false;
                }
                before.iter().enumerate().all(|(column, &cell)| {
                    if column < index {
                        same_rect(cell, after[column])
                    } else {
                        same_rect(Rect { x: cell.x + width, ..cell }, after[column + 1])
                    }
                })
            })
    }
}

fn same_rect(left: Rect, right: Rect) -> bool {
    [(left.x, right.x), (left.y, right.y), (left.width, right.width), (left.height, right.height)]
        .into_iter().all(|(left, right)| (left - right).abs() <= 0.02)
}

fn layout_state(
    core: &DocumentCore, address: TableAddress, rows: u16, columns: u16, original_bounds: Option<Rect>,
) -> Result<Option<LayoutState>, EditDocumentError> {
    layout_state_for_owners(core, address, rows, columns, original_bounds, None)
}

fn layout_state_for_owners(
    core: &DocumentCore, address: TableAddress, rows: u16, columns: u16, original_bounds: Option<Rect>,
    owners: Option<&[(u16, u16)]>,
) -> Result<Option<LayoutState>, EditDocumentError> {
    let mut placement = None;
    let mut outside = Vec::new();
    for page in 0..core.page_count() {
        let mut tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let fragment = if let Some(owners) = owners {
            let mut found = None;
            inspect_table_layout(&tree.root, address, page_rect(tree.root.bbox), rows, columns, owners, &mut found)
                .map(|()| found)
        } else {
            complete_table_fragment(&tree.root, address, rows, columns)
        };
        let removed = match fragment {
            Ok(Some(node)) if placement.is_none() => {
                placement = Some(TablePlacement {
                    page,
                    bounds: page_rect(node.bbox),
                    cells: node.children.iter().filter_map(|child| {
                        matches!(&child.node_type, RenderNodeType::TableCell(_)).then(|| page_rect(child.bbox))
                    }).collect(),
                });
                Some(node.id)
            }
            Ok(None) => None,
            _ => return Ok(None),
        };
        normalize_outside_tree(&mut tree.root, removed)?;
        if let (Some(table), Some(before)) = (placement.as_ref().filter(|table| table.page == page), original_bounds) {
            let x = before.x + before.width;
            let extension = Rect {
                x, width: table.bounds.x + table.bounds.width - x, ..table.bounds
            };
            if extension.width > 0.0 && intersects_visible_content(&tree.root, extension) {
                return Ok(None);
            }
        }
        outside.push(record_digest(&tree.root));
    }
    Ok(placement.map(|table| LayoutState { table, outside }))
}

fn disjoint_column_layout(
    core: &DocumentCore, address: TableAddress, columns: u16, original: Option<Rect>,
) -> Result<LayoutState, EditDocumentError> {
    let owners: &[(u16, u16)] = if columns == 2 {
        &[(0, 0), (0, 1), (1, 1)]
    } else {
        &[(0, 0), (0, 1), (0, 2), (1, 1), (1, 2)]
    };
    layout_state_for_owners(core, address, 2, columns, original, Some(owners))?
        .ok_or(EditDocumentError::UnsupportedContent)
}

fn matches_disjoint_column_layout(before: &LayoutState, after: &LayoutState, width: u32, insert: bool) -> bool {
    let (narrow, wide) = if insert { (before, after) } else { (after, before) };
    let width = f64::from(width) / 75.0;
    let (narrow, wide) = (&narrow.table, &wide.table);
    let ([left, upper, lower], [merged, upper_blank, upper_moved, lower_blank, lower_moved]) =
        (narrow.cells.as_slice(), wide.cells.as_slice()) else { return false };
    before.outside == after.outside && narrow.page == wide.page
        && same_rect(Rect { width: narrow.bounds.width + width, ..narrow.bounds }, wide.bounds)
        && same_rect(*left, *merged)
        && [(upper, upper_blank, upper_moved), (lower, lower_blank, lower_moved)]
            .into_iter().all(|(&old, &blank, &moved)| {
                same_rect(Rect { width, ..old }, blank) && same_rect(Rect { x: old.x + width, ..old }, moved)
            })
}

fn intersects_visible_content(node: &RenderNode, area: Rect) -> bool {
    if !node.visible || node.editor_only {
        return false;
    }
    match &node.node_type {
        RenderNodeType::PageBackground(_) => false,
        RenderNodeType::Page(_) | RenderNodeType::Header | RenderNodeType::Footer
        | RenderNodeType::MasterPage | RenderNodeType::Body { .. } | RenderNodeType::Column(_)
        | RenderNodeType::FootnoteArea | RenderNodeType::TextLine(_) => {
            node.children.iter().any(|child| intersects_visible_content(child, area))
        }
        RenderNodeType::TextRun(run) if run.text.is_empty() => false,
        _ => {
            let bounds = page_rect(node.bbox);
            let overlaps = bounds.x < area.x + area.width && bounds.x + bounds.width > area.x
                && bounds.y < area.y + area.height && bounds.y + bounds.height > area.y;
            overlaps || node.children.iter().any(|child| intersects_visible_content(child, area))
        }
    }
}

fn normalize_outside_tree(node: &mut RenderNode, removed: Option<NodeId>) -> Result<(), EditDocumentError> {
    // Render IDs are allocated during layout. Adding cells can renumber unrelated nodes.
    node.id = 0;
    // Recomposition can differ in the last binary places even with the same geometry.
    // This precision is over a million times finer than one HWPUNIT.
    const PRECISION: f64 = 100_000_000.0;
    let bounds = &mut node.bbox;
    for value in [&mut bounds.x, &mut bounds.y, &mut bounds.width, &mut bounds.height] {
        let scaled = *value * PRECISION;
        if !scaled.is_finite() {
            return Err(EditDocumentError::EditFailed);
        }
        *value = scaled.round() / PRECISION + 0.0;
    }
    node.children.retain(|child| Some(child.id) != removed);
    for child in &mut node.children {
        normalize_outside_tree(child, removed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::document_core::{TableColumnWidths, TableCreationOptions};
    use ::rhwp::renderer::render_tree::{BoundingBox, PageRenderTree};
    use crate::{
        BodyParagraph, CellParagraph, Document, DocumentFormat, FontSlant, FontWeight,
        NewDocument, PageRange, open_document,
    };

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const HOST: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
    const TEXTS: [[&str; 2]; 2] = [["ㄱ🙂 왼쪽", "오른쪽"], ["둘째 왼쪽", "표😀서식"]];

    #[derive(Debug, PartialEq, Eq)]
    struct A036EmptyBodyTail {
        table: TableAddress,
        section_digest: Digest,
    }

    #[derive(Debug, PartialEq, Eq)]
    enum A036TailRejection {
        UnsupportedOwner,
        NonemptyParagraph(BodyParagraph),
    }

    fn inspect_a036_empty_body_tail(
        document: &Document, address: TableAddress,
    ) -> Result<A036EmptyBodyTail, A036TailRejection> {
        use ::rhwp::model::paragraph::ColumnBreakType;
        use A036TailRejection::{NonemptyParagraph, UnsupportedOwner};
        let core = &document.inner.core;
        let [section] = core.document().sections.as_slice() else { return Err(UnsupportedOwner); };
        if document.inner.opened_format != Some(DocumentFormat::Hwp) || core.page_count() != 1
            || address.anchor.section != 0 || !simple_table_anchor(core, address)
            || !body_table(core, address).is_some_and(|table| has_disjoint_column_grid(table, 2))
        {
            return Err(UnsupportedOwner);
        }
        // The body model retains paragraphs and non-rendered controls that
        // source locations and projected glyphs cannot prove absent.
        for (paragraph, model) in section.paragraphs.iter().enumerate().skip(address.anchor.paragraph + 1) {
            if !model.text.is_empty() || !model.controls.is_empty() || model.control_mask != 0
                || model.char_count > 1 || model.raw_break_type != 0 || model.column_type != ColumnBreakType::None
                || model.numbering_restart.is_some() || !model.tab_extended.is_empty() || has_unmapped_annotations(model)
            {
                return Err(NonemptyParagraph(BodyParagraph { section: 0, paragraph }));
            }
        }
        Ok(A036EmptyBodyTail { table: address, section_digest: section_model_digest(section) })
    }

    #[test]
    #[ignore = "raw HWP body ownership evidence before enabling any A036 product path"]
    fn n007_a036_raw_tail_rejects_hidden_comment_after_table() {
        use ::rhwp::model::{control::HiddenComment, paragraph::Paragraph};

        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.create_table_native(0, 0, 0, 2, 2).unwrap();
        let address = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 })
            .unwrap().into_iter().next().unwrap();
        seed.core.merge_table_cells_native(0, address.anchor.paragraph, address.control, 0, 0, 1, 0).unwrap();
        let format = DocumentFormat::Hwp;
        let original = seed.encode(format).unwrap();
        let baseline = open_document(&original).unwrap();
        assert_eq!(inspect_a036_empty_body_tail(&baseline, address).unwrap().table, address);
        assert_eq!(inspect_a036_empty_body_tail(&baseline, TableAddress { control: usize::MAX, ..address }),
            Err(A036TailRejection::UnsupportedOwner));
        let hwpx = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(inspect_a036_empty_body_tail(&hwpx, address), Err(A036TailRejection::UnsupportedOwner));

        let mut model = baseline.inner.core.document().clone();
        let section = &mut model.sections[0];
        section.raw_stream = None;
        let trailing = section.paragraphs.len();
        let mut contents = Paragraph::default();
        contents.insert_text_at(0, "숨은 본문");
        let mut paragraph = Paragraph::default();
        paragraph.char_count = 9;
        paragraph.controls.push(Control::HiddenComment(Box::new(HiddenComment { paragraphs: vec![contents], ..Default::default() })));
        section.paragraphs.push(paragraph);
        seed.core.set_document(model);
        let hidden = open_document(&seed.encode(format).unwrap()).unwrap();
        let source = &hidden.inner.core.document().sections[0].paragraphs[trailing];
        assert!(source.text.is_empty());
        let [Control::HiddenComment(comment)] = source.controls.as_slice() else { panic!("missing raw hidden comment") };
        assert_eq!(comment.paragraphs[0].text, "숨은 본문");
        let projection = hidden.layout(PageRange(0..1)).unwrap();
        assert_eq!(projection.total_pages, 1);
        assert!(projection.pages[0].text.iter().all(|run| !run.text.contains("숨은 본문")));
        assert_eq!(inspect_a036_empty_body_tail(&hidden, address),
            Err(A036TailRejection::NonemptyParagraph(BodyParagraph { section: 0, paragraph: trailing })));
        assert_eq!(inspect_a036_empty_body_tail(&open_document(&original).unwrap(), address),
            inspect_a036_empty_body_tail(&baseline, address));
    }

    fn sample(narrow: bool) -> (Document, TableAddress) {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let core = &mut document.core;
        core.insert_text_native(0, 0, 0, "표 앞").unwrap();
        let options = TableCreationOptions {
            column_widths: narrow.then(|| TableColumnWidths::Absolute(vec![9_000, 12_500])),
            ..TableCreationOptions::default()
        };
        core.create_table_with_options_native(0, 0, 3, 2, 2, &options).unwrap();
        let address = document.tables_in_paragraph(HOST).unwrap()[0];
        let core = &mut document.core;
        core.insert_text_native(0, 2, 0, "표 뒤😀").unwrap();
        core.insert_section_break_native(0, 2, "표 뒤😀".chars().count()).unwrap();
        core.insert_text_native(1, 0, 0, "다른 구역🙂").unwrap();
        for (row, texts) in TEXTS.into_iter().enumerate() {
            for (column, text) in texts.into_iter().enumerate() {
                core.insert_text_in_cell_native(0, 1, address.control, row * 2 + column, 0, 0, text).unwrap();
            }
        }
        core.apply_char_format_in_cell_native(0, 1, address.control, 3, 0, 0, 4,
            r#"{"bold":true,"italic":true,"fontSize":1500}"#).unwrap();
        (Document { inner: document }, address)
    }

    fn check_reopened(document: &Document, table: TableAddress, index: u16, widths: &[u32], height: u32) {
        let model = body_table(&document.inner.core, table).unwrap();
        assert_eq!(model.get_column_widths(), widths);
        assert_eq!(model.common.width, widths.iter().sum::<u32>());
        assert_eq!(model.common.height, height);
        for (row, texts) in TEXTS.into_iter().enumerate() {
            for (col, text) in texts.into_iter().enumerate() {
                let column = col as u16 + u16::from(col as u16 >= index);
                let cell = CellParagraph { table, row: row as u16, column, paragraph: 0 };
                assert_eq!(document.cell_paragraph_text(cell).unwrap(), text);
            }
            let cell = CellParagraph { table, row: row as u16, column: index, paragraph: 0 };
            assert_eq!(document.cell_paragraph_text(cell).unwrap(), "");
        }
        assert_eq!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 0 }).unwrap(), "표 앞");
        assert_eq!(document.paragraph_text(BodyParagraph { section: 0, paragraph: 2 }).unwrap(), "표 뒤😀");
        let other = document.layout(PageRange(1..2)).unwrap();
        assert!(other.pages[0].text.iter().any(|run| run.text.contains("다른 구역")));
        let layout = document.layout(PageRange(0..1)).unwrap();
        let runs = layout.pages[0].text.iter().filter(|run| run.font_weight == FontWeight::Bold).collect::<Vec<_>>();
        assert_eq!(runs.iter().map(|run| run.text.as_str()).collect::<String>(), "표😀서식");
        assert!(runs.iter().all(|run| run.font_slant == FontSlant::Italic && run.font_size == 20.0));
    }

    #[test]
    fn left_middle_and_right_insertions_preserve_original_cells_in_both_formats() {
        let (sample, _) = sample(true);
        for format in FORMATS {
            let original = sample.encode(format).unwrap();
            for (selected, side, index, widths) in [
                (0, TableColumnSide::Left, 0, [9_000, 9_000, 12_500]),
                (0, TableColumnSide::Right, 1, [9_000, 9_000, 12_500]),
                (1, TableColumnSide::Right, 2, [9_000, 12_500, 12_500]),
            ] {
                let mut document = open_document(&original).unwrap();
                let table = document.tables_in_paragraph(HOST).unwrap()[0];
                let height = body_table(&document.inner.core, table).unwrap().common.height;
                let unchanged_page = document.layout(PageRange(1..2)).unwrap();
                let expected = AppliedTableColumnInsertion { table, inserted_column: index, rows: 2, columns: 3 };
                assert_eq!(document.insert_table_column(table, selected, side), Ok(expected), "{format:?} {side:?}");
                check_reopened(&document, table, index, &widths, height);
                assert_eq!(document.layout(PageRange(1..2)).unwrap(), unchanged_page);
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.tables_in_paragraph(HOST).unwrap(), [table]);
                check_reopened(&reopened, table, index, &widths, height);
                assert_eq!(reopened.layout(PageRange(1..2)).unwrap(), unchanged_page);
            }
        }
    }

    #[test]
    fn g114_n007_hwpx_disjoint_column_retargets_a_preserved_explicit_reference() {
        // Synthetic XML p@id ownership, separate from the standard caret's body-list ordinal.
        const PART: &str = "Scripts/n007-paragraph-reference.xml";
        let format = DocumentFormat::Hwpx;
        let (mut fixture, address) = sample(true);
        let anchor = address.anchor;
        fixture.inner.core.merge_table_cells_native(anchor.section, anchor.paragraph, address.control,
            0, 0, 1, 0).unwrap();
        let owners = |doc: &Document| {
            let table = body_table(&doc.inner.core, address).unwrap();
            table.cells.iter().flat_map(|cell| {
                cell.paragraphs.iter().enumerate().map(move |(paragraph, model)| {
                    let id = u32::from_le_bytes(model.raw_header_extra[6..10].try_into().unwrap());
                    (id, (cell.row, cell.col, paragraph), model.text.clone())
                })
            }).collect::<Vec<_>>()
        };
        let mut seed = open_document(&fixture.encode(format).unwrap()).unwrap();
        let original = owners(&seed);
        let left = original.iter().find(|(_, owner, _)| *owner == (0, 0, 0)).unwrap();
        let right = original.iter().find(|(_, owner, _)| *owner == (0, 1, 0)).unwrap();
        assert_ne!(left.0, right.0);
        let reference = format!(r#"<n:references xmlns:n="urn:jueony:test:n007"><n:stable paraIDRef="{}"/><n:shifted paraIDRef="{}"/></n:references>"#,
            left.0, right.0).into_bytes();
        seed.inner.core.document_mut().hwpx_aux_entries.push((PART.to_owned(), reference.clone()));
        let input = seed.encode(format).unwrap();

        let mut source = open_document(&input).unwrap();
        assert_eq!(source.inner.core.document().hwpx_aux_entry(PART), Some(reference.as_slice()));
        assert_eq!(owners(&source), original);
        let baseline = source.encode(format).unwrap();
        assert_eq!(source.insert_table_column(address, 1, TableColumnSide::Left),
            Err(TableColumnInsertionError::UnsupportedContent));
        assert_eq!(source.encode(format).unwrap(), baseline);

        let mut scratch = open_document(&input).unwrap();
        scratch.inner.core.insert_table_column_native(anchor.section, anchor.paragraph, address.control, 1, false).unwrap();
        let reopened = open_document(&scratch.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.inner.core.document().hwpx_aux_entry(PART), Some(reference.as_slice()));
        let readback = owners(&reopened);
        for rows in [&original, &readback] {
            for referenced in [left.0, right.0] {
                assert_eq!(rows.iter().filter(|(id, _, _)| *id == referenced).count(), 1);
            }
        }
        assert_eq!(readback.iter().find(|(id, _, _)| *id == left.0), Some(left));
        let survivor = readback.iter().find(|(_, owner, _)| *owner == (0, 2, 0)).unwrap();
        let rebound = readback.iter().find(|(id, _, _)| *id == right.0).unwrap();
        assert_eq!(survivor.2, right.2);
        assert_ne!(survivor.0, right.0);
        assert_eq!(rebound.1, (0, 1, 0));
        assert!(rebound.2.is_empty());
        println!("p@id {} previously resolved to {:?}, now resolves to {:?}; original text survives at p@id {}",
            right.0, right.1, rebound.1, survivor.0);
        assert_eq!(source.encode(format).unwrap(), baseline);
    }

    #[test]
    #[ignore = "diagnoses HWP CTRL_HEADER preservation without opening the product boundary"]
    fn n007_disjoint_column_hwp_preserves_short_and_explicit_ctrl_headers() {
        check_disjoint_column_hwp_headers(false);
    }

    #[test]
    #[ignore = "run explicitly to verify the HWP-only public column path"]
    fn n007_disjoint_column_hwp_exact_insert_and_reverse() {
        check_disjoint_column_hwp_headers(true);
    }

    #[test]
    #[ignore = "record exact source and render inputs for the HWP Agent readback discrepancy"]
    fn n007_hwp_disjoint_column_trailing_body_lineseg_evidence() {
        use ::rhwp::parser::{cfb_reader::CfbReader, record::Record, tags};

        fn raw_line_segments(bytes: &[u8], section: u32, paragraph: usize) -> Vec<Vec<u8>> {
            let mut reader = CfbReader::open(bytes).unwrap();
            let header = reader.read_file_header().unwrap();
            let data = reader.read_body_text_section(section, header[36] & 1 != 0, false).unwrap();
            let records = Record::read_all(&data).unwrap();
            let index = records.iter().enumerate()
                .filter(|(_, record)| record.level == 0 && record.tag_id == tags::HWPTAG_PARA_HEADER)
                .nth(paragraph).unwrap().0;
            records[index + 1..].iter().take_while(|record| record.level > 0)
                .filter(|record| record.level == 1 && record.tag_id == tags::HWPTAG_PARA_LINE_SEG)
                .map(|record| record.data.clone()).collect()
        }

        fn trailing_run(
            node: &RenderNode, owner: BodyParagraph, path: &mut Vec<(&'static str, Rect)>,
            evidence: &mut Vec<(Vec<(&'static str, Rect)>, Rect, f64, Option<usize>)>,
        ) {
            let kind = match &node.node_type {
                RenderNodeType::Page(_) => "page",
                RenderNodeType::Body { .. } => "body",
                RenderNodeType::Column(_) => "column",
                RenderNodeType::TextLine(_) => "text_line",
                RenderNodeType::Table(_) => "table",
                RenderNodeType::TableCell(_) => "cell",
                RenderNodeType::Header => "header",
                RenderNodeType::Footer => "footer",
                _ => "other",
            };
            if !node.visible || node.editor_only { return; }
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if run.display_or_text() == "표 뒤😀" && run.section_index == Some(owner.section)
                    && run.para_index == Some(owner.paragraph) && run.cell_context.is_none()
                {
                    evidence.push((path.clone(), page_rect(node.bbox), run.baseline, run.char_start));
                }
            }
            path.push((kind, page_rect(node.bbox)));
            for child in &node.children {
                trailing_run(child, owner, path, evidence);
            }
            path.pop();
        }

        let format = DocumentFormat::Hwp;
        let mut fixture = open_document(include_bytes!(
            "../../../../apps/editor-native/tests/fixtures/narrow-table.hwpx"
        )).unwrap();
        let address = (0..3).find_map(|paragraph| {
            fixture.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).ok()?.first().copied()
        }).unwrap();
        fixture.merge_table_cells(address, (0, 0), (1, 0)).unwrap();
        let original = fixture.encode(format).unwrap();
        let mut editor = open_document(&original).unwrap();
        let section = address.anchor.section;
        let owner = {
            let paragraphs = &editor.inner.core.document().sections[section].paragraphs;
            let matches: Vec<_> = paragraphs.iter().enumerate()
                .filter(|(_, source)| source.text == "표 뒤😀").map(|(paragraph, _)| paragraph).collect();
            let [paragraph] = matches.as_slice() else { panic!("expected a unique trailing body source") };
            BodyParagraph { section, paragraph: *paragraph }
        };
        assert_eq!((section, address.anchor.paragraph, owner.paragraph), (0, 1, 2));
        let snapshot = |doc: &Document, label, columns| {
            let paragraphs = &doc.inner.core.document().sections[section].paragraphs;
            let source = &paragraphs[owner.paragraph];
            assert_eq!(source.text, "표 뒤😀");
            let table = disjoint_column_layout(&doc.inner.core, address, columns, None).unwrap().table;
            let model = body_table(&doc.inner.core, address).unwrap();
            let tree = doc.inner.core.build_page_render_tree(table.page).unwrap();
            let mut evidence = Vec::new();
            trailing_run(&tree.root, owner, &mut Vec::new(), &mut evidence);
            let [(path, bounds, baseline, scalar)] = evidence.as_slice() else { panic!("expected one owned visible run: {evidence:?}") };
            assert!(path.iter().any(|(kind, _)| *kind == "body"));
            assert!(!path.iter().any(|(kind, _)| matches!(*kind, "table" | "cell" | "header" | "footer")));
            println!("{label}: owner={owner:?}, scalar={scalar:?}, page={}, parent={path:?}, table={:?}, cells={:?}",
                table.page, table.bounds, table.cells);
            println!("{label}: raw_header={:?}, line_segments={:?}, bounds={bounds:?}, baseline_offset={baseline:?}, absolute_baseline={:?}",
                source.raw_header_extra, source.line_segs, bounds.y + baseline);
            println!("{label}: table_owner={address:?}, preceding_lines={:?}, anchor_lines={:?}, tracks={:?}/{:?}, raw_ctrl={:?}",
                paragraphs[address.anchor.paragraph - 1].line_segs, paragraphs[address.anchor.paragraph].line_segs,
                model.get_column_widths(), model.get_raw_row_heights(), model.raw_ctrl_data);
            (source.line_segs.clone(), source.raw_header_extra.clone())
        };
        snapshot(&editor, "original", 2);
        editor.insert_table_column(address, 0, TableColumnSide::Right).unwrap();
        let live = snapshot(&editor, "edited live", 3);
        let saved = editor.encode(format).unwrap();
        let reopened = open_document(&saved).unwrap();
        let reopened_model = snapshot(&reopened, "saved readback", 3);
        let no_op = reopened.encode(format).unwrap();
        let raw = |bytes: &[u8]| raw_line_segments(bytes, section as u32, owner.paragraph);
        let input = raw(&original);
        let output = raw(&saved);
        let written_again = raw(&no_op);
        println!("owned PARA_LINE_SEG raw original={input:?}; saved={output:?}; no-op={written_again:?}");
        println!("comparisons: original_vs_saved_payload={}, saved_vs_no_op_payload={}, live_vs_reopened_lines={}, live_vs_reopened_header={}",
            input == output, output == written_again, live.0 == reopened_model.0, live.1 == reopened_model.1);
    }

    fn check_disjoint_column_hwp_headers(check_round_trip: bool) {
        use ::rhwp::model::control::Control;
        use ::rhwp::parser::{cfb_reader::CfbReader, record::Record, tags};

        fn raw_table_header(bytes: &[u8]) -> Vec<u8> {
            let mut reader = CfbReader::open(bytes).unwrap();
            let flags = reader.read_file_header().unwrap();
            let body = reader.read_body_text_section(0, flags[36] & 1 != 0, false).unwrap();
            let controls: Vec<_> = Record::read_all(&body).unwrap().into_iter()
                .filter(|record| record.tag_id == tags::HWPTAG_CTRL_HEADER
                    && record.data.starts_with(&tags::CTRL_TABLE.to_le_bytes()))
                .collect();
            let [header] = controls.as_slice() else { panic!("expected one table CTRL_HEADER") };
            header.data[4..].to_vec()
        }

        let (mut fixture, address) = sample(true);
        let anchor = address.anchor;
        fixture.inner.core.merge_table_cells_native(anchor.section, anchor.paragraph, address.control,
            0, 0, 1, 0).unwrap();
        let short = fixture.encode(DocumentFormat::Hwp).unwrap();
        let short_raw = raw_table_header(&short);
        assert_eq!(short_raw.len(), 38);
        assert_eq!(&short_raw[36..], &[0, 0]);

        let mut alternate = open_document(&short).unwrap();
        let section = &mut alternate.inner.core.document_mut().sections[anchor.section];
        section.raw_stream = None;
        let Control::Table(table) = &mut section.paragraphs[anchor.paragraph].controls[address.control] else { panic!() };
        table.common.description = "보존".into();
        table.common.raw_extra = vec![0xa5, 0x5a];
        let mut explicit_raw = short_raw[..36].to_vec();
        explicit_raw.extend_from_slice(&0_i32.to_le_bytes());
        explicit_raw.extend_from_slice(&2_u16.to_le_bytes());
        explicit_raw.extend("보존".encode_utf16().flat_map(u16::to_le_bytes));
        explicit_raw.extend_from_slice(&table.common.raw_extra);
        table.raw_ctrl_data = explicit_raw.clone();
        table.raw_ctrl_seal = Some(record_digest(&table.common));
        let explicit = alternate.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(raw_table_header(&explicit), explicit_raw);

        for (input, original_raw) in [(short, short_raw), (explicit, explicit_raw)] {
            let mut document = open_document(&input).unwrap();
            if check_round_trip {
                check_disjoint_hwp_round_trip(&mut document, address, &raw_table_header);
                continue;
            }
            let old = body_table(&document.inner.core, address).unwrap().clone();
            assert_eq!(old.raw_ctrl_data, original_raw);
            assert_eq!(old.raw_ctrl_seal, Some(record_digest(&old.common)));
            document.inner.core.insert_table_column_native(
                anchor.section, anchor.paragraph, address.control, 1, false).unwrap();
            let updated = body_table(&document.inner.core, address).unwrap();
            let mut expected_common = old.common.clone();
            expected_common.width = 34000;
            assert_eq!(record_digest(&updated.common), record_digest(&expected_common));
            let mut expected_raw = original_raw;
            expected_raw[RAW_WIDTH].copy_from_slice(&34000_u32.to_le_bytes());
            assert_eq!(updated.raw_ctrl_data, expected_raw);
            assert_eq!(updated.raw_ctrl_seal, old.raw_ctrl_seal);

            let rewritten = raw_table_header(&document.encode(DocumentFormat::Hwp).unwrap());
            if expected_raw.len() == 38 {
                let mut regenerated = expected_raw.clone();
                // After instance ID and before the zero-length description.
                regenerated.splice(36..36, 0_i32.to_le_bytes());
                assert_eq!(rewritten, regenerated);
            } else {
                assert_eq!(rewritten, expected_raw);
            }

            // Diagnostic only: witness that exact, width-only preservation can
            // be tested without masking even the explicit header's opaque bytes.
            let section = &mut document.inner.core.document_mut().sections[anchor.section];
            let Control::Table(table) = &mut section.paragraphs[anchor.paragraph].controls[address.control] else { panic!() };
            table.raw_ctrl_seal = Some(record_digest(&expected_common));
            let saved = document.encode(DocumentFormat::Hwp).unwrap();
            assert_eq!(raw_table_header(&saved), expected_raw);
            let reopened = open_document(&saved).unwrap();
            assert_eq!(record_digest(&body_table(&reopened.inner.core, address).unwrap().common),
                record_digest(&expected_common));
        }
    }

    fn check_disjoint_hwp_round_trip(
        document: &mut Document, address: TableAddress, raw_header: &impl Fn(&[u8]) -> Vec<u8>,
    ) {
        let format = DocumentFormat::Hwp;
        let anchor = address.anchor;
        let original = document.encode(format).unwrap();
        let baseline = document.layout(PageRange(0..2)).unwrap();
        let old = body_table(&document.inner.core, address).unwrap().clone();
        assert_eq!((old.row_count, old.col_count), (2, 2));
        assert_eq!(old.get_column_widths(), [9_000, 12_500]);
        let untouched = |doc: &Document| {
            let model = doc.inner.core.document();
            let mut section = copy_section_model(&model.sections[anchor.section]);
            take_table(&mut section, address).unwrap();
            (section_model_digest(&section), other_section_state(model, anchor.section), document_resource_state(model))
        };
        let protected_state = untouched(document);
        let verify_untouched = |doc: &Document| {
            let (section, neighbors, resources) = untouched(doc);
            assert_eq!(section, protected_state.0, "section outside the target table");
            assert_eq!(neighbors, protected_state.1, "other sections");
            assert!(resources == protected_state.2, "document resources");
        };
        assert_eq!(document.insert_table_column(address, 1, TableColumnSide::Right),
            Err(TableColumnInsertionError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), original);
        let undo = document.inner.checkpoint().unwrap();
        let mut native = old.clone();
        native.insert_column(1, false).unwrap();
        for corrupt in [false, true] {
            let mut candidate = native.clone();
            if corrupt {
                candidate.common.locked = !candidate.common.locked;
            } else {
                *candidate.raw_ctrl_data.last_mut().unwrap() ^= 1;
            }
            let seal = candidate.raw_ctrl_seal;
            assert!(!reseal_hwp_width(&mut candidate, &old, 34_000));
            assert_eq!(candidate.raw_ctrl_seal, seal);
        }
        assert_eq!(document.insert_table_column(address, 0, TableColumnSide::Right),
            Ok(AppliedTableColumnInsertion { table: address, inserted_column: 1, rows: 2, columns: 3 }));
        let inserted = document.encode(format).unwrap();
        let mut expected_raw = raw_header(&original);
        expected_raw[RAW_WIDTH].copy_from_slice(&34_000_u32.to_le_bytes());
        assert_eq!(raw_header(&inserted), expected_raw);
        let mut reopened = open_document(&inserted).unwrap();
        let added = body_table(&reopened.inner.core, address).unwrap().clone();
        verify_untouched(&reopened);
        assert_eq!((added.row_count, added.col_count), (2, 3));
        assert_eq!(added.row_sizes, [3, 2]);
        assert_eq!(added.get_column_widths(), [9_000, 12_500, 12_500]);
        assert_eq!(table_metadata(&added), table_metadata(&old));
        for cell in &old.cells {
            let mut expected = cell.clone();
            expected.col += u16::from(cell.col == 1);
            let actual = &added.cells[added.cell_index_at(expected.row, expected.col).unwrap()];
            assert_eq!(record_digest(actual), record_digest(&expected), "survivor ({},{})", expected.row, expected.col);
        }
        for row in 0..2 {
            let blank = CellParagraph { table: address, row, column: 1, paragraph: 0 };
            assert_eq!(reopened.cell_paragraph_text(blank), Ok(""));
        }
        let layout = reopened.layout(PageRange(0..2)).unwrap();
        assert_eq!(layout.pages[0].merged_cells, baseline.pages[0].merged_cells);
        assert_eq!(layout.pages[1], baseline.pages[1]);
        for old in &baseline.pages[0].table_cells {
            let cell_at = |column| layout.pages[0].table_cells.iter().find(|new| {
                (new.table, new.row, new.column) == (old.table, old.row, column)
            }).unwrap();
            let width = 12_500.0 / 75.0;
            assert_eq!(old.column, 1);
            assert!(same_rect(cell_at(1).bounds, Rect { width, ..old.bounds }));
            assert!(same_rect(cell_at(2).bounds, Rect { x: old.bounds.x + width, ..old.bounds }));
        }
        assert!(reopened.delete_empty_table_column(address, 2).is_err());
        assert_eq!(reopened.encode(format).unwrap(), inserted);
        assert_eq!(reopened.delete_empty_table_column(address, 1), Ok((2, 2)));
        let reversed = reopened.encode(format).unwrap();
        assert_eq!(raw_header(&reversed), raw_header(&original));
        let restored = open_document(&reversed).unwrap();
        verify_untouched(&restored);
        assert_eq!(record_digest(body_table(&restored.inner.core, address).unwrap()), record_digest(&old));
        assert_eq!(restored.layout(PageRange(0..2)).unwrap(), baseline);
        let redo = document.inner.checkpoint().unwrap();
        document.inner.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
        document.inner.restore_checkpoint(&redo).unwrap();
        assert_eq!(document.encode(format).unwrap(), inserted);
    }

    #[test]
    fn widening_past_the_page_rolls_back_after_native_insertion() {
        let (sample, _) = sample(false);
        for format in FORMATS {
            let mut document = open_document(&sample.encode(format).unwrap()).unwrap();
            let table = document.tables_in_paragraph(HOST).unwrap()[0];
            let before = FORMATS.map(|format| document.encode(format).unwrap());
            let layout = document.layout(PageRange(0..2)).unwrap();
            assert_eq!(document.insert_table_column(table, 0, TableColumnSide::Right),
                Err(TableColumnInsertionError::WouldChangeLayout), "{format:?}");
            assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
            assert_eq!(document.layout(PageRange(0..2)).unwrap(), layout);
        }
    }

    #[test]
    fn centered_table_with_room_cannot_move_its_left_boundary() {
        let (mut sample, table) = sample(true);
        sample.inner.core.set_table_properties_native(0, 1, table.control,
            r#"{"horzAlign":"Center"}"#).unwrap();
        for format in FORMATS {
            let mut document = open_document(&sample.encode(format).unwrap()).unwrap();
            let table = document.tables_in_paragraph(HOST).unwrap()[0];
            let before = FORMATS.map(|format| document.encode(format).unwrap());
            let old_layout = layout_state(&document.inner.core, table, 2, 2, None).unwrap().unwrap();
            let mut probe = open_document(&sample.encode(format).unwrap()).unwrap();
            probe.inner.core.insert_table_column_native(0, 1, table.control, 0, true).unwrap();
            let moved = layout_state(&probe.inner.core, table, 2, 3, None).unwrap().unwrap();
            assert!((old_layout.table.bounds.x - moved.table.bounds.x).abs() > 1.0, "{format:?}");
            assert_eq!(document.insert_table_column(table, 0, TableColumnSide::Right),
                Err(TableColumnInsertionError::WouldChangeLayout), "{format:?}");
            assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
        }
    }

    #[test]
    fn the_extension_detects_new_overlap_with_visible_neighbors() {
        let mut tree = PageRenderTree::new(0, 800.0, 1_100.0);
        let area = Rect { x: 350.0, y: 140.0, width: 100.0, height: 50.0 };
        let touching = RenderNode::new(2, RenderNodeType::TextBox, BoundingBox::new(450.0, 155.0, 100.0, 10.0));
        let mut overlapping = RenderNode::new(3, RenderNodeType::TextBox, BoundingBox::new(440.0, 155.0, 100.0, 10.0));
        overlapping.editor_only = true;
        tree.root.children.extend([touching, overlapping]);
        assert!(!intersects_visible_content(&tree.root, area));
        tree.root.children[1].editor_only = false;
        assert!(intersects_visible_content(&tree.root, area));
    }

    #[test]
    fn merged_protected_and_invalid_columns_leave_both_encodings_unchanged() {
        for merged in [false, true] {
            let (mut document, table) = sample(true);
            if merged {
                document.inner.core.merge_table_cells_native(0, 1, table.control, 0, 0, 0, 1).unwrap();
            } else {
                document.inner.core.set_cell_properties_native(0, 1, table.control, 2, r#"{"cellProtect":true}"#).unwrap();
            }
            for format in FORMATS {
                let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
                let before = FORMATS.map(|format| reopened.encode(format).unwrap());
                let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
                assert_eq!(reopened.insert_table_column(table, 2, TableColumnSide::Left), Err(TableColumnInsertionError::InvalidColumnIndex));
                let missing = TableAddress { control: usize::MAX, ..table };
                assert_eq!(reopened.insert_table_column(missing, 1, TableColumnSide::Left), Err(TableColumnInsertionError::TableNotFound));
                assert_eq!(reopened.insert_table_column(table, 1, TableColumnSide::Left), Err(TableColumnInsertionError::UnsupportedContent), "{format:?}");
                assert_eq!(FORMATS.map(|format| reopened.encode(format).unwrap()), before);
            }
        }
    }
}
