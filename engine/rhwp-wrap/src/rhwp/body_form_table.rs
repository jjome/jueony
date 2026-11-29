use ::rhwp::model::{control::Control, paragraph::Paragraph, raw_provenance::section_model_digest};
use ::rhwp::renderer::render_tree::{FieldMarkerType, RenderNode, RenderNodeType};

use super::{
    body_table, page_rect, resolve_cell_paragraph, supports_plain_body_edit, EngineDocument,
    preservation::{character_shapes, copy_section_model, erase_text_for_structure_check, form_resource_state,
        raw_section_can_rebuild, ResourceState},
    table_rows::complete_table_fragment,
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
}

pub struct FlatTableForm {
    pub paragraphs: Vec<FormSourceParagraph>,
    /// Stored direct story paragraphs and their read-only body hosts.
    pub story_paragraphs: Vec<DirectStoryFormParagraph>,
    table: TableAddress,
    page: u32,
    page_count: u32,
    cell_geometry: Vec<Rect>,
    story_bands: Vec<(HeaderFooterAddress, Vec<u32>)>,
    structure: [u8; 32],
    resources: ResourceState,
}

impl FlatTableForm {
    /// Check the same table, physical page, cell rectangles and story owners after editing.
    pub fn same_grid(&self, other: &Self) -> bool {
        self.table == other.table && self.page == other.page && self.page_count == other.page_count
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
        let table = self.comparison_source_table(MAX_CELLS).ok_or(UNSUPPORTED)?;
        let address = table.address;
        let page = self.flat_fill_grid_page(address)?;
        let table_model = body_table(&self.core, address).ok_or(UNSUPPORTED)?;
        let tree = self.core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let fragment = complete_table_fragment(&tree.root, address, table.dimensions.0, table.dimensions.1)
            .map_err(|_| UNSUPPORTED)?.ok_or(UNSUPPORTED)?;
        let mut rendered_cells = fragment.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::TableCell(_)));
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
                    paragraphs.push(read_paragraph(DocumentSourceLocation::Body(body), original)?);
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
                if cell.span != (1, 1) || cell.paragraphs.len() != 1 { return Err(UNSUPPORTED); }
                let target = CellParagraph { table: address, row: cell.start.0, column: cell.start.1, paragraph: 0 };
                let resolved = resolve_cell_paragraph(&self.core, target)?;
                let rendered = rendered_cells.next().ok_or(UNSUPPORTED)?;
                if !cell_text_is_fully_rendered(rendered, target, resolved.index, cell.paragraphs[0])
                    || table_model.cell_index_at(target.row, target.column) != Some(resolved.index)
                {
                    return Err(UNSUPPORTED);
                }
                let mut rect = page_rect(rendered.bbox);
                rect.x -= origin.x;
                rect.y -= origin.y;
                geometry.push(rect);
                paragraphs.push(read_paragraph(DocumentSourceLocation::Cell(target), resolved.paragraph)?);
                erase_text_for_structure_check(&mut table_copy.cells[resolved.index].paragraphs[0]);
            }
        }
        if rendered_cells.next().is_some() || geometry.len() != table.cells.len() { return Err(UNSUPPORTED); }
        let story_bands = self.append_direct_form_stories(section, &mut model, &mut story_paragraphs)?;

        Ok(FlatTableForm {
            paragraphs, story_paragraphs, table: address, page, page_count: self.core.page_count(), cell_geometry: geometry, story_bands,
            structure: section_model_digest(&model), resources: form_resource_state(document),
        })
    }
}

fn read_paragraph(
    location: DocumentSourceLocation, paragraph: &Paragraph,
) -> Result<FormSourceParagraph, EditDocumentError> {
    if paragraph.text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}')) {
        return Err(UNSUPPORTED);
    }
    let character_shapes = character_shapes(paragraph).ok_or(UNSUPPORTED)?;
    Ok(FormSourceParagraph { location, text: paragraph.text.clone(), character_shapes })
}

fn cell_text_is_fully_rendered(node: &RenderNode, target: CellParagraph, cell_index: usize, source: &str) -> bool {
    let mut text = String::new();
    collect_cell_text(node, node, target, cell_index, &mut text) && text == source
}

fn collect_cell_text(
    root: &RenderNode, node: &RenderNode, target: CellParagraph, cell_index: usize, text: &mut String,
) -> bool {
    if !node.visible || node.editor_only { return true; }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if !run.text.is_empty() {
            let Some(context) = run.cell_context.as_ref() else { return false };
            let [path] = context.path.as_slice() else { return false };
            if run.section_index != Some(target.table.anchor.section)
                || context.parent_para_index != target.table.anchor.paragraph || context.in_textbox
                || path.control_index != target.table.control || path.cell_index != cell_index
                || path.cell_para_index != target.paragraph || run.char_start != Some(text.chars().count())
                || run.display_or_text() != run.text || run.is_vertical || run.rotation != 0.0
                || run.char_overlap.is_some() || run.field_marker != FieldMarkerType::None
                || node.bbox.width <= 0.0 || node.bbox.height <= 0.0 || !root.bbox.contains(&node.bbox)
            {
                return false;
            }
            text.push_str(&run.text);
        }
    }
    node.children.iter().all(|child| collect_cell_text(root, child, target, cell_index, text))
}
