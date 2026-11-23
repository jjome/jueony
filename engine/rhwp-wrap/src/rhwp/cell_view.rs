use ::rhwp::renderer::layout::CellContext;
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::{body_table, page_rect, parse_body_caret_rect, scalar_json_field, Control, EngineDocument};
use crate::{BodyParagraph, CaretRect, CellViewPosition, NestedTableOwner, TableAddress, TableCellRegion};

type PathEntry = (usize, usize, usize);

impl EngineDocument {
    pub(crate) fn view_page_count(&self) -> u32 {
        self.core.page_count()
    }

    pub(crate) fn view_cell_hit(&self, page: u32, x: f64, y: f64) -> Option<(CellViewPosition, CaretRect)> {
        if page >= self.core.page_count() || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let encoded = self.core.hit_test_native(page, x, y).ok()?;
        let (root, path, scalar, caret) = parse_hit(&encoded)?;
        let mut table = body_table(&self.core, root)?;
        let mut owners = Vec::new();
        for (index, &(_, cell, paragraph)) in path.iter().enumerate() {
            let cell = table.cells.get(cell)?;
            let Some(&(control, _, _)) = path.get(index + 1) else {
                let text = cell.paragraphs.get(paragraph)?.text.as_str();
                let byte = text.char_indices().map(|(byte, _)| byte).chain([text.len()]).nth(scalar)?;
                return Some((CellViewPosition { root, owners, row: cell.row, column: cell.col, paragraph, byte }, caret));
            };
            let Control::Table(nested) = cell.paragraphs.get(paragraph)?.controls.get(control)? else { return None };
            owners.push(NestedTableOwner { row: cell.row, column: cell.col, paragraph, control });
            table = nested;
        }
        None
    }

    pub(crate) fn view_table_regions(
        &self, page: u32, root: TableAddress, owners: &[NestedTableOwner],
    ) -> Vec<TableCellRegion> {
        let Some((path, control)) = self.view_path(root, owners) else { return Vec::new() };
        let Ok(tree) = self.core.build_page_render_tree(page) else { return Vec::new() };
        let mut regions = Vec::new();
        visit(&tree.root, &mut |node| {
            let RenderNodeType::Table(table) = &node.node_type else { return };
            let matches_context = match (&table.cell_context, path.is_empty()) {
                (None, true) => table.para_index == Some(root.anchor.paragraph),
                (Some(context), false) => matches_table_path(context, root.anchor.paragraph, &path, control),
                _ => false,
            };
            if table.section_index != Some(root.anchor.section) || table.control_index != Some(control) || !matches_context {
                return;
            }
            regions.extend(node.children.iter().filter_map(|node| {
                let RenderNodeType::TableCell(cell) = &node.node_type else { return None };
                (node.visible && !node.editor_only && !cell.page_fragment).then(|| TableCellRegion {
                    table: root, row: cell.row, column: cell.col, bounds: page_rect(node.bbox),
                })
            }));
        });
        regions
    }

    pub(crate) fn view_cell_caret(&self, position: &CellViewPosition) -> Option<CaretRect> {
        let text = self.view_cell(position.root, &position.owners, position.row, position.column)?
            .paragraphs.get(position.paragraph)?.text.as_str();
        text.get(..position.byte)?;
        // Only publish a caret returned by native hit testing for the exact source and byte.
        for page in 0..self.core.page_count() {
            let regions = self.view_table_regions(page, position.root, &position.owners);
            let Some(region) = regions.iter().find(|r| (r.row, r.column) == (position.row, position.column)) else { continue };
            let tree = self.core.build_page_render_tree(page).ok()?;
            let mut probe = Vec::new();
            visit(&tree.root, &mut |node| {
                if matches!(node.node_type, RenderNodeType::TextRun(_)) {
                    let bounds = page_rect(node.bbox);
                    let y = bounds.y + bounds.height / 2.0;
                    if y >= region.bounds.y && y < region.bounds.y + region.bounds.height
                        && bounds.x >= region.bounds.x && bounds.x < region.bounds.x + region.bounds.width {
                        probe.push((bounds.x, (bounds.x + bounds.width).min(region.bounds.x + region.bounds.width - 0.001), y));
                    }
                }
            });
            let b = region.bounds;
            probe.push((b.x + 0.001, b.x + b.width - 0.001, b.y + b.height / 2.0));
            for (mut left, mut right, y) in probe {
                for _ in 0..24 {
                    let x = (left + right) / 2.0;
                    let Some((hit, caret)) = self.view_cell_hit(page, x, y) else { break };
                    if hit.root != position.root || hit.owners != position.owners || hit.row != position.row
                        || hit.column != position.column || hit.paragraph != position.paragraph {
                        break;
                    }
                    if hit.byte == position.byte { return Some(caret); }
                    if hit.byte < position.byte { left = x; } else { right = x; }
                }
            }
        }
        None
    }

