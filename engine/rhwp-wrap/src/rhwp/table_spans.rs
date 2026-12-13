use ::rhwp::model::{
    control::Control,
    document::Section,
    paragraph::{NumberingMarker, Paragraph},
    raw_provenance::{record_digest, section_model_digest},
    style::{HeadType, ParaShape},
    table::{Table, TablePageBreak},
};
use ::rhwp::{DocumentCore, renderer::render_tree::{RenderNode, RenderNodeType}};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::cell_geometry::{caret_in_region, parse_cell_caret};
use super::table_rows::{complete_grid_page, simple_table_anchor, supports_unbroken_simple_table, take_table};
use super::{body_table, EngineDocument};
use crate::{CaretRect, CellParagraph, DocumentFormat, EditDocumentError, TableAddress, TableStructureError};

#[path = "merged_primary_contract.rs"]
mod spanning;

impl EngineDocument {
    pub(super) fn merged_primary_source(&self, target: CellParagraph) -> Result<(&Table, usize, &Paragraph, u32), EditDocumentError> {
        self.merged_primary_source_for(target, false)
    }

    fn merged_primary_source_for(&self, target: CellParagraph, field_tail: bool) -> Result<(&Table, usize, &Paragraph, u32), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let address = target.table;
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        // A primary covering more than one row is edited only when every page frame and a
        // same-format reopen prove the result; see `replace_merged_primary_paragraph`.
        // Its table may break across pages. A field-tail edit stays on a one-page table.
        let vertical = self.opened_format.is_some()
            && self.core.page_count() <= spanning::MAX_COMPARED_PAGES && vertical_primary_shape(table, target);
        // Hangul's Ctrl+N,T table (splits at a page edge, 제목 줄 자동 반복 with no title cell,
        // 12-13) is edited as one that does not split while its grid lies on one page.
        let one_page_new_table = || -> Result<bool, EditDocumentError> {
            Ok(table.page_break == TablePageBreak::RowBreak && complete_grid(&self.core, address, table)?)
        };
        if !simple_table_anchor(&self.core, address) || table.caption.is_some()
            || (table.page_break != TablePageBreak::None && (field_tail || !vertical) && !one_page_new_table()?)
            || table.cells.iter().any(|cell| cell.is_header)
            || !table.zones.is_empty() || table.common.locked || table.common.size_protect
            || table.common.treat_as_char
        {
            return Err(UnsupportedContent);
        }
        let index = table.cell_index_at(target.row, target.column).ok_or(InvalidRange)?;
        let cell = table.cells.get(index).filter(|cell| (cell.row, cell.col) == (target.row, target.column)
            && ((cell.row_span == 1 && cell.col_span > 1) || vertical)
            && !cell.cell_protect() && !cell.is_header
            && cell.field_name.is_none() && cell.text_direction == 0)
            .ok_or(UnsupportedContent)?;
        let source = cell.paragraphs.get(target.paragraph).ok_or(InvalidRange)?;
        let shape = self.core.document().doc_info.para_shapes.get(usize::from(source.para_shape_id))
            .ok_or(UnsupportedContent)?;
        if !valid_merged_paragraph_text(&source.text)
            || has_numbering(shape) || source.numbering_restart.is_some()
            || !source.tab_extended.is_empty()
            || if field_tail { field_edit_bounds(target, source).is_none() }
                else { !source.controls.is_empty() || super::has_unmapped_annotations(source) }
            || cell.paragraphs.iter().enumerate().any(|(index, paragraph)| {
                (!field_tail || index != target.paragraph)
                    && (!paragraph.controls.is_empty() || super::has_unmapped_annotations(paragraph))
                    && field_sibling(CellParagraph { paragraph: index, ..target }, paragraph).is_none()
            })
            || source.char_shapes.is_empty()
            || source.char_shapes.iter().any(|shape| shape.char_shape_id != source.char_shapes[0].char_shape_id)
        {
            return Err(UnsupportedContent);
        }
        let page = match grid_page(&self.core, address, table)? {
            Some(page) => page,
            None if vertical && !field_tail => spanning::first_table_page(&self.core, address)?,
            None => return Err(UnsupportedContent),
        };
        Ok((table, index, source, page))
    }

    pub(crate) fn merged_primary_paragraph(&self, target: CellParagraph) -> Result<&str, EditDocumentError> {
        self.merged_primary_source(target).map(|(_, _, source, _)| source.text.as_str())
    }

    pub(crate) fn merged_primary_paragraph_shape_ids(
        &self, target: CellParagraph,
    ) -> Result<(u8, u16, u32), EditDocumentError> {
        self.merged_primary_source(target).map(|(_, _, source, _)|
            (source.style_id, source.para_shape_id, source.char_shapes[0].char_shape_id))
    }

    pub(crate) fn replace_merged_primary_paragraph(
        &mut self, target: CellParagraph, original: &str, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if original == replacement || !valid_merged_paragraph_text(replacement) {
            return Err(InvalidRange);
        }
        let address = target.table;
        let (table, index, source, original_page) = self.merged_primary_source(target)?;
        if source.text != original {
            return Err(InvalidRange);
        }
        let vertical = vertical_primary_shape(table, target);
        let source_shapes = (source.style_id, source.para_shape_id, source.char_shapes[0].char_shape_id);
        // The text may change length while every page frame, apart from the cell's own content, stays the same.
        let grid_before = grid_page(&self.core, address, table)?;
        let vertical_proof = if vertical {
            if original.is_empty() || replacement.is_empty() {
                return Err(InvalidRange);
            }
            let saved_before = spanning::reopen(&spanning::export_same_format(&self.core, self.opened_format)?)?;
            Some((spanning::page_frames(&self.core, target)?, saved_before))
        } else {
            None
        };
        let mut expected = table.clone();
        let paragraph = &mut expected.cells[index].paragraphs[target.paragraph];
        let count = original.chars().count();
        if paragraph.delete_text_at(0, count) != count {
            return Err(EditFailed);
        }
        if !replacement.is_empty() {
            paragraph.insert_text_at(0, replacement);
        }
        let siblings = sibling_evidence(&self.core, target, index, original_page)?;
        let format = self.opened_format;
        let owner = &table.cells[index];
        let mixed_sibling = (format == Some(DocumentFormat::Hwp)
            && self.core.page_count() == 1 && original_page == 0
            && (table.row_count, table.col_count) == (2, 2)
            && (target.row, target.column, target.paragraph) == (0, 0, 0)
            && (owner.row_span, owner.col_span) == (1, 2)
            && owner.paragraphs.len() == 2
            && siblings.is_empty() && !replacement.is_empty()
            && original.chars().count() == replacement.chars().count()
            && original.encode_utf16().count() == replacement.encode_utf16().count())
            .then(|| &owner.paragraphs[1])
            .filter(|p| p.line_segs.len() == 1 && p.line_segs[0].vertical_pos == 0
                && p.char_shapes.len() == 2 && p.char_shapes[0].char_shape_id != p.char_shapes[1].char_shape_id
                && !p.text.is_empty() && valid_merged_paragraph_text(&p.text)
                && p.controls.is_empty() && p.tab_extended.is_empty()
                && !super::has_unmapped_annotations(p))
            .cloned();
        self.apply_table_geometry(address, expected, |cell| cell == index, |core| {
            let (section, host, control) = (address.anchor.section, address.anchor.paragraph, address.control);
            if count != 0 {
                core.delete_text_in_cell_native(section, host, control, index, target.paragraph, 0, count)
                    .map_err(|_| EditFailed)?;
            }
            if !replacement.is_empty() {
                core.insert_text_in_cell_native(section, host, control, index, target.paragraph, 0, replacement)
                    .map_err(|_| EditFailed)?;
            }
            let table = body_table(core, address).ok_or(EditFailed)?;
            if grid_page(core, address, table)? != grid_before {
                return Err(EditFailed);
            }
            if let Some((frames, saved_before)) = vertical_proof.as_ref() {
                if spanning::page_frames(core, target)? != *frames {
                    return Err(EditFailed);
                }
                let reopened = spanning::reopen(&spanning::export_same_format(core, format)?)?;
                let (_, _, saved, page) = reopened.merged_primary_source(target)?;
                if page != original_page || saved.text != replacement
                    || (saved.style_id, saved.para_shape_id, saved.char_shapes[0].char_shape_id) != source_shapes
                    || document_resource_state(core.document()) != document_resource_state(reopened.core.document())
                    || !spanning::same_pages(core, &reopened.core)?
                    || !spanning::saved_difference_is_target_only(saved_before, &reopened, target)?
                {
                    return Err(EditFailed);
                }
            }
            if let Some(before) = mixed_sibling.as_ref() {
                restore_hwp_mixed_sibling_line(core, target, index, before)?;
            }
            if !siblings.is_empty() {
                if sibling_evidence(core, target, index, original_page)? != siblings {
                    return Err(EditFailed);
                }
                let encoded = match format {
                    Some(DocumentFormat::Hwp) => core.export_hwp_with_adapter_snapshot_with_report(),
                    Some(DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
                    _ => return Err(EditDocumentError::UnsupportedContent),
                }.map_err(|_| EditFailed)?;
                if !encoded.content_loss().is_empty() {
                    return Err(EditFailed);
                }
                let reopened = EngineDocument::open(&encoded.into_bytes()).map_err(|_| EditFailed)?;
                let table = body_table(&reopened.core, address).ok_or(EditFailed)?;
                let reopened_index = table.cell_index_at(target.row, target.column).ok_or(EditFailed)?;
                if grid_page(&reopened.core, address, table)? != Some(original_page)
                    || sibling_evidence(&reopened.core, target, reopened_index, original_page)? != siblings
                {
                    return Err(EditFailed);
                }
            }
            Ok(())
        })
    }

    pub(crate) fn merged_primary_field_tail(
        &self, target: CellParagraph, range: std::ops::Range<usize>,
    ) -> Result<&str, EditDocumentError> {
        let (_, _, source, _) = self.merged_primary_source_for(target, true)?;
        let bounds = field_edit_bounds(target, source).ok_or(EditDocumentError::UnsupportedContent)?;
        if range.is_empty() || !bounds.iter().any(|bound| range.start >= bound.start && range.end <= bound.end) {
            return Err(EditDocumentError::InvalidRange);
        }
        source.text.get(range).filter(|text| valid_merged_paragraph_text(text) && !text.contains('\u{fffc}'))
            .ok_or(EditDocumentError::InvalidRange)
    }

    pub(crate) fn find_merged_primary_field_tail(&self, target: CellParagraph, selected: &str)
        -> Result<std::ops::Range<usize>, EditDocumentError> {
        let (_, index, source, page) = self.merged_primary_source_for(target, true)?;
        if selected.is_empty() {
            return Err(EditDocumentError::InvalidRange);
        }
        let start = source.text.find(selected).filter(|&start| {
            !source.text[start + selected.chars().next().unwrap().len_utf8()..].contains(selected)
        }).ok_or(EditDocumentError::InvalidRange)?;
        let range = start..start + selected.len();
        self.merged_primary_field_tail(target, range.clone())?;
        if source.field_ranges.len() == 2 {
            let from = source.text[..range.start].chars().count();
            let to = source.text[..range.end].chars().count();
            protected_field_tail(&self.core, target, index, page, from, Some(to))?;
        }
        Ok(range)
    }

    pub(crate) fn replace_merged_primary_field_tail(
        &mut self, target: CellParagraph, range: std::ops::Range<usize>, original: &str, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let selected = self.merged_primary_field_tail(target, range.clone())?;
        if selected != original || original == replacement || !valid_merged_paragraph_text(replacement)
            || replacement.contains('\u{fffc}') || replacement.chars().count() != original.chars().count()
            || replacement.encode_utf16().count() != original.encode_utf16().count()
        {
            return Err(InvalidRange);
        }
        let (table, index, source, page) = self.merged_primary_source_for(target, true)?;
        if self.core.page_count() != 1 || table.cells[index].paragraphs.iter().enumerate().any(|(i, p)| {
            i != target.paragraph && (!p.controls.is_empty() || p.text.contains('\t'))
        }) {
            return Err(UnsupportedContent);
        }
        let start = source.text[..range.start].chars().count();
        let count = original.chars().count();
        let preserved_after = (source.field_ranges.len() == 2).then_some(start + count);
        let before = protected_field_tail(&self.core, target, index, page, start, preserved_after)?;
        let mut expected = table.clone();
        expected.cells[index].paragraphs[target.paragraph].text.replace_range(range, replacement);
        let expected_text = expected.cells[index].paragraphs[target.paragraph].text.clone();
        let address = target.table;
        let format = self.opened_format;
        // A field paragraph in a primary covering several rows also keeps every non-target record and page.
        let spanning_before = if vertical_primary_shape(table, target) {
            Some((spanning::reopen(&spanning::export_same_format(&self.core, format)?)?,
                spanning::page_frames(&self.core, target)?))
        } else {
            None
        };
        self.apply_table_geometry(address, expected, |cell| cell == index, |core| {
            let anchor = address.anchor;
            core.replace_text_in_cell_native_deferred_pagination(anchor.section, anchor.paragraph,
                address.control, index, target.paragraph, start, count, replacement)
                .map_err(|error| { report("field tail replacement in the engine", &error); EditFailed })?;
            core.flush_deferred_pagination();
            let live_tail = protected_field_tail(core, target, index, page, start, preserved_after)
                .map_err(|error| { report("live protected field and prefix", &error); error })?;
            if live_tail != before {
                report("live protected field and prefix", "the field, the protected prefix or a caret moved");
                return Err(EditFailed);
            }
            let encoded = match format {
                Some(DocumentFormat::Hwp) => core.export_hwp_with_adapter_snapshot_with_report(),
                Some(DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
                _ => return Err(UnsupportedContent),
            }.map_err(|error| { report("field tail same-format save", &error); EditFailed })?;
            if !encoded.content_loss().is_empty() {
                report("field tail same-format save", "the save reported content loss");
                return Err(EditFailed);
            }
            let reopened = EngineDocument::open(&encoded.into_bytes())
                .map_err(|_| { report("field tail same-format save", "the saved bytes do not reopen"); EditFailed })?;
            let (table, reopened_index, source, reopened_page) = reopened.merged_primary_source_for(target, true)
                .map_err(|error| { report("reopened field primary", &error); error })?;
            let reopened_tail = protected_field_tail(&reopened.core, target, reopened_index, page, start, preserved_after)
                .map_err(|error| { report("reopened protected field and prefix", &error); error })?;
            if table.cells.len() != body_table(core, address).ok_or(EditFailed)?.cells.len()
                || source.text != expected_text || reopened_page != page || reopened_tail != before
            {
                report("reopened field primary", "cell count, text, page or the protected field differs");
                return Err(EditFailed);
            }
            if let Some((saved_before, frames)) = spanning_before.as_ref() {
                // A primary covering several rows uses the multi-page proof of
                // `replace_merged_primary_paragraph` in place of the one-page split check.
                if spanning::page_frames(core, target)? != *frames {
                    report("field tail page frames", "a page frame outside the primary's own content changed");
                    return Err(EditFailed);
                }
                if !spanning::same_pages(core, &reopened.core)? {
                    report("field tail reopened pages", "a page differs between the live and reopened documents");
                    return Err(EditFailed);
                }
                if !spanning::saved_difference_is_target_only(saved_before, &reopened, target)? {
                    report("field tail saved records", "a record other than the target paragraph changed");
                    return Err(EditFailed);
                }
                return Ok(());
            }
            super::table_rows::verify_split_page(core, &reopened)
                .map_err(|error| { report("field tail one-page split check", &error); error })?;
            Ok(())
        }).map_err(|error| { report("field tail edit", &error); error })
    }

    pub(crate) fn can_edit_table_span(
        &self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> bool {
        self.table_span_plan(address, start, end).is_ok()
    }

    pub(crate) fn edit_table_span(
        &mut self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> Result<(), TableStructureError> {
        let (row, col) = start;
        let TableAddress { anchor, control } = address;
        self.edit_table_span_checked(address, start, end, |core| {
            match end {
                Some((last_row, last_col)) => core.merge_table_cells_native(
                    anchor.section, anchor.paragraph, control, row, col, last_row, last_col,
                ),
                None => core.split_table_cell_native(anchor.section, anchor.paragraph, control, row, col),
            }.map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn edit_table_span_checked(
        &mut self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
        update: impl FnOnce(&mut DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<(), TableStructureError> {
        let (mut expected_table, reflow_end, expected_section) = self.table_span_plan(address, start, end)?;
        let expected_section = section_model_digest(&expected_section);
        let document = self.core.document();
        let section_index = address.anchor.section;
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            update(core)?;

            let document = core.document();
            let mut section = copy_section_model(&document.sections[section_index]);
            let mut table = take_table(&mut section, address).ok_or(EditDocumentError::EditFailed)?;
            if !complete_grid(core, address, &table)? {
                return Err(EditDocumentError::EditFailed);
            }
            clear_reflow_state(&mut expected_table, start, reflow_end);
            clear_reflow_state(&mut table, start, reflow_end);
            if record_digest(&table) != record_digest(&expected_table)
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => TableStructureError::RecoveryFailed,
            _ => TableStructureError::UpdateFailed,
        })
    }

    fn table_span_plan(
        &self, address: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> Result<(Table, (u16, u16), Section), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent, UpdateFailed};

        let table = body_table(&self.core, address).ok_or(TableNotFound)?;
        if !simple_table_anchor(&self.core, address) {
            return Err(UnsupportedContent);
        }

        let (row, col) = start;
        let mut expected_table = table.clone();
        let reflow_end = if let Some((last_row, last_col)) = end {
            if !supports_unbroken_simple_table(table) || start == (last_row, last_col)
                || row > last_row || col > last_col
                || last_row >= table.row_count || last_col >= table.col_count
            {
                return Err(UnsupportedContent);
            }
            expected_table.merge_cells(row, col, last_row, last_col).map_err(|_| UnsupportedContent)?;
            start
        } else {
            let cell = table.cell_index_at(row, col).and_then(|index| table.cells.get(index))
                .filter(|cell| (cell.row, cell.col) == start && !cell.cell_protect())
                .ok_or(UnsupportedContent)?;
            let row_end = row.checked_add(cell.row_span).ok_or(UnsupportedContent)?;
            let col_end = col.checked_add(cell.col_span).ok_or(UnsupportedContent)?;
            expected_table.split_cell(row, col).map_err(|_| UnsupportedContent)?;
            if !supports_unbroken_simple_table(&expected_table)
                || !preserves_split_axis(table, &expected_table.get_column_widths()[usize::from(col)..usize::from(col_end)],
                    col, cell.width, |cell| (cell.col, cell.col_span, cell.width))
                || !preserves_split_axis(table, &expected_table.get_raw_row_heights()[usize::from(row)..usize::from(row_end)],
                    row, cell.height, |cell| (cell.row, cell.row_span, cell.height))
            {
                return Err(UnsupportedContent);
            }
            (row_end - 1, col_end - 1)
        };

        if !complete_grid(&self.core, address, table).map_err(|_| UpdateFailed)? {
            return Err(UnsupportedContent);
        }

        let document = self.core.document();
        let section_index = address.anchor.section;
        let section = &document.sections[section_index];
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(UnsupportedContent);
        }
        take_table(&mut expected_section, address).ok_or(TableNotFound)?;
        Ok((expected_table, reflow_end, expected_section))
    }
}

#[derive(PartialEq)]
struct SiblingEvidence {
    paragraph: usize,
    text: String,
    kind: SiblingKind,
    carets: Vec<CaretRect>,
}

#[derive(PartialEq)]
enum SiblingKind {
    Tab(Vec<[u16; 7]>, ::rhwp::model::style::TabDef),
    Number { id: u16, level: u8, definition: [u8; 32], marker: String, bounds: crate::Rect, baseline: f64 },
    Field {
        control: [u8; 32],
        end_field_id: u32,
        font: u32,
        range: std::ops::Range<usize>,
        runs: Vec<FieldRun>,
    },
}

#[derive(PartialEq)]
struct FieldRun {
    text: String,
    bounds: crate::Rect,
    baseline: f64,
    font_family: String,
    font_size: f64,
}

/// Reports why a merged primary field-tail edit stopped, so a test run shows the stage
/// and the engine's own message behind `EditFailed`.
fn report(step: &str, detail: impl std::fmt::Debug) {
    eprintln!("[rhwp-wrap N004] merged primary {step}: {detail:?}");
}

fn field_sibling(target: CellParagraph, paragraph: &Paragraph) -> Option<crate::CellInputField<'_>> {
    let field = super::fields::read_simple_cell_field(target, paragraph)?;
    let super::Control::Field(control) = &paragraph.controls[field.address.control] else { return None; };
    (!super::has_unmapped_paragraph_metadata(paragraph)
        && control.memo_paragraphs.is_empty()
        && paragraph.tab_extended.is_empty()
        && paragraph.numbering_restart.is_none()
        && valid_merged_paragraph_text(&paragraph.text)
        && !paragraph.text.contains('\u{fffc}')
        && paragraph.char_shapes.len() == 1 && paragraph.char_shapes[0].start_pos == 0)
        .then_some(field)
}

fn field_edit_bounds(target: CellParagraph, paragraph: &Paragraph) -> Option<[std::ops::Range<usize>; 2]> {
    let text = paragraph.text.as_str();
    if let Some(field) = field_sibling(target, paragraph) {
        let boundary = text[field.bytes.end..].chars().next()?;
        return Some([field.bytes.end + boundary.len_utf8()..text.len(), 0..0]);
    }
    use ::rhwp::model::control::{Control, FieldType};
    let [Control::Field(first), Control::Field(second)] = paragraph.controls.as_slice() else { return None; };
    let [left, right] = paragraph.field_ranges.as_slice() else { return None; };
    if left.control_idx != 0 || right.control_idx != 1 || left.inner_slot_count != 0 || right.inner_slot_count != 0
        || first.field_id == second.field_id || [first, second].iter().any(|field| {
            field.field_type != FieldType::ClickHere || field.field_id == 0
                || field.ctrl_id == 0 || !field.memo_paragraphs.is_empty()
        })
        || super::has_unmapped_paragraph_metadata(paragraph) || !paragraph.tab_extended.is_empty()
        || paragraph.numbering_restart.is_some() || !valid_merged_paragraph_text(text) || text.contains('\u{fffc}')
        || paragraph.char_shapes.len() != 1 || paragraph.char_shapes[0].start_pos != 0
    {
        return None;
    }
    let left = super::fields::range_bytes(text, left)?;
    let right = super::fields::range_bytes(text, right)?;
    if left.is_empty() || right.is_empty() || left.end >= right.start {
        return None;
    }
    let gap = &text[left.end..right.start];
    let begin = left.end + gap.chars().next()?.len_utf8();
    let end = right.start - gap.chars().next_back()?.len_utf8();
    let between = (begin < end).then_some(begin..end)?;
    let prefix_end = text[..left.start].char_indices().next_back().map_or(0, |(index, _)| index);
    Some([between, 0..prefix_end])
}

#[derive(PartialEq)]
struct ProtectedFieldTail {
    prefix: String,
    suffix: String,
    field: [u8; 32],
    offsets: Vec<u32>,
    style: (u8, u16, u32),
    carets: Vec<CaretRect>,
}

fn protected_field_tail(
    core: &DocumentCore, target: CellParagraph, index: usize, page: u32, start: usize, after: Option<usize>,
) -> Result<ProtectedFieldTail, EditDocumentError> {
    use EditDocumentError::UnsupportedContent;
    let address = target.table;
    let table = body_table(core, address).ok_or(UnsupportedContent)?;
    if core.page_count() != 1 || grid_page(core, address, table)? != Some(page) {
        return Err(UnsupportedContent);
    }
    let paragraph = table.cells.get(index).and_then(|cell| cell.paragraphs.get(target.paragraph))
        .ok_or(UnsupportedContent)?;
    field_edit_bounds(target, paragraph).ok_or(UnsupportedContent)?;
    if after.is_some() {
        let fields = core.collect_all_fields();
        for (range_index, control) in paragraph.controls.iter().enumerate() {
            let super::Control::Field(field) = control else { return Err(UnsupportedContent); };
            let mut matches = fields.iter().filter(|entry| entry.field.field_id == field.field_id);
            let owner = matches.next().ok_or(UnsupportedContent)?;
            if matches.next().is_some() || owner.location.section_index != address.anchor.section
                || owner.location.para_index != address.anchor.paragraph || owner.field_range_index != range_index
                || !matches!(owner.location.nested_path.as_slice(),
                    [::rhwp::document_core::queries::field_query::NestedEntry::TableCell {
                        control_index, cell_index, para_index,
                    }] if (*control_index, *cell_index, *para_index) == (address.control, index, target.paragraph))
                || super::fields::range_bytes(&paragraph.text, &paragraph.field_ranges[range_index])
                    .is_none_or(|range| paragraph.text[range] != owner.value)
            {
                return Err(UnsupportedContent);
            }
        }
    }
    let carets = (0..=start).chain(after.into_iter().flat_map(|end| end..=paragraph.text.chars().count())).map(|offset| {
        let caret = core.get_cursor_rect_in_cell_native(address.anchor.section, address.anchor.paragraph,
            address.control, index, target.paragraph, offset).map_err(|_| UnsupportedContent)?;
        parse_cell_caret(&caret).filter(|caret| caret.page_index == page).ok_or(UnsupportedContent)
    }).collect::<Result<_, _>>()?;
    Ok(ProtectedFieldTail {
        prefix: paragraph.text.chars().take(start).collect(),
        suffix: after.map_or_else(String::new, |end| paragraph.text.chars().skip(end).collect()),
        field: record_digest(&(&paragraph.controls, &paragraph.field_ranges, paragraph.char_count)),
        offsets: paragraph.char_offsets.clone(),
        style: (paragraph.style_id, paragraph.para_shape_id, paragraph.char_shapes[0].char_shape_id),
        carets,
    })
}

fn has_numbering(shape: &ParaShape) -> bool {
    shape.head_type != HeadType::None || shape.numbering_id != 0 || shape.para_level != 0
}

fn restore_hwp_mixed_sibling_line(
    core: &mut DocumentCore, target: CellParagraph, index: usize, before: &Paragraph,
) -> Result<(), EditDocumentError> {
    use EditDocumentError::EditFailed;
    use super::table_rows::verify_split_page;
    let address = target.table;
    let section_index = address.anchor.section;
    let actual = body_table(core, address).and_then(|table| table.cells.get(index))
        .filter(|cell| (cell.row, cell.col, cell.row_span, cell.col_span) == (0, 0, 1, 2))
        .and_then(|cell| cell.paragraphs.get(1)).ok_or(EditFailed)?;
    let original_digest = record_digest(before);
    if record_digest(actual) == original_digest {
        return Ok(());
    }
    let mut restored = actual.clone();
    let [line] = restored.line_segs.as_mut_slice() else { return Err(EditFailed); };
    // Batch 64 proved this exact HWP cache transition with full page equality.
    if line.vertical_pos != 1600 {
        return Err(EditFailed);
    }
    line.vertical_pos = before.line_segs[0].vertical_pos;
    if record_digest(&restored) != original_digest {
        return Err(EditFailed);
    }

    let mut model = core.document().clone();
    let section = &mut model.sections[section_index];
    section.raw_stream = None;
    let Control::Table(table) = &mut section.paragraphs[address.anchor.paragraph].controls[address.control]
        else { return Err(EditFailed); };
    table.cells[index].paragraphs[1] = restored;
    let expected = section_model_digest(section);
    let neighbors = other_section_state(&model, section_index);
    let resources = document_resource_state(&model);
    let verify = |core: &DocumentCore| {
        let document = core.document();
        if core.page_count() != 1
            || body_table(core, address).and_then(|table| table.cells.get(index))
                .and_then(|cell| cell.paragraphs.get(1))
                .is_none_or(|sibling| record_digest(sibling) != original_digest)
            || document.sections.get(section_index).is_none_or(|section| section_model_digest(section) != expected)
            || other_section_state(document, section_index) != neighbors
            || document_resource_state(document) != resources
        {
            return Err(EditFailed);
        }
        Ok(())
    };
    // Stage the repair independently so we can compare against the live edited page.
    let mut staged = EngineDocument::create(crate::NewDocument::default()).map_err(|_| EditFailed)?;
    staged.core.set_document(model.clone());
    verify(&staged.core)?;
    verify_split_page(core, &staged)?;
    let encoded = staged.core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| EditFailed)?;
    if !encoded.content_loss().is_empty() {
        return Err(EditFailed);
    }
    let reopened = EngineDocument::open(&encoded.into_bytes()).map_err(|_| EditFailed)?;
    verify(&reopened.core)?;
    verify_split_page(core, &reopened)?;
    core.set_document(model);
    verify(core)?;
    verify_split_page(core, &reopened)
}

fn sibling_evidence(
    core: &DocumentCore, target: CellParagraph, index: usize, page: u32,
) -> Result<Vec<SiblingEvidence>, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    let address = target.table;
    let table = body_table(core, address).ok_or(EditFailed)?;
    let cell = table.cells.get(index).ok_or(EditFailed)?;
    let document = core.document();
    let shapes: Vec<_> = cell.paragraphs.iter().map(|paragraph| {
        document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id)).ok_or(UnsupportedContent)
    }).collect::<Result<_, _>>()?;
    if !cell.paragraphs.iter().zip(&shapes).any(|(paragraph, shape)| {
        paragraph.text.contains('\t') || has_numbering(shape) || paragraph.numbering_restart.is_some()
            || !paragraph.field_ranges.is_empty()
    }) {
        return Ok(Vec::new());
    }
    let tree = core.build_page_render_tree(page).map_err(|_| EditFailed)?;
    let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
    let mut root = None;
    super::table_rows::inspect_table_layout(&tree.root, address, super::page_rect(tree.root.bbox),
        table.row_count, table.col_count, &coordinates, &mut root).map_err(|_| UnsupportedContent)?;
    let cell_node = root.ok_or(UnsupportedContent)?.children.iter().find(|node| {
        matches!(&node.node_type, RenderNodeType::TableCell(cell) if cell.row == target.row && cell.col == target.column)
    }).ok_or(UnsupportedContent)?;
    let bounds = super::page_rect(cell_node.bbox);
    let mut evidence = Vec::new();
    let mut numbered = false;
    let mut field_seen = false;
    for (paragraph_index, (paragraph, shape)) in cell.paragraphs.iter().zip(shapes).enumerate() {
        if paragraph_index == target.paragraph {
            continue;
        }
        if paragraph.numbering_restart.is_some() {
            return Err(UnsupportedContent);
        }
        let kind = if !paragraph.field_ranges.is_empty() {
            if field_seen || has_numbering(shape) {
                return Err(UnsupportedContent);
            }
            field_seen = true;
            let owner = CellParagraph { paragraph: paragraph_index, ..target };
            let field = field_sibling(owner, paragraph).ok_or(UnsupportedContent)?;
            let mut runs = Vec::new();
            owned_text_runs(cell_node, address, index, paragraph_index, &mut runs);
            if runs.iter().map(|run| run.text.as_str()).collect::<String>() != paragraph.text {
                return Err(UnsupportedContent);
            }
            SiblingKind::Field { control: record_digest(&paragraph.controls[field.address.control]),
                end_field_id: paragraph.field_ranges[0].end_field_id,
                font: paragraph.char_shapes[0].char_shape_id, range: field.bytes, runs }
        } else if has_numbering(shape) {
            if numbered || paragraph.text.contains('\t') || !paragraph.tab_extended.is_empty() {
                return Err(UnsupportedContent);
            }
            numbered = true;
            let id = shape.numbering_id;
            let definition = id.checked_sub(1)
                .and_then(|index| document.doc_info.numberings.get(usize::from(index))).ok_or(UnsupportedContent)?;
            if shape.head_type != HeadType::Number || shape.para_level != 0
                || !super::paragraph_alignment::is_basic_numbering(definition) || definition.level_formats[0] != "^1."
            {
                return Err(UnsupportedContent);
            }
            let NumberingMarker::Text(marker, _) = &paragraph.numbering_marker else { return Err(UnsupportedContent); };
            let mut runs = Vec::new();
            number_marker_runs(cell_node, address, index, paragraph_index, marker, &mut runs);
            let [(marker_bounds, baseline)] = runs.as_slice() else { return Err(UnsupportedContent); };
            let mut definition = definition.clone();
            definition.raw_data = None;
            definition.raw_para_heads = None;
            definition.raw_para_heads_namespaces = None;
            SiblingKind::Number { id, level: shape.para_level, definition: record_digest(&definition),
                marker: marker.clone(), bounds: *marker_bounds, baseline: *baseline }
        } else if paragraph.text.contains('\t') {
            let definition = document.doc_info.tab_defs.get(usize::from(shape.tab_def_id)).ok_or(UnsupportedContent)?;
            if paragraph.tab_extended.len() != paragraph.text.matches('\t').count()
                || definition.tabs.iter().any(|tab| tab.tab_type != 0)
            {
                return Err(UnsupportedContent);
            }
            SiblingKind::Tab(paragraph.tab_extended.clone(), definition.clone())
        } else {
            continue;
        };
        let count = paragraph.text.chars().count();
        if count > 512 || paragraph.text.chars().any(|ch| ch != '\t' && ch.is_control())
        {
            return Err(UnsupportedContent);
        }
        let carets = (0..=count).map(|offset| {
            let encoded = core.get_cursor_rect_in_cell_native(
                address.anchor.section, address.anchor.paragraph, address.control, index, paragraph_index, offset,
            ).map_err(|_| UnsupportedContent)?;
            parse_cell_caret(&encoded)
                .filter(|caret| caret.page_index == page && caret_in_region(*caret, bounds))
                .ok_or(UnsupportedContent)
        }).collect::<Result<_, _>>()?;
        evidence.push(SiblingEvidence {
            paragraph: paragraph_index, text: paragraph.text.clone(), kind, carets,
        });
    }
    if field_seen && evidence.len() != 1 {
        return Err(UnsupportedContent);
    }
    Ok(evidence)
}

