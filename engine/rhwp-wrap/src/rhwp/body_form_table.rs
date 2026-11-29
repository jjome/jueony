use ::rhwp::model::{control::Control, paragraph::Paragraph, raw_provenance::section_model_digest};
use ::rhwp::renderer::render_tree::{FieldMarkerType, RenderNode, RenderNodeType};

use super::{
    body_table, page_rect, resolve_cell_paragraph, supports_plain_body_edit, EngineDocument,
    preservation::{character_shapes, copy_section_model, erase_text_for_structure_check, form_resource_state,
        raw_section_can_rebuild, ResourceState},
    table_rows::inspect_table_layout,
};
use crate::{BodyParagraph, CellParagraph, DirectStoryFormParagraph, DocumentSourceLocation, EditDocumentError,
    HeaderFooterAddress, Rect, TableAddress};

const MAX_CELLS: usize = 200;
const UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;

/// One located paragraph in a fully inventoried body and table form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormSourceParagraph {
    pub location: DocumentSourceLocation,
    pub text: String,
    pub character_shapes: Vec<u32>,
    pub column_span: u16,
    pub two_paragraph_cell: bool,
}

pub struct FlatTableForm {
    pub paragraphs: Vec<FormSourceParagraph>,
    /// Stored direct story paragraphs and their read-only body hosts.
    pub story_paragraphs: Vec<DirectStoryFormParagraph>,
    table: TableAddress,
    dimensions: (u16, u16),
    page: u32,
    page_count: u32,
    cell_geometry: Vec<FormCellGeometry>,
    story_bands: Vec<(HeaderFooterAddress, Vec<u32>)>,
    structure: [u8; 32],
    resources: ResourceState,
}

#[derive(PartialEq)]
struct FormCellGeometry {
    start: (u16, u16),
    span: (u16, u16),
    bounds: Rect,
}

impl FlatTableForm {
    /// Check the same table, physical page, cell rectangles and story owners after editing.
    pub fn same_grid(&self, other: &Self) -> bool {
        self.table == other.table && self.dimensions == other.dimensions && self.page == other.page && self.page_count == other.page_count
            && self.cell_geometry == other.cell_geometry && self.story_bands == other.story_bands
    }

    /// Compare all non-text section metadata and resources in the staged document.
    pub fn preserves_structure(&self, other: &Self) -> bool {
        self.same_grid(other) && self.structure == other.structure && self.resources == other.resources
    }
}

impl EngineDocument {
    pub(crate) fn flat_table_form(&self) -> Result<FlatTableForm, EditDocumentError> {
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return Err(UNSUPPORTED) };
        if document.provenance.hwp3_lineage || section.section_def.text_direction != 0
            || !section.section_def.master_pages.is_empty() || !section.section_def.extra_child_records.is_empty()
        {
            return Err(UNSUPPORTED);
        }
        let table = self.body_form_source_table(MAX_CELLS).ok_or(UNSUPPORTED)?;
        let address = table.address;
        let table_model = body_table(&self.core, address).ok_or(UNSUPPORTED)?;
        let mut spans = table.cells.iter().filter(|cell| cell.span != (1, 1));
        let merged = if let Some(cell) = spans.next() {
            if table.dimensions != (2, 2) || cell.span != (1, 2) || spans.next().is_some()
                || table.cells.iter().any(|cell| cell.paragraphs.len() != 1)
            {
                return Err(UNSUPPORTED);
            }
            let target = CellParagraph { table: address, row: cell.start.0, column: cell.start.1, paragraph: 0 };
            let (_, index, paragraph, page) = self.merged_primary_source(target)?;
            Some((target, index, paragraph, page))
        } else {
            None
        };
        let page = match merged {
            Some((_, _, _, page)) => page,
            None => self.flat_fill_grid_page(address)?,
        };
        let coordinates: Vec<_> = table.cells.iter().map(|cell| cell.start).collect();
        let tree = self.core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let mut fragment = None;
        inspect_table_layout(&tree.root, address, page_rect(tree.root.bbox), table.dimensions.0, table.dimensions.1,
            &coordinates, &mut fragment).map_err(|_| UNSUPPORTED)?;
        let fragment = fragment.ok_or(UNSUPPORTED)?;
        let mut rendered_cells = fragment.children.iter().filter_map(|node| match &node.node_type {
            RenderNodeType::TableCell(cell) => Some((node, cell)),
            _ => None,
        });
        let origin = page_rect(fragment.bbox);
        let mut geometry = Vec::with_capacity(table.cells.len());
        let mut paragraphs = Vec::new();
        let mut story_paragraphs = Vec::new();
        let mut model = copy_section_model(section);
        if !raw_section_can_rebuild(section, &model) { return Err(UNSUPPORTED); }