    fn view_path(&self, root: TableAddress, owners: &[NestedTableOwner]) -> Option<(Vec<PathEntry>, usize)> {
        let mut table = body_table(&self.core, root)?;
        let mut control = root.control;
        let mut path = Vec::new();
        for owner in owners {
            let index = table.cells.iter().position(|cell| (cell.row, cell.col) == (owner.row, owner.column))?;
            path.push((control, index, owner.paragraph));
            let Control::Table(nested) = table.cells[index].paragraphs.get(owner.paragraph)?.controls.get(owner.control)?
                else { return None };
            control = owner.control;
            table = nested;
        }
        Some((path, control))
    }
}

fn visit(node: &RenderNode, visit_node: &mut impl FnMut(&RenderNode)) {
    if node.visible && !node.editor_only {
        visit_node(node);
        for child in &node.children {
            visit(child, visit_node);
        }
    }
}

fn matches_table_path(context: &CellContext, paragraph: usize, path: &[PathEntry], control: usize) -> bool {
    !context.in_textbox && context.parent_para_index == paragraph && context.path.len() == path.len() + 1
        && context.path.last().is_some_and(|entry| entry.control_index == control)
        && context.path.iter().zip(path).all(|(entry, &expected)| {
            (entry.control_index, entry.cell_index, entry.cell_para_index) == expected
        })
}

fn parse_hit(encoded: &str) -> Option<(TableAddress, Vec<PathEntry>, usize, CaretRect)> {
    let mut fields = encoded.strip_prefix('{')?.strip_suffix('}')?.splitn(8, ',');
    let section = scalar_json_field(fields.next()?, "\"sectionIndex\"")?;
    let _: usize = scalar_json_field(fields.next()?, "\"paragraphIndex\"")?;
    let scalar = scalar_json_field(fields.next()?, "\"charOffset\"")?;
    let paragraph = scalar_json_field(fields.next()?, "\"parentParaIndex\"")?;
    let control = scalar_json_field(fields.next()?, "\"controlIndex\"")?;
    let cell = scalar_json_field(fields.next()?, "\"cellIndex\"")?;
    let cell_paragraph = scalar_json_field(fields.next()?, "\"cellParaIndex\"")?;
    let (path, caret) = fields.next()?.strip_prefix("\"cellPath\":[{")?.split_once("}],\"cursorRect\":")?;
    let path = path.split("},{").map(|entry| {
        let mut parts = entry.split(',');
        let control = scalar_json_field(parts.next()?, "\"controlIndex\"")?;
        let cell = scalar_json_field(parts.next()?, "\"cellIndex\"")?;
        let paragraph = scalar_json_field(parts.next()?, "\"cellParaIndex\"")?;
        parts.next().is_none().then_some((control, cell, paragraph))
    }).collect::<Option<Vec<_>>>()?;
    if path.first().copied()? != (control, cell, cell_paragraph) || path.len() > 9 { return None; }
    Some((TableAddress { anchor: BodyParagraph { section, paragraph }, control }, path, scalar, parse_body_caret_rect(caret)?))
}