fn owned_text_runs(
    node: &RenderNode, address: TableAddress, cell: usize, paragraph: usize,
    runs: &mut Vec<FieldRun>,
) {
    if !node.visible || node.editor_only {
        return;
    }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if run.char_start.is_some() && !run.text.is_empty()
            && run.section_index == Some(address.anchor.section)
            && run.cell_context.as_ref().is_some_and(|context| {
                context.parent_para_index == address.anchor.paragraph
                    && matches!(context.path.as_slice(), [owner]
                        if (owner.control_index, owner.cell_index, owner.cell_para_index)
                            == (address.control, cell, paragraph))
            })
        {
            runs.push(FieldRun {
                text: run.display_or_text().to_owned(), bounds: super::page_rect(node.bbox),
                baseline: run.baseline, font_family: run.style.font_family.clone(), font_size: run.style.font_size,
            });
        }
    }
    for child in &node.children {
        owned_text_runs(child, address, cell, paragraph, runs);
    }
}

fn number_marker_runs(
    node: &RenderNode, address: TableAddress, cell: usize, paragraph: usize,
    marker: &str, runs: &mut Vec<(crate::Rect, f64)>,
) {
    if !node.visible || node.editor_only {
        return;
    }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if run.char_start.is_none() && run.display_or_text() == marker
            && run.section_index == Some(address.anchor.section)
            && run.cell_context.as_ref().is_some_and(|context| {
                context.parent_para_index == address.anchor.paragraph
                    && matches!(context.path.as_slice(), [owner]
                        if (owner.control_index, owner.cell_index, owner.cell_para_index)
                            == (address.control, cell, paragraph))
            })
        {
            runs.push((super::page_rect(node.bbox), run.baseline));
        }
    }
    for child in &node.children {
        number_marker_runs(child, address, cell, paragraph, marker, runs);
    }
}