        for (index, original) in section.paragraphs.iter().enumerate() {
            let body = BodyParagraph { section: 0, paragraph: index };
            if body != address.anchor {
                if supports_plain_body_edit(original) {
                    paragraphs.push(read_paragraph(DocumentSourceLocation::Body(body), original, 1, false)?);
                    erase_text_for_structure_check(&mut model.paragraphs[index]);
                } else {
                    story_paragraphs.push(DirectStoryFormParagraph::body(body, original)?);
                }
                continue;
            }
            let Some(Control::Table(table_copy)) = model.paragraphs[index].controls.get_mut(address.control) else {
                return Err(UNSUPPORTED);
            };
            for cell in &table.cells {
                let two_paragraph_cell = cell.paragraphs.len() == 2;
                if two_paragraph_cell && cell.paragraphs.iter().any(|text| text.trim().is_empty()) { return Err(UNSUPPORTED); }
                let target = CellParagraph { table: address, row: cell.start.0, column: cell.start.1, paragraph: 0 };
                let (cell_index, primary_paragraph) = if let Some((primary, index, paragraph, _)) = merged.filter(|_| cell.span == (1, 2)) {
                    if target != primary { return Err(UNSUPPORTED); }
                    (index, paragraph)
                } else {
                    let resolved = resolve_cell_paragraph(&self.core, target)?;
                    (resolved.index, resolved.paragraph)
                };
                let (rendered, rendered_cell) = rendered_cells.next().ok_or(UNSUPPORTED)?;
                if (rendered_cell.row_span, rendered_cell.col_span) != cell.span
                    || ((merged.is_some() || two_paragraph_cell) && rendered_cell.model_cell_index != u32::try_from(cell_index).ok())
                    || table_model.cell_index_at(target.row, target.column) != Some(cell_index)
                    || !cell_text_is_fully_rendered(rendered, target, cell_index, &cell.paragraphs)
                {
                    return Err(UNSUPPORTED);
                }
                let mut rect = page_rect(rendered.bbox);
                rect.x -= origin.x;
                rect.y -= origin.y;
                geometry.push(FormCellGeometry { start: cell.start, span: cell.span, bounds: rect });
                for paragraph in 0..cell.paragraphs.len() {
                    let target = CellParagraph { paragraph, ..target };
                    let source = if paragraph == 0 { primary_paragraph } else { resolve_cell_paragraph(&self.core, target)?.paragraph };
                    paragraphs.push(read_paragraph(DocumentSourceLocation::Cell(target), source, cell.span.1, two_paragraph_cell)?);
                    erase_text_for_structure_check(&mut table_copy.cells[cell_index].paragraphs[paragraph]);
                }
            }
        }
        if rendered_cells.next().is_some() || geometry.len() != table.cells.len() { return Err(UNSUPPORTED); }
        let story_bands = self.append_direct_form_stories(section, &mut model, &mut story_paragraphs)?;

        Ok(FlatTableForm {
            paragraphs, story_paragraphs, table: address, dimensions: table.dimensions, page, page_count: self.core.page_count(),
            cell_geometry: geometry, story_bands,
            structure: section_model_digest(&model), resources: form_resource_state(document),
        })
    }
}

fn read_paragraph(
    location: DocumentSourceLocation, paragraph: &Paragraph, column_span: u16, two_paragraph_cell: bool,
) -> Result<FormSourceParagraph, EditDocumentError> {
    if paragraph.text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}')) {
        return Err(UNSUPPORTED);
    }
    let character_shapes = character_shapes(paragraph).ok_or(UNSUPPORTED)?;
    Ok(FormSourceParagraph { location, text: paragraph.text.clone(), character_shapes, column_span, two_paragraph_cell })
}

fn cell_text_is_fully_rendered(node: &RenderNode, target: CellParagraph, cell_index: usize, source: &[&str]) -> bool {
    let mut text = vec![String::new(); source.len()];
    let mut last_paragraph = 0;
    collect_cell_text(node, node, target, cell_index, &mut text, &mut last_paragraph)
        && text.iter().map(String::as_str).eq(source.iter().copied())
}

fn collect_cell_text(
    root: &RenderNode, node: &RenderNode, target: CellParagraph, cell_index: usize,
    paragraphs: &mut [String], last_paragraph: &mut usize,
) -> bool {
    if !node.visible || node.editor_only { return true; }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if !run.text.is_empty() {
            let Some(context) = run.cell_context.as_ref() else { return false };
            let [path] = context.path.as_slice() else { return false };
            let Some(text) = paragraphs.get_mut(path.cell_para_index) else { return false };
            if run.section_index != Some(target.table.anchor.section)
                || context.parent_para_index != target.table.anchor.paragraph || context.in_textbox
                || path.control_index != target.table.control || path.cell_index != cell_index
                || path.cell_para_index < *last_paragraph || run.char_start != Some(text.chars().count())
                || run.display_or_text() != run.text || run.is_vertical || run.rotation != 0.0
                || run.char_overlap.is_some() || run.field_marker != FieldMarkerType::None
                || node.bbox.width <= 0.0 || node.bbox.height <= 0.0 || !root.bbox.contains(&node.bbox)
            {
                return false;
            }
            *last_paragraph = path.cell_para_index;
            text.push_str(&run.text);
        }
    }
    node.children.iter().all(|child| collect_cell_text(root, child, target, cell_index, paragraphs, last_paragraph))
}
