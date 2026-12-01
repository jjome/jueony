//! N004: proofs for edits of merged primary cells that cover more than one row.
//!
//! - Page frames: every page renders the same before and after the edit, apart from the content of
//!   the target cell, whose text must stay inside each painted fragment of the cell.
//! - Saved-copy contract for non-target records: the same-format reopens before and after the edit
//!   differ only in the target paragraph's text and in the line layout of the target cell.

use super::{CellParagraph, DocumentCore, DocumentFormat, EditDocumentError, EngineDocument, RenderNode, RenderNodeType,
    TableAddress, copy_section_model, document_resource_state, other_section_state, record_digest, section_model_digest,
    take_table};

/// The most pages a spanning-primary edit renders and compares.
pub(super) const MAX_COMPARED_PAGES: u32 = 64;

/// Tolerance in device-independent pixels for a text run inside its cell.
const SLACK: f64 = 0.5;

/// Same-format bytes from the exporter that the readback uses, refusing any reported content loss.
pub(super) fn export_same_format(core: &DocumentCore, format: Option<DocumentFormat>) -> Result<Vec<u8>, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    let output = match format {
        Some(DocumentFormat::Hwp) => core.export_hwp_with_adapter_snapshot_with_report(),
        Some(DocumentFormat::Hwpx) => core.export_hwpx_native_with_report(),
        _ => return Err(UnsupportedContent),
    }.map_err(|_| EditFailed)?;
    if !output.content_loss().is_empty() {
        return Err(EditFailed);
    }
    Ok(output.into_bytes())
}

pub(super) fn reopen(bytes: &[u8]) -> Result<EngineDocument, EditDocumentError> {
    EngineDocument::open(bytes).map_err(|_| EditDocumentError::EditFailed)
}

fn is_body_table(node: &RenderNode, address: TableAddress) -> bool {
    matches!(&node.node_type, RenderNodeType::Table(owner)
        if owner.section_index == Some(address.anchor.section) && owner.para_index == Some(address.anchor.paragraph)
            && owner.control_index == Some(address.control) && owner.cell_context.is_none())
}

/// The first page that paints any fragment of the body table.
pub(super) fn first_table_page(core: &DocumentCore, address: TableAddress) -> Result<u32, EditDocumentError> {
    fn contains(node: &RenderNode, address: TableAddress) -> bool {
        is_body_table(node, address) || node.children.iter().any(|child| contains(child, address))
    }
    if core.page_count() > MAX_COMPARED_PAGES {
        return Err(EditDocumentError::UnsupportedContent);
    }
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        if contains(&tree.root, address) {
            return Ok(page);
        }
    }
    Err(EditDocumentError::UnsupportedContent)
}

fn runs_inside(node: &RenderNode, cell: (f64, f64, f64, f64)) -> bool {
    let (x, y, width, height) = cell;
    let inside = !matches!(node.node_type, RenderNodeType::TextRun(_))
        || (node.bbox.x >= x - SLACK && node.bbox.y >= y - SLACK
            && node.bbox.x + node.bbox.width <= x + width + SLACK
            && node.bbox.y + node.bbox.height <= y + height + SLACK);
    inside && node.children.iter().all(|child| runs_inside(child, cell))
}

/// Digests of every page with the target primary's content left out.
/// Fails when any text of the target cell is painted outside its fragment.
pub(super) fn page_frames(core: &DocumentCore, target: CellParagraph) -> Result<Vec<[u8; 32]>, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    fn clear(node: &mut RenderNode, target: CellParagraph) -> Result<usize, EditDocumentError> {
        let mut cleared = 0;
        if is_body_table(node, target.table) {
            for child in &mut node.children {
                if matches!(&child.node_type, RenderNodeType::TableCell(cell)
                    if (cell.row, cell.col) == (target.row, target.column) && cell.row_span > 1)
                {
                    let bounds = (child.bbox.x, child.bbox.y, child.bbox.width, child.bbox.height);
                    if !runs_inside(child, bounds) {
                        return Err(EditDocumentError::EditFailed);
                    }
                    child.children.clear();
                    cleared += 1;
                }
            }
            return Ok(cleared);
        }
        for child in &mut node.children {
            cleared += clear(child, target)?;
        }
        Ok(cleared)
    }
    let count = core.page_count();
    if count == 0 || count > MAX_COMPARED_PAGES {
        return Err(UnsupportedContent);
    }
    let mut frames = Vec::with_capacity(count as usize);
    let mut cleared = 0;
    for page in 0..count {
        let mut tree = core.build_page_render_tree(page).map_err(|_| EditFailed)?;
        cleared += clear(&mut tree.root, target)?;
        frames.push(record_digest(&tree.root));
    }
    if cleared == 0 {
        return Err(UnsupportedContent);
    }
    Ok(frames)
}