fn preserves_split_axis(
    table: &Table, sizes: &[u32], start: u16, original: u32,
    axis: impl Fn(&::rhwp::model::table::Cell) -> (u16, u16, u32),
) -> bool {
    if sizes.iter().copied().map(u64::from).sum::<u64>() != u64::from(original) {
        return false;
    }
    if sizes.len() == 1 {
        return true;
    }
    // Equal-division fallback can produce the right total and wrong individual
    // lengths. Every subdivided slot needs an independent, consistent witness.
    sizes.iter().enumerate().all(|(offset, &size)| {
        let slot = start + offset as u16;
        let mut witnesses = table.cells.iter().map(&axis)
            .filter(|&(index, span, _)| index == slot && span == 1)
            .map(|(_, _, length)| length);
        size > 0 && witnesses.next() == Some(size) && witnesses.all(|length| length == size)
    })
}

fn valid_merged_paragraph_text(text: &str) -> bool {
    text.chars().count() <= 4000 && !text.chars().any(char::is_control)
}

pub(super) fn clear_reflow_state(table: &mut Table, (row, col): (u16, u16), (last_row, last_col): (u16, u16)) {
    // Resized and new cells can regenerate line placement. Their text and formatting must still match.
    for cell in &mut table.cells {
        if (row..=last_row).contains(&cell.row) && (col..=last_col).contains(&cell.col) {
            for paragraph in &mut cell.paragraphs {
                paragraph.line_segs.clear();
                paragraph.layout_space_metrics.clear();
                paragraph.cell_vpos_reset = None;
            }
        }
    }
}

