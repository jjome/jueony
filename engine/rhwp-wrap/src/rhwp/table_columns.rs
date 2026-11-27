use std::ops::Range;

use ::rhwp::DocumentCore;
use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
use ::rhwp::model::table::{Cell, Table};
use ::rhwp::renderer::render_tree::{NodeId, RenderNode, RenderNodeType};

use super::preservation::{
    Digest, copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild,
};
use super::table_rows::{
    complete_table_fragment, simple_table_anchor, supports_simple_table, take_table,
};
use super::{EngineDocument, body_table, page_rect};
use crate::{
    AppliedTableColumnInsertion, EditDocumentError, Rect, TableAddress, TableColumnInsertionError,
    TableColumnSide,
};

// The pinned CommonObjAttr header stores width as a little-endian DWORD.
const RAW_WIDTH: Range<usize> = 12..16;

impl EngineDocument {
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
    let mut placement = None;
    let mut outside = Vec::new();
    for page in 0..core.page_count() {
        let mut tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let removed = match complete_table_fragment(&tree.root, address, rows, columns) {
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