/// Every page renders identically in the live document and its same-format reopen.
pub(super) fn same_pages(live: &DocumentCore, reopened: &DocumentCore) -> Result<bool, EditDocumentError> {
    let count = live.page_count();
    if count != reopened.page_count() || count > MAX_COMPARED_PAGES {
        return Ok(false);
    }
    for page in 0..count {
        let left = live.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let right = reopened.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        if record_digest(&left.root) != record_digest(&right.root) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The saved-copy contract for non-target records.
///
/// `before` and `after` are same-format reopens of the document before and after one edit of the
/// target paragraph. Other sections, resources, the rest of the target section, every other cell and
/// every other paragraph record must be identical. In the target cell only line layout may differ,
/// and in the target paragraph also the text and the records derived from it.
pub(super) fn saved_difference_is_target_only(
    before: &EngineDocument, after: &EngineDocument, target: CellParagraph,
) -> Result<bool, EditDocumentError> {
    // Names the first differing group, so a refused run shows what the save changed.
    fn differs(detail: impl std::fmt::Display) -> Result<bool, EditDocumentError> {
        eprintln!("[rhwp-wrap N004] merged primary saved records: {detail}");
        Ok(false)
    }
    let (old, new) = (before.core.document(), after.core.document());
    let section = target.table.anchor.section;
    if old.sections.len() != new.sections.len() || section >= old.sections.len()
        || other_section_state(old, section) != other_section_state(new, section)
        || document_resource_state(old) != document_resource_state(new)
    {
        return differs("another section or a shared resource");
    }
    let mut old_section = copy_section_model(&old.sections[section]);
    let mut new_section = copy_section_model(&new.sections[section]);
    let (Some(mut old_table), Some(new_table)) =
        (take_table(&mut old_section, target.table), take_table(&mut new_section, target.table)) else {
        return differs("the table is missing");
    };
    if section_model_digest(&old_section) != section_model_digest(&new_section) {
        return differs("the section outside the table");
    }
    if old_table.cells.len() != new_table.cells.len() {
        return differs("the cell count");
    }
    let Some(index) = old_table.cell_index_at(target.row, target.column) else { return differs("the target cell") };
    let (old_cell, new_cell) = (&mut old_table.cells[index], &new_table.cells[index]);
    if old_cell.paragraphs.len() != new_cell.paragraphs.len() || target.paragraph >= old_cell.paragraphs.len() {
        return differs("the target cell's paragraph count");
    }
    for (number, (old_paragraph, new_paragraph)) in old_cell.paragraphs.iter_mut().zip(&new_cell.paragraphs).enumerate() {
        old_paragraph.line_segs.clone_from(&new_paragraph.line_segs);
        // An HWP paragraph header stores three counts (character shapes, range tags, line
        // records) before its instance ID, and a save rewrites them from the paragraph. The line
        // records are layout data here, so their count is too; the instance ID is still compared.
        if old_paragraph.raw_header_extra.len() >= 6 && new_paragraph.raw_header_extra.len() >= 6 {
            old_paragraph.raw_header_extra[..6].copy_from_slice(&new_paragraph.raw_header_extra[..6]);
        }
        old_paragraph.source_line_seg_vertical_pos.clone_from(&new_paragraph.source_line_seg_vertical_pos);
        old_paragraph.layout_space_metrics.clone_from(&new_paragraph.layout_space_metrics);
        old_paragraph.layout_only_fill_lines = new_paragraph.layout_only_fill_lines;
        if number == target.paragraph {
            old_paragraph.text.clone_from(&new_paragraph.text);
            old_paragraph.char_count = new_paragraph.char_count;
            old_paragraph.char_offsets.clone_from(&new_paragraph.char_offsets);
            old_paragraph.range_tags.clone_from(&new_paragraph.range_tags);
            old_paragraph.field_ranges.clone_from(&new_paragraph.field_ranges);
            old_paragraph.has_para_text = new_paragraph.has_para_text;
        }
    }
    if record_digest(&*old_table) == record_digest(&*new_table) {
        return Ok(true);
    }
    for (number, (old_cell, new_cell)) in old_table.cells.iter().zip(&new_table.cells).enumerate() {
        if record_digest(old_cell) == record_digest(new_cell) {
            continue;
        }
        for (paragraph, (left, right)) in old_cell.paragraphs.iter().zip(&new_cell.paragraphs).enumerate() {
            if record_digest(left) == record_digest(right) {
                continue;
            }
            let groups = [
                ("text", record_digest(&left.text) != record_digest(&right.text)),
                ("controls", record_digest(&left.controls) != record_digest(&right.controls)),
                ("field ranges", record_digest(&left.field_ranges) != record_digest(&right.field_ranges)),
                ("character shapes", record_digest(&left.char_shapes) != record_digest(&right.char_shapes)),
                ("line records", record_digest(&left.line_segs) != record_digest(&right.line_segs)),
                ("header extra", left.raw_header_extra != right.raw_header_extra),
            ];
            let named: Vec<&str> = groups.iter().filter(|(_, changed)| *changed).map(|(name, _)| *name).collect();
            return differs(format!("cell {number} ({}, {}) paragraph {paragraph}: {}",
                old_cell.row, old_cell.col, if named.is_empty() { "other paragraph fields".into() } else { named.join(", ") }));
        }
        return differs(format!("cell {number} ({}, {}) outside its paragraphs", old_cell.row, old_cell.col));
    }
    differs("table attributes outside its cells")
}
