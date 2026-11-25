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
pub struct TableCellPage {
    pub index: u32,
    /// Render order, including distinct visible fragments of the same model cell.
    pub cells: Vec<ProjectedTableCell>,
}

impl EngineDocument {
    pub(crate) fn project_table_cells(&self, range: PageRange) -> Result<Vec<TableCellPage>, LayoutDocumentError> {
        let count = self.core.page_count();
        if range.0.start > range.0.end || range.0.end > count {
            return Err(LayoutDocumentError::InvalidPageRange);
        }
        range.0.map(|index| {
            let tree = self.core.build_page_render_tree(index).map_err(|_| LayoutDocumentError::LayoutFailed)?;
            let mut page = TableCellPage { index, cells: Vec::new() };
            self.collect_table_cells(&tree.root, index, false, None, &mut page.cells);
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
