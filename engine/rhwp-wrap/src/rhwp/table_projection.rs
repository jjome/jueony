use super::{Control, EngineDocument, LayoutDocumentError, Paragraph, RenderNode, RenderNodeType, Table, page_rect};
use crate::{BodyParagraph, PageRange};
use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TableOwnerStep {
    pub control: usize,
    pub cell: usize,
    pub paragraph: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedTableOwner {
    pub anchor: BodyParagraph,
    /// Outer-to-inner route to the paragraph owning this table.
    pub ancestors: Vec<TableOwnerStep>,
    pub control: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedCellText {
    pub paragraph: usize,
    /// Unicode scalar indices in the original cell paragraph.
    pub characters: Range<usize>,
    /// UTF-8 byte position of the verified run start in its source paragraph.
    pub byte_start: usize,
    pub bounds: crate::Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedTableCell {
    pub owner: ProjectedTableOwner,
    /// Canonical model cell index, including for merged cells.
    pub model_cell: usize,
    /// The Cartesian product gives all grid aliases, including the canonical origin.
    pub rows: Range<u32>,
    pub columns: Range<u32>,
    pub bounds: crate::Rect,
    pub page_fragment: bool,
    pub text: Vec<ProjectedCellText>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedRightCaption {
    pub anchor: BodyParagraph,
    pub control: usize,
    /// A verified single caption run, starting at its first visible character.
    pub bounds: crate::Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableCellPage {
    pub index: u32,
    /// Render order, including distinct visible fragments of the same model cell.
    pub cells: Vec<ProjectedTableCell>,
    pub right_captions: Vec<ProjectedRightCaption>,
}

impl EngineDocument {
    pub(crate) fn project_table_cells(&self, range: PageRange) -> Result<Vec<TableCellPage>, LayoutDocumentError> {
        let count = self.core.page_count();
        if range.0.start > range.0.end || range.0.end > count {
            return Err(LayoutDocumentError::InvalidPageRange);
        }
        range.0.map(|index| {
            let tree = self.core.build_page_render_tree(index).map_err(|_| LayoutDocumentError::LayoutFailed)?;
            let mut page = TableCellPage { index, cells: Vec::new(), right_captions: Vec::new() };
            self.collect_table_cells(&tree.root, index, false, None, &mut page.cells);
            collect_right_captions(self, &tree.root, page_rect(tree.root.bbox), false, &page.cells, &mut page.right_captions);
            Ok(page)
        }).collect()
    }

    fn collect_table_cells(
        &self, node: &RenderNode, page: u32, in_body: bool,
        enclosing: Option<(&ProjectedTableOwner, usize)>, cells: &mut Vec<ProjectedTableCell>,
    ) {
        if !node.visible || node.editor_only {
            return;
        }
        let in_body = match &node.node_type {
            RenderNodeType::Body { .. } => true,
            RenderNodeType::MasterPage | RenderNodeType::Header | RenderNodeType::Footer
            | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_) => return,
            _ => in_body,
        };
        if let RenderNodeType::Table(rendered) = &node.node_type {
            if !in_body { return; }
            let resolved = (|| {
                let section = rendered.section_index?;
                let control = rendered.control_index?;
                let (paragraph, steps) = match rendered.cell_context.as_ref() {
                    Some(context) => {
                        // A TableNode appends its own control with placeholder cell coordinates.
                        let (current, ancestors) = context.path.split_last()?;
                        let parent = ancestors.last()?;
                        if context.in_textbox || current.control_index != control
                            || rendered.para_index != Some(parent.cell_para_index)
                        {
                            return None;
                        }
                        (context.parent_para_index, ancestors)
                    }
                    None => (rendered.para_index?, &[][..]),
                };
                let ancestors = steps.iter().map(|step| TableOwnerStep {
                    control: step.control_index, cell: step.cell_index, paragraph: step.cell_para_index,
                }).collect();
                let owner = ProjectedTableOwner { anchor: BodyParagraph { section, paragraph }, ancestors, control };
                if !matches_enclosing_owner(&owner, enclosing) { return None; }
                let mut source = self.core.document().sections.get(section)?.paragraphs.get(paragraph)?;
                for step in &owner.ancestors {
                    source = table_at(source, step.control)?.cells.get(step.cell)?.paragraphs.get(step.paragraph)?;
                }
                Some((table_at(source, control)?, owner))
            })();
            if let Some((table, owner)) = resolved {
                for child in &node.children {
                    if let Some(mut cell) = project_cell(child, table, &owner) {
                        let model_cell = cell.model_cell;
                        if owner.ancestors.is_empty() && cell.rows.len() == 1 && cell.columns.len() == 1 {
                            let address = crate::TableAddress { anchor: owner.anchor, control: owner.control };
                            if !super::cell_geometry::is_direct_cell_owner_on_page(&self.core, address, table, model_cell, page) {
                                cell.text.clear();
                            }
                        }
                        cells.push(cell);
                        self.collect_table_cells(child, page, in_body, Some((&owner, model_cell)), cells);
                    }
                }
            }
            return;
        }
        for child in &node.children {
            self.collect_table_cells(child, page, in_body, enclosing, cells);
        }
    }
}

fn matches_enclosing_owner(
    owner: &ProjectedTableOwner, enclosing: Option<(&ProjectedTableOwner, usize)>,
) -> bool {
    match (owner.ancestors.split_last(), enclosing) {
        (None, None) => true,
        (Some((last, ancestors)), Some((parent, model_cell))) => {
            owner.anchor == parent.anchor && ancestors == parent.ancestors
                && last.control == parent.control && last.cell == model_cell
        }
        _ => false,
    }
}

fn table_at(paragraph: &Paragraph, control: usize) -> Option<&Table> {
    match paragraph.controls.get(control)? {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

fn project_cell(node: &RenderNode, table: &Table, owner: &ProjectedTableOwner) -> Option<ProjectedTableCell> {
    let RenderNodeType::TableCell(rendered) = &node.node_type else { return None };
    if !node.visible || node.editor_only {
        return None;
    }
    let model_cell = match rendered.model_cell_index {
        Some(index) => index as usize,
        None => {
            let mut candidates = table.cells.iter().enumerate()
                .filter(|(_, cell)| cell.row == rendered.row && cell.col == rendered.col);
            let (index, _) = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            index
        }
    };
    let cell = table.cells.get(model_cell)?;
    if cell.row_span == 0 || cell.col_span == 0 {
        return None;
    }
    let rows = u32::from(cell.row)..u32::from(cell.row) + u32::from(cell.row_span);
    let columns = u32::from(cell.col)..u32::from(cell.col) + u32::from(cell.col_span);
    if !rows.contains(&u32::from(rendered.row)) || !columns.contains(&u32::from(rendered.col)) {
        return None;
    }
    if owner.ancestors.is_empty() && rows.len() == 1 && columns.len() == 1
        && (rendered.row_span != 1 || rendered.col_span != 1
            || table.cell_index_at(cell.row, cell.col) != Some(model_cell))
    {
        return None;
    }
    let mut text = Vec::new();
    for child in &node.children {
        collect_text(child, owner, model_cell, &cell.paragraphs, &mut text);
    }
    Some(ProjectedTableCell {
        owner: owner.clone(), model_cell, rows, columns, bounds: page_rect(node.bbox),
        page_fragment: rendered.page_fragment, text,
    })
}

fn collect_text(
    node: &RenderNode, owner: &ProjectedTableOwner, model_cell: usize,
    paragraphs: &[Paragraph], text: &mut Vec<ProjectedCellText>,
) {
    if !node.visible || node.editor_only || matches!(node.node_type,
        RenderNodeType::Table(_) | RenderNodeType::TextBox | RenderNodeType::Group(_))
    {
        return;
    }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        let range = (|| {
            let context = run.cell_context.as_ref()?;
            let (last, ancestors) = context.path.split_last()?;
            if context.in_textbox || context.parent_para_index != owner.anchor.paragraph
                || run.section_index != Some(owner.anchor.section)
                || last.control_index != owner.control || last.cell_index != model_cell
                || !ancestors.iter().map(|step| TableOwnerStep {
                    control: step.control_index, cell: step.cell_index, paragraph: step.cell_para_index,
                }).eq(owner.ancestors.iter().copied())
            {
                return None;
            }
            let paragraph = paragraphs.get(last.cell_para_index)?;
            let start = run.char_start?;
            let len = run.text.chars().count();
            let end = start.checked_add(len)?;
            if len == 0 || start > paragraph.text.len()
                || !paragraph.text.chars().skip(start).take(len).eq(run.text.chars())
            {
                return None;
            }
            Some(ProjectedCellText {
                paragraph: last.cell_para_index, characters: start..end,
                byte_start: paragraph.text.char_indices().nth(start)?.0, bounds: page_rect(node.bbox),
            })
        })();
        text.extend(range);
        return;
    }
    for child in &node.children {
        collect_text(child, owner, model_cell, paragraphs, text);
    }
}

// A right caption can share model indices with header/footer content. The body
// branch, caption tag and cell context must agree before a run is actionable.
fn collect_right_captions(
    engine: &EngineDocument, node: &RenderNode, paper: crate::Rect, in_body: bool,
    cells: &[ProjectedTableCell], captions: &mut Vec<ProjectedRightCaption>,
) {
    use ::rhwp::model::shape::CaptionDirection;
    use ::rhwp::renderer::render_tree::CaptionControlKind;
    if !node.visible || node.editor_only { return; }
    let in_body = match &node.node_type {
        RenderNodeType::Body { .. } => true,
        RenderNodeType::MasterPage | RenderNodeType::Header | RenderNodeType::Footer
        | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_)
        | RenderNodeType::Table(_) | RenderNodeType::TableCell(_) => return,
        _ => in_body,
    };
    if let RenderNodeType::TextLine(line) = &node.node_type {
        if !in_body { return; }
        let candidate = (|| {
            let tag = line.caption_owner?;
            if tag.control_kind != CaptionControlKind::Table || tag.caption_ordinal != 0 { return None; }
            let anchor = BodyParagraph { section: tag.sec_idx, paragraph: tag.para_idx };
            let host = engine.core.document().sections.get(anchor.section)?.paragraphs.get(anchor.paragraph)?;
            let table = table_at(host, tag.control_idx)?;
            if table.repeat_header || table.page_break != ::rhwp::model::table::TablePageBreak::None {
                return None;
            }
            if table.cells.iter().any(|cell| cell.paragraphs.iter().any(|paragraph|
                paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))))
            {
                return None;
            }
            let caption = table.caption.as_ref()?;
            if caption.direction != CaptionDirection::Right { return None; }
            let [paragraph] = caption.paragraphs.as_slice() else { return None };
            if !paragraph.controls.is_empty() || paragraph.text.starts_with(char::is_whitespace) { return None; }

            // Require the full, flat source grid on the audited page.
            let mut seen = std::collections::HashSet::new();
            for cell in cells.iter().filter(|cell| cell.owner.anchor == anchor
                && cell.owner.control == tag.control_idx && cell.owner.ancestors.is_empty())
            {
                if cell.page_fragment || cell.rows.len() != 1 || cell.columns.len() != 1
                    || !seen.insert(cell.model_cell)
                { return None; }
            }
            if seen.len() != table.cells.len() || seen.is_empty() { return None; }

            let mut runs = node.children.iter().filter(|child| child.visible && !child.editor_only);
            let child = runs.next()?;
            if runs.next().is_some() { return None; }
            let RenderNodeType::TextRun(run) = &child.node_type else { return None };
            let context = run.cell_context.as_ref()?;
            let [step] = context.path.as_slice() else { return None };
            if context.in_textbox || context.parent_para_index != anchor.paragraph
                || step.control_index != tag.control_idx || step.cell_index != super::objects::TABLE_CAPTION_CELL
                || step.cell_para_index != 0 || run.char_start != Some(0)
                || run.text.is_empty() || run.text != paragraph.text || run.is_vertical
                || run.rotation != 0.0 || run.display_text.as_deref().is_some_and(|display| display != run.text)
            { return None; }
            let bounds = page_rect(child.bbox);
            if ![paper.width, paper.height, bounds.x, bounds.y, bounds.width, bounds.height]
                .into_iter().all(f64::is_finite)
                || bounds.width <= 0.0 || bounds.height <= 0.0 || bounds.x < 0.0
                || bounds.x >= paper.width || bounds.y < 0.0 || bounds.y >= paper.height
                || bounds.x + bounds.width <= paper.width + 0.01
            { return None; }
            Some(ProjectedRightCaption { anchor, control: tag.control_idx, bounds })
        })();
        captions.extend(candidate);
        return;
    }
    for child in &node.children {
        collect_right_captions(engine, child, paper, in_body, cells, captions);
    }
}

#[cfg(test)]
mod right_caption_tests {
    use super::*;
    use crate::DocumentFormat;
    use ::rhwp::model::shape::CaptionDirection;

    #[test]
    fn same_address_caption_is_refused_in_header_footer_and_cut_cell_projections() {
        let bytes = include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = crate::open_document(bytes).unwrap();
            let table = seed.inner.core.document_mut().sections[0].paragraphs[1].controls.iter_mut()
                .find_map(|control| match control { Control::Table(table) => Some(table), _ => None }).unwrap();
            let caption = table.caption.as_mut().unwrap();
            caption.direction = CaptionDirection::Right;
            caption.spacing = 3500;
            caption.paragraphs.remove(0);
            let paragraph = &mut caption.paragraphs[0];
            paragraph.delete_text_at(0, paragraph.text.chars().count());
            paragraph.insert_text_at(0, "Caption proof");
            let document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let page = document.project_table_cells(PageRange(0..1)).unwrap().remove(0);
            assert_eq!(page.right_captions.len(), 1, "{format:?}");
            let root = document.inner.core.build_page_render_tree(0).unwrap().root;
            let paper = page_rect(root.bbox);
            for as_footer in [false, true] {
                let mut outside = root.clone();
                assert!(replace_body_branch(&mut outside, as_footer));
                let mut warnings = Vec::new();
                collect_right_captions(&document.inner, &outside, paper, false, &page.cells, &mut warnings);
                assert!(warnings.is_empty());
            }
            let mut fragments = page.cells.clone();
            for cell in &mut fragments { cell.page_fragment = true; }
            let mut warnings = Vec::new();
            collect_right_captions(&document.inner, &root, paper, false, &fragments, &mut warnings);
            assert!(warnings.is_empty());
            println!("{format:?}: genuine body proof rejected with identical header/footer tags and cut cells");
        }
    }

    fn replace_body_branch(node: &mut RenderNode, as_footer: bool) -> bool {
        if matches!(node.node_type, RenderNodeType::Body { .. }) {
            node.node_type = if as_footer { RenderNodeType::Footer } else { RenderNodeType::Header };
            return true;
        }
        node.children.iter_mut().any(|child| replace_body_branch(child, as_footer))
    }
}