fn complete_grid(core: &DocumentCore, address: TableAddress, table: &Table) -> Result<bool, EditDocumentError> {
    Ok(grid_page(core, address, table)?.is_some())
}

/// A primary cell that covers more than one row: a vertical or a rectangular merge.
/// Any of its paragraphs is addressable. The edit itself keeps the length and proves the page frame.
fn vertical_primary_shape(table: &Table, target: CellParagraph) -> bool {
    table.cell_index_at(target.row, target.column).and_then(|index| table.cells.get(index))
        .is_some_and(|owner| (owner.row, owner.col) == (target.row, target.column)
            && owner.row_span > 1 && owner.col_span >= 1 && target.paragraph < owner.paragraphs.len())
}


fn grid_page(core: &DocumentCore, address: TableAddress, table: &Table) -> Result<Option<u32>, EditDocumentError> {
    let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
    complete_grid_page(core, address, table.row_count, table.col_count, &coordinates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellParagraph, CellTextRange, DocumentFormat, NewDocument, PageLength, TextPosition};
    use ::rhwp::model::control::Control;

    #[test]
    fn n004_vertical_primary_hwpx_replaces_one_equal_length_paragraph() {
        let format = DocumentFormat::Hwpx;
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.create_table_native(0, 0, 0, 2, 2).unwrap();
        let table = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        seed.core.insert_text_in_cell_native(0, 0, table.control, 0, 0, 0, "앞 셀").unwrap();
        seed.core.insert_text_in_cell_native(0, 0, table.control, 3, 0, 0, "이웃").unwrap();
        seed.core.merge_table_cells_native(0, 0, table.control, 0, 0, 1, 0).unwrap();
        let bytes = seed.encode(format).unwrap();
        let mut document = EngineDocument::open(&bytes).unwrap();
        let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let covered = CellParagraph { row: 1, ..target };
        let neighbor = CellParagraph { row: 1, column: 1, ..target };
        let original = document.encode(format).unwrap();
        let undo = document.core.save_snapshot_native();
        // A change that wraps and grows the merged rows is refused; so is a covered address.
        let wrapping = "가나다라마바사아자차카타파하".repeat(8);
        for (cell, replacement) in [(target, wrapping.as_str()), (covered, "뒤 셀")] {
            assert!(document.replace_merged_primary_paragraph(cell, "앞 셀", replacement).is_err());
            assert_eq!(document.encode(format).unwrap(), original);
        }
        let shapes = document.merged_primary_paragraph_shape_ids(target).unwrap();
        document.replace_merged_primary_paragraph(target, "앞 셀", "앞 칸").unwrap();
        let edited = document.encode(format).unwrap();
        let reopened = EngineDocument::open(&edited).unwrap();
        assert_eq!(reopened.merged_primary_paragraph(target), Ok("앞 칸"));
        assert_eq!(reopened.merged_primary_paragraph_shape_ids(target), Ok(shapes));
        assert_eq!(reopened.cell_paragraph_text(neighbor), Ok("이웃"));
        document.core.restore_snapshot_native(undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
    }

    #[test]
    fn n004_public_hwp_mixed_sibling_repair_round_trips_and_restores_checkpoints() {
        let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
        seed.core.create_table_native(0, 0, 0, 2, 2).unwrap();
        let table = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        for (index, text) in [(0, "앞 셀"), (1, "뒤 셀"), (2, "이웃")] {
            seed.core.insert_text_in_cell_native(0, 0, table.control, index, 0, 0, text).unwrap();
        }
        seed.core.merge_table_cells_native(0, 0, table.control, 0, 0, 0, 1).unwrap();
        seed.core.apply_char_format_in_cell_native(0, 0, table.control, 0, 1, 2, 3,
            r#"{"bold":true}"#).unwrap();
        let format = DocumentFormat::Hwp;
        let original = seed.encode(format).unwrap();
        let mut document = crate::open_document(&original).unwrap();
        let target = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let sibling_digest = |doc: &crate::Document| {
            let model = body_table(&doc.inner.core, table).unwrap();
            let cell = &model.cells[model.cell_index_at(0, 0).unwrap()];
            assert_eq!((cell.row_span, cell.col_span), (1, 2));
            assert_eq!(cell.paragraphs[1].line_segs[0].vertical_pos, 0);
            record_digest(&cell.paragraphs[1])
        };
        let sibling = sibling_digest(&document);
        let before = document.encode(format).unwrap();
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.replace_merged_primary_paragraph(target, "틀림", "앞 칸"),
            Err(EditDocumentError::InvalidRange));
        assert_eq!(document.encode(format).unwrap(), before);
        document.replace_merged_primary_paragraph(target, "앞 셀", "앞 칸").unwrap();
        let edited = document.encode(format).unwrap();
        let redo = document.checkpoint().unwrap();
        let reopened = crate::open_document(&edited).unwrap();
        for doc in [&document, &reopened] {
            assert_eq!(sibling_digest(doc), sibling);
            assert_eq!(doc.merged_primary_paragraph(target), Ok("앞 칸"));
            assert_eq!(doc.inner.cell_paragraph_text(CellParagraph { row: 1, ..target }), Ok("이웃"));
            assert_eq!(doc.layout(crate::PageRange(0..1)).unwrap(),
                document.layout(crate::PageRange(0..1)).unwrap());
        }
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), before);
        document.restore_checkpoint(&redo).unwrap();
        assert_eq!(document.encode(format).unwrap(), edited);
        assert_eq!(sibling_digest(&document), sibling);
    }

    #[test]
    fn n004_keeps_both_fields_and_boundaries_in_both_formats() {
        let fixture = |different| if different {
            include_bytes!("../../../../apps/editor-native/tests/fixtures/n004-between-fields-different.hwpx").as_slice()
        } else {
            include_bytes!("../../../../apps/editor-native/tests/fixtures/n004-between-fields-same.hwpx").as_slice()
        };
        for different in [false, true] {
            let seed = crate::open_document(fixture(different)).unwrap();
            let address = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
            let target = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let mut doc = crate::open_document(&seed.encode(format).unwrap()).unwrap();
                let original = doc.encode(format).unwrap();
                let range = doc.find_merged_primary_field_tail(target, "다가").unwrap();
                for phrase in ["나다가", "다가😀", "기존", "나다"] {
                    assert!(doc.find_merged_primary_field_tail(target, phrase).is_err(), "{phrase}");
                }
                let outside = CellParagraph { row: 1, ..target };
                assert!(doc.find_merged_primary_field_tail(outside, "다가").is_err());
                for replacement in ["한", "😀가"] {
                    assert!(doc.replace_merged_primary_field_tail(target, range.clone(), "다가", replacement).is_err());
                }
                assert_eq!(doc.encode(format).unwrap(), original);
                let checkpoint = doc.inner.checkpoint().unwrap();
                doc.replace_merged_primary_field_tail(target, range.clone(), "다가", "마바")
                    .unwrap_or_else(|error| panic!("{format:?}/{different}: {error:?}"));
                let reopened = crate::open_document(&doc.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.merged_primary_field_tail(target, range.clone()), Ok("마바"));
                doc.inner.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(doc.encode(format).unwrap(), original);
            }
        }
    }

    #[test]
    fn n004_replaces_only_equal_length_plain_field_tail() {
        let seed = crate::open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/n004-merged-sibling-field.hwpx")).unwrap();
        let address = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        let target = CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
        let end = "가😀기존나다".len();
        let tail = "가😀기존나".len()..end;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let original = doc.encode(format).unwrap();
            assert!(doc.merged_primary_field_tail(target, "가😀".len()..end).is_err());
            assert!(doc.merged_primary_field_tail(target, "가😀기존".len()..end).is_err());
            assert_eq!(doc.merged_primary_field_tail(target, tail.clone()), Ok("다"));
            for changes in ["", "두자", "😀"] {
                assert_eq!(doc.replace_merged_primary_field_tail(target, tail.clone(), "다", changes),
                    Err(EditDocumentError::InvalidRange));
                assert_eq!(doc.encode(format).unwrap(), original);
            }
            let checkpoint = doc.inner.checkpoint().unwrap();
            doc.replace_merged_primary_field_tail(target, tail.clone(), "다", "마")
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let saved = crate::open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(saved.merged_primary_field_tail(target, tail.clone()), Ok("마"));
            doc.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn n004_preserves_read_only_field_sibling_in_both_formats() {
        let source = crate::open_document(include_bytes!(
            "../../../../apps/editor-native/tests/fixtures/win32-input-field.hwpx"
        )).unwrap();
        let mut field = source.inner.core.document().sections[0].paragraphs[0].clone();
        let anchor_units = field.char_offsets[0];
        for offset in &mut field.char_offsets {
            *offset -= anchor_units;
        }
        field.char_count -= anchor_units;
        field.controls.retain(|control| matches!(control, Control::Field(_)));
        field.ctrl_data_records.clear();
        field.field_ranges[0].control_idx = 0;
        let mut seed = crate::open_document(include_bytes!(
            "../../../../apps/editor-native/tests/fixtures/a048-exact-split.hwpx"
        )).unwrap();
        let address = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        seed.merge_table_cells(address, (0, 0), (0, 1)).unwrap();
        let mut model = seed.inner.core.document().clone();
        let Control::Table(table) = &mut model.sections[0].paragraphs[0].controls[address.control] else {
            panic!("expected table");
        };
        table.cells[0].paragraphs[0] = field;
        seed.inner.core.set_document(model);
        let plain = CellParagraph { table: address, row: 0, column: 0, paragraph: 1 };
        let field = CellParagraph { paragraph: 0, ..plain };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            let before = sibling_evidence(&document.inner.core, plain, 0, 0)
                .unwrap_or_else(|error| panic!("{format:?} field evidence: {error:?}"));
            let paragraph = &body_table(&document.inner.core, address).unwrap().cells[0].paragraphs[0];
            let protected = field_sibling(field, paragraph).unwrap();
            assert_eq!((protected.address.field_id, protected.value), (1, "기존"));
            assert_eq!(document.replace_merged_primary_paragraph(field, "가😀기존나다", "X"), Err(EditDocumentError::UnsupportedContent));
            let checkpoint = document.inner.checkpoint().unwrap();
            document.replace_merged_primary_paragraph(plain, "상단", "변경")
                .unwrap_or_else(|error| panic!("{format:?} field sibling edit: {error:?}"));
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.merged_primary_paragraph(plain), Ok("변경"));
            assert!(sibling_evidence(&reopened.inner.core, plain, 0, 0).unwrap() == before);
            document.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn n004_preserves_read_only_tab_sibling_in_both_formats() {
        let fixture = include_bytes!("../../../../apps/editor-native/tests/fixtures/a048-exact-split.hwpx");
        let mut seed = crate::open_document(fixture).unwrap();
        let address = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        seed.merge_table_cells(address, (0, 0), (0, 1)).unwrap();
        let mut model = seed.inner.core.document().clone();
        let defs = &mut model.doc_info.tab_defs;
        let tab_id = defs.len() as u16;
        defs.push(::rhwp::model::style::TabDef {
            tabs: vec![::rhwp::model::style::TabItem { position: 7200, tab_type: 0, fill_type: 0 }],
            ..Default::default()
        });
        let Control::Table(table) = &mut model.sections[0].paragraphs[0].controls[address.control] else {
            panic!("expected table");
        };
        let tab = &mut table.cells[0].paragraphs[0];
        tab.delete_text_at(0, tab.text.chars().count());
        tab.insert_text_at(0, "A\tB");
        tab.tab_extended = vec![[0; 7]];
        let shapes = &mut model.doc_info.para_shapes;
        let mut shape = shapes[usize::from(tab.para_shape_id)].clone();
        shape.tab_def_id = tab_id;
        shape.raw_data = None;
        tab.para_shape_id = shapes.len() as u16;
        shapes.push(shape);
        seed.inner.core.set_document(model);
        let plain = CellParagraph { table: address, row: 0, column: 0, paragraph: 1 };
        let tab = CellParagraph { paragraph: 0, ..plain };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            let before = sibling_evidence(&document.inner.core, plain, 0, 0).unwrap();
            assert_eq!(before[0].text, "A\tB");
            assert!(matches!(&before[0].kind, SiblingKind::Tab(_, def) if def.tabs[0].position == 7200));
            assert_eq!(before[0].carets.len(), 4);
            assert_eq!(document.replace_merged_primary_paragraph(tab, "A\tB", "X"), Err(EditDocumentError::UnsupportedContent));
            let checkpoint = document.inner.checkpoint().unwrap();
            document.replace_merged_primary_paragraph(plain, "상단", "변경")
                .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.merged_primary_paragraph(plain), Ok("변경"));
            assert!(sibling_evidence(&reopened.inner.core, plain, 0, 0).unwrap() == before);
            document.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn n004_preserves_read_only_number_sibling_in_both_formats() {
        use ::rhwp::model::style::{Numbering, NumberingHead, ParaShapeMods};
        let mut seed = crate::open_document(include_bytes!(
            "../../../../apps/editor-native/tests/fixtures/a048-exact-split.hwpx"
        )).unwrap();
        let address = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        seed.merge_table_cells(address, (0, 0), (0, 1)).unwrap();
        let mut model = seed.inner.core.document().clone();
        model.doc_info.numberings.push(Numbering {
            heads: [NumberingHead { attr: 8, text_distance: 50, ..Default::default() }; 7],
            level_formats: super::super::paragraph_alignment::basic_numbering_formats(crate::BasicNumberingPattern::Decimal),
            start_number: 1,
            level_start_numbers: [1; 7],
            ..Default::default()
        });
        let id = model.doc_info.numberings.len() as u16;
        let Control::Table(table) = &mut model.sections[0].paragraphs[0].controls[address.control] else {
            panic!("expected table");
        };
        let numbered = &mut table.cells[0].paragraphs[0];
        let shapes = &mut model.doc_info.para_shapes;
        let shape = ParaShapeMods { head_type: Some(HeadType::Number), numbering_id: Some(id),
            para_level: Some(0), ..Default::default() }.apply_to(&shapes[usize::from(numbered.para_shape_id)]);
        numbered.para_shape_id = shapes.len() as u16;
        shapes.push(shape);
        seed.inner.core.set_document(model);
        let plain = CellParagraph { table: address, row: 0, column: 0, paragraph: 1 };
        let numbered = CellParagraph { paragraph: 0, ..plain };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            let before = sibling_evidence(&document.inner.core, plain, 0, 0)
                .unwrap_or_else(|error| panic!("{format:?} evidence: {error:?}"));
            assert!(matches!(&before[0].kind, SiblingKind::Number { marker, id: actual, level: 0, .. }
                if marker == "1." && *actual == id));
            assert_eq!(before[0].carets.len(), 3);
            assert_eq!(document.replace_merged_primary_paragraph(numbered, "앞🙂", "X"), Err(EditDocumentError::UnsupportedContent));
            let checkpoint = document.inner.checkpoint().unwrap();
            document.replace_merged_primary_paragraph(plain, "상단", "변경")
                .unwrap_or_else(|error| panic!("{format:?} edit: {error:?}"));
            let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.merged_primary_paragraph(plain), Ok("변경"));
            assert!(sibling_evidence(&reopened.inner.core, plain, 0, 0).unwrap() == before);
            document.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn n003_split_preserves_unequal_witnesses_after_hwpx_reopen() {
        for vertical in [false, true] {
            let mut document = if vertical {
                crate::open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/g098-vertical-row.hwpx")).unwrap()
            } else {
                crate::open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/a048-exact-split.hwpx")).unwrap()
            };
            let address = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
            if !vertical {
                let (_, height) = document.table_cell_size(address, (0, 0)).unwrap();
                document.set_table_cell_size(address, (0, 0), (PageLength(16000), height)).unwrap();
                document.merge_table_cells(address, (0, 0), (0, 1)).unwrap();
            }
            let format = DocumentFormat::Hwpx;
            let original = document.encode(format).unwrap();
            let mut document = crate::open_document(&original).unwrap();
            let checkpoint = document.inner.checkpoint().unwrap();
            let before = body_table(&document.inner.core, address).unwrap();
            let text: Vec<_> = before.cells[0].paragraphs.iter().map(|p| p.text.clone()).collect();
            let styles: Vec<_> = before.cells[0].paragraphs.iter()
                .map(|p| (p.style_id, p.para_shape_id, p.char_shapes[0].char_shape_id)).collect();
            let expected = if vertical {
                before.get_raw_row_heights()
            } else {
                before.get_column_widths()
            };
            assert_ne!(expected[0], expected[1]);
            document.split_table_cell(address, (0, 0)).unwrap();
            let saved = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let after = body_table(&saved.inner.core, address).unwrap();
            assert_eq!(after.cells.len(), 4);
            assert_eq!(if vertical { after.get_raw_row_heights() } else { after.get_column_widths() }, expected);
            assert_eq!(after.cells[0].paragraphs.iter().map(|p| p.text.clone()).collect::<Vec<_>>(), text);
            assert_eq!(after.cells[0].paragraphs.iter()
                .map(|p| (p.style_id, p.para_shape_id, p.char_shapes[0].char_shape_id)).collect::<Vec<_>>(), styles);
            let blank = &after.cells[if vertical { 2 } else { 1 }].paragraphs[0];
            assert!(blank.text.is_empty());
            assert_eq!((blank.style_id, blank.para_shape_id, blank.char_shapes[0].char_shape_id), styles[0]);
            assert_eq!(saved.layout(crate::PageRange(0..1)).unwrap().total_pages, 1);
            document.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn a005_rectangle_preserves_four_source_paragraphs_in_both_formats() {
        let mut fixture = crate::new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = fixture.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 },
            2, 2, PageLength(24000)).unwrap().table;
        let entries = ["좌상🙂", "우상", "좌하", "우하🧩"];
        for (index, text) in entries.into_iter().enumerate() {
            let cell = CellParagraph { table, row: (index / 2) as u16, column: (index % 2) as u16, paragraph: 0 };
            fixture.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, text).unwrap();
        }
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp] {
            let mut document = crate::open_document(&fixture.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            let checkpoint = document.inner.checkpoint().unwrap();
            let model = body_table(&document.inner.core, table).unwrap();
            let source = (model.common.width, model.common.height);
            for (from, to) in [((0, 0), (2, 1)), ((1, 1), (0, 0)), ((0, 0), (0, 0))] {
                assert!(!document.inner.can_edit_table_span(table, from, Some(to)));
                assert_eq!(document.inner.edit_table_span(table, from, Some(to)), Err(TableStructureError::UnsupportedContent));
                assert_eq!(document.encode(format).unwrap(), original);
            }
            assert!(document.inner.can_edit_table_span(table, (0, 0), Some((1, 1))));
            document.inner.edit_table_span(table, (0, 0), Some((1, 1))).unwrap();
            let merged = document.encode(format).unwrap();
            let reopened = crate::open_document(&merged).unwrap();
            let model = body_table(&reopened.inner.core, table).unwrap();
            assert_eq!((model.row_count, model.col_count), (2, 2));
            assert_eq!((model.common.width, model.common.height), source);
            let [owner] = model.cells.as_slice() else { panic!("expected one representative owner") };
            assert_eq!((owner.row, owner.col, owner.row_span, owner.col_span), (0, 0, 2, 2));
            assert_eq!(owner.paragraphs.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), entries);
            assert!(!document.inner.can_edit_table_span(table, (0, 0), Some((1, 1))));
            assert_eq!(document.inner.edit_table_span(table, (0, 0), Some((1, 1))), Err(TableStructureError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), merged);
            document.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn rectangle_merge_rolls_back_same_length_text_corruption_in_another_table() {
        let mut fixture = crate::new_document(NewDocument::default()).unwrap();
        let at = |paragraph| TextPosition { paragraph: BodyParagraph { section: 0, paragraph }, byte: 0 };
        fixture.paste_body(at(0), at(0), &["", "between", ""]).unwrap();
        let target = fixture.insert_table_with_width(at(0), 3, 3, PageLength(27000)).unwrap().table;
        let separator = (1..=3).find(|&index| fixture.paragraph_text(at(index).paragraph) == Ok("between")).unwrap();
        let neighbor = fixture.insert_table_with_width(at(separator + 1), 1, 1, PageLength(18000)).unwrap().table;
        let cell = |table| CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        for (table, text) in [(target, "AA"), (neighbor, "XY")] {
            fixture.replace_cell_text(CellTextRange { paragraph: cell(table), bytes: 0..0 }, text).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = crate::open_document(&fixture.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let start = (0, 0);
            let end = Some((1, 1));
            assert!(document.inner.can_edit_table_span(target, start, end));
            let mutation = document.inner.edit_table_span_checked(target, start, end, |core| {
                core.merge_table_cells_native(0, target.anchor.paragraph, target.control, 0, 0, 1, 1)
                    .map_err(|_| EditDocumentError::EditFailed)?;
                let Control::Table(other) = &mut core.document_mut().sections[0]
                    .paragraphs[neighbor.anchor.paragraph].controls[neighbor.control] else { panic!("neighbor table") };
                let text = &mut other.cells[0].paragraphs[0].text;
                assert_eq!(text.as_str(), "XY");
                text.replace_range(.., "XZ");
                Ok(())
            });
            assert_eq!(mutation, Err(TableStructureError::UpdateFailed));
            assert_eq!(document.encode(format).unwrap(), before);
            document.inner.edit_table_span(target, start, end).unwrap();
            assert_eq!(document.inner.cell_paragraph_text(cell(neighbor)), Ok("XY"));
        }
    }
}

#[cfg(test)]
#[path = "table_spans_followup_tests.rs"]
mod followup_tests;
